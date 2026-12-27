package beastsearch

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"time"
)

const defaultTimeout = 30 * time.Second

// ClientOption configures a Client.
type ClientOption func(*Client)

// WithBinary overrides the `bs` binary path.
func WithBinary(path string) ClientOption {
	return func(c *Client) {
		c.explicitBinary = strings.TrimSpace(path)
	}
}

// WithTimeout sets the default per-command timeout applied when ctx has no deadline.
func WithTimeout(d time.Duration) ClientOption {
	return func(c *Client) {
		if d > 0 {
			c.timeout = d
		}
	}
}

// WithWorkDir sets the working directory for CLI invocations.
func WithWorkDir(dir string) ClientOption {
	return func(c *Client) {
		c.workDir = dir
	}
}

// WithEnv sets extra environment variables (KEY=VALUE) passed to the CLI.
func WithEnv(env []string) ClientOption {
	return func(c *Client) {
		c.env = append([]string(nil), env...)
	}
}

// WithHook appends a lifecycle hook.
func WithHook(hook Hook) ClientOption {
	return func(c *Client) {
		if hook != nil {
			c.hooks = append(c.hooks, hook)
		}
	}
}

// WithRunner installs a custom command runner (useful for unit tests).
func WithRunner(runner Runner) ClientOption {
	return func(c *Client) {
		c.runner = runner
	}
}

// Client wraps the Beast Search (`bs`) CLI with typed methods, hooks, and error decoding.
type Client struct {
	explicitBinary string
	binary         string
	timeout        time.Duration
	workDir        string
	env            []string
	hooks          []Hook
	runner         Runner
}

// New constructs a Client with auto-resolved binary path and default exec runner.
func New(opts ...ClientOption) *Client {
	c := &Client{
		timeout: defaultTimeout,
		runner:  defaultExecRunner,
	}
	for _, opt := range opts {
		if opt != nil {
			opt(c)
		}
	}
	c.binary = ResolveBinary(c.explicitBinary, os.Getenv("BS_BIN"), runtime.GOOS, exec.LookPath, fileExists)
	return c
}

// Binary returns the resolved binary path used by this client.
func (c *Client) Binary() string {
	return c.binary
}

// BinaryNameForOS returns `bs.exe` on Windows and `bs` otherwise.
func BinaryNameForOS(goos string) string {
	if goos == "windows" {
		return "bs.exe"
	}
	return "bs"
}

// ResolveBinary resolves the `bs` binary via explicit override, BS_BIN, LookPath, and local bin dirs.
func ResolveBinary(
	explicit string,
	envBin string,
	goos string,
	lookPath func(string) (string, error),
	exists func(string) bool,
) string {
	if trimmed := strings.TrimSpace(explicit); trimmed != "" {
		return trimmed
	}
	if trimmed := strings.TrimSpace(envBin); trimmed != "" {
		return trimmed
	}
	exeName := BinaryNameForOS(goos)
	if lookPath != nil {
		if found, err := lookPath(exeName); err == nil && found != "" {
			return found
		}
	}
	if exists != nil {
		if home, err := os.UserHomeDir(); err == nil && home != "" {
			candidates := []string{
				filepath.Join(home, ".local", "bin", exeName),
				filepath.Join(home, ".cargo", "bin", exeName),
			}
			for _, cand := range candidates {
				if exists(cand) {
					return cand
				}
			}
		}
	}
	return exeName
}

func fileExists(path string) bool {
	info, err := os.Stat(path)
	return err == nil && !info.IsDir()
}

func defaultExecRunner(ctx context.Context, binary string, args []string, workDir string, env []string) (RunResult, error) {
	cmd := exec.CommandContext(ctx, binary, args...)
	if workDir != "" {
		cmd.Dir = workDir
	}
	if len(env) > 0 {
		cmd.Env = append(os.Environ(), env...)
	}
	var stdout, stderr bytes.Buffer
	cmd.Stdout = &stdout
	cmd.Stderr = &stderr
	err := cmd.Run()
	if err == nil {
		return RunResult{
			Stdout:   stdout.String(),
			Stderr:   stderr.String(),
			ExitCode: 0,
		}, nil
	}
	var exitErr *exec.ExitError
	if errors.As(err, &exitErr) {
		return RunResult{
			Stdout:   stdout.String(),
			Stderr:   stderr.String(),
			ExitCode: exitErr.ExitCode(),
		}, nil
	}
	return RunResult{
		Stdout: stdout.String(),
		Stderr: stderr.String(),
	}, err
}

