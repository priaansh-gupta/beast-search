import { execFile } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, extname, join } from "node:path";

import { runAfterHooks, runBeforeHooks, runErrorHooks } from "./hooks.ts";
import {
  BeastSearchError,
  VALID_LOCAL_AI_TIERS,
  type AcademiaExchangesOptions,
  type AcademiaScholarshipsOptions,
  type AcademiaTestsOptions,
  type AcademiaUniOptions,
  type AcademiaVisaOptions,
  type AuditOptions,
  type BeastClientOptions,
  type BeastErrorEnvelope,
  type BeastHook,
  type BooksOptions,
  type ColorsOptions,
  type CommandRunner,
  type CommunitiesOptions,
  type ConfigResetResult,
  type DealsOptions,
  type DocsOptions,
  type DoomscrollOptions,
  type ExtractOptions,
  type FetchOptions,
  type GitOptions,
  type HookEvent,
  type HunterOptions,
  type IntentOptions,
  type InvestorsOptions,
  type JobsOptions,
  type JsonValue,
  type LegalOptions,
  type LocalAiStatus,
  type LocalAiTier,
  type LocalOptions,
  type MapsOptions,
  type MediaOptions,
  type MusicOptions,
  type NewsOptions,
  type PapersOptions,
  type PatentsOptions,
  type PkgOptions,
  type ProspectsOptions,
  type ResearchOptions,
  type RunnerOptions,
  type RunnerResult,
  type SafetyOptions,
  type SearchOptions,
  type ShopOptions,
  type SimpleSearchOptions,
  type SocialFeedOptions,
  type SponsorsOptions,
  type StartupsOptions,
  type VisasOptions,
  type WatchPageOptions,
  type WatchPriceOptions,
  type WatchStatusOptions,
} from "./types.ts";

const DEFAULT_TIMEOUT_MS = 30_000;
const DEFAULT_MAX_BUFFER_BYTES = 10 * 1024 * 1024;

export interface ResolveBinaryOptions {
  binary?: string;
  env?: Record<string, string | undefined>;
  platform?: NodeJS.Platform;
  cwd?: string;
  exists?: (candidate: string) => boolean;
  readdir?: (dir: string) => string[];
}

export interface ResolvedInvocation {
  binary: string;
  prefixArgs: string[];
}

/**
 * Returns the platform-appropriate Beast Search executable name.
 */
export function binaryNameForPlatform(platform: NodeJS.Platform = process.platform): string {
  return platform === "win32" ? "bs.exe" : "bs";
}

function isWindowsBatchScript(candidate: string): boolean {
  const ext = extname(candidate).toLowerCase();
  return ext === ".cmd" || ext === ".bat";
}

function isJsScript(candidate: string): boolean {
  return extname(candidate).toLowerCase() === ".js";
}

