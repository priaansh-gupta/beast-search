/** Structured v0.5.0 ErrorEnvelope payload emitted by `bs`. */
export interface ErrorEnvelope {
  code: string;
  message: string;
  retryable: boolean;
  did_you_mean?: string[];
  retry_example?: string;
  hint: string;
  expected_schema?: Record<string, unknown> | null;
  field?: string | null;
}

export interface BeastErrorEnvelope {
  error: string;
  why?: string;
  suggestion?: string;
  example?: string;
  code?: string;
  message?: string;
  retryable?: boolean;
  did_you_mean?: string[];
  retry_example?: string;
  hint?: string;
  expected_schema?: Record<string, unknown> | null;
  field?: string | null;
}

export class BeastSearchError extends Error {
  readonly code: string;
  readonly why?: string;
  readonly suggestion?: string;
  readonly example?: string;
  readonly messageText?: string;
  readonly retryable?: boolean;
  readonly didYouMean?: readonly string[];
  readonly retryExample?: string;
  readonly hint?: string;
  readonly expectedSchema?: Record<string, unknown>;
  readonly field?: string;
  readonly exitCode?: number;
  readonly stderr: string;
  readonly args: readonly string[];

  constructor(
    envelope: BeastErrorEnvelope,
    options?: { exitCode?: number; stderr?: string; args?: readonly string[]; cause?: unknown },
  ) {
    const suggestion = envelope.suggestion ?? envelope.hint;
    const parts = [envelope.error];
    if (envelope.why) {
      parts.push(`why: ${envelope.why}`);
    }
    if (suggestion) {
      parts.push(`suggestion: ${suggestion}`);
    }
    if (envelope.example) {
      parts.push(`example: ${envelope.example}`);
    }
    super(parts.join(" | "), options?.cause !== undefined ? { cause: options.cause } : undefined);
    this.name = "BeastSearchError";
    this.code = envelope.code ?? envelope.error;
    this.why = envelope.why;
    this.suggestion = suggestion;
    this.example = envelope.example;
    this.messageText = envelope.message ?? envelope.why;
    this.retryable = envelope.retryable;
    this.didYouMean = envelope.did_you_mean;
    this.retryExample = envelope.retry_example ?? envelope.example;
    this.hint = envelope.hint ?? envelope.suggestion;
    this.expectedSchema = envelope.expected_schema ?? undefined;
    this.field = envelope.field ?? undefined;
    this.exitCode = options?.exitCode;
    this.stderr = options?.stderr ?? "";
    this.args = options?.args ?? [];
  }
}

/** Canonical v0.5.0 error codes where retrying the exact same call may succeed. */
export const RETRYABLE_ERROR_CODES: readonly string[] = [
  "RATE_LIMITED",
  "UPSTREAM_TIMEOUT",
  "NETWORK_ERROR",
  "BATCH_TIMEOUT",
  "SNAPSHOT_STALE",
];

const RETRYABLE_ERROR_CODE_SET = new Set(RETRYABLE_ERROR_CODES);

/** Returns `true` only for known retryable v0.5.0 error codes (fail-closed `false` for unknowns). */
export function isRetryableErrorCode(code: string): boolean {
  return RETRYABLE_ERROR_CODE_SET.has(code.trim().toUpperCase());
}

/**
 * Classifies whether retrying the failed SDK error or error code identically may succeed.
 * Honors an explicit `retryable` boolean when present; otherwise falls back to
 * `RETRYABLE_ERROR_CODES`.
 */
export function isRetryable(
  errOrCode: BeastSearchError | BeastErrorEnvelope | ErrorEnvelope | string,
): boolean {
  if (typeof errOrCode === "string") {
    return isRetryableErrorCode(errOrCode);
  }
  if (typeof errOrCode.retryable === "boolean") {
    return errOrCode.retryable;
  }
  if (errOrCode instanceof BeastSearchError) {
    return isRetryableErrorCode(errOrCode.code);
  }
  const code = errOrCode.code ?? ("error" in errOrCode ? errOrCode.error : "");
  return isRetryableErrorCode(code);
}

export interface RunnerResult {
  stdout: string;
  stderr: string;
  exitCode: number;
}

export interface RunnerOptions {
  binary: string;
  args: readonly string[];
  timeoutMs: number;
  cwd?: string;
  env?: Record<string, string | undefined>;
}