// ParseErrorEnvelope decodes a self-healing JSON error envelope from stderr or stdout.
func ParseErrorEnvelope(stderr, stdout string, exitCode int) ErrorEnvelope {
	type nestedBody struct {
		Code         string   `json:"code"`
		Message      string   `json:"message"`
		Retryable    *bool    `json:"retryable"`
		DidYouMean   []string `json:"did_you_mean"`
		RetryExample string   `json:"retry_example"`
		Hint         string   `json:"hint"`
	}
	type nestedEnvelope struct {
		Error nestedBody `json:"error"`
	}
	for _, raw := range []string{stderr, stdout} {
		trimmed := strings.TrimSpace(raw)
		if trimmed == "" {
			continue
		}
		var nested nestedEnvelope
		if err := json.Unmarshal([]byte(trimmed), &nested); err == nil && nested.Error.Code != "" {
			b := nested.Error
			return ErrorEnvelope{
				Error:        b.Code,
				Why:          b.Message,
				Suggestion:   b.Hint,
				Example:      b.RetryExample,
				Code:         b.Code,
				Message:      b.Message,
				Retryable:    b.Retryable,
				DidYouMean:   b.DidYouMean,
				RetryExample: b.RetryExample,
				Hint:         b.Hint,
			}
		}
		var env ErrorEnvelope
		if err := json.Unmarshal([]byte(trimmed), &env); err == nil && env.Error != "" {
			return env
		}
	}
	fallback := strings.TrimSpace(stderr)
	if fallback == "" {
		fallback = strings.TrimSpace(stdout)
	}
	if fallback != "" {
		return ErrorEnvelope{
			Error: "command failed",
			Why:   fallback,
		}
	}
	return ErrorEnvelope{
		Error: "command failed",
		Why:   fmt.Sprintf("process exited with code %d", exitCode),
	}
}

func (c *Client) withContextTimeout(ctx context.Context) (context.Context, context.CancelFunc) {
	if ctx == nil {
		ctx = context.Background()
	}
	if _, hasDeadline := ctx.Deadline(); hasDeadline {
		return ctx, func() {}
	}
	return context.WithTimeout(ctx, c.timeout)
}

// RunRaw invokes `bs` directly with argument array, lifecycle hooks, and error decoding.
func (c *Client) RunRaw(ctx context.Context, command string, args []string) (RunResult, error) {
	runCtx, cancel := c.withContextTimeout(ctx)
	defer cancel()

	start := time.Now()
	argsCopy := append([]string(nil), args...)
	runBeforeHooks(runCtx, c.hooks, HookEvent{
		Phase:   "before",
		Command: command,
		Args:    argsCopy,
		Binary:  c.binary,
		Time:    start,
	})

	result, err := c.runner(runCtx, c.binary, argsCopy, c.workDir, c.env)
	duration := time.Since(start)
	if err != nil {
		sdkErr := &BeastSearchError{
			Envelope: ErrorEnvelope{
				Error:      "process execution failed",
				Why:        err.Error(),
				Suggestion: "Ensure the `bs` binary exists and is executable, or set BS_BIN.",
				Example:    "export BS_BIN=/path/to/bs",
			},
			Args:  argsCopy,
			Cause: err,
		}
		runErrorHooks(runCtx, c.hooks, HookEvent{
			Phase:    "error",
			Command:  command,
			Args:     argsCopy,
			Binary:   c.binary,
			Time:     time.Now(),
			Duration: duration,
			Err:      sdkErr,
		})
		return result, sdkErr
	}

	if result.ExitCode != 0 {
		sdkErr := &BeastSearchError{
			Envelope: ParseErrorEnvelope(result.Stderr, result.Stdout, result.ExitCode),
			ExitCode: result.ExitCode,
			Stderr:   result.Stderr,
			Args:     argsCopy,
		}
		runErrorHooks(runCtx, c.hooks, HookEvent{
			Phase:    "error",
			Command:  command,
			Args:     argsCopy,
			Binary:   c.binary,
			Time:     time.Now(),
			Duration: duration,
			ExitCode: result.ExitCode,
			Stdout:   result.Stdout,
			Stderr:   result.Stderr,
			Err:      sdkErr,
		})
		return result, sdkErr
	}

	runAfterHooks(runCtx, c.hooks, HookEvent{
		Phase:    "after",
		Command:  command,
		Args:     argsCopy,
		Binary:   c.binary,
		Time:     time.Now(),
		Duration: duration,
		ExitCode: result.ExitCode,
		Stdout:   result.Stdout,
		Stderr:   result.Stderr,
	})
	return result, nil
}