function parseVersionTuple(dirName: string): number[] | null {
  const m = /^v(\d+)\.(\d+)\.(\d+)/i.exec(dirName);
  if (!m) {
    return null;
  }
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

function compareCacheVersionsDesc(a: string, b: string): number {
  const va = parseVersionTuple(a);
  const vb = parseVersionTuple(b);
  if (va && vb) {
    for (let i = 0; i < 3; i += 1) {
      if (vb[i] !== va[i]) {
        return vb[i] - va[i];
      }
    }
  } else if (va) {
    return -1;
  } else if (vb) {
    return 1;
  }
  return b.localeCompare(a);
}

function findCachedBinary(
  home: string,
  exeName: string,
  exists: (candidate: string) => boolean,
  readdir: (dir: string) => string[],
): string | undefined {
  const cacheRoot = join(home, ".cache", "beast-search");
  let entries: string[];
  try {
    entries = readdir(cacheRoot);
  } catch {
    return undefined;
  }
  const versionDirs = entries
    .filter((name) => name.toLowerCase().startsWith("v"))
    .sort(compareCacheVersionsDesc);
  for (const dir of versionDirs) {
    const candidate = join(cacheRoot, dir, exeName);
    if (exists(candidate)) {
      return candidate;
    }
  }
  return undefined;
}

function findNpmJsShim(
  shimPath: string,
  exists: (candidate: string) => boolean,
): string | undefined {
  const shimDir = dirname(shimPath);
  const candidates = [
    join(shimDir, "node_modules", "@priaansh-gupta", "beast-search", "bin", "bs.js"),
    join(shimDir, "..", "node_modules", "@priaansh-gupta", "beast-search", "bin", "bs.js"),
    join(shimDir, "bin", "bs.js"),
  ];
  for (const candidate of candidates) {
    if (exists(candidate)) {
      return candidate;
    }
  }
  return undefined;
}

function resolveNodeExecutable(
  env: Record<string, string | undefined>,
  platform: NodeJS.Platform,
  exists: (candidate: string) => boolean,
): string {
  const pathVar = env.PATH ?? env.Path ?? "";
  const sep = platform === "win32" ? ";" : ":";
  const nodeName = platform === "win32" ? "node.exe" : "node";
  for (const dir of pathVar.split(sep)) {
    const trimmed = dir.trim();
    if (!trimmed) {
      continue;
    }
    const candidate = join(trimmed, nodeName);
    if (exists(candidate)) {
      return candidate;
    }
  }
  return process.execPath || nodeName;
}

/**
 * Resolves the `bs` (POSIX) or native `bs.exe` / npm `bin/bs.js` (Windows) path via:
 * 1. Explicit `binary` option
 * 2. `BS_BIN` environment variable
 * 3. `BS_BINARY_PATH` environment variable (when it exists)
 * 4. `PATH` native executable entries (`.exe` only on Windows; never `.cmd`/`.bat`)
 * 5. `~/.cache/beast-search/v<version>/bs.exe` sorted newest-first
 * 6. Standard local bin directories (`~/.local/bin`, `~/.cargo/bin`, `<cwd>/target/release`)
 * 7. On Windows, npm `bin/bs.js` discovered next to a `bs.cmd`/`bs.bat` shim on `PATH`
 */
export function resolveBinary(options: ResolveBinaryOptions = {}): string {
  const platform = options.platform ?? process.platform;
  const env = options.env ?? process.env;
  const exists = options.exists ?? existsSync;
  const readdir = options.readdir ?? readdirSync;
  const exeName = binaryNameForPlatform(platform);

  const explicit = options.binary?.trim();
  if (explicit) {
    if (platform === "win32" && isWindowsBatchScript(explicit)) {
      const jsShim = findNpmJsShim(explicit, exists);
      if (jsShim) {
        return jsShim;
      }
      throw new Error(
        `Refusing to use Windows batch shim '${explicit}' with no adjacent bin/bs.js (CVE-2024-27980 / cmd.exe injection risk). Set BS_BIN or BS_BINARY_PATH to the native bs.exe binary.`,
      );
    }
    return explicit;
  }

  const fromEnv = env.BS_BIN?.trim();
  if (fromEnv) {
    if (platform === "win32" && isWindowsBatchScript(fromEnv)) {
      const jsShim = findNpmJsShim(fromEnv, exists);
      if (jsShim) {
        return jsShim;
      }
      throw new Error(
        `Refusing to use Windows batch shim '${fromEnv}' with no adjacent bin/bs.js (CVE-2024-27980 / cmd.exe injection risk). Set BS_BIN or BS_BINARY_PATH to the native bs.exe binary.`,
      );
    }
    return fromEnv;
  }

  const fromBinaryPath = env.BS_BINARY_PATH?.trim();
  if (fromBinaryPath && exists(fromBinaryPath)) {
    if (platform !== "win32" || !isWindowsBatchScript(fromBinaryPath)) {
      return fromBinaryPath;
    }
    const jsShim = findNpmJsShim(fromBinaryPath, exists);
    if (jsShim) {
      return jsShim;
    }
  }

  const pathVar = env.PATH ?? env.Path ?? "";
  const sep = platform === "win32" ? ";" : ":";
  const batchShims: string[] = [];
  for (const dir of pathVar.split(sep)) {
    const trimmed = dir.trim();
    if (!trimmed) {
      continue;
    }
    const candidate = join(trimmed, exeName);
    if (exists(candidate)) {
      return candidate;
    }
    if (platform === "win32") {
      for (const shimName of ["bs.cmd", "bs.CMD", "bs.bat"]) {
        const shim = join(trimmed, shimName);
        if (exists(shim)) {
          batchShims.push(shim);
        }
      }
    }
  }

  const home = env.HOME ?? env.USERPROFILE ?? homedir();
  const cached = findCachedBinary(home, exeName, exists, readdir);
  if (cached) {
    return cached;
  }

  const localDirs = [
    join(home, ".local", "bin"),
    join(home, ".cargo", "bin"),
    ...(options.cwd ? [join(options.cwd, "target", "release")] : []),
  ];
  for (const dir of localDirs) {
    const candidate = join(dir, exeName);
    if (exists(candidate)) {
      return candidate;
    }
  }

  if (platform === "win32") {
    for (const shim of batchShims) {
      const jsShim = findNpmJsShim(shim, exists);
      if (jsShim) {
        return jsShim;
      }
    }
  }

  return exeName;
}

/**
 * Resolves the safe executable + prefix args to run without spawning `.cmd`/`.bat` directly.
 */
export function resolveInvocation(options: ResolveBinaryOptions = {}): ResolvedInvocation {
  const platform = options.platform ?? process.platform;
  const env = options.env ?? process.env;
  const exists = options.exists ?? existsSync;
  const resolved = resolveBinary(options);

  if (platform === "win32" && isJsScript(resolved)) {
    return {
      binary: resolveNodeExecutable(env, platform, exists),
      prefixArgs: [resolved],
    };
  }
  return { binary: resolved, prefixArgs: [] };
}

/**
 * Parses a self-healing `ErrorEnvelope` JSON payload (`error`, `why`, `suggestion`, `example`).
 * Falls back safely to a plain message envelope when output is not valid JSON.
 */
export function parseErrorEnvelope(
  stderr: string,
  stdout = "",
  exitCode?: number,
): BeastErrorEnvelope {
  for (const raw of [stderr, stdout]) {
    const text = raw.trim();
    if (!text) {
      continue;
    }
    try {
      const parsed = JSON.parse(text) as unknown;
      if (parsed !== null && typeof parsed === "object" && "error" in parsed) {
        const errField = (parsed as { error: unknown }).error;
        if (errField !== null && typeof errField === "object") {
          const b = errField as Record<string, unknown>;
          if (typeof b.code === "string" && typeof b.message === "string") {
            const dym = Array.isArray(b.did_you_mean)
              ? b.did_you_mean.filter((v): v is string => typeof v === "string")
              : undefined;
            const hint = typeof b.hint === "string" ? b.hint : undefined;
            const retryExample = typeof b.retry_example === "string" ? b.retry_example : undefined;
            return {
              error: b.code,
              why: b.message,
              suggestion: hint,
              example: retryExample,
              code: b.code,
              message: b.message,
              retryable: typeof b.retryable === "boolean" ? b.retryable : false,
              did_you_mean: dym && dym.length > 0 ? dym : undefined,
              retry_example: retryExample,
              hint,
            };
          }
        }
        if (typeof errField === "string") {
          const obj = parsed as Record<string, unknown>;
          return {
            error: errField,
            code: typeof obj.code === "string" ? obj.code : errField,
            why: typeof obj.why === "string" ? obj.why : undefined,
            suggestion: typeof obj.suggestion === "string" ? obj.suggestion : undefined,
            example: typeof obj.example === "string" ? obj.example : undefined,
          };
        }
      }
    } catch {
      // Non-JSON output; continue to fallback.
    }
  }

  const fallback = stderr.trim() || stdout.trim();
  if (fallback) {
    return {
      error: "command failed",
      why: fallback,
    };
  }
  return {
    error: "command failed",
    why: exitCode !== undefined ? `process exited with code ${exitCode}` : "unknown error",
  };
}

/**
 * Validates that a local-AI tier string is one of `off | low | medium | high`.
 */
export function validateLocalAiTier(tier: string): LocalAiTier {
  const normalized = tier.trim().toLowerCase();
  if ((VALID_LOCAL_AI_TIERS as readonly string[]).includes(normalized)) {
    return normalized as LocalAiTier;
  }
  throw new BeastSearchError({
    error: "invalid local_ai.tier",
    why: `received '${tier}', expected one of: ${VALID_LOCAL_AI_TIERS.join(", ")}`,
    suggestion: "Use 'off', 'low', 'medium', or 'high'.",
    example: "await client.localAiSetTier('low')",
  });
}

function createDefaultRunner(maxBufferBytes: number): CommandRunner {
  return (options: RunnerOptions): Promise<RunnerResult> =>
    new Promise<RunnerResult>((resolve, reject) => {
      if (process.platform === "win32" && isWindowsBatchScript(options.binary)) {
        reject(
          new Error(
            `Refusing to execute Windows batch shim '${options.binary}' directly with shell=false (CVE-2024-27980 / cmd.exe injection risk). Set BS_BIN or BS_BINARY_PATH to the native bs.exe binary.`,
          ),
        );
        return;
      }
      execFile(
        options.binary,
        [...options.args],
        {
          shell: false,
          timeout: options.timeoutMs,
          maxBuffer: maxBufferBytes,
          cwd: options.cwd,
          env: options.env ? { ...process.env, ...options.env } : process.env,
          windowsHide: true,
        },
        (error, stdout, stderr) => {
          const out = typeof stdout === "string" ? stdout : String(stdout);
          const err = typeof stderr === "string" ? stderr : String(stderr);
          if (!error) {
            resolve({ stdout: out, stderr: err, exitCode: 0 });
            return;
          }
          if (typeof error.code === "number") {
            resolve({ stdout: out, stderr: err, exitCode: error.code });
            return;
          }
          reject(error);
        },
      );
    });
}

export class BeastClient {
  readonly binary: string;
  readonly prefixArgs: readonly string[];
  readonly timeoutMs: number;
  readonly cwd?: string;
  readonly env?: Record<string, string | undefined>;
  private readonly runner: CommandRunner;
  private readonly hooks: BeastHook[];

  constructor(options: BeastClientOptions = {}) {
    this.cwd = options.cwd;
    this.env = options.env;
    const invocation = resolveInvocation({
      binary: options.binary,
      env: options.env ? { ...process.env, ...options.env } : process.env,
      cwd: options.cwd,
    });
    this.binary = invocation.binary;
    this.prefixArgs = invocation.prefixArgs;
    this.timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
    this.runner = options.runner ?? createDefaultRunner(options.maxBufferBytes ?? DEFAULT_MAX_BUFFER_BYTES);
    this.hooks = options.hooks ? [...options.hooks] : [];
  }

  /** Registers an additional lifecycle hook. */
  use(hook: BeastHook): this {
    this.hooks.push(hook);
    return this;
  }

  /** Executes a raw `bs` command with lifecycle hooks and error envelope decoding. */
  async runRaw(
    command: string,
    args: readonly string[],
    timeoutMs?: number,
  ): Promise<RunnerResult> {
    const start = Date.now();
    const beforeEvent: HookEvent = {
      phase: "before",
      command,
      args: [...args],
      binary: this.binary,
      timestamp: new Date(start).toISOString(),
    };
    await runBeforeHooks(this.hooks, beforeEvent);

    const fullArgs = this.prefixArgs.length > 0 ? [...this.prefixArgs, ...args] : args;
    let result: RunnerResult;
    try {
      result = await this.runner({
        binary: this.binary,
        args: fullArgs,
        timeoutMs: timeoutMs ?? this.timeoutMs,
        cwd: this.cwd,
        env: this.env,
      });
    } catch (cause) {
      const durationMs = Date.now() - start;
      const err = new BeastSearchError(
        {
          error: "process execution failed",
          why: cause instanceof Error ? cause.message : String(cause),
          suggestion: "Ensure the `bs` binary exists and is executable, or set BS_BIN.",
          example: "export BS_BIN=/path/to/bs",
        },
        { args, cause },
      );
      await runErrorHooks(this.hooks, {
        phase: "error",
        command,
        args: [...args],
        binary: this.binary,
        timestamp: new Date().toISOString(),
        durationMs,
        error: err,
      });
      throw err;
    }

    const durationMs = Date.now() - start;
    if (result.exitCode !== 0) {
      const envelope = parseErrorEnvelope(result.stderr, result.stdout, result.exitCode);
      const err = new BeastSearchError(envelope, {
        exitCode: result.exitCode,
        stderr: result.stderr,
        args,
      });
      await runErrorHooks(this.hooks, {
        phase: "error",
        command,
        args: [...args],
        binary: this.binary,
        timestamp: new Date().toISOString(),
        durationMs,
        exitCode: result.exitCode,
        stdout: result.stdout,
        stderr: result.stderr,
        error: err,
      });
      throw err;
    }

    await runAfterHooks(this.hooks, {
      phase: "after",
      command,
      args: [...args],
      binary: this.binary,
      timestamp: new Date().toISOString(),
      durationMs,
      exitCode: result.exitCode,
      stdout: result.stdout,
      stderr: result.stderr,
    });
    return result;
  }

  /** Executes a `bs ... --json` command and decodes its JSON stdout. */
  async runJson<T = JsonValue>(
    command: string,
    args: readonly string[],
    timeoutMs?: number,
  ): Promise<T> {
    const finalArgs = args.includes("--json") ? args : [...args, "--json"];
    const result = await this.runRaw(command, finalArgs, timeoutMs);
    const trimmed = result.stdout.trim();
    if (!trimmed) {
      throw new BeastSearchError(
        {
          error: "empty JSON output",
          why: `command '${command}' exited 0 with empty stdout`,
        },
        { exitCode: result.exitCode, stderr: result.stderr, args: finalArgs },
      );
    }
    try {
      return JSON.parse(trimmed) as T;
    } catch (cause) {
      throw new BeastSearchError(
        {
          error: "invalid JSON output",
          why: cause instanceof Error ? cause.message : String(cause),
        },
        { exitCode: result.exitCode, stderr: result.stderr, args: finalArgs, cause },
      );
    }
  }

  search<T = JsonValue>(query: string, opts: SearchOptions = {}): Promise<T> {
    const args = ["search", query];
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    if (opts.maxChars !== undefined) args.push("--max-chars", String(opts.maxChars));
    if (opts.budgetTokens !== undefined) args.push("--budget-tokens", String(opts.budgetTokens));
    if (opts.textOnly) args.push("--text-only");
    return this.runJson<T>("search", args, opts.timeoutMs);
  }

  fetch<T = JsonValue>(url: string, opts: FetchOptions = {}): Promise<T> {
    const args = ["fetch", url];
    if (opts.format) args.push("--format", opts.format);
    if (opts.css) args.push("--css", opts.css);
    if (opts.impersonate) args.push("--impersonate", opts.impersonate);
    if (opts.noFallbacks) args.push("--no-fallbacks");
    if (opts.noChallenges) args.push("--no-challenges");
    if (opts.timeoutMs !== undefined) args.push("--timeout", String(opts.timeoutMs));
    if (opts.raw) args.push("--raw");
    if (opts.outline) args.push("--outline");
    if (opts.noLinks) args.push("--no-links");
    if (opts.maxChars !== undefined) args.push("--max-chars", String(opts.maxChars));
    if (opts.budgetTokens !== undefined) args.push("--budget-tokens", String(opts.budgetTokens));
    if (opts.textOnly) args.push("--text-only");
    return this.runJson<T>("fetch", args, opts.timeoutMs);
  }

  async extract(
    method: "get" | "post" | "put" | "delete",
    url: string,
    out: string,
    opts: ExtractOptions = {},
  ): Promise<RunnerResult> {
    const args = ["extract", method, url, out];
    if (opts.cssSelector) args.push("--css-selector", opts.cssSelector);
    if (opts.mainOnly !== undefined) args.push("--main-only", String(opts.mainOnly));
    if (opts.headers) {
      for (const header of opts.headers) {
        args.push("--header", header);
      }
    }
    if (opts.data !== undefined) args.push("--data", opts.data);
    if (opts.jsonBody !== undefined) args.push("--json-body", opts.jsonBody);
    if (opts.cookies !== undefined) args.push("--cookies", opts.cookies);
    if (opts.impersonate) args.push("--impersonate", opts.impersonate);
    if (opts.timeoutSec !== undefined) args.push("--timeout", String(opts.timeoutSec));
    return this.runRaw("extract", args, opts.timeoutMs);
  }

  docs<T = JsonValue>(target: string, opts: DocsOptions = {}): Promise<T> {
    const args = ["docs", target];
    if (opts.query) args.push("--query", opts.query);
    if (opts.version) args.push("--version", opts.version);
    if (opts.ecosystem) args.push("--ecosystem", opts.ecosystem);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("docs", args, opts.timeoutMs);
  }

  research<T = JsonValue>(query: string, opts: ResearchOptions = {}): Promise<T> {
    const args = ["research", query];
    if (opts.depth !== undefined) args.push("--depth", String(opts.depth));
    if (opts.perDomain !== undefined) args.push("--per-domain", String(opts.perDomain));
    if (opts.noAcademic) args.push("--no-academic");
    if (opts.category) args.push("--category", opts.category);
    if (opts.country) args.push("--country", opts.country);
    if (opts.maxChars !== undefined) args.push("--max-chars", String(opts.maxChars));
    if (opts.budgetTokens !== undefined) args.push("--budget-tokens", String(opts.budgetTokens));
    if (opts.textOnly) args.push("--text-only");
    return this.runJson<T>("research", args, opts.timeoutMs);
  }

  jobs<T = JsonValue>(opts: JobsOptions = {}): Promise<T> {
    const args = ["jobs"];
    if (opts.query) args.push(opts.query);
    if (opts.company) args.push("--company", opts.company);
    if (opts.country) args.push("--country", opts.country);
    if (opts.region) args.push("--region", opts.region);
    if (opts.remote) args.push("--remote");
    if (opts.atsOnly) args.push("--ats-only");
    if (opts.feedsOnly) args.push("--feeds-only");
    if (opts.analyze) args.push("--analyze");
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("jobs", args, opts.timeoutMs);
  }

  papers<T = JsonValue>(query: string, opts: PapersOptions = {}): Promise<T> {
    const args = ["papers", query];
    if (opts.sources && opts.sources.length > 0) args.push("--source", opts.sources.join(","));
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("papers", args, opts.timeoutMs);
  }

  audit<T = JsonValue>(url: string, opts: AuditOptions = {}): Promise<T> {
    const args = ["audit", url];
    if (opts.keywords) args.push("--keywords");
    if (opts.cro) args.push("--cro");
    if (opts.maxGraphPages !== undefined) {
      args.push("--max-graph-pages", String(opts.maxGraphPages));
    }
    if (opts.graphDb) args.push("--graph-db", opts.graphDb);
    return this.runJson<T>("audit", args, opts.timeoutMs);
  }

  hunter<T = JsonValue>(target?: string, opts: HunterOptions = {}): Promise<T> {
    const args = ["hunter"];
    if (target) args.push(target);
    if (opts.handle) args.push("--handle");
    if (opts.site) args.push("--site", opts.site);
    if (opts.rdap) args.push("--rdap");
    if (opts.subdomains) args.push("--subdomains");
    if (opts.tech) args.push("--tech");
    if (opts.ioc) args.push("--ioc");
    if (opts.iocWindow) args.push("--ioc-window", opts.iocWindow);
    if (opts.iocType) args.push("--ioc-type", opts.iocType);
    if (opts.checkUrl) args.push("--check-url", opts.checkUrl);
    if (opts.checkIp) args.push("--check-ip", opts.checkIp);
    if (opts.checkHash) args.push("--check-hash", opts.checkHash);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("hunter", args, opts.timeoutMs);
  }

  local<T = JsonValue>(query?: string, opts: LocalOptions = {}): Promise<T> {
    const args = ["local"];
    if (query) args.push(query);
    if (opts.sessions) args.push("--sessions");
    if (opts.allowLocalRoots) {
      for (const root of opts.allowLocalRoots) {
        args.push("--allow-local-root", root);
      }
    }
    if (opts.watch) args.push("--watch");
    if (opts.props) args.push("--props", opts.props);
    if (opts.allDrives) args.push("--all-drives");
    if (opts.listArchive) args.push("--list-archive", opts.listArchive);
    if (opts.duplicates) args.push("--duplicates");
    if (opts.scan) args.push("--scan", opts.scan);
    if (opts.checkScanners) args.push("--check-scanners");
    if (opts.gitStatus) args.push("--git-status", opts.gitStatus);
    if (opts.mode) args.push("--mode", opts.mode);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("local", args, opts.timeoutMs);
  }

  colors<T = JsonValue>(action: string, opts: ColorsOptions = {}): Promise<T> {
    const args = ["colors", action];
    if (opts.a !== undefined) args.push(opts.a);
    if (opts.b !== undefined) args.push(opts.b);
    if (opts.scheme) args.push("--scheme", opts.scheme);
    if (opts.ratio !== undefined) args.push("--ratio", String(opts.ratio));
    return this.runJson<T>("colors", args, opts.timeoutMs);
  }

  pkg<T = JsonValue>(name?: string, opts: PkgOptions = {}): Promise<T> {
    const args = ["pkg"];
    if (name) args.push(name);
    if (opts.ecosystem) args.push("--ecosystem", opts.ecosystem);
    if (opts.manifest) args.push("--manifest", opts.manifest);
    if (opts.advisories !== undefined) args.push("--advisories", String(opts.advisories));
    return this.runJson<T>("pkg", args, opts.timeoutMs);
  }

  git<T = JsonValue>(target: string, opts: GitOptions = {}): Promise<T> {
    const args = ["git", target];
    if (opts.targetArg) args.push(opts.targetArg);
    if (opts.ingest) args.push("--ingest");
    if (opts.compress) args.push("--compress");
    if (opts.diagram) args.push("--diagram");
    if (opts.wiki) args.push("--wiki");
    if (opts.search) args.push("--search", opts.search);
    if (opts.awesome) args.push("--awesome");
    if (opts.branch) args.push("--branch", opts.branch);
    if (opts.subpath) args.push("--subpath", opts.subpath);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("git", args, opts.timeoutMs);
  }

  // Wave 5 configuration helpers (`bs config get/set/list/reset`).

  async configGet(key: string, timeoutMs?: number): Promise<string> {
    const result = await this.runRaw("config.get", ["config", "get", key], timeoutMs);
    return result.stdout.trim();
  }

  async configSet(key: string, value: string, timeoutMs?: number): Promise<string> {
    const result = await this.runRaw("config.set", ["config", "set", key, value], timeoutMs);
    return result.stdout.trim();
  }

  async configList(timeoutMs?: number): Promise<Record<string, string>> {
    const result = await this.runRaw("config.list", ["config", "list"], timeoutMs);
    const entries: Record<string, string> = {};
    for (const line of result.stdout.split(/\r?\n/)) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      const idx = trimmed.indexOf("=");
      if (idx <= 0) continue;
      const key = trimmed.slice(0, idx).trim();
      const value = trimmed.slice(idx + 1).trim();
      entries[key] = value;
    }
    return entries;
  }

  async configReset(timeoutMs?: number): Promise<ConfigResetResult> {
    const result = await this.runRaw("config.reset", ["config", "reset"], timeoutMs);
    return { reset: true, raw: result.stdout.trim() };
  }

  // Wave 5 local-AI helpers (`local_ai.tier`: off | low | medium | high).

  async localAiStatus(timeoutMs?: number): Promise<LocalAiStatus> {
    const raw = await this.configGet("local_ai.tier", timeoutMs);
    const tier = validateLocalAiTier(raw);
    return {
      tier,
      enabled: tier !== "off",
      raw,
    };
  }

  async localAiSetTier(tier: LocalAiTier, timeoutMs?: number): Promise<LocalAiStatus> {
    const validated = validateLocalAiTier(tier);
    const raw = await this.configSet("local_ai.tier", validated, timeoutMs);
    return {
      tier: validated,
      enabled: validated !== "off",
      raw,
    };
  }

  // Wave D & Wave E domain wrappers.

  academiaUni<T = JsonValue>(query: string, opts: AcademiaUniOptions = {}): Promise<T> {
    const args = ["academia", "uni", query];
    if (opts.country) args.push("--country", opts.country);
    if (opts.compare) args.push("--compare");
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("academia.uni", args, opts.timeoutMs);
  }

  academiaScholarships<T = JsonValue>(opts: AcademiaScholarshipsOptions = {}): Promise<T> {
    const args = ["academia", "scholarships"];
    if (opts.query) args.push(opts.query);
    if (opts.country) args.push("--country", opts.country);
    if (opts.hostCountry) args.push("--host-country", opts.hostCountry);
    if (opts.originCountry) args.push("--origin-country", opts.originCountry);
    if (opts.field) args.push("--field", opts.field);
    if (opts.level) args.push("--level", opts.level);
    if (opts.ics) args.push("--ics", opts.ics);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("academia.scholarships", args, opts.timeoutMs);
  }

  academiaTests<T = JsonValue>(opts: AcademiaTestsOptions = {}): Promise<T> {
    const args = ["academia", "tests"];
    if (opts.query) args.push(opts.query);
    if (opts.country) args.push("--country", opts.country);
    if (opts.liveDates) args.push("--live-dates");
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("academia.tests", args, opts.timeoutMs);
  }

  academiaVisa<T = JsonValue>(opts: AcademiaVisaOptions = {}): Promise<T> {
    const args = ["academia", "visa"];
    if (opts.country) args.push("--country", opts.country);
    return this.runJson<T>("academia.visa", args, opts.timeoutMs);
  }

  academiaExchanges<T = JsonValue>(opts: AcademiaExchangesOptions = {}): Promise<T> {
    const args = ["academia", "exchanges"];
    if (opts.query) args.push(opts.query);
    if (opts.region) args.push("--region", opts.region);
    if (opts.level) args.push("--level", opts.level);
    if (opts.registries) args.push("--registries");
    return this.runJson<T>("academia.exchanges", args, opts.timeoutMs);
  }

  startups<T = JsonValue>(query: string, opts: StartupsOptions = {}): Promise<T> {
    const args = ["startups", query];
    if (opts.mode) args.push("--mode", opts.mode);
    if (opts.batch) args.push("--batch", opts.batch);
    if (opts.country) args.push("--country", opts.country);
    if (opts.type) args.push("--type", opts.type);
    if (opts.openOnly) args.push("--open-only");
    if (opts.equityFree) args.push("--equity-free");
    if (opts.ics) args.push("--ics", opts.ics);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("startups", args, opts.timeoutMs);
  }

  async configSourcesList(timeoutMs?: number): Promise<string> {
    const result = await this.runRaw("config.sources.list", ["config", "sources", "list"], timeoutMs);
    return result.stdout.trim();
  }

  async configSourcesInit(name: string, timeoutMs?: number): Promise<string> {
    const result = await this.runRaw(
      "config.sources.init",
      ["config", "sources", "init", name],
      timeoutMs,
    );
    return result.stdout.trim();
  }

  async configSourcesValidate(name?: string, timeoutMs?: number): Promise<string> {
    const args = ["config", "sources", "validate"];
    if (name) args.push(name);
    const result = await this.runRaw("config.sources.validate", args, timeoutMs);
    return result.stdout.trim();
  }

  async configSourcesImportOpml(file: string, timeoutMs?: number): Promise<string> {
    const result = await this.runRaw(
      "config.sources.import-opml",
      ["config", "sources", "import-opml", file],
      timeoutMs,
    );
    return result.stdout.trim();
  }

  async configSourcesExportOpml(file: string, timeoutMs?: number): Promise<string> {
    const result = await this.runRaw(
      "config.sources.export-opml",
      ["config", "sources", "export-opml", file],
      timeoutMs,
    );
    return result.stdout.trim();
  }

  communities<T = JsonValue>(query: string, opts: CommunitiesOptions = {}): Promise<T> {
    const args = ["communities", query];
    if (opts.platforms && opts.platforms.length > 0) {
      args.push("--platform", opts.platforms.join(","));
    }
    if (opts.persona) args.push("--persona", opts.persona);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("communities", args, opts.timeoutMs);
  }

  music<T = JsonValue>(query: string, opts: MusicOptions = {}): Promise<T> {
    const args = ["music", query];
    if (opts.kind) args.push("--kind", opts.kind);
    if (opts.source) args.push("--source", opts.source);
    if (opts.artist) args.push("--artist", opts.artist);
    if (opts.licenseType) args.push("--license-type", opts.licenseType);
    if (opts.audioSource) args.push("--audio-source", opts.audioSource);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("music", args, opts.timeoutMs);
  }

  sponsors<T = JsonValue>(query: string, opts: SponsorsOptions = {}): Promise<T> {
    const args = ["sponsors", query];
    if (opts.handle) args.push("--handle", opts.handle);
    if (opts.url) args.push("--url", opts.url);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("sponsors", args, opts.timeoutMs);
  }

  investors<T = JsonValue>(query: string, opts: InvestorsOptions = {}): Promise<T> {
    const args = ["investors", query];
    if (opts.stage) args.push("--stage", opts.stage);
    if (opts.sector) args.push("--sector", opts.sector);
    if (opts.geo) args.push("--geo", opts.geo);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("investors", args, opts.timeoutMs);
  }

  visas<T = JsonValue>(country: string, opts: VisasOptions = {}): Promise<T> {
    const args = ["visas", "--country", country];
    if (opts.type) args.push("--type", opts.type);
    if (opts.live) args.push("--live");
    return this.runJson<T>("visas", args, opts.timeoutMs);
  }

  shop<T = JsonValue>(query: string, opts: ShopOptions = {}): Promise<T> {
    const args = ["shop", query];
    if (opts.kind) args.push("--kind", opts.kind);
    if (opts.country) args.push("--country", opts.country);
    if (opts.currency) args.push("--currency", opts.currency);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("shop", args, opts.timeoutMs);
  }

  deals<T = JsonValue>(query?: string, opts: DealsOptions = {}): Promise<T> {
    const args = ["deals"];
    if (query && query.trim()) args.push(query.trim());
    if (opts.category) args.push("--category", opts.category);
    if (opts.region) args.push("--region", opts.region);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("deals", args, opts.timeoutMs);
  }

  // Lead finder, legal, safety, and watch domain wrappers.

  prospects<T = JsonValue>(query: string, opts: ProspectsOptions = {}): Promise<T> {
    const args = ["prospects", query];
    if (opts.mode) args.push("--mode", opts.mode);
    if (opts.sources && opts.sources.length > 0) args.push("--source", opts.sources.join(","));
    if (opts.atsSlugs && opts.atsSlugs.length > 0) args.push("--ats", opts.atsSlugs.join(","));
    if (opts.appId) args.push("--app-id", opts.appId);
    if (opts.country) args.push("--country", opts.country);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    return this.runJson<T>("prospects", args, opts.timeoutMs);
  }

  legal<T = JsonValue>(query?: string, opts: LegalOptions = {}): Promise<T> {
    const args = ["legal"];
    if (query && query.trim()) args.push(query.trim());
    if (opts.country) args.push("--country", opts.country);
    if (opts.kind) args.push("--kind", opts.kind);
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    if (opts.listSources) args.push("--list-sources");
    return this.runJson<T>("legal", args, opts.timeoutMs);
  }

  safety<T = JsonValue>(query?: string, opts: SafetyOptions = {}): Promise<T> {
    const args = ["safety"];
    if (query && query.trim()) args.push(query.trim());
    if (opts.category) args.push("--category", opts.category);
    if (opts.country) args.push("--country", opts.country);
    if (opts.region) args.push("--region", opts.region);
    if (opts.year !== undefined) args.push("--year", String(opts.year));
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    if (opts.listSources) args.push("--list-sources");
    return this.runJson<T>("safety", args, opts.timeoutMs);
  }

  watchStatus<T = JsonValue>(opts: WatchStatusOptions = {}): Promise<T> {
    const args = ["watch", "status"];
    if (opts.stateFile) args.push("--state-file", opts.stateFile);
    return this.runJson<T>("watch.status", args, opts.timeoutMs);
  }

  watchPrice<T = JsonValue>(key: string, opts: WatchPriceOptions): Promise<T> {
    const args = ["watch", "price", key, "--price-cents", String(opts.priceCents)];
    if (opts.currency) args.push("--currency", opts.currency);
    if (opts.stock) args.push("--stock", opts.stock);
    if (opts.url) args.push("--url", opts.url);
    if (opts.stateFile) args.push("--state-file", opts.stateFile);
    return this.runJson<T>("watch.price", args, opts.timeoutMs);
  }

  watchPage<T = JsonValue>(key: string, opts: WatchPageOptions = {}): Promise<T> {
    const args = ["watch", "page", key];
    if (opts.url) args.push("--url", opts.url);
    if (opts.body !== undefined) args.push("--body", opts.body);
    if (opts.stateFile) args.push("--state-file", opts.stateFile);
    return this.runJson<T>("watch.page", args, opts.timeoutMs);
  }

  // B44 Tier 2 domain wrappers.

  private appendContextFlags(
    args: string[],
    opts: { limit?: number; maxChars?: number; budgetTokens?: number; textOnly?: boolean },
  ): void {
    if (opts.limit !== undefined) args.push("--limit", String(opts.limit));
    if (opts.maxChars !== undefined) args.push("--max-chars", String(opts.maxChars));
    if (opts.budgetTokens !== undefined) args.push("--budget-tokens", String(opts.budgetTokens));
    if (opts.textOnly) args.push("--text-only");
  }

  media<T = JsonValue>(query: string, opts: MediaOptions = {}): Promise<T> {
    const args = ["media", query];
    if (opts.kind) args.push("--kind", opts.kind);
    if (opts.source) args.push("--source", opts.source);
    this.appendContextFlags(args, opts);
    return this.runJson<T>("media", args, opts.timeoutMs);
  }

  news<T = JsonValue>(query: string, opts: NewsOptions = {}): Promise<T> {
    const args = ["news", query];
    if (opts.country) args.push("--country", opts.country);
    if (opts.topic) args.push("--topic", opts.topic);
    this.appendContextFlags(args, opts);
    return this.runJson<T>("news", args, opts.timeoutMs);
  }

  maps<T = JsonValue>(query: string, opts: MapsOptions = {}): Promise<T> {
    const args = ["maps", query];
    if (opts.city) args.push("--city", opts.city);
    if (opts.lat !== undefined) args.push("--lat", String(opts.lat));
    if (opts.lon !== undefined) args.push("--lon", String(opts.lon));
    this.appendContextFlags(args, opts);
    return this.runJson<T>("maps", args, opts.timeoutMs);
  }

  intent<T = JsonValue>(query: string, opts: IntentOptions = {}): Promise<T> {
    const args = ["intent", query];
    this.appendContextFlags(args, opts);
    return this.runJson<T>("intent", args, opts.timeoutMs);
  }

  patents<T = JsonValue>(query: string, opts: PatentsOptions = {}): Promise<T> {
    const args = ["patents", query];
    this.appendContextFlags(args, opts);
    return this.runJson<T>("patents", args, opts.timeoutMs);
  }

  books<T = JsonValue>(query: string, opts: BooksOptions = {}): Promise<T> {
    const args = ["books", query];
    this.appendContextFlags(args, opts);
    return this.runJson<T>("books", args, opts.timeoutMs);
  }

  reddit<T = JsonValue>(query: string, opts: SocialFeedOptions = {}): Promise<T> {
    const args = ["reddit", query];
    if (opts.sort) args.push("--sort", opts.sort);
    this.appendContextFlags(args, opts);
    return this.runJson<T>("reddit", args, opts.timeoutMs);
  }

  x<T = JsonValue>(query: string, opts: SimpleSearchOptions = {}): Promise<T> {
    const args = ["x", query];
    this.appendContextFlags(args, opts);
    return this.runJson<T>("x", args, opts.timeoutMs);
  }

  youtube<T = JsonValue>(query: string, opts: SimpleSearchOptions = {}): Promise<T> {
    const args = ["youtube", query];
    this.appendContextFlags(args, opts);
    return this.runJson<T>("youtube", args, opts.timeoutMs);
  }

  insta<T = JsonValue>(query: string, opts: SimpleSearchOptions = {}): Promise<T> {
    const args = ["insta", query];
    this.appendContextFlags(args, opts);
    return this.runJson<T>("insta", args, opts.timeoutMs);
  }

  facebook<T = JsonValue>(query: string, opts: SimpleSearchOptions = {}): Promise<T> {
    const args = ["facebook", query];
    this.appendContextFlags(args, opts);
    return this.runJson<T>("facebook", args, opts.timeoutMs);
  }

  doomscroll<T = JsonValue>(query?: string, opts: DoomscrollOptions = {}): Promise<T> {
    const args = ["doomscroll"];
    if (query && query.trim()) args.push(query.trim());
    if (opts.platform) args.push("--platform", opts.platform);
    this.appendContextFlags(args, opts);
    return this.runJson<T>("doomscroll", args, opts.timeoutMs);
  }
}
