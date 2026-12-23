# Interactive Shell (`bs shell` / `bs>`)

`bs shell` starts an interactive `bs>` command loop that lets you run any Beast Search subcommand repeatedly without re-typing `bs`. Running `bs` with no arguments inside an interactive terminal (TTY) also launches this shell automatically, while piped or non-TTY invocations behave non-interactively.

## Part 1 — Marketing Overview

When you are researching a topic, checking a few URLs, inspecting documentation, and running a quick audit back-to-back, re-typing the binary prefix on every command interrupts your flow.

The `bs>` interactive shell keeps everything in one fast, lightweight session with quote-aware argument splitting, built-in help, and error isolation. If you mistype a command or hit a transient network hiccup, it prints the diagnostic and drops you cleanly back at the prompt instead of exiting.

**Who uses `bs shell`:**
- **Developers** running quick back-to-back searches, fetches, and doc lookups in one session.
- **Researchers** exploring topics interactively without writing disposable wrapper scripts.
- **Demo presenters & learners** walking through Beast Search features smoothly from a single prompt.

---

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["bs shell (or bare bs in TTY)"] --> B["print_banner (stderr TTY only)"]
    B --> C["bs> Prompt Loop (stdin)"]
    C --> D{"Built-in?"}
    D -- "exit / quit / :q / EOF" --> E["Exit Session"]
    D -- "help" --> F["Print Example Commands"]
    D -- "empty line" --> C
    D -- "subcommand" --> G["split_shell_words"]
    G --> H["Cli::try_parse_from(['bs', ...])"]
    H -- "Parse Error" --> I["Print clap error & continue"]
    H -- "Valid CLI" --> J["dispatch(cli)"]
    J --> K["Print result / error & continue"]
    I --> C
    K --> C
```

### Exact CLI Syntax & Built-in Commands

```text
bs shell
# Or run bare `bs` inside an interactive TTY:
bs
```

Inside the `bs>` prompt:

| Input | Behavior |
| --- | --- |
| `<subcommand> [args...]` | Parses and executes any `bs` subcommand (with quote-aware word splitting). |
| `help` | Prints quick usage examples for `search`, `fetch`, `crawl`, `install-mcp`, `update`, and `exit`. |
| `exit`, `quit`, `:q`, or EOF (`Ctrl+D` / `Ctrl+Z`) | Exits the shell cleanly. |

Example session:

```text
bs> search "rust html5ever" --limit 5
bs> fetch https://example.com/ --format md
bs> crawl https://example.com/docs --depth 1 --max-pages 20
bs> install-mcp
bs> update --check
bs> exit
```

### `config.toml` Toggles

The shell obeys `output.ansi` (overridden by `NO_COLOR`) for prompt and banner styling. When `stderr` is not a TTY, the ASCII banner and `[tag]` progress lines are suppressed automatically.

### Safety & Self-Healing Rules

- **TTY guard:** Auto-launch only triggers when `std::env::args_os().len() == 1` and both `stdin` and `stdout` are terminals (`is_terminal()`). Scripts and CI pipes never hang waiting for a prompt.
- **Error isolation:** Invalid flags or failing subcommands print their error message and return to the `bs>` prompt instead of crashing the session.
- **Subcommand reuse:** Every command entered inside `bs>` flows through the exact same `clap` parser (`Cli::try_parse_from`) and `dispatch` handler as standalone CLI invocations.

### Honest Zero-Key Boundaries

- Zero API keys or external terminal libraries required.
- The `bs>` loop uses standard line-buffered input (`stdin.lock().read_line`); it does not manage a persistent background daemon or store command history on disk.

### FAQ

**Can I pass quoted queries with spaces inside `bs>`?**
Yes. `split_shell_words` handles quoted strings so commands like `search "async rust"` parse identically to your OS shell.

**Will running `bs` in a script or pipe hang on the prompt?**
No. `should_launch_repl` checks that both `stdin` and `stdout` are TTYs before entering the loop.

**How do I leave the shell?**
Type `exit`, `quit`, `:q`, or send EOF (`Ctrl+D` on macOS/Linux, `Ctrl+Z` then Enter on Windows).

[Docs Index](README.md)
