import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  BeastClient,
  BeastSearchError,
  binaryNameForPlatform,
  parseErrorEnvelope,
  resolveBinary,
  resolveInvocation,
  validateLocalAiTier,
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
  });

  it("handles Wave 5 config and localAi helpers", async () => {
    const calls = [];
    const client = new BeastClient({
      binary: "/mock/bs",
      runner: async (opts) => {
        calls.push(opts.args);
        if (opts.args[1] === "get") return { stdout: "low\n", stderr: "", exitCode: 0 };
        if (opts.args[1] === "set") return { stdout: "updated\n", stderr: "", exitCode: 0 };
        if (opts.args[1] === "list") {
          return { stdout: "mode = lean\nlocal_ai.tier = low\n", stderr: "", exitCode: 0 };
        }
        return { stdout: "reset /tmp/config.toml\n", stderr: "", exitCode: 0 };
      },
    });

    assert.equal(await client.configGet("local_ai.tier"), "low");
    assert.equal(await client.configSet("mode", "full"), "updated");
    assert.deepEqual(await client.configList(), { mode: "lean", "local_ai.tier": "low" });
    assert.equal((await client.configReset()).reset, true);
    assert.deepEqual(await client.localAiStatus(), { tier: "low", enabled: true, raw: "low" });
    assert.deepEqual(await client.localAiSetTier("high"), {
      tier: "high",
      enabled: true,
      raw: "updated",
    });

    assert.throws(() => validateLocalAiTier("ultra"), BeastSearchError);
    await assert.rejects(() => client.localAiSetTier("ultra"), BeastSearchError);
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
});