// RunJSON appends `--json` (if not already present) and returns raw JSON output.
func (c *Client) RunJSON(ctx context.Context, command string, args []string) (json.RawMessage, error) {
	finalArgs := append([]string(nil), args...)
	hasJSON := false
	for _, a := range finalArgs {
		if a == "--json" {
			hasJSON = true
			break
		}
	}
	if !hasJSON {
		finalArgs = append(finalArgs, "--json")
	}
	res, err := c.RunRaw(ctx, command, finalArgs)
	if err != nil {
		return nil, err
	}
	trimmed := strings.TrimSpace(res.Stdout)
	if trimmed == "" {
		return nil, &BeastSearchError{
			Envelope: ErrorEnvelope{
				Error: "empty JSON output",
				Why:   fmt.Sprintf("command %q exited 0 with empty stdout", command),
			},
			ExitCode: res.ExitCode,
			Stderr:   res.Stderr,
			Args:     finalArgs,
		}
	}
	if !json.Valid([]byte(trimmed)) {
		return nil, &BeastSearchError{
			Envelope: ErrorEnvelope{
				Error: "invalid JSON output",
				Why:   fmt.Sprintf("command %q returned malformed JSON", command),
			},
			ExitCode: res.ExitCode,
			Stderr:   res.Stderr,
			Args:     finalArgs,
		}
	}
	return json.RawMessage(trimmed), nil
}

func (c *Client) Search(ctx context.Context, query string, opts SearchOptions) (json.RawMessage, error) {
	args := []string{"search", query}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "search", args)
}

func (c *Client) Fetch(ctx context.Context, url string, opts FetchOptions) (json.RawMessage, error) {
	args := []string{"fetch", url}
	if opts.Format != "" {
		args = append(args, "--format", opts.Format)
	}
	if opts.CSS != "" {
		args = append(args, "--css", opts.CSS)
	}
	if opts.Impersonate != "" {
		args = append(args, "--impersonate", opts.Impersonate)
	}
	if opts.NoFallbacks {
		args = append(args, "--no-fallbacks")
	}
	if opts.NoChallenges {
		args = append(args, "--no-challenges")
	}
	if opts.TimeoutMS > 0 {
		args = append(args, "--timeout", strconv.FormatInt(opts.TimeoutMS, 10))
	}
	if opts.Raw {
		args = append(args, "--raw")
	}
	if opts.Outline {
		args = append(args, "--outline")
	}
	if opts.NoLinks {
		args = append(args, "--no-links")
	}
	return c.RunJSON(ctx, "fetch", args)
}

