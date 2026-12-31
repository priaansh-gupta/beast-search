import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  BeastClient,
  BeastSearchError,
  CLI_TIMEOUT_GRACE_MS,
  DEFAULT_MAX_BUFFER_BYTES,
  DEFAULT_TIMEOUT_MS,
  RETRYABLE_ERROR_CODES,
  binaryNameForPlatform,
  isRetryable,
  isRetryableErrorCode,
  parseErrorEnvelope,
  resolveBinary,
  resolveInvocation,
} from "../src/index.ts";

describe("resolveBinary", () => {
  it("picks bs.exe on win32 and bs on posix", () => {
    assert.equal(binaryNameForPlatform("win32"), "bs.exe");
    assert.equal(binaryNameForPlatform("linux"), "bs");
    assert.equal(binaryNameForPlatform("darwin"), "bs");
  });

  it("prefers explicit binary over BS_BIN and PATH", () => {
    const resolved = resolveBinary({
      binary: "/custom/bs",
      env: { BS_BIN: "/env/bs", PATH: "/usr/bin" },
      exists: () => true,
    });
    assert.equal(resolved, "/custom/bs");
  });

  it("uses BS_BIN when explicit binary is unset", () => {
    const resolved = resolveBinary({
      env: { BS_BIN: "C:\\tools\\bs.exe", PATH: "C:\\Windows" },
      platform: "win32",
      exists: () => false,
    });
    assert.equal(resolved, "C:\\tools\\bs.exe");
  });

  it("finds executable on PATH using platform binary name", () => {
    const seen = [];
    const resolved = resolveBinary({
      env: { PATH: "/opt/bin:/usr/local/bin" },
      platform: "linux",
      exists: (candidate) => {
        seen.push(candidate);
        return candidate.endsWith("bs");
      },
    });
    assert.equal(seen.length, 1);
    assert.match(resolved, /opt[\\/]bin[\\/]bs$/);
  });

  it("never returns bs.cmd / bs.CMD / bs.bat directly on Windows and unwraps npm bin/bs.js", () => {
    const jsPath = "C:\\npm\\node_modules\\@priaansh-gupta\\beast-search\\bin\\bs.js";
    const resolved = resolveBinary({
      env: { PATH: "C:\\npm", HOME: "C:\\empty", USERPROFILE: "C:\\empty" },
      platform: "win32",
      exists: (candidate) =>
        candidate === "C:\\npm\\bs.CMD" ||
        candidate === jsPath,
      readdir: () => [],
    });
    assert.equal(resolved, jsPath);

    const inv = resolveInvocation({
      env: { PATH: "C:\\npm;C:\\node", HOME: "C:\\empty", USERPROFILE: "C:\\empty" },
      platform: "win32",
      exists: (candidate) =>
        candidate === "C:\\npm\\bs.CMD" ||
        candidate === jsPath ||
        candidate === "C:\\node\\node.exe",
      readdir: () => [],
    });
    assert.equal(inv.binary, "C:\\node\\node.exe");
    assert.deepEqual(inv.prefixArgs, [jsPath]);

    // When only bs.bat exists with no sibling bs.js, fall back to bs.exe (never bs.bat).
    const fallback = resolveBinary({
      env: { PATH: "C:\\tools", HOME: "C:\\empty", USERPROFILE: "C:\\empty" },
      platform: "win32",
      exists: (candidate) => candidate.endsWith("bs.bat"),
      readdir: () => [],
    });
    assert.equal(fallback, "bs.exe");
  });

  it("uses BS_BINARY_PATH when valid and picks newest ~/.cache/beast-search/v*/bs.exe", () => {
    const fromBp = resolveBinary({
      env: { BS_BINARY_PATH: "C:\\custom\\bs.exe", PATH: "C:\\npm" },
      platform: "win32",
      exists: (candidate) => candidate === "C:\\custom\\bs.exe",
      readdir: () => [],
    });
    assert.equal(fromBp, "C:\\custom\\bs.exe");

    const newest = resolveBinary({
      env: { PATH: "C:\\empty", USERPROFILE: "C:\\Users\\dev" },
      platform: "win32",
      exists: (candidate) => candidate.endsWith("bs.exe") && candidate.includes("beast-search"),
      readdir: () => ["v0.4.7", "v0.4.8", "v0.10.0", "notes"],
    });
    assert.match(newest, /v0\.10\.0[\\/]bs\.exe$/);
  });

  it("passes &, |, ^, % metacharacters verbatim without a shell", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async (opts) => {
        calls.push(opts);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });
    const nasty = "a & b | c ^ d %PATH%";
    await client.search(nasty, { limit: 0 });
    assert.deepEqual(calls[0].args, ["search", nasty, "--limit", "0", "--json"]);
  });

  it("refuses to spawn a Windows .cmd/.bat shim with no adjacent bin/bs.js (B10)", () => {
    assert.throws(
      () =>
        resolveBinary({
          binary: "C:\\nonexistent\\bs.cmd",
          platform: "win32",
          exists: () => false,
        }),
      /Refusing to use Windows batch shim/i,
    );
    assert.throws(
      () =>
        resolveBinary({
          env: { BS_BIN: "C:\\nonexistent\\bs.bat" },
          platform: "win32",
          exists: () => false,
        }),
      /Refusing to use Windows batch shim/i,
    );
    if (process.platform === "win32") {
      assert.throws(
        () => new BeastClient({ binary: "C:\\nonexistent\\bs.cmd" }),
        /Refusing to use Windows batch shim/i,
      );
    }
  });

  it("passes shared Windows safe-spawn injection vectors verbatim without a shell", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async (opts) => {
        calls.push(opts.args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });
    for (const vec of ["arg with spaces", "& dir", "| calc"]) {
      await client.search(vec);
    }
    assert.deepEqual(calls, [
      ["search", "arg with spaces", "--json"],
      ["search", "& dir", "--json"],
      ["search", "| calc", "--json"],
    ]);
  });
});

