package beastsearch

import (
	"context"
	"encoding/json"
	"strings"
)

// ErrorEnvelope mirrors the self-healing JSON error payload emitted by `bs`.
//
// It supports both the legacy flat envelope (`error`, `why`, `suggestion`, `example`)
// and the canonical v0.5.0 nested envelope
// (`{"error":{"code","message","retryable","did_you_mean"?,"retry_example"?,"hint","expected_schema"?,"field"?}}`).
type ErrorEnvelope struct {
	Error          string          `json:"error"`
	Why            string          `json:"why,omitempty"`
	Suggestion     string          `json:"suggestion,omitempty"`
	Example        string          `json:"example,omitempty"`
	Code           string          `json:"code,omitempty"`
	Message        string          `json:"message,omitempty"`
	Retryable      *bool           `json:"retryable,omitempty"`
	DidYouMean     []string        `json:"did_you_mean,omitempty"`
	RetryExample   string          `json:"retry_example,omitempty"`
	Hint           string          `json:"hint,omitempty"`
	ExpectedSchema json.RawMessage `json:"expected_schema,omitempty"`
	Field          string          `json:"field,omitempty"`
}

// IsRetryable reports whether retrying the same invocation may succeed.
//
// An explicit `retryable` flag from the CLI/server always wins; otherwise
// canonical transient codes return true and all other codes return false.
func (e ErrorEnvelope) IsRetryable() bool {
	if e.Retryable != nil {
		return *e.Retryable
	}
	code := strings.ToUpper(strings.TrimSpace(e.Code))
	if code == "" {
		code = strings.ToUpper(strings.TrimSpace(e.Error))
	}
	switch code {
	case "RATE_LIMITED", "UPSTREAM_TIMEOUT", "NETWORK_ERROR", "BATCH_TIMEOUT", "SNAPSHOT_STALE":
		return true
	default:
		return false
	}
}

// BeastSearchError is returned when a CLI invocation fails or returns invalid output.
type BeastSearchError struct {
	Envelope ErrorEnvelope
	ExitCode int
	Stderr   string
	Args     []string
	Cause    error
}

// Error implements the error interface with actionable context.
func (e *BeastSearchError) Error() string {
	if e == nil {
		return "<nil>"
	}
	parts := []string{e.Envelope.Error}
	if e.Envelope.Why != "" {
		parts = append(parts, "why: "+e.Envelope.Why)
	}
	if e.Envelope.Field != "" {
		parts = append(parts, "field: "+e.Envelope.Field)
	}
	if e.Envelope.Suggestion != "" {
		parts = append(parts, "suggestion: "+e.Envelope.Suggestion)
	} else if e.Envelope.Hint != "" {
		parts = append(parts, "hint: "+e.Envelope.Hint)
	}
	if e.Envelope.Example != "" {
		parts = append(parts, "example: "+e.Envelope.Example)
	}
	return strings.Join(parts, " | ")
}

// IsRetryable reports whether retrying the failed command may succeed.
func (e *BeastSearchError) IsRetryable() bool {
	if e == nil {
		return false
	}
	return e.Envelope.IsRetryable()
}

// Unwrap returns the underlying cause if any.
func (e *BeastSearchError) Unwrap() error {
	if e == nil {
		return nil
	}
	return e.Cause
}

// RunResult captures the output of a single CLI invocation.
type RunResult struct {
	Stdout   string
	Stderr   string
	ExitCode int
}

// Runner executes the `bs` binary with an explicit argument slice (no shell).
type Runner func(ctx context.Context, binary string, args []string, workDir string, env []string) (RunResult, error)

// RuntimeAssetsStatus mirrors `schema/runtime_assets_status_v050.json`,
// returned by `bs status --json`.
type RuntimeAssetsStatus struct {
	Ready               bool    `json:"ready"`
	Version             string  `json:"version"`
	Bytes               uint64  `json:"bytes"`
	CacheDir            string  `json:"cache_dir"`
	CompactExtractReady bool    `json:"compact_extract_ready"`
	StaticEmbedReady    bool    `json:"static_embed_ready"`
	LastError           *string `json:"last_error"`
}

