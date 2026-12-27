package beastsearch

import (
	"context"
	"fmt"
	"strings"
)

// LocalAITier represents the configured Beast Search local-AI compute tier.
type LocalAITier string

const (
	LocalAITierOff    LocalAITier = "off"
	LocalAITierLow    LocalAITier = "low"
	LocalAITierMedium LocalAITier = "medium"
	LocalAITierHigh   LocalAITier = "high"
)

// ValidateLocalAITier normalizes and validates a local-AI tier value.
func ValidateLocalAITier(raw string) (LocalAITier, error) {
	switch LocalAITier(strings.ToLower(strings.TrimSpace(raw))) {
	case LocalAITierOff:
		return LocalAITierOff, nil
	case LocalAITierLow:
		return LocalAITierLow, nil
	case LocalAITierMedium:
		return LocalAITierMedium, nil
	case LocalAITierHigh:
		return LocalAITierHigh, nil
	default:
		return "", &BeastSearchError{
			Envelope: ErrorEnvelope{
				Error:      "invalid local_ai.tier",
				Why:        fmt.Sprintf("received %q, expected off, low, medium, or high", raw),
				Suggestion: "Use one of: off, low, medium, high.",
				Example:    "client.LocalAISetTier(ctx, beastsearch.LocalAITierLow)",
			},
		}
	}
}

// ErrorEnvelope mirrors the self-healing JSON error payload emitted by `bs`.
//
// It supports both the legacy flat envelope (`error`, `why`, `suggestion`, `example`)
// and the Wave E nested envelope
// (`{"error":{"code","message","retryable","did_you_mean"?,"retry_example"?,"hint"}}`).
type ErrorEnvelope struct {
	Error        string   `json:"error"`
	Why          string   `json:"why,omitempty"`
	Suggestion   string   `json:"suggestion,omitempty"`
	Example      string   `json:"example,omitempty"`
	Code         string   `json:"code,omitempty"`
	Message      string   `json:"message,omitempty"`
	Retryable    *bool    `json:"retryable,omitempty"`
	DidYouMean   []string `json:"did_you_mean,omitempty"`
	RetryExample string   `json:"retry_example,omitempty"`
	Hint         string   `json:"hint,omitempty"`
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
	if e.Envelope.Suggestion != "" {
		parts = append(parts, "suggestion: "+e.Envelope.Suggestion)
	}
	if e.Envelope.Example != "" {
		parts = append(parts, "example: "+e.Envelope.Example)
	}
	return strings.Join(parts, " | ")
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

// LocalAIStatus describes the active `local_ai.tier` configuration.
type LocalAIStatus struct {
	Tier    LocalAITier `json:"tier"`
	Enabled bool        `json:"enabled"`
	Raw     string      `json:"raw"`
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
	TargetArg string
	Ingest    bool
	Compress  bool
	Diagram   bool
	Wiki      bool
	Search    string
	Awesome   bool
	Branch    string
	Subpath   string
	Limit     int
	HasLimit  bool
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