describe("parseErrorEnvelope", () => {
  it("decodes self-healing JSON envelopes and mirrors error -> code (B9)", () => {
    const env = parseErrorEnvelope(
      JSON.stringify({
        error: "unknown config key",
        why: "no such key 'foo'",
        suggestion: "Use one of: mode, tools, allow_local_roots.",
        example: "bs config set mode lean",
      }),
    );
    assert.equal(env.error, "unknown config key");
    assert.equal(env.code, "unknown config key");
    assert.equal(env.why, "no such key 'foo'");
    assert.equal(env.suggestion, "Use one of: mode, tools, allow_local_roots.");
    assert.equal(env.example, "bs config set mode lean");
  });

  it("falls back safely for non-JSON stderr", () => {
    const env = parseErrorEnvelope("boom: permission denied", "", 2);
    assert.equal(env.error, "command failed");
    assert.equal(env.why, "boom: permission denied");
  });
});

describe("BeastClient", () => {
  it("builds typed --json argument arrays without a shell", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async (opts) => {
        calls.push(opts);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });

    await client.search("rust async", { limit: 5 });
    await client.fetch("https://example.com", { format: "md", raw: true, outline: true, noLinks: true });
    await client.docs("tokio", { query: "select", version: "1.40", ecosystem: "docsrs", limit: 4 });
    await client.research("zero trust", { depth: 2, perDomain: 3, noAcademic: true });
    await client.jobs({ query: "rust", company: "acme", remote: true, limit: 10 });
    await client.papers("rag", { sources: ["arxiv", "openalex"], limit: 3 });
    await client.audit("https://example.com", { keywords: true, cro: true, maxGraphPages: 2 });
    await client.hunter("octocat", { handle: true, limit: 20 });
    await client.local("todo", { sessions: true, mode: "hybrid", allowLocalRoots: ["/repo"] });
    await client.colors("contrast", { a: "#000000", b: "#ffffff" });
    await client.pkg("serde", { ecosystem: "crates", advisories: true });
    await client.git("owner/repo", { diagram: true, limit: 5 });
    await client.git("owner/repo", { reverse: true, historyFile: "src/main.rs", limit: 5 });

    assert.deepEqual(calls[0].args, ["search", "rust async", "--limit", "5", "--json"]);
    assert.deepEqual(calls[1].args, [
      "fetch",
      "https://example.com",
      "--format",
      "md",
      "--raw",
      "--outline",
      "--no-links",
      "--json",
    ]);
    assert.deepEqual(calls[2].args, [
      "docs",
      "tokio",
      "--query",
      "select",
      "--version",
      "1.40",
      "--ecosystem",
      "docsrs",
      "--limit",
      "4",
      "--json",
    ]);
    assert.deepEqual(calls[3].args, [
      "research",
      "zero trust",
      "--depth",
      "2",
      "--per-domain",
      "3",
      "--no-academic",
      "--json",
    ]);
    assert.deepEqual(calls[4].args, [
      "jobs",
      "rust",
      "--company",
      "acme",
      "--remote",
      "--limit",
      "10",
      "--json",
    ]);
    assert.deepEqual(calls[5].args, ["papers", "rag", "--source", "arxiv,openalex", "--limit", "3", "--json"]);
    assert.deepEqual(calls[6].args, [
      "audit",
      "https://example.com",
      "--keywords",
      "--cro",
      "--max-graph-pages",
      "2",
      "--json",
    ]);
    assert.deepEqual(calls[7].args, ["hunter", "octocat", "--handle", "--limit", "20", "--json"]);
    assert.deepEqual(calls[8].args, [
      "local",
      "todo",
      "--sessions",
      "--allow-local-root",
      "/repo",
      "--mode",
      "hybrid",
      "--json",
    ]);
    assert.deepEqual(calls[9].args, ["colors", "contrast", "#000000", "#ffffff", "--json"]);
    assert.deepEqual(calls[10].args, [
      "pkg",
      "serde",
      "--ecosystem",
      "crates",
      "--advisories",
      "true",
      "--json",
    ]);
    assert.deepEqual(calls[11].args, ["git", "owner/repo", "--diagram", "--limit", "5", "--json"]);
    assert.deepEqual(calls[12].args, [
      "git",
      "owner/repo",
      "--reverse",
      "--history",
      "src/main.rs",
      "--limit",
      "5",
      "--json",
    ]);
  });

  it("handles Wave 5 config and runtimeAssetsStatus helpers", async () => {
    const calls = [];
    const statusPayload = {
      ready: true,
      version: "0.5.0",
      bytes: 1024,
      cache_dir: "/tmp/bs-cache",
      compact_extract_ready: true,
      static_embed_ready: true,
      last_error: null,
    };
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async (opts) => {
        calls.push(opts.args);
        if (opts.args[0] === "status") {
          return { stdout: JSON.stringify(statusPayload), stderr: "", exitCode: 0 };
        }
        if (opts.args[1] === "get") return { stdout: "lean\n", stderr: "", exitCode: 0 };
        if (opts.args[1] === "set") return { stdout: "updated\n", stderr: "", exitCode: 0 };
        if (opts.args[1] === "list") {
          return { stdout: "mode = lean\n", stderr: "", exitCode: 0 };
        }
        return { stdout: "reset /tmp/config.toml\n", stderr: "", exitCode: 0 };
      },
    });

    assert.equal(await client.configGet("mode"), "lean");
    assert.equal(await client.configSet("mode", "full"), "updated");
    assert.deepEqual(await client.configList(), { mode: "lean" });
    assert.equal((await client.configReset()).reset, true);
    const status = await client.runtimeAssetsStatus();
    assert.deepEqual(status, statusPayload);
    assert.deepEqual(calls[4], ["status", "--json"]);
    assert.equal("localAiStatus" in client, false);
    assert.equal("localAiSetTier" in client, false);
  });

  it("invokes lifecycle hooks in order and emits BeastSearchError on failure", async () => {
    const events = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      hooks: [
        {
          beforeCall: (e) => events.push(`before:${e.command}`),
          afterCall: (e) => events.push(`after:${e.command}`),
          onError: (e) => events.push(`error:${e.command}:${e.error?.code}`),
        },
      ],
      runner: async (opts) => {
        if (opts.args[1] === "ok") {
          return { stdout: "{}", stderr: "", exitCode: 0 };
        }
        return {
          stdout: "",
          stderr: JSON.stringify({
            error: "request timed out",
            why: "host took too long",
            suggestion: "Increase --timeout.",
            example: "bs fetch https://example.com --timeout 60000",
          }),
          exitCode: 1,
        };
      },
    });

    await client.search("ok");
    await assert.rejects(
      () => client.search("slow"),
      (err) => {
        assert.ok(err instanceof BeastSearchError);
        assert.equal(err.code, "request timed out");
        assert.equal(err.why, "host took too long");
        assert.equal(err.suggestion, "Increase --timeout.");
        assert.equal(err.example, "bs fetch https://example.com --timeout 60000");
        assert.equal(err.exitCode, 1);
        return true;
      },
    );

    assert.deepEqual(events, [
      "before:search",
      "after:search",
      "before:search",
      "error:search:request timed out",
    ]);
  });

  it("handles Wave D and Wave E commands and nested ErrorEnvelope", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async (opts) => {
        calls.push(opts.args);
        if (opts.args[0] === "config") {
          return { stdout: "ok\n", stderr: "", exitCode: 0 };
        }
        return { stdout: JSON.stringify({ items: [], ok: true }), stderr: "", exitCode: 0 };
      },
    });

    await client.academiaUni("MIT,ETH", { country: "US", compare: true, limit: 5 });
    await client.academiaScholarships({ query: "CS", country: "DE", level: "masters", ics: "s.ics", limit: 8 });
    await client.academiaTests({ query: "GRE", country: "US", liveDates: true, limit: 3 });
    await client.academiaVisa({ country: "GB" });
    await client.academiaExchanges({ query: "erasmus", region: "EU", level: "ug", registries: true });
    await client.startups("ai", {
      mode: "sponsors",
      batch: "W24",
      country: "US",
      type: "grant",
      openOnly: true,
      equityFree: true,
      ics: "g.ics",
      limit: 6,
    });
    assert.equal(await client.configSourcesList(), "ok");
    await client.configSourcesInit("news");
    await client.configSourcesValidate("jobs");
    await client.configSourcesImportOpml("in.opml");
    await client.configSourcesExportOpml("out.opml");
    await client.communities("rust", { platforms: ["discord", "reddit"], persona: "developer", limit: 15 });
    await client.music("ambient", { kind: "lyrics", source: "lrclib", artist: "eno", limit: 4 });
    await client.sponsors("tokio", { handle: "tokio-rs", url: "https://tokio.rs", limit: 12 });

    assert.deepEqual(calls, [
      ["academia", "uni", "MIT,ETH", "--country", "US", "--compare", "--limit", "5", "--json"],
      ["academia", "scholarships", "CS", "--country", "DE", "--level", "masters", "--ics", "s.ics", "--limit", "8", "--json"],
      ["academia", "tests", "GRE", "--country", "US", "--live-dates", "--limit", "3", "--json"],
      ["academia", "visa", "--country", "GB", "--json"],
      ["academia", "exchanges", "erasmus", "--region", "EU", "--level", "ug", "--registries", "--json"],
      ["startups", "ai", "--mode", "sponsors", "--batch", "W24", "--country", "US", "--type", "grant", "--open-only", "--equity-free", "--ics", "g.ics", "--limit", "6", "--json"],
      ["config", "sources", "list"],
      ["config", "sources", "init", "news"],
      ["config", "sources", "validate", "jobs"],
      ["config", "sources", "import-opml", "in.opml"],
      ["config", "sources", "export-opml", "out.opml"],
      ["communities", "rust", "--platform", "discord,reddit", "--persona", "developer", "--limit", "15", "--json"],
      ["music", "ambient", "--kind", "lyrics", "--source", "lrclib", "--artist", "eno", "--limit", "4", "--json"],
      ["sponsors", "tokio", "--handle", "tokio-rs", "--url", "https://tokio.rs", "--limit", "12", "--json"],
    ]);

    const nested = parseErrorEnvelope(
      JSON.stringify({
        error: {
          code: "INVALID_FLAG",
          message: "unknown flag: --limt",
          retryable: false,
          did_you_mean: ["--limit"],
          retry_example: "bs communities rust --limit 5",
          hint: "Did you mean '--limit'?",
        },
      }),
    );
    assert.equal(nested.code, "INVALID_FLAG");
    assert.equal(nested.message, "unknown flag: --limt");
    assert.equal(nested.retryable, false);
    assert.deepEqual(nested.did_you_mean, ["--limit"]);
    assert.equal(nested.retry_example, "bs communities rust --limit 5");
    assert.equal(nested.hint, "Did you mean '--limit'?");
  });

  it("builds Wave F args (investors, visas, music sfx, local file intel)", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });
    await client.investors("climate", { stage: "seed", sector: "energy", geo: "US", limit: 10 });
    await client.visas("GB", { type: "startup", live: true });
    await client.shop("3017620422003", { kind: "barcode", country: "FR", currency: "EUR", limit: 5 });
    await client.deals("laptop", { category: "tech", region: "US", limit: 8 });
    await client.deals(undefined, { category: "games", limit: 5 });
    await client.music("thunder", { kind: "sfx", source: "openverse", licenseType: "commercial", audioSource: "freesound", limit: 5 });
    await client.local(undefined, { props: "a.bin", allDrives: true, listArchive: "a.zip", duplicates: true, scan: "a.bin", checkScanners: true, gitStatus: "." });

    assert.deepEqual(calls, [
      ["investors", "climate", "--stage", "seed", "--sector", "energy", "--geo", "US", "--limit", "10", "--json"],
      ["visas", "--country", "GB", "--type", "startup", "--live", "--json"],
      ["shop", "3017620422003", "--kind", "barcode", "--country", "FR", "--currency", "EUR", "--limit", "5", "--json"],
      ["deals", "laptop", "--category", "tech", "--region", "US", "--limit", "8", "--json"],
      ["deals", "--category", "games", "--limit", "5", "--json"],
      ["music", "thunder", "--kind", "sfx", "--source", "openverse", "--license-type", "commercial", "--audio-source", "freesound", "--limit", "5", "--json"],
      ["local", "--props", "a.bin", "--all-drives", "--list-archive", "a.zip", "--duplicates", "--scan", "a.bin", "--check-scanners", "--git-status", ".", "--json"],
    ]);
  });

  it("builds prospects, legal, safety, watch args", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });

    await client.prospects("devtools", {
      mode: "b2b",
      sources: ["hn", "github"],
      atsSlugs: ["stripe"],
      appId: "12345",
      country: "us",
      limit: 15,
    });
    await client.legal("privacy", { country: "eu", kind: "regulation", limit: 10 });
    await client.legal(undefined, { country: "us", listSources: true });
    await client.safety("honda civic", { category: "vehicle-recall", year: 2022, limit: 8 });
    await client.watchStatus({ stateFile: "watch.json" });
    await client.watchPrice("sku-1", {
      priceCents: 1999,
      currency: "USD",
      stock: "in_stock",
      url: "https://example.com/p",
      stateFile: "watch.json",
    });
    await client.watchPage("changelog", {
      url: "https://example.com/changelog",
      stateFile: "watch.json",
    });

    assert.deepEqual(calls, [
      ["prospects", "devtools", "--mode", "b2b", "--source", "hn,github", "--ats", "stripe", "--app-id", "12345", "--country", "us", "--limit", "15", "--json"],
      ["legal", "privacy", "--country", "eu", "--kind", "regulation", "--limit", "10", "--json"],
      ["legal", "--country", "us", "--list-sources", "--json"],
      ["safety", "honda civic", "--category", "vehicle-recall", "--year", "2022", "--limit", "8", "--json"],
      ["watch", "status", "--state-file", "watch.json", "--json"],
      ["watch", "price", "sku-1", "--price-cents", "1999", "--currency", "USD", "--stock", "in_stock", "--url", "https://example.com/p", "--state-file", "watch.json", "--json"],
      ["watch", "page", "changelog", "--url", "https://example.com/changelog", "--state-file", "watch.json", "--json"],
    ]);
  });

  it("emits --json-body and not --json in extract() (B16)", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: "", stderr: "", exitCode: 0 };
      },
    });
    await client.extract("post", "https://example.com/api", "out.json", {
      jsonBody: '{"hello":"world"}',
    });
    const args = calls[0];
    assert.deepEqual(args, [
      "extract",
      "post",
      "https://example.com/api",
      "out.json",
      "--json-body",
      '{"hello":"world"}',
    ]);
    assert.equal(args.includes("--json"), false);
  });

  it("supports B44 Tier 1 flags and Tier 2 wrappers", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });

    // Tier 1 flags
    await client.hunter("octocat", { handle: true, site: "github" });
    await client.jobs({ query: "rust", analyze: true });
    await client.academiaScholarships({
      query: "CS",
      hostCountry: "DE",
      originCountry: "IN",
      field: "ai",
    });
    await client.search("q", { maxChars: 1000, budgetTokens: 250, textOnly: true });
    await client.fetch("https://example.com", { maxChars: 2000, budgetTokens: 500, textOnly: true });
    await client.research("topic", { maxChars: 3000, budgetTokens: 750, textOnly: true });

    // Tier 2 wrappers
    await client.media("cats", { kind: "image", limit: 3 });
    await client.news("ai", { country: "US", topic: "technology", limit: 4 });
    await client.maps("coffee", { city: "Seattle", lat: 47.6, lon: -122.3, limit: 5 });
    await client.intent("best laptops", { textOnly: true });
    await client.patents("battery", { limit: 2 });
    await client.books("dune", { limit: 2 });
    await client.reddit("rust", { sort: "top", limit: 5 });
    await client.x("rustlang", { limit: 5 });
    await client.youtube("async rust", { limit: 5 });
    await client.insta("architecture", { limit: 5 });
    await client.facebook("community", { limit: 5 });
    await client.doomscroll("tech", { platform: "news", limit: 5 });

    assert.deepEqual(calls, [
      ["hunter", "octocat", "--handle", "--site", "github", "--json"],
      ["jobs", "rust", "--analyze", "--json"],
      ["academia", "scholarships", "CS", "--host-country", "DE", "--origin-country", "IN", "--field", "ai", "--json"],
      ["search", "q", "--max-chars", "1000", "--budget-tokens", "250", "--text-only", "--json"],
      ["fetch", "https://example.com", "--max-chars", "2000", "--budget-tokens", "500", "--text-only", "--json"],
      ["research", "topic", "--max-chars", "3000", "--budget-tokens", "750", "--text-only", "--json"],
      ["media", "cats", "--kind", "image", "--limit", "3", "--json"],
      ["news", "ai", "--country", "US", "--topic", "technology", "--limit", "4", "--json"],
      ["maps", "coffee", "--city", "Seattle", "--lat", "47.6", "--lon", "-122.3", "--limit", "5", "--json"],
      ["intent", "best laptops", "--text-only", "--json"],
      ["patents", "battery", "--limit", "2", "--json"],
      ["books", "dune", "--limit", "2", "--json"],
      ["reddit", "rust", "--sort", "top", "--limit", "5", "--json"],
      ["x", "rustlang", "--limit", "5", "--json"],
      ["youtube", "async rust", "--limit", "5", "--json"],
      ["insta", "architecture", "--limit", "5", "--json"],
      ["facebook", "community", "--limit", "5", "--json"],
      ["doomscroll", "tech", "--platform", "news", "--limit", "5", "--json"],
    ]);
  });

  it("separates CLI --timeout grace from commands without --timeout", async () => {
    const seen = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      timeoutMs: 12_000,
      runner: async (opts) => {
        seen.push({ args: opts.args, timeoutMs: opts.timeoutMs });
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });

    assert.equal(CLI_TIMEOUT_GRACE_MS, 5_000);
    await client.search("q");
    await client.search("q", { timeoutMs: 1 });
    await client.fetch("https://example.com", { timeoutMs: 10_000 });
    await client.extract("get", "https://example.com", "out.md", { timeoutSec: 15 });
    await client.extract("get", "https://example.com", "out.md", {
      timeoutSec: 15,
      timeoutMs: 25_000,
    });

    assert.equal(seen[0].timeoutMs, 12_000);
    assert.equal(seen[1].timeoutMs, 1);
    assert.deepEqual(seen[2].args, ["fetch", "https://example.com", "--timeout", "10000", "--json"]);
    assert.equal(seen[2].timeoutMs, 10_000 + CLI_TIMEOUT_GRACE_MS);
    assert.deepEqual(seen[3].args, [
      "extract",
      "get",
      "https://example.com",
      "out.md",
      "--timeout",
      "15",
    ]);
    assert.equal(seen[3].timeoutMs, 15_000 + CLI_TIMEOUT_GRACE_MS);
    assert.equal(seen[4].timeoutMs, 25_000 + CLI_TIMEOUT_GRACE_MS);
  });

  it("closes stdin in default runner so stdin-reading hooks return immediately", async () => {
    const script = "let d=''; process.stdin.on('data',c=>d+=c); process.stdin.on('end',()=>process.stdout.write('{}'));";
    const client = new BeastClient({
      binary: process.execPath,
      timeoutMs: 2_000,
    });
    const start = Date.now();
    const res = await client.runRaw("inline-stdin-eof", ["-e", script]);
    const elapsed = Date.now() - start;
    assert.equal(res.exitCode, 0);
    assert.equal(res.stdout, "{}");
    assert.ok(elapsed < 1_500, `expected immediate EOF return, took ${elapsed}ms`);
  });

  it("rejects with TIMEOUT when default runner kills a timed-out command", async () => {
    const client = new BeastClient({
      binary: process.execPath,
    });
    await assert.rejects(
      () => client.runRaw("slow-inline", ["-e", "setTimeout(()=>{}, 5000)"], 100),
      (err) => {
        assert.ok(err instanceof BeastSearchError);
        assert.equal(err.code, "TIMEOUT");
        assert.match(err.why ?? "", /timed out after 100ms/);
        return true;
      },
    );
  });

  it("trims and rejects empty/whitespace query in doomscroll with INVALID_QUERY", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });

    await client.doomscroll("   rust   ", { platform: "news" });
    assert.deepEqual(calls, [["doomscroll", "rust", "--platform", "news", "--json"]]);

    for (const bad of ["   \t  ", "", undefined]) {
      await assert.rejects(
        () => client.doomscroll(bad, { limit: 3 }),
        (err) => {
          assert.ok(err instanceof BeastSearchError);
          assert.equal(err.code, "INVALID_QUERY");
          assert.equal(err.retryable, false);
          assert.equal(err.field, "query");
          return true;
        },
      );
    }
    assert.equal(calls.length, 1);
  });

  it("decodes S4 error fields, propagates hint, and recovers trailing JSON", async () => {
    const schema = { type: "object", required: ["query"] };
    const nested = parseErrorEnvelope(
      [
        "WARN retrying transient DNS lookup",
        JSON.stringify({
          error: {
            code: "INVALID_VALUE",
            message: "limit must be between 0 and 20",
            retryable: false,
            did_you_mean: ["--limit"],
            retry_example: "bs search rust --limit 10",
            hint: "Pass a value in 0..=20.",
            expected_schema: schema,
            field: "--limit",
          },
          exit_code: 2,
        }),
      ].join("\n"),
    );
    assert.equal(nested.code, "INVALID_VALUE");
    assert.equal(nested.retryable, false);
    assert.equal(nested.hint, "Pass a value in 0..=20.");
    assert.equal(nested.suggestion, "Pass a value in 0..=20.");
    assert.deepEqual(nested.expected_schema, schema);
    assert.equal(nested.field, "--limit");

    const err = new BeastSearchError(nested, { exitCode: 2 });
    assert.deepEqual(err.expectedSchema, schema);
    assert.equal(err.field, "--limit");
    assert.equal(err.suggestion, "Pass a value in 0..=20.");
    assert.match(err.message, /suggestion: Pass a value in 0\.\.=20\./);

    const flat = parseErrorEnvelope(
      JSON.stringify({
        error: "RATE_LIMITED",
        why: "upstream returned 429",
        hint: "Retry after backoff.",
        retryable: true,
        did_you_mean: ["search"],
        expected_schema: schema,
        field: "query",
      }),
    );
    assert.equal(flat.code, "RATE_LIMITED");
    assert.equal(flat.retryable, true);
    assert.equal(flat.suggestion, "Retry after backoff.");
    assert.equal(flat.hint, "Retry after backoff.");
    assert.deepEqual(flat.did_you_mean, ["search"]);
    assert.deepEqual(flat.expected_schema, schema);
    assert.equal(flat.field, "query");

    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async () => ({
        stdout: "INFO cache warm\nWARN fallback engine used\n{\"ok\":true,\"count\":2}\n",
        stderr: "",
        exitCode: 0,
      }),
    });
    assert.deepEqual(await client.search("trailing"), { ok: true, count: 2 });
  });

  it("builds args for v0.5.0 CLI parity wrappers", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });

    await client.searchBatch(["rust", "go"], { limit: 4, textOnly: true });
    await client.crawl("https://example.com", {
      depth: 2,
      maxPages: 10,
      concurrency: 3,
      out: "crawl.jsonl",
      format: "jsonl",
      crawldir: ".crawl",
      robots: true,
      allowedDomains: ["example.com"],
      cssSelector: "article",
    });
    await client.map("https://example.com", { maxUrls: 50, noLinks: true });
    await client.batch("@batch.json", { compact: true, noFallbacks: true });
    await client.dataset("climate", { sources: ["zenodo", "owid"], limit: 5, preview: true });
    await client.vuln("CVE-2024-0001", { format: "sarif", limit: 3 });
    await client.siteCheck("https://example.com", { checks: ["headers", "tls"] });
    await client.ui("table", { framework: "react", theme: "minimal", cro: true, limit: 10 });
    await client.fonts("inter", { category: "sans-serif", scale: true, basePx: 16, ratio: "1.25", limit: 5 });
    await client.apis("weather", { noAuth: true, https: true, cors: "yes", check: true, limit: 8 });
    await client.free("hosting", { category: "dev", stack: true, compare: true, limit: 6 });
    await client.skillSearch("browser", { kind: "skill", pin: "pin.json", limit: 5 });
    await client.mcpSearch("search", { kind: "mcp", verifyPin: "pin.json", limit: 5 });
    await client.design("https://example.com", { width: 1280, height: 720, export: "dtcg", breakpoints: true });
    await client.linkedin("rust engineer", { limit: 4 });
    await client.tiktok("coding", { limit: 4 });
    await client.markets("AAPL");

    assert.deepEqual(calls, [
      ["search-batch", "rust", "go", "--limit", "4", "--text-only", "--json"],
      [
        "crawl",
        "https://example.com",
        "--depth",
        "2",
        "--max-pages",
        "10",
        "--concurrency",
        "3",
        "--out",
        "crawl.jsonl",
        "--format",
        "jsonl",
        "--crawldir",
        ".crawl",
        "--robots",
        "--allowed-domain",
        "example.com",
        "--css-selector",
        "article",
        "--json",
      ],
      ["map", "https://example.com", "--max-urls", "50", "--no-links", "--json"],
      ["batch", "@batch.json", "--compact", "--no-fallbacks", "--json"],
      ["dataset", "climate", "--source", "zenodo,owid", "--limit", "5", "--preview", "--json"],
      ["vuln", "CVE-2024-0001", "--format", "sarif", "--limit", "3", "--json"],
      ["site-check", "https://example.com", "--checks", "headers,tls", "--json"],
      ["ui", "table", "--framework", "react", "--theme", "minimal", "--cro", "--limit", "10", "--json"],
      ["fonts", "inter", "--category", "sans-serif", "--scale", "--base-px", "16", "--ratio", "1.25", "--limit", "5", "--json"],
      ["apis", "weather", "--no-auth", "--https", "--cors", "yes", "--check", "--limit", "8", "--json"],
      ["free", "hosting", "--category", "dev", "--stack", "--compare", "--limit", "6", "--json"],
      ["skill-search", "browser", "--kind", "skill", "--pin", "pin.json", "--limit", "5", "--json"],
      ["mcp-search", "search", "--kind", "mcp", "--verify-pin", "pin.json", "--limit", "5", "--json"],
      ["design", "https://example.com", "--width", "1280", "--height", "720", "--export", "dtcg", "--breakpoints", "--json"],
      ["linkedin", "rust engineer", "--limit", "4", "--json"],
      ["tiktok", "coding", "--limit", "4", "--json"],
      ["markets", "AAPL", "--json"],
    ]);
  });

  it("builds args for v0.5.0 auth, analytics, and hook wrappers", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });

    await client.authStatus("x");
    await client.authSet("x", {
      acceptTos: true,
      allowPlaintextAuthFile: true,
      stdin: true,
      fromEnv: "X_COOKIE",
    });
    await client.authRemove("x");
    await client.authVerify("x");

    await client.analyticsRecord("search", {
      domain: "web",
      detail: "rust",
      spool: "spool.ndjson",
    });
    await client.analyticsQuery({
      event: "search",
      domain: "web",
      since: 1700000000,
      limit: 25,
      spool: "spool.ndjson",
    });
    await client.analyticsSummary({ since: 1700000000, spool: "spool.ndjson" });
    await client.analyticsPrune({ olderThanSecs: 86400, spool: "spool.ndjson" });

    await client.hook("pre-tool-use", { ide: "antigravity" });

    assert.deepEqual(calls, [
      ["auth", "status", "x", "--json"],
      [
        "auth",
        "set",
        "x",
        "--accept-tos",
        "--allow-plaintext-auth-file",
        "--stdin",
        "--from-env",
        "X_COOKIE",
        "--json",
      ],
      ["auth", "remove", "x", "--json"],
      ["auth", "verify", "x", "--json"],
      ["analytics", "record", "search", "--domain", "web", "--detail", "rust", "--spool", "spool.ndjson", "--json"],
      [
        "analytics",
        "query",
        "--event",
        "search",
        "--domain",
        "web",
        "--since",
        "1700000000",
        "--limit",
        "25",
        "--spool",
        "spool.ndjson",
        "--json",
      ],
      ["analytics", "summary", "--since", "1700000000", "--spool", "spool.ndjson", "--json"],
      ["analytics", "prune", "--older-than-secs", "86400", "--spool", "spool.ndjson", "--json"],
      ["hook", "pre-tool-use", "--ide", "antigravity"],
    ]);
  });

  it("verifies RuntimeAssetsStatus matches the 7-field v0.5.0 schema", async () => {
    const payload = {
      ready: false,
      version: "",
      bytes: 0,
      cache_dir: "C:\\cache\\beast-search",
      compact_extract_ready: false,
      static_embed_ready: false,
      last_error: null,
    };
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async () => ({ stdout: JSON.stringify(payload), stderr: "", exitCode: 0 }),
    });
    const status = await client.runtimeAssetsStatus();
    assert.deepEqual(
      Object.keys(status).sort(),
      [
        "bytes",
        "cache_dir",
        "compact_extract_ready",
        "last_error",
        "ready",
        "static_embed_ready",
        "version",
      ],
    );
    assert.equal(status.last_error, null);
  });

  it("prefers USERPROFILE over HOME on win32 in resolveBinary", () => {
    const resolved = resolveBinary({
      env: {
        PATH: "C:\\empty",
        HOME: "C:\\fake-home",
        USERPROFILE: "C:\\Users\\alice",
      },
      platform: "win32",
      exists: (candidate) =>
        candidate === "C:\\Users\\alice\\.cache\\beast-search\\v0.5.0\\bs.exe" ||
        candidate === "C:\\fake-home\\.cache\\beast-search\\v0.5.0\\bs.exe",
      readdir: () => ["v0.5.0"],
    });
    assert.equal(resolved, "C:\\Users\\alice\\.cache\\beast-search\\v0.5.0\\bs.exe");
  });

  it("classifies retryable error codes including SNAPSHOT_STALE via isRetryable", () => {
    assert.ok(RETRYABLE_ERROR_CODES.includes("SNAPSHOT_STALE"));
    assert.equal(isRetryableErrorCode("SNAPSHOT_STALE"), true);
    assert.equal(isRetryableErrorCode("rate_limited"), true);
    assert.equal(isRetryableErrorCode("INVALID_FLAG"), false);
    assert.equal(isRetryable("SNAPSHOT_STALE"), true);
    assert.equal(isRetryable("UNKNOWN_CODE"), false);
    assert.equal(
      isRetryable(new BeastSearchError({ error: "SNAPSHOT_STALE", code: "SNAPSHOT_STALE" })),
      true,
    );
    assert.equal(
      isRetryable(
        new BeastSearchError({ error: "SNAPSHOT_STALE", code: "SNAPSHOT_STALE", retryable: false }),
      ),
      false,
    );
  });

  it("supports optional query in news()", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async ({ args }) => {
        calls.push(args);
        return { stdout: JSON.stringify({ ok: true }), stderr: "", exitCode: 0 };
      },
    });
    await client.news(undefined, { country: "US", topic: "technology" });
    await client.news("  rust  ", { limit: 3 });
    assert.deepEqual(calls, [
      ["news", "--country", "US", "--topic", "technology", "--json"],
      ["news", "rust", "--limit", "3", "--json"],
    ]);
  });

  it("uses unified 30s default timeout and 16 MiB default maxBuffer", () => {
    assert.equal(DEFAULT_TIMEOUT_MS, 30_000);
    assert.equal(DEFAULT_MAX_BUFFER_BYTES, 16 * 1024 * 1024);
    const client = new BeastClient({ binary: "/mock/bs" });
    assert.equal(client.timeoutMs, 30_000);
  });
});