// ConfigResetResult summarizes a `bs config reset` invocation.
type ConfigResetResult struct {
	Reset bool   `json:"reset"`
	Raw   string `json:"raw"`
}

// SearchOptions configures `bs search`.
type SearchOptions struct {
	Limit        int
	HasLimit     bool
	MaxChars     int
	BudgetTokens int
	TextOnly     bool
}

// FetchOptions configures `bs fetch`.
type FetchOptions struct {
	Format       string
	CSS          string
	Impersonate  string
	NoFallbacks  bool
	NoChallenges bool
	TimeoutMS    int64
	Raw          bool
	Outline      bool
	NoLinks      bool
	MaxChars     int
	BudgetTokens int
	TextOnly     bool
}

// ExtractOptions configures `bs extract`.
type ExtractOptions struct {
	CSSSelector string
	MainOnly    *bool
	Headers     []string
	Data        string
	JSONBody    string
	Cookies     string
	Impersonate string
	TimeoutSec  int64
}

// DocsOptions configures `bs docs`.
type DocsOptions struct {
	Query     string
	Version   string
	Ecosystem string
	Limit     int
	HasLimit  bool
}

// ResearchOptions configures `bs research`.
type ResearchOptions struct {
	Depth      int
	PerDomain  int
	NoAcademic bool
	Category   string
	Country    string
}

// JobsOptions configures `bs jobs`.
type JobsOptions struct {
	Query     string
	Company   string
	Country   string
	Region    string
	Remote    bool
	ATSOnly   bool
	FeedsOnly bool
	Analyze   bool
	Limit     int
	HasLimit  bool
}

// PapersOptions configures `bs papers`.
type PapersOptions struct {
	Sources  []string
	Limit    int
	HasLimit bool
}

// AuditOptions configures `bs audit`.
type AuditOptions struct {
	Keywords      bool
	CRO           bool
	MaxGraphPages int
	GraphDB       string
}

// HunterOptions configures `bs hunter`.
type HunterOptions struct {
	Handle     bool
	RDAP       bool
	Subdomains bool
	Tech       bool
	IOC        bool
	IOCWindow  string
	IOCType    string
	CheckURL   string
	CheckIP    string
	CheckHash  string
	Site       string
	Limit      int
	HasLimit   bool
}

// LocalOptions configures `bs local`.
type LocalOptions struct {
	Sessions        bool
	AllowLocalRoots []string
	Watch           bool
	Props           string
	AllDrives       bool
	ListArchive     string
	Duplicates      bool
	Scan            string
	CheckScanners   bool
	GitStatus       string
	Mode            string
	Limit           int
	HasLimit        bool
}

// ColorsOptions configures `bs colors`.
type ColorsOptions struct {
	A      string
	B      string
	Scheme string
	Ratio  *float64
}

// PkgOptions configures `bs pkg`.
type PkgOptions struct {
	Ecosystem  string
	Manifest   string
	Advisories *bool
}

// GitOptions configures `bs git`.
type GitOptions struct {
	TargetArg   string
	Ingest      bool
	Compress    bool
	Diagram     bool
	Wiki        bool
	Reverse     bool
	HistoryFile string
	Search      string
	Awesome     bool
	Branch      string
	Subpath     string
	Limit       int
	HasLimit    bool
}

// AcademiaUniOptions configures `bs academia uni`.
type AcademiaUniOptions struct {
	Country  string
	Compare  bool
	Limit    int
	HasLimit bool
}

// AcademiaScholarshipsOptions configures `bs academia scholarships`.
type AcademiaScholarshipsOptions struct {
	Query         string
	Country       string
	HostCountry   string
	OriginCountry string
	Field         string
	Level         string
	ICS           string
	Limit         int
	HasLimit      bool
}

// AcademiaTestsOptions configures `bs academia tests`.
type AcademiaTestsOptions struct {
	Query     string
	Country   string
	LiveDates bool
	Limit     int
	HasLimit  bool
}

// AcademiaVisaOptions configures `bs academia visa`.
type AcademiaVisaOptions struct {
	Country string
}

