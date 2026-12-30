# Accessibility Statement

Beast Search (`bs`) `v0.5.0` is an open-source (`AGPL-3.0-only`) CLI and 1-tool MCP server (`bs_run`). We aim to keep its output, documentation, and interactive prompts practical for users relying on screen readers, keyboards, and assistive tooling.

## Current Accessibility Support

- **Plain-text & structured output:** All commands emit linear, UTF-8 plain text by default and support `--json` for machine-readable output with screen readers or scripts.
- **No forced interactivity:** Every interactive prompt (such as `bs install` / `bs uninstall` and `bs config`) provides non-interactive CLI flags (`--client`, `--yes`, `--dry-run`).
- **Keyboard-only navigation:** The interactive multi-select TUI supports arrow keys, `Space`, and `Enter` without requiring a mouse.
- **Diagnostics on `stderr`:** Warnings and errors are written to `stderr` so `stdout` stays clean for piping and readers.
- **Color & contrast:** CLI styling uses ANSI colors and works cleanly on terminals that disable or override color output.
- **Static HTML accessibility audits:** `bs audit --a11y` checks fetched web pages for common static HTML accessibility issues, and `bs colors` computes WCAG 2.1 AA/AAA and APCA contrast ratios plus CVD simulations.
- **Text alternatives for visuals:** All features shown in `assets/bs-features.svg` (40 cards, 20 left × 20 right) are documented in full as structured Markdown tables in [`FEATURES.md`](FEATURES.md) and [`README.md`](README.md).

## Supported Environments

- **Operating systems:** Windows, macOS, and Linux (`bs` standalone native binaries; Rust `1.101.0` / MSRV `1.101`).
- **Interfaces:** Standard terminals, screen readers reading terminal output, and MCP clients (`stdio` or Streamable HTTP serving `bs_run` with `53` canonical read-only actions).

## Known Limitations

- The interactive checkbox TUI (`bs install` with no flags) requires an interactive TTY; use `--client` flags in non-TTY or screen-reader environments where TUI redrawing is noisy.
- `assets/bs-features.svg` is a visual overview diagram; rely on [`FEATURES.md`](FEATURES.md) for full text-based navigation.
- Some upstream web pages fetched by `bs fetch` may contain poorly structured HTML; Beast Search prunes markup into Markdown where possible, but source quality varies.

## Reporting Accessibility Barriers

If you encounter an accessibility issue in the CLI, TUI, MCP output, or documentation, please open an issue on [GitHub Issues](https://github.com/priaansh-gupta/beast-search/issues) with the command you ran, your OS/terminal/screen reader, and what would help.