func (c *Client) Extract(ctx context.Context, method, url, out string, opts ExtractOptions) (RunResult, error) {
	args := []string{"extract", method, url, out}
	if opts.CSSSelector != "" {
		args = append(args, "--css-selector", opts.CSSSelector)
	}
	if opts.MainOnly != nil {
		args = append(args, "--main-only", strconv.FormatBool(*opts.MainOnly))
	}
	for _, h := range opts.Headers {
		args = append(args, "--header", h)
	}
	if opts.Data != "" {
		args = append(args, "--data", opts.Data)
	}
	if opts.JSONBody != "" {
		args = append(args, "--json", opts.JSONBody)
	}
	if opts.Cookies != "" {
		args = append(args, "--cookies", opts.Cookies)
	}
	if opts.Impersonate != "" {
		args = append(args, "--impersonate", opts.Impersonate)
	}
	if opts.TimeoutSec > 0 {
		args = append(args, "--timeout", strconv.FormatInt(opts.TimeoutSec, 10))
	}
	return c.RunRaw(ctx, "extract", args)
}

func (c *Client) Docs(ctx context.Context, target string, opts DocsOptions) (json.RawMessage, error) {
	args := []string{"docs", target}
	if opts.Query != "" {
		args = append(args, "--query", opts.Query)
	}
	if opts.Version != "" {
		args = append(args, "--version", opts.Version)
	}
	if opts.Ecosystem != "" {
		args = append(args, "--ecosystem", opts.Ecosystem)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "docs", args)
}