// AcademiaExchangesOptions configures `bs academia exchanges`.
type AcademiaExchangesOptions struct {
	Query      string
	Region     string
	Level      string
	Registries bool
}

// StartupsOptions configures `bs startups`.
type StartupsOptions struct {
	Mode        string
	Batch       string
	Country     string
	ProgramType string
	OpenOnly    bool
	EquityFree  bool
	ICS         string
	Limit       int
	HasLimit    bool
}

// CommunitiesOptions configures `bs communities`.
type CommunitiesOptions struct {
	Platforms []string
	Persona   string
	Limit     int
	HasLimit  bool
}

// MusicOptions configures `bs music`.
type MusicOptions struct {
	Kind        string
	Source      string
	Artist      string
	LicenseType string
	AudioSource string
	Limit       int
	HasLimit    bool
}

// SponsorsOptions configures `bs sponsors`.
type SponsorsOptions struct {
	Handle   string
	URL      string
	Limit    int
	HasLimit bool
}

// InvestorsOptions configures `bs investors`.
type InvestorsOptions struct {
	Stage    string
	Sector   string
	Geo      string
	Limit    int
	HasLimit bool
}

// VisasOptions configures `bs visas`.
type VisasOptions struct {
	Type string
	Live bool
}

// ShopOptions configures `bs shop`.
type ShopOptions struct {
	Kind     string
	Country  string
	Currency string
	Limit    int
	HasLimit bool
}

// DealsOptions configures `bs deals`.
type DealsOptions struct {
	Category string
	Region   string
	Limit    int
	HasLimit bool
}

// ProspectsOptions configures `bs prospects` (Lead Finder).
type ProspectsOptions struct {
	Mode     string
	Sources  []string
	ATSSlugs []string
	AppID    string
	Country  string
	Limit    int
	HasLimit bool
}

// LegalOptions configures `bs legal`.
type LegalOptions struct {
	Country     string
	Kind        string
	Limit       int
	HasLimit    bool
	ListSources bool
}

// SafetyOptions configures `bs safety` (Consumer Safety).
type SafetyOptions struct {
	Category    string
	Country     string
	Region      string
	Year        int
	Limit       int
	HasLimit    bool
	ListSources bool
}

// WatchStatusOptions configures `bs watch status`.
type WatchStatusOptions struct {
	StateFile string
}

// WatchPriceOptions configures `bs watch price`.
type WatchPriceOptions struct {
	PriceCents uint64
	Currency   string
	Stock      string
	URL        string
	StateFile  string
}

// WatchPageOptions configures `bs watch page`.
type WatchPageOptions struct {
	URL       string
	Body      string
	HasBody   bool
	StateFile string
}

// MediaOptions configures `bs media`.
type MediaOptions struct {
	Kind     string
	Limit    int
	HasLimit bool
}

// NewsOptions configures `bs news`.
type NewsOptions struct {
	Country  string
	Topic    string
	Limit    int
	HasLimit bool
}

// MapsOptions configures `bs maps`.
type MapsOptions struct {
	Limit    int
	HasLimit bool
}

// IntentOptions configures `bs intent`.
type IntentOptions struct {
	Limit    int
	HasLimit bool
}

// PatentsOptions configures `bs patents`.
type PatentsOptions struct {
	Limit    int
	HasLimit bool
}

// BooksOptions configures `bs books`.
type BooksOptions struct {
	Limit    int
	HasLimit bool
}

// RedditOptions configures `bs reddit`.
type RedditOptions struct {
	Limit    int
	HasLimit bool
}

// XOptions configures `bs x`.
type XOptions struct {
	Limit    int
	HasLimit bool
}

// YouTubeOptions configures `bs youtube`.
type YouTubeOptions struct {
	Limit    int
	HasLimit bool
}

// InstaOptions configures `bs insta`.
type InstaOptions struct {
	Limit    int
	HasLimit bool
}

// FacebookOptions configures `bs facebook`.
type FacebookOptions struct {
	Limit    int
	HasLimit bool
}