export type CommandRunner = (options: RunnerOptions) => Promise<RunnerResult>;

export interface BeastClientOptions {
  /** Explicit path to the `bs` or `bs.exe` binary. */
  binary?: string;
  /** Default timeout per CLI invocation in milliseconds (default: 30_000). */
  timeoutMs?: number;
  /** Optional working directory for CLI invocations. */
  cwd?: string;
  /** Optional environment overrides merged over `process.env`. */
  env?: Record<string, string | undefined>;
  /** Maximum stdout/stderr buffer size in bytes for the default runner (default: 10 MiB). */
  maxBufferBytes?: number;
  /** Optional custom command runner for testing or alternative runtimes. */
  runner?: CommandRunner;
  /** Optional lifecycle hooks. */
  hooks?: readonly BeastHook[];
}

export interface BeastHook {
  beforeCall?: (event: HookEvent) => void | Promise<void>;
  afterCall?: (event: HookEvent) => void | Promise<void>;
  onError?: (event: HookEvent) => void | Promise<void>;
}

export interface HookEvent {
  phase: "before" | "after" | "error";
  command: string;
  args: readonly string[];
  binary: string;
  timestamp: string;
  durationMs?: number;
  exitCode?: number;
  stdout?: string;
  stderr?: string;
  error?: BeastSearchError | Error;
}

export interface SearchOptions {
  limit?: number;
  maxChars?: number;
  budgetTokens?: number;
  textOnly?: boolean;
  timeoutMs?: number;
}

export interface FetchOptions {
  format?: "md" | "markdown" | "text" | "html";
  css?: string;
  impersonate?: "safari" | "chrome" | "firefox" | "edge" | "random" | "none";
  noFallbacks?: boolean;
  noChallenges?: boolean;
  timeoutMs?: number;
  raw?: boolean;
  outline?: boolean;
  noLinks?: boolean;
  maxChars?: number;
  budgetTokens?: number;
  textOnly?: boolean;
}

export interface ExtractOptions {
  cssSelector?: string;
  mainOnly?: boolean;
  headers?: readonly string[];
  data?: string;
  jsonBody?: string;
  cookies?: string;
  impersonate?: string;
  timeoutSec?: number;
  timeoutMs?: number;
}