func (c *Client) Research(ctx context.Context, query string, opts ResearchOptions) (json.RawMessage, error) {
	args := []string{"research", query}
	if opts.Depth > 0 {
		args = append(args, "--depth", strconv.Itoa(opts.Depth))
	}
	if opts.PerDomain > 0 {
		args = append(args, "--per-domain", strconv.Itoa(opts.PerDomain))
	}
	if opts.NoAcademic {
		args = append(args, "--no-academic")
	}
	if opts.Category != "" {
		args = append(args, "--category", opts.Category)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	return c.RunJSON(ctx, "research", args)
}

func (c *Client) Jobs(ctx context.Context, opts JobsOptions) (json.RawMessage, error) {
	args := []string{"jobs"}
	if opts.Query != "" {
		args = append(args, opts.Query)
	}
	if opts.Company != "" {
		args = append(args, "--company", opts.Company)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.Region != "" {
		args = append(args, "--region", opts.Region)
	}
	if opts.Remote {
		args = append(args, "--remote")
	}
	if opts.ATSOnly {
		args = append(args, "--ats-only")
	}
	if opts.FeedsOnly {
		args = append(args, "--feeds-only")
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "jobs", args)
}

func (c *Client) Papers(ctx context.Context, query string, opts PapersOptions) (json.RawMessage, error) {
	args := []string{"papers", query}
	if len(opts.Sources) > 0 {
		args = append(args, "--source", strings.Join(opts.Sources, ","))
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "papers", args)
}

func (c *Client) Audit(ctx context.Context, url string, opts AuditOptions) (json.RawMessage, error) {
	args := []string{"audit", url}
	if opts.Keywords {
		args = append(args, "--keywords")
	}
	if opts.CRO {
		args = append(args, "--cro")
	}
	if opts.MaxGraphPages > 0 {
		args = append(args, "--max-graph-pages", strconv.Itoa(opts.MaxGraphPages))
	}
	if opts.GraphDB != "" {
		args = append(args, "--graph-db", opts.GraphDB)
	}
	return c.RunJSON(ctx, "audit", args)
}

func (c *Client) Hunter(ctx context.Context, target string, opts HunterOptions) (json.RawMessage, error) {
	args := []string{"hunter"}
	if target != "" {
		args = append(args, target)
	}
	if opts.Handle {
		args = append(args, "--handle")
	}
	if opts.RDAP {
		args = append(args, "--rdap")
	}
	if opts.Subdomains {
		args = append(args, "--subdomains")
	}
	if opts.Tech {
		args = append(args, "--tech")
	}
	if opts.IOC {
		args = append(args, "--ioc")
	}
	if opts.IOCWindow != "" {
		args = append(args, "--ioc-window", opts.IOCWindow)
	}
	if opts.IOCType != "" {
		args = append(args, "--ioc-type", opts.IOCType)
	}
	if opts.CheckURL != "" {
		args = append(args, "--check-url", opts.CheckURL)
	}
	if opts.CheckIP != "" {
		args = append(args, "--check-ip", opts.CheckIP)
	}
	if opts.CheckHash != "" {
		args = append(args, "--check-hash", opts.CheckHash)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "hunter", args)
}

func (c *Client) Local(ctx context.Context, query string, opts LocalOptions) (json.RawMessage, error) {
	args := []string{"local"}
	if query != "" {
		args = append(args, query)
	}
	if opts.Sessions {
		args = append(args, "--sessions")
	}
	for _, root := range opts.AllowLocalRoots {
		args = append(args, "--allow-local-root", root)
	}
	if opts.Watch {
		args = append(args, "--watch")
	}
	if opts.Props != "" {
		args = append(args, "--props", opts.Props)
	}
	if opts.AllDrives {
		args = append(args, "--all-drives")
	}
	if opts.ListArchive != "" {
		args = append(args, "--list-archive", opts.ListArchive)
	}
	if opts.Duplicates {
		args = append(args, "--duplicates")
	}
	if opts.Scan != "" {
		args = append(args, "--scan", opts.Scan)
	}
	if opts.CheckScanners {
		args = append(args, "--check-scanners")
	}
	if opts.GitStatus != "" {
		args = append(args, "--git-status", opts.GitStatus)
	}
	if opts.Mode != "" {
		args = append(args, "--mode", opts.Mode)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "local", args)
}

func (c *Client) Colors(ctx context.Context, action string, opts ColorsOptions) (json.RawMessage, error) {
	args := []string{"colors", action}
	if opts.A != "" {
		args = append(args, opts.A)
	}
	if opts.B != "" {
		args = append(args, opts.B)
	}
	if opts.Scheme != "" {
		args = append(args, "--scheme", opts.Scheme)
	}
	if opts.Ratio != nil {
		args = append(args, "--ratio", strconv.FormatFloat(*opts.Ratio, 'f', -1, 64))
	}
	return c.RunJSON(ctx, "colors", args)
}

func (c *Client) Pkg(ctx context.Context, name string, opts PkgOptions) (json.RawMessage, error) {
	args := []string{"pkg"}
	if name != "" {
		args = append(args, name)
	}
	if opts.Ecosystem != "" {
		args = append(args, "--ecosystem", opts.Ecosystem)
	}
	if opts.Manifest != "" {
		args = append(args, "--manifest", opts.Manifest)
	}
	if opts.Advisories != nil {
		args = append(args, "--advisories", strconv.FormatBool(*opts.Advisories))
	}
	return c.RunJSON(ctx, "pkg", args)
}

func (c *Client) Git(ctx context.Context, target string, opts GitOptions) (json.RawMessage, error) {
	args := []string{"git", target}
	if opts.TargetArg != "" {
		args = append(args, opts.TargetArg)
	}
	if opts.Ingest {
		args = append(args, "--ingest")
	}
	if opts.Compress {
		args = append(args, "--compress")
	}
	if opts.Diagram {
		args = append(args, "--diagram")
	}
	if opts.Wiki {
		args = append(args, "--wiki")
	}
	if opts.Search != "" {
		args = append(args, "--search", opts.Search)
	}
	if opts.Awesome {
		args = append(args, "--awesome")
	}
	if opts.Branch != "" {
		args = append(args, "--branch", opts.Branch)
	}
	if opts.Subpath != "" {
		args = append(args, "--subpath", opts.Subpath)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "git", args)
}

// Wave 5 configuration helpers (`bs config get/set/list/reset`).

func (c *Client) ConfigGet(ctx context.Context, key string) (string, error) {
	res, err := c.RunRaw(ctx, "config.get", []string{"config", "get", key})
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(res.Stdout), nil
}

func (c *Client) ConfigSet(ctx context.Context, key, value string) (string, error) {
	res, err := c.RunRaw(ctx, "config.set", []string{"config", "set", key, value})
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(res.Stdout), nil
}

func (c *Client) ConfigList(ctx context.Context) (map[string]string, error) {
	res, err := c.RunRaw(ctx, "config.list", []string{"config", "list"})
	if err != nil {
		return nil, err
	}
	entries := make(map[string]string)
	for _, line := range strings.Split(res.Stdout, "\n") {
		trimmed := strings.TrimSpace(line)
		if trimmed == "" {
			continue
		}
		k, v, ok := strings.Cut(trimmed, "=")
		if !ok {
			continue
		}
		key := strings.TrimSpace(k)
		if key != "" {
			entries[key] = strings.TrimSpace(v)
		}
	}
	return entries, nil
}

func (c *Client) ConfigReset(ctx context.Context) (ConfigResetResult, error) {
	res, err := c.RunRaw(ctx, "config.reset", []string{"config", "reset"})
	if err != nil {
		return ConfigResetResult{}, err
	}
	return ConfigResetResult{Reset: true, Raw: strings.TrimSpace(res.Stdout)}, nil
}

// Wave 5 local-AI helpers (`local_ai.tier`: off | low | medium | high).

func (c *Client) LocalAIStatus(ctx context.Context) (LocalAIStatus, error) {
	raw, err := c.ConfigGet(ctx, "local_ai.tier")
	if err != nil {
		return LocalAIStatus{}, err
	}
	tier, err := ValidateLocalAITier(raw)
	if err != nil {
		return LocalAIStatus{}, err
	}
	return LocalAIStatus{
		Tier:    tier,
		Enabled: tier != LocalAITierOff,
		Raw:     raw,
	}, nil
}

func (c *Client) LocalAISetTier(ctx context.Context, tier LocalAITier) (LocalAIStatus, error) {
	validated, err := ValidateLocalAITier(string(tier))
	if err != nil {
		return LocalAIStatus{}, err
	}
	raw, err := c.ConfigSet(ctx, "local_ai.tier", string(validated))
	if err != nil {
		return LocalAIStatus{}, err
	}
	return LocalAIStatus{
		Tier:    validated,
		Enabled: validated != LocalAITierOff,
		Raw:     raw,
	}, nil
}

// Wave D & Wave E domain wrappers.

func (c *Client) AcademiaUni(ctx context.Context, query string, opts AcademiaUniOptions) (json.RawMessage, error) {
	args := []string{"academia", "uni", query}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.Compare {
		args = append(args, "--compare")
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "academia.uni", args)
}

func (c *Client) AcademiaScholarships(ctx context.Context, opts AcademiaScholarshipsOptions) (json.RawMessage, error) {
	args := []string{"academia", "scholarships"}
	if opts.Query != "" {
		args = append(args, opts.Query)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.Level != "" {
		args = append(args, "--level", opts.Level)
	}
	if opts.ICS != "" {
		args = append(args, "--ics", opts.ICS)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "academia.scholarships", args)
}

func (c *Client) AcademiaTests(ctx context.Context, opts AcademiaTestsOptions) (json.RawMessage, error) {
	args := []string{"academia", "tests"}
	if opts.Query != "" {
		args = append(args, opts.Query)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.LiveDates {
		args = append(args, "--live-dates")
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "academia.tests", args)
}

func (c *Client) AcademiaVisa(ctx context.Context, opts AcademiaVisaOptions) (json.RawMessage, error) {
	args := []string{"academia", "visa"}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	return c.RunJSON(ctx, "academia.visa", args)
}

func (c *Client) AcademiaExchanges(ctx context.Context, opts AcademiaExchangesOptions) (json.RawMessage, error) {
	args := []string{"academia", "exchanges"}
	if opts.Query != "" {
		args = append(args, opts.Query)
	}
	if opts.Region != "" {
		args = append(args, "--region", opts.Region)
	}
	if opts.Level != "" {
		args = append(args, "--level", opts.Level)
	}
	if opts.Registries {
		args = append(args, "--registries")
	}
	return c.RunJSON(ctx, "academia.exchanges", args)
}

func (c *Client) Startups(ctx context.Context, query string, opts StartupsOptions) (json.RawMessage, error) {
	args := []string{"startups", query}
	if opts.Mode != "" {
		args = append(args, "--mode", opts.Mode)
	}
	if opts.Batch != "" {
		args = append(args, "--batch", opts.Batch)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.ProgramType != "" {
		args = append(args, "--type", opts.ProgramType)
	}
	if opts.OpenOnly {
		args = append(args, "--open-only")
	}
	if opts.EquityFree {
		args = append(args, "--equity-free")
	}
	if opts.ICS != "" {
		args = append(args, "--ics", opts.ICS)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "startups", args)
}

func (c *Client) ConfigSourcesList(ctx context.Context) (string, error) {
	res, err := c.RunRaw(ctx, "config.sources.list", []string{"config", "sources", "list"})
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(res.Stdout), nil
}

func (c *Client) ConfigSourcesInit(ctx context.Context, name string) (string, error) {
	res, err := c.RunRaw(ctx, "config.sources.init", []string{"config", "sources", "init", name})
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(res.Stdout), nil
}

func (c *Client) ConfigSourcesValidate(ctx context.Context, name string) (string, error) {
	args := []string{"config", "sources", "validate"}
	if name != "" {
		args = append(args, name)
	}
	res, err := c.RunRaw(ctx, "config.sources.validate", args)
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(res.Stdout), nil
}

func (c *Client) ConfigSourcesImportOPML(ctx context.Context, file string) (string, error) {
	res, err := c.RunRaw(ctx, "config.sources.import-opml", []string{"config", "sources", "import-opml", file})
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(res.Stdout), nil
}

func (c *Client) ConfigSourcesExportOPML(ctx context.Context, file string) (string, error) {
	res, err := c.RunRaw(ctx, "config.sources.export-opml", []string{"config", "sources", "export-opml", file})
	if err != nil {
		return "", err
	}
	return strings.TrimSpace(res.Stdout), nil
}

func (c *Client) Communities(ctx context.Context, query string, opts CommunitiesOptions) (json.RawMessage, error) {
	args := []string{"communities", query}
	if len(opts.Platforms) > 0 {
		args = append(args, "--platform", strings.Join(opts.Platforms, ","))
	}
	if opts.Persona != "" {
		args = append(args, "--persona", opts.Persona)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "communities", args)
}

func (c *Client) Music(ctx context.Context, query string, opts MusicOptions) (json.RawMessage, error) {
	args := []string{"music", query}
	if opts.Kind != "" {
		args = append(args, "--kind", opts.Kind)
	}
	if opts.Source != "" {
		args = append(args, "--source", opts.Source)
	}
	if opts.Artist != "" {
		args = append(args, "--artist", opts.Artist)
	}
	if opts.LicenseType != "" {
		args = append(args, "--license-type", opts.LicenseType)
	}
	if opts.AudioSource != "" {
		args = append(args, "--audio-source", opts.AudioSource)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "music", args)
}

func (c *Client) Sponsors(ctx context.Context, query string, opts SponsorsOptions) (json.RawMessage, error) {
	args := []string{"sponsors", query}
	if opts.Handle != "" {
		args = append(args, "--handle", opts.Handle)
	}
	if opts.URL != "" {
		args = append(args, "--url", opts.URL)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "sponsors", args)
}

func (c *Client) Investors(ctx context.Context, query string, opts InvestorsOptions) (json.RawMessage, error) {
	args := []string{"investors", query}
	if opts.Stage != "" {
		args = append(args, "--stage", opts.Stage)
	}
	if opts.Sector != "" {
		args = append(args, "--sector", opts.Sector)
	}
	if opts.Geo != "" {
		args = append(args, "--geo", opts.Geo)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "investors", args)
}

func (c *Client) Visas(ctx context.Context, country string, opts VisasOptions) (json.RawMessage, error) {
	args := []string{"visas", "--country", country}
	if opts.Type != "" {
		args = append(args, "--type", opts.Type)
	}
	if opts.Live {
		args = append(args, "--live")
	}
	return c.RunJSON(ctx, "visas", args)
}

func (c *Client) Shop(ctx context.Context, query string, opts ShopOptions) (json.RawMessage, error) {
	args := []string{"shop", query}
	if opts.Kind != "" {
		args = append(args, "--kind", opts.Kind)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.Currency != "" {
		args = append(args, "--currency", opts.Currency)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "shop", args)
}

func (c *Client) Deals(ctx context.Context, query string, opts DealsOptions) (json.RawMessage, error) {
	args := []string{"deals"}
	if strings.TrimSpace(query) != "" {
		args = append(args, strings.TrimSpace(query))
	}
	if opts.Category != "" {
		args = append(args, "--category", opts.Category)
	}
	if opts.Region != "" {
		args = append(args, "--region", opts.Region)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "deals", args)
}

// Lead finder, legal, safety, and watch domain wrappers.

func (c *Client) Prospects(ctx context.Context, query string, opts ProspectsOptions) (json.RawMessage, error) {
	args := []string{"prospects", query}
	if opts.Mode != "" {
		args = append(args, "--mode", opts.Mode)
	}
	if len(opts.Sources) > 0 {
		args = append(args, "--source", strings.Join(opts.Sources, ","))
	}
	if len(opts.ATSSlugs) > 0 {
		args = append(args, "--ats", strings.Join(opts.ATSSlugs, ","))
	}
	if opts.AppID != "" {
		args = append(args, "--app-id", opts.AppID)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	return c.RunJSON(ctx, "prospects", args)
}

func (c *Client) Legal(ctx context.Context, query string, opts LegalOptions) (json.RawMessage, error) {
	args := []string{"legal"}
	if strings.TrimSpace(query) != "" {
		args = append(args, strings.TrimSpace(query))
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.Kind != "" {
		args = append(args, "--kind", opts.Kind)
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	if opts.ListSources {
		args = append(args, "--list-sources")
	}
	return c.RunJSON(ctx, "legal", args)
}

func (c *Client) Safety(ctx context.Context, query string, opts SafetyOptions) (json.RawMessage, error) {
	args := []string{"safety"}
	if strings.TrimSpace(query) != "" {
		args = append(args, strings.TrimSpace(query))
	}
	if opts.Category != "" {
		args = append(args, "--category", opts.Category)
	}
	if opts.Country != "" {
		args = append(args, "--country", opts.Country)
	}
	if opts.Region != "" {
		args = append(args, "--region", opts.Region)
	}
	if opts.Year > 0 {
		args = append(args, "--year", strconv.Itoa(opts.Year))
	}
	if opts.Limit > 0 {
		args = append(args, "--limit", strconv.Itoa(opts.Limit))
	}
	if opts.ListSources {
		args = append(args, "--list-sources")
	}
	return c.RunJSON(ctx, "safety", args)
}

func (c *Client) WatchStatus(ctx context.Context, opts WatchStatusOptions) (json.RawMessage, error) {
	args := []string{"watch", "status"}
	if opts.StateFile != "" {
		args = append(args, "--state-file", opts.StateFile)
	}
	return c.RunJSON(ctx, "watch.status", args)
}

func (c *Client) WatchPrice(ctx context.Context, key string, opts WatchPriceOptions) (json.RawMessage, error) {
	args := []string{"watch", "price", key, "--price-cents", strconv.FormatUint(opts.PriceCents, 10)}
	if opts.Currency != "" {
		args = append(args, "--currency", opts.Currency)
	}
	if opts.Stock != "" {
		args = append(args, "--stock", opts.Stock)
	}
	if opts.URL != "" {
		args = append(args, "--url", opts.URL)
	}
	if opts.StateFile != "" {
		args = append(args, "--state-file", opts.StateFile)
	}
	return c.RunJSON(ctx, "watch.price", args)
}

func (c *Client) WatchPage(ctx context.Context, key string, opts WatchPageOptions) (json.RawMessage, error) {
	args := []string{"watch", "page", key}
	if opts.URL != "" {
		args = append(args, "--url", opts.URL)
	}
	if opts.Body != "" || opts.HasBody {
		args = append(args, "--body", opts.Body)
	}
	if opts.StateFile != "" {
		args = append(args, "--state-file", opts.StateFile)
	}
	return c.RunJSON(ctx, "watch.page", args)
}