// DoomscrollOptions configures `bs doomscroll`.
type DoomscrollOptions struct {
	Limit    int
	HasLimit bool
}

// SearchBatchOptions configures `bs search-batch`.
type SearchBatchOptions struct {
	Limit    int
	HasLimit bool
}

// CrawlOptions configures `bs crawl`.
type CrawlOptions struct {
	Depth          int
	MaxPages       int
	Concurrency    int
	Out            string
	Format         string
	CrawlDir       string
	Robots         bool
	AllowedDomains []string
	CSSSelector    string
}

// MapOptions configures `bs map`.
type MapOptions struct {
	MaxURLs int
	NoLinks bool
}

// BatchOptions configures `bs batch`.
type BatchOptions struct {
	Compact     bool
	NoFallbacks bool
}

// DatasetOptions configures `bs dataset`.
type DatasetOptions struct {
	Sources  []string
	Limit    int
	HasLimit bool
	Preview  bool
}

// VulnOptions configures `bs vuln`.
type VulnOptions struct {
	SBOMFile string
	Format   string
	Limit    int
	HasLimit bool
}

// SiteCheckOptions configures `bs site-check`.
type SiteCheckOptions struct {
	Checks []string
}

// UIOptions configures `bs ui`.
type UIOptions struct {
	Framework string
	Category  string
	Style     string
	Theme     string
	CRO       bool
	Limit     int
	HasLimit  bool
}

// FontsOptions configures `bs fonts`.
type FontsOptions struct {
	Category   string
	Source     string
	Pairing    string
	Fontsource bool
	Scale      bool
	Hygiene    bool
	Limit      int
	HasLimit   bool
}

// APIsOptions configures `bs apis`.
type APIsOptions struct {
	Category string
	NoAuth   bool
	HTTPS    bool
	CORS     string
	Check    bool
	Limit    int
	HasLimit bool
}

// FreeOptions configures `bs free`.
type FreeOptions struct {
	Category    string
	Subcategory string
	Stack       bool
	Compare     bool
	Limit       int
	HasLimit    bool
}

// SkillSearchOptions configures `bs skill-search` and `bs mcp-search`.
type SkillSearchOptions struct {
	Kind      string
	Pin       string
	VerifyPin string
	Limit     int
	HasLimit  bool
}

// DesignOptions configures `bs design`.
type DesignOptions struct {
	CDPURL      string
	Width       int
	Height      int
	Lint        string
	Export      string
	Patterns    string
	HasPatterns bool
	Breakpoints bool
}

// LinkedInOptions configures `bs linkedin`.
type LinkedInOptions struct {
	Limit      int
	HasLimit   bool
	CookieFile string
	CDPURL     string
}

// TikTokOptions configures `bs tiktok`.
type TikTokOptions struct {
	Limit      int
	HasLimit   bool
	CookieFile string
	CDPURL     string
}

// MCPSearchOptions configures `bs mcp-search`.
type MCPSearchOptions = SkillSearchOptions

// MarketsOptions configures `bs markets`.
type MarketsOptions struct{}

// HookOptions configures `bs hook`.
type HookOptions struct {
	IDE string
}

// AuthSetOptions configures `bs auth set`.
type AuthSetOptions struct {
	AcceptTOS              bool
	AllowPlaintextAuthFile bool
	Stdin                  bool
	FromEnv                string
}

// AnalyticsRecordOptions configures `bs analytics record`.
type AnalyticsRecordOptions struct {
	Domain string
	Detail string
	Spool  string
}

// AnalyticsQueryOptions configures `bs analytics query`.
type AnalyticsQueryOptions struct {
	Event    string
	Domain   string
	Since    uint64
	HasSince bool
	Limit    int
	HasLimit bool
	Spool    string
}

// AnalyticsSummaryOptions configures `bs analytics summary`.
type AnalyticsSummaryOptions struct {
	Since    uint64
	HasSince bool
	Spool    string
}

// AnalyticsPruneOptions configures `bs analytics prune`.
type AnalyticsPruneOptions struct {
	OlderThanSecs    uint64
	HasOlderThanSecs bool
	Spool            string
}