export interface DocsOptions {
  query?: string;
  version?: string;
  ecosystem?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface ResearchOptions {
  depth?: number;
  perDomain?: number;
  noAcademic?: boolean;
  category?: string;
  country?: string;
  maxChars?: number;
  budgetTokens?: number;
  textOnly?: boolean;
  timeoutMs?: number;
}

export interface JobsOptions {
  query?: string;
  company?: string;
  country?: string;
  region?: string;
  remote?: boolean;
  atsOnly?: boolean;
  feedsOnly?: boolean;
  analyze?: boolean;
  limit?: number;
  timeoutMs?: number;
}

export interface PapersOptions {
  sources?: readonly string[];
  limit?: number;
  timeoutMs?: number;
}

export interface AuditOptions {
  keywords?: boolean;
  cro?: boolean;
  maxGraphPages?: number;
  graphDb?: string;
  timeoutMs?: number;
}

export interface HunterOptions {
  handle?: boolean;
  site?: string;
  rdap?: boolean;
  subdomains?: boolean;
  tech?: boolean;
  ioc?: boolean;
  iocWindow?: string;
  iocType?: string;
  checkUrl?: string;
  checkIp?: string;
  checkHash?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface LocalOptions {
  sessions?: boolean;
  allowLocalRoots?: readonly string[];
  watch?: boolean;
  props?: string;
  allDrives?: boolean;
  listArchive?: string;
  duplicates?: boolean;
  scan?: string;
  checkScanners?: boolean;
  gitStatus?: string;
  mode?: "fuzzy" | "bm25" | "hybrid";
  limit?: number;
  timeoutMs?: number;
}

export interface ColorsOptions {
  a?: string;
  b?: string;
  scheme?: string;
  ratio?: number;
  timeoutMs?: number;
}

export interface PkgOptions {
  ecosystem?: string;
  manifest?: string;
  advisories?: boolean;
  timeoutMs?: number;
}

export interface GitOptions {
  targetArg?: string;
  ingest?: boolean;
  compress?: boolean;
  diagram?: boolean;
  wiki?: boolean;
  reverse?: boolean;
  historyFile?: string;
  search?: string;
  awesome?: boolean;
  branch?: string;
  subpath?: string;
  limit?: number;
  timeoutMs?: number;
}

export type JsonValue =
  | string
  | number
  | boolean
  | null
  | JsonValue[]
  | { [key: string]: JsonValue };

/** Read-only status payload returned by `bs status --json`. */
export interface RuntimeAssetsStatus {
  ready: boolean;
  version: string;
  bytes: number;
  cache_dir: string;
  compact_extract_ready: boolean;
  static_embed_ready: boolean;
  last_error: string | null;
}

export interface ConfigResetResult {
  reset: boolean;
  raw: string;
}

// Wave D & Wave E options

export interface AcademiaUniOptions {
  country?: string;
  compare?: boolean;
  limit?: number;
  timeoutMs?: number;
}

export interface AcademiaScholarshipsOptions {
  query?: string;
  country?: string;
  hostCountry?: string;
  originCountry?: string;
  field?: string;
  level?: string;
  ics?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface AcademiaTestsOptions {
  query?: string;
  country?: string;
  liveDates?: boolean;
  limit?: number;
  timeoutMs?: number;
}

export interface AcademiaVisaOptions {
  country?: string;
  timeoutMs?: number;
}

export interface AcademiaExchangesOptions {
  query?: string;
  region?: string;
  level?: string;
  registries?: boolean;
  timeoutMs?: number;
}

export type StartupsMode = "launches" | "funding" | "funded" | "launch" | "sponsors" | "investors";

export interface StartupsOptions {
  mode?: StartupsMode;
  batch?: string;
  country?: string;
  type?: string;
  openOnly?: boolean;
  equityFree?: boolean;
  ics?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface CommunitiesOptions {
  platforms?: readonly string[];
  persona?: string;
  limit?: number;
  timeoutMs?: number;
}

export type MusicKind = "track" | "album" | "artist" | "lyrics" | "radio" | "cover" | "sfx";

export interface MusicOptions {
  kind?: MusicKind;
  source?: string;
  artist?: string;
  licenseType?: string;
  audioSource?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface SponsorsOptions {
  handle?: string;
  url?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface InvestorsOptions {
  stage?: string;
  sector?: string;
  geo?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface VisasOptions {
  type?: string;
  live?: boolean;
  timeoutMs?: number;
}

export interface ShopOptions {
  kind?: "product" | "barcode" | "flights" | "trains" | string;
  country?: string;
  currency?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface DealsOptions {
  category?: "general" | "tech" | "games" | "groceries" | "travel" | "student" | "tickets" | string;
  region?: string;
  limit?: number;
  timeoutMs?: number;
}

// Lead finder, legal, safety, and watch options

export type ProspectsMode = "b2b" | "b2c";

export interface ProspectsOptions {
  mode?: ProspectsMode;
  sources?: readonly string[];
  atsSlugs?: readonly string[];
  appId?: string;
  country?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface LegalOptions {
  country?: string;
  kind?: "legislation" | "regulation" | "case-law" | "official-journal" | string;
  limit?: number;
  listSources?: boolean;
  timeoutMs?: number;
}

export type SafetyCategory =
  | "food-recall"
  | "drug-recall"
  | "device-recall"
  | "drug-label"
  | "rxnorm"
  | "product-recall"
  | "vehicle-recall"
  | "financial-complaint"
  | "drug-pricing"
  | "food-score";

export interface SafetyOptions {
  category?: SafetyCategory | string;
  country?: string;
  region?: "global" | "americas" | "europe" | "asia" | "oceania" | "africa" | string;
  year?: number;
  limit?: number;
  listSources?: boolean;
  timeoutMs?: number;
}

export interface WatchStatusOptions {
  stateFile?: string;
  timeoutMs?: number;
}

export type WatchStockStatus = "in_stock" | "out_of_stock" | "unknown";

export interface WatchPriceOptions {
  priceCents: number;
  currency?: string;
  stock?: WatchStockStatus | string;
  url?: string;
  stateFile?: string;
  timeoutMs?: number;
}

export interface WatchPageOptions {
  url?: string;
  body?: string;
  stateFile?: string;
  timeoutMs?: number;
}

// B44 Tier 2 domain wrapper options

export interface SimpleSearchOptions {
  limit?: number;
  maxChars?: number;
  budgetTokens?: number;
  textOnly?: boolean;
  timeoutMs?: number;
}

export interface MediaOptions extends SimpleSearchOptions {
  kind?: string;
  source?: string;
}

export interface NewsOptions extends SimpleSearchOptions {
  country?: string;
  topic?: string;
}

export interface MapsOptions extends SimpleSearchOptions {
  city?: string;
  lat?: number;
  lon?: number;
}

export interface IntentOptions extends SimpleSearchOptions {}

export interface PatentsOptions extends SimpleSearchOptions {}

export interface BooksOptions extends SimpleSearchOptions {}

export interface SocialFeedOptions extends SimpleSearchOptions {
  sort?: string;
}

export interface DoomscrollOptions extends SimpleSearchOptions {
  platform?: string;
}

// v0.5.0 CLI parity wrapper options

export interface SearchBatchOptions {
  limit?: number;
  maxChars?: number;
  budgetTokens?: number;
  textOnly?: boolean;
  timeoutMs?: number;
}

export interface CrawlOptions {
  depth?: number;
  maxPages?: number;
  concurrency?: number;
  out?: string;
  format?: string;
  crawldir?: string;
  robots?: boolean;
  allowedDomains?: readonly string[];
  cssSelector?: string;
  timeoutMs?: number;
}

export interface MapOptions {
  maxUrls?: number;
  noLinks?: boolean;
  timeoutMs?: number;
}

export interface BatchOptions {
  compact?: boolean;
  noFallbacks?: boolean;
  timeoutMs?: number;
}

export interface DatasetOptions {
  sources?: readonly string[];
  limit?: number;
  preview?: boolean;
  timeoutMs?: number;
}

export interface VulnOptions {
  sbomFile?: string;
  format?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface SiteCheckOptions {
  checks?: readonly string[];
  timeoutMs?: number;
}

export interface UiOptions {
  framework?: string;
  category?: string;
  style?: string;
  theme?: string;
  cro?: boolean;
  limit?: number;
  timeoutMs?: number;
}

export interface FontsOptions {
  category?: string;
  source?: string;
  pairing?: string;
  fontsource?: boolean;
  scale?: boolean;
  hygiene?: boolean;
  basePx?: number;
  ratio?: string;
  minVp?: number;
  maxVp?: number;
  fontSize?: number;
  lineHeight?: number;
  measure?: number;
  limit?: number;
  timeoutMs?: number;
}

export interface ApisOptions {
  category?: string;
  noAuth?: boolean;
  https?: boolean;
  cors?: string;
  check?: boolean;
  limit?: number;
  timeoutMs?: number;
}

export interface FreeOptions {
  category?: string;
  subcategory?: string;
  stack?: boolean;
  compare?: boolean;
  limit?: number;
  timeoutMs?: number;
}

export interface SkillSearchOptions {
  kind?: string;
  pin?: string;
  verifyPin?: string;
  limit?: number;
  timeoutMs?: number;
}

export interface DesignOptions {
  cdpUrl?: string;
  width?: number;
  height?: number;
  lint?: string;
  export?: string;
  patterns?: string;
  breakpoints?: boolean;
  timeoutMs?: number;
}

export interface SocialPlatformOptions {
  limit?: number;
  cookieFile?: string;
  cdpUrl?: string;
  timeoutMs?: number;
}

export interface MarketsOptions {
  timeoutMs?: number;
}

export interface HookOptions {
  ide?: "antigravity" | "claude-code" | "cursor" | "codex" | "gemini" | "opencode" | "auto" | string;
  timeoutMs?: number;
}

export interface AuthStatusOptions {
  timeoutMs?: number;
}

export interface AuthSetOptions {
  acceptTos?: boolean;
  allowPlaintextAuthFile?: boolean;
  stdin?: boolean;
  fromEnv?: string;
  timeoutMs?: number;
}

export interface AuthPlatformOptions {
  timeoutMs?: number;
}

export interface AnalyticsRecordOptions {
  domain?: string;
  detail?: string;
  spool?: string;
  timeoutMs?: number;
}

export interface AnalyticsQueryOptions {
  event?: string;
  domain?: string;
  since?: number;
  limit?: number;
  spool?: string;
  timeoutMs?: number;
}

export interface AnalyticsSummaryOptions {
  since?: number;
  spool?: string;
  timeoutMs?: number;
}

export interface AnalyticsPruneOptions {
  olderThanSecs?: number;
  spool?: string;
  timeoutMs?: number;
}
