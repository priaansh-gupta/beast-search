#![forbid(unsafe_code)]
//! Minimal interactive terminal UI widgets styled with the Rusty Theme.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use bs_core::error::{BeastError, Result};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

/// Rusty Theme primary accent (`#c74d33`).
pub const RUST_PRIMARY: &str = "\x1b[38;2;199;77;51m";
/// Rusty Theme secondary gold/ochre accent (`#c7964d`).
pub const RUST_GOLD: &str = "\x1b[38;2;199;150;77m";
/// Rusty Theme ochre alias (`#c7964d`).
pub const RUST_OCHRE: &str = RUST_GOLD;
/// Rusty Theme muted sage accent (`#839794`).
pub const RUST_SAGE: &str = "\x1b[38;2;131;151;148m";
/// ANSI bold sequence.
pub const BOLD: &str = "\x1b[1m";
/// ANSI reset sequence.
pub const RESET: &str = "\x1b[0m";

/// Clack-style vertical rail glyphs paired with ASCII fallbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeGlyphs {
    /// Vertical rail connector (`│` or `|`).
    pub rail: &'static str,
    /// Open diamond step marker (`◇` or `o`).
    pub diamond_open: &'static str,
    /// Filled diamond intro/header marker (`◆` or `*`).
    pub diamond_filled: &'static str,
    /// Closing corner rail marker (`└` or `\`).
    pub corner: &'static str,
}

/// Unicode Clack-style rail glyphs.
pub const UNICODE_GLYPHS: ThemeGlyphs = ThemeGlyphs {
    rail: "│",
    diamond_open: "◇",
    diamond_filled: "◆",
    corner: "└",
};

/// Plain ASCII rail glyphs used when `NO_COLOR`, `--no-color`, or `TERM=dumb` is active.
pub const ASCII_GLYPHS: ThemeGlyphs = ThemeGlyphs {
    rail: "|",
    diamond_open: "o",
    diamond_filled: "*",
    corner: "\\",
};

/// Returns `true` when plain ASCII glyphs should be used instead of Unicode rails
/// (honors `--no-color`, `NO_COLOR`, and `TERM=dumb`).
#[must_use]
pub fn use_plain_ascii() -> bool {
    !colors_enabled()
}

/// Returns [`ASCII_GLYPHS`] when `plain_ascii` is `true`, otherwise [`UNICODE_GLYPHS`].
#[must_use]
pub const fn glyphs(plain_ascii: bool) -> ThemeGlyphs {
    if plain_ascii {
        ASCII_GLYPHS
    } else {
        UNICODE_GLYPHS
    }
}

/// Formats a Clack-style intro header line (`◆  title` / `*  title`).
#[must_use]
pub fn format_rail_intro_with_style(title: &str, use_color: bool, plain_ascii: bool) -> String {
    let g = glyphs(plain_ascii);
    format!(
        "{}  {}",
        paint_bold(use_color, RUST_PRIMARY, g.diamond_filled),
        paint_bold(use_color, RUST_OCHRE, title)
    )
}

/// Formats a Clack-style intro header line honoring `NO_COLOR`, `--no-color`, and `TERM=dumb`.
#[must_use]
pub fn format_rail_intro(title: &str) -> String {
    format_rail_intro_with_style(title, colors_enabled(), use_plain_ascii())
}

/// Formats a Clack-style step header line (`◇  label` / `o  label`).
#[must_use]
pub fn format_rail_step_with_style(label: &str, use_color: bool, plain_ascii: bool) -> String {
    let g = glyphs(plain_ascii);
    format!(
        "{}  {}",
        paint(use_color, RUST_OCHRE, g.diamond_open),
        paint_bold(use_color, RUST_OCHRE, label)
    )
}

/// Formats a Clack-style step header line honoring `NO_COLOR`, `--no-color`, and `TERM=dumb`.
#[must_use]
pub fn format_rail_step(label: &str) -> String {
    format_rail_step_with_style(label, colors_enabled(), use_plain_ascii())
}

/// Formats a Clack-style body line prefixed with the vertical rail (`│  text` / `|  text`).
#[must_use]
pub fn format_rail_line_with_style(text: &str, use_color: bool, plain_ascii: bool) -> String {
    let g = glyphs(plain_ascii);
    format!("{}  {text}", paint(use_color, RUST_SAGE, g.rail))
}

/// Formats a Clack-style body line honoring `NO_COLOR`, `--no-color`, and `TERM=dumb`.
#[must_use]
pub fn format_rail_line(text: &str) -> String {
    format_rail_line_with_style(text, colors_enabled(), use_plain_ascii())
}

/// Formats a Clack-style closing footer line (`└  text` / `\  text`).
#[must_use]
pub fn format_rail_outro_with_style(text: &str, use_color: bool, plain_ascii: bool) -> String {
    let g = glyphs(plain_ascii);
    format!(
        "{}  {}",
        paint(use_color, RUST_SAGE, g.corner),
        paint(use_color, RUST_SAGE, text)
    )
}

/// Formats a Clack-style closing footer line honoring `NO_COLOR`, `--no-color`, and `TERM=dumb`.
#[must_use]
pub fn format_rail_outro(text: &str) -> String {
    format_rail_outro_with_style(text, colors_enabled(), use_plain_ascii())
}

static NO_COLOR_OVERRIDE: AtomicBool = AtomicBool::new(false);

/// Explicitly disables or re-enables ANSI color output (e.g. for `--no-color`).
pub fn set_no_color(disabled: bool) {
    NO_COLOR_OVERRIDE.store(disabled, Ordering::Relaxed);
}

/// Returns `true` when ANSI color output is permitted (honors `--no-color`, `NO_COLOR`, and `TERM=dumb`).
#[must_use]
pub fn colors_enabled() -> bool {
    if NO_COLOR_OVERRIDE.load(Ordering::Relaxed) {
        return false;
    }
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    !no_color && !is_dumb_terminal()
}

/// Returns `true` when the terminal advertises itself as `dumb`.
#[must_use]
pub fn is_dumb_terminal() -> bool {
    std::env::var("TERM")
        .ok()
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("dumb"))
}

fn paint(use_color: bool, code: &str, text: &str) -> String {
    if use_color {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}

fn paint_bold(use_color: bool, code: &str, text: &str) -> String {
    if use_color {
        format!("{code}{BOLD}{text}{RESET}")
    } else {
        text.to_string()
    }
}

/// A selectable row in a single-select or multi-select TUI list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectItem {
    /// Machine-readable identifier returned on confirmation.
    pub id: String,
    /// Short display label.
    pub label: String,
    /// Optional muted description shown next to the label.
    pub description: String,
    /// Whether the item starts checked (used by [`MultiSelectState`]).
    pub selected: bool,
}

impl SelectItem {
    /// Creates a new [`SelectItem`].
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        description: impl Into<String>,
        selected: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: description.into(),
            selected,
        }
    }
}

/// Abstracted key actions for deterministic TUI state testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Move cursor up.
    Up,
    /// Move cursor down.
    Down,
    /// Toggle current item (`Space`).
    Toggle,
    /// Toggle all items (`a`).
    ToggleAll,
    /// Toggle visibility of secondary/undetected items (`s`).
    ToggleShowAll,
    /// Confirm selection (`Enter`).
    Confirm,
    /// Cancel prompt (`Esc` / `q` / `Ctrl+C`).
    Cancel,
}

/// Outcome of handling a key in a TUI widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome<T> {
    /// Keep rendering and waiting for more input.
    Continue,
    /// User confirmed selection.
    Confirmed(T),
    /// User cancelled interaction.
    Cancelled,
}

/// Pure state machine for the multi-select checkbox widget (`[x]` / `[ ]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiSelectState {
    /// Prompt title.
    pub title: String,
    /// Selectable items.
    pub items: Vec<SelectItem>,
    /// Current cursor row index.
    pub cursor: usize,
}

impl MultiSelectState {
    /// Creates a new [`MultiSelectState`].
    #[must_use]
    pub fn new(title: impl Into<String>, items: Vec<SelectItem>) -> Self {
        Self {
            title: title.into(),
            items,
            cursor: 0,
        }
    }

    /// Moves the cursor up by one row, wrapping to the bottom.
    pub fn move_up(&mut self) {
        if self.items.is_empty() {
            return;
        }
        if self.cursor == 0 {
            self.cursor = self.items.len() - 1;
        } else {
            self.cursor -= 1;
        }
    }

    /// Moves the cursor down by one row, wrapping to the top.
    pub fn move_down(&mut self) {
        if self.items.is_empty() {
            return;
        }
        self.cursor = (self.cursor + 1) % self.items.len();
    }

    /// Toggles the item under the cursor.
    pub fn toggle_current(&mut self) {
        if let Some(item) = self.items.get_mut(self.cursor) {
            item.selected = !item.selected;
        }
    }

    /// Toggles all items: deselects all if every item is selected, otherwise selects all.
    pub fn toggle_all(&mut self) {
        let all_selected = !self.items.is_empty() && self.items.iter().all(|i| i.selected);
        for item in &mut self.items {
            item.selected = !all_selected;
        }
    }

    /// Returns the IDs of all currently checked items in display order.
    #[must_use]
    pub fn selected_ids(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|i| i.selected)
            .map(|i| i.id.clone())
            .collect()
    }

    /// Applies one [`KeyAction`] to the state.
    pub fn handle_key(&mut self, action: KeyAction) -> StepOutcome<Vec<String>> {
        match action {
            KeyAction::Up => {
                self.move_up();
                StepOutcome::Continue
            }
            KeyAction::Down => {
                self.move_down();
                StepOutcome::Continue
            }
            KeyAction::Toggle => {
                self.toggle_current();
                StepOutcome::Continue
            }
            KeyAction::ToggleAll => {
                self.toggle_all();
                StepOutcome::Continue
            }
            KeyAction::ToggleShowAll => StepOutcome::Continue,
            KeyAction::Confirm => StepOutcome::Confirmed(self.selected_ids()),
            KeyAction::Cancel => StepOutcome::Cancelled,
        }
    }

    /// Renders the multi-select widget as a string styled with the Rusty Theme
    /// (honoring `NO_COLOR`, `--no-color`, and `TERM=dumb`).
    #[must_use]
    pub fn render(&self) -> String {
        self.render_with_style(colors_enabled(), use_plain_ascii())
    }

    /// Renders the multi-select widget with explicit color and ASCII-fallback flags.
    #[must_use]
    pub fn render_with_style(&self, use_color: bool, plain_ascii: bool) -> String {
        let sep = if plain_ascii { "-" } else { "—" };
        let hint = if plain_ascii {
            "  up/down move | Space toggle | a toggle all | Enter confirm | Esc cancel"
        } else {
            "  ↑/↓ move · Space toggle · a toggle all · Enter confirm · Esc cancel"
        };
        let mut out = String::new();
        out.push_str(&format!(
            "{}\r\n",
            paint_bold(use_color, RUST_GOLD, &self.title)
        ));
        for (idx, item) in self.items.iter().enumerate() {
            let active = idx == self.cursor;
            let pointer = if active {
                paint_bold(use_color, RUST_PRIMARY, ">")
            } else {
                " ".to_string()
            };
            let checkbox = if item.selected {
                paint(use_color, RUST_PRIMARY, "[x]")
            } else {
                paint(use_color, RUST_SAGE, "[ ]")
            };
            let label = if active {
                paint_bold(use_color, RUST_GOLD, &item.label)
            } else if item.selected {
                paint(use_color, RUST_GOLD, &item.label)
            } else {
                item.label.clone()
            };
            if item.description.is_empty() {
                out.push_str(&format!("  {pointer} {checkbox} {label}\r\n"));
            } else {
                let desc = paint(use_color, RUST_SAGE, &format!("{sep} {}", item.description));
                out.push_str(&format!("  {pointer} {checkbox} {label} {desc}\r\n"));
            }
        }
        out.push_str(&format!("{}\r\n", paint(use_color, RUST_SAGE, hint)));
        out
    }
}

/// Pure state machine for a single-select list widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingleSelectState {
    /// Prompt title.
    pub title: String,
    /// Selectable options.
    pub items: Vec<SelectItem>,
    /// Current cursor row index.
    pub cursor: usize,
}

impl SingleSelectState {
    /// Creates a new [`SingleSelectState`] with `default_index` clamped to item bounds.
    #[must_use]
    pub fn new(title: impl Into<String>, items: Vec<SelectItem>, default_index: usize) -> Self {
        let cursor = if items.is_empty() {
            0
        } else {
            default_index.min(items.len() - 1)
        };
        Self {
            title: title.into(),
            items,
            cursor,
        }
    }

    /// Moves cursor up, wrapping to bottom.
    pub fn move_up(&mut self) {
        if self.items.is_empty() {
            return;
        }
        if self.cursor == 0 {
            self.cursor = self.items.len() - 1;
        } else {
            self.cursor -= 1;
        }
    }

    /// Moves cursor down, wrapping to top.
    pub fn move_down(&mut self) {
        if self.items.is_empty() {
            return;
        }
        self.cursor = (self.cursor + 1) % self.items.len();
    }

    /// Returns the ID of the currently focused item.
    #[must_use]
    pub fn selected_id(&self) -> Option<String> {
        self.items.get(self.cursor).map(|i| i.id.clone())
    }

    /// Applies one [`KeyAction`] to the state.
    pub fn handle_key(&mut self, action: KeyAction) -> StepOutcome<String> {
        match action {
            KeyAction::Up => {
                self.move_up();
                StepOutcome::Continue
            }
            KeyAction::Down => {
                self.move_down();
                StepOutcome::Continue
            }
            KeyAction::Confirm => match self.selected_id() {
                Some(id) => StepOutcome::Confirmed(id),
                None => StepOutcome::Cancelled,
            },
            KeyAction::Cancel => StepOutcome::Cancelled,
            KeyAction::Toggle | KeyAction::ToggleAll | KeyAction::ToggleShowAll => {
                StepOutcome::Continue
            }
        }
    }

    /// Renders the single-select widget styled with the Rusty Theme
    /// (honoring `NO_COLOR`, `--no-color`, and `TERM=dumb`).
    #[must_use]
    pub fn render(&self) -> String {
        self.render_with_style(colors_enabled(), use_plain_ascii())
    }

    /// Renders the single-select widget with explicit color and ASCII-fallback flags.
    #[must_use]
    pub fn render_with_style(&self, use_color: bool, plain_ascii: bool) -> String {
        let sep = if plain_ascii { "-" } else { "—" };
        let hint = if plain_ascii {
            "  up/down move | Enter confirm | Esc cancel"
        } else {
            "  ↑/↓ move · Enter confirm · Esc cancel"
        };
        let mut out = String::new();
        out.push_str(&format!(
            "{}\r\n",
            paint_bold(use_color, RUST_GOLD, &self.title)
        ));
        for (idx, item) in self.items.iter().enumerate() {
            let active = idx == self.cursor;
            let pointer = if active {
                paint_bold(use_color, RUST_PRIMARY, ">")
            } else {
                " ".to_string()
            };
            let bullet = if active {
                paint(use_color, RUST_PRIMARY, "(*)")
            } else {
                paint(use_color, RUST_SAGE, "( )")
            };
            let label = if active {
                paint_bold(use_color, RUST_GOLD, &item.label)
            } else {
                item.label.clone()
            };
            if item.description.is_empty() {
                out.push_str(&format!("  {pointer} {bullet} {label}\r\n"));
            } else {
                let desc = paint(use_color, RUST_SAGE, &format!("{sep} {}", item.description));
                out.push_str(&format!("  {pointer} {bullet} {label} {desc}\r\n"));
            }
        }
        out.push_str(&format!("{}\r\n", paint(use_color, RUST_SAGE, hint)));
        out
    }
}

struct RawModeGuard;

impl RawModeGuard {
    fn enter() -> Result<Self> {
        enable_raw_mode()
            .map_err(|e| BeastError::Config(format!("failed to enable terminal raw mode: {e}")))?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
    }
}

fn read_key_action() -> Result<Option<KeyAction>> {
    let ev = event::read()
        .map_err(|e| BeastError::Config(format!("failed to read terminal input: {e}")))?;
    let Event::Key(key) = ev else {
        return Ok(None);
    };
    if key.kind != KeyEventKind::Press {
        return Ok(None);
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c')) {
        return Ok(Some(KeyAction::Cancel));
    }
    let action = match key.code {
        KeyCode::Up | KeyCode::Char('k') => Some(KeyAction::Up),
        KeyCode::Down | KeyCode::Char('j') => Some(KeyAction::Down),
        KeyCode::Char(' ') => Some(KeyAction::Toggle),
        KeyCode::Char('a') | KeyCode::Char('A') => Some(KeyAction::ToggleAll),
        KeyCode::Char('s') | KeyCode::Char('S') => Some(KeyAction::ToggleShowAll),
        KeyCode::Enter => Some(KeyAction::Confirm),
        KeyCode::Esc | KeyCode::Char('q') => Some(KeyAction::Cancel),
        _ => None,
    };
    Ok(action)
}

fn draw_frame(stdout: &mut io::Stdout, frame: &str, prev_lines: usize) -> Result<usize> {
    if prev_lines > 0 && !is_dumb_terminal() {
        write!(stdout, "\x1b[{prev_lines}A\r\x1b[J")?;
    }
    write!(stdout, "{frame}")?;
    stdout.flush()?;
    Ok(frame.matches('\n').count())
}

/// Fail-closed default `allow_local_roots` policy (`[]`) for guided `bs install`.
#[must_use]
pub fn default_allow_local_roots() -> Vec<std::path::PathBuf> {
    Vec::new()
}

/// Builds an optional, unchecked-by-default workspace opt-in row for `allow_local_roots`
/// during `bs install` (keeps local filesystem access fail-closed unless explicitly selected).
#[must_use]
pub fn workspace_root_opt_in_item(workspace_root: &std::path::Path) -> SelectItem {
    SelectItem::new(
        workspace_root.to_string_lossy().into_owned(),
        "Allow current workspace root (optional)",
        format!(
            "Why ON: enables local search/scan inside {}. Why OFF: keeps allow_local_roots = [] (fail-closed).",
            workspace_root.display()
        ),
        false,
    )
}

/// Resolves `allow_local_roots` from an explicit workspace opt-in toggle.
///
/// Always returns `[]` unless `opt_in_workspace` is `true` and a root is provided.
#[must_use]
pub fn resolve_install_allow_local_roots(
    workspace_root: Option<&std::path::Path>,
    opt_in_workspace: bool,
) -> Vec<std::path::PathBuf> {
    if opt_in_workspace && let Some(root) = workspace_root {
        vec![root.to_path_buf()]
    } else {
        default_allow_local_roots()
    }
}

/// Runs an interactive multi-select checkbox prompt in the terminal.
pub fn multi_select(title: &str, items: Vec<SelectItem>) -> Result<Vec<String>> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let _guard = RawModeGuard::enter()?;
    let mut stdout = io::stdout();
    let mut state = MultiSelectState::new(title, items);
    let mut prev_lines = 0;

    loop {
        let frame = state.render();
        prev_lines = draw_frame(&mut stdout, &frame, prev_lines)?;
        let Some(action) = read_key_action()? else {
            continue;
        };
        match state.handle_key(action) {
            StepOutcome::Continue => {}
            StepOutcome::Confirmed(ids) => {
                writeln!(stdout)?;
                stdout.flush()?;
                return Ok(ids);
            }
            StepOutcome::Cancelled => {
                writeln!(stdout)?;
                stdout.flush()?;
                return Err(BeastError::Config("interactive selection cancelled".into()));
            }
        }
    }
}

/// A filterable entry in [`FilterableMultiSelectState`] (e.g. detected vs all clients).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterableItem {
    /// Underlying selectable row.
    pub item: SelectItem,
    /// `true` when visible in the default filtered view (e.g. installed on this machine).
    pub primary: bool,
}

/// Multi-select widget that hides secondary items until the user toggles `"Show all"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterableMultiSelectState {
    /// Prompt title.
    pub title: String,
    /// All candidate rows (primary + secondary).
    pub entries: Vec<FilterableItem>,
    /// Whether secondary rows are currently shown.
    pub show_all: bool,
    /// Current cursor row index (may point at the trailing `"Show all"` toggle row).
    pub cursor: usize,
    /// Label for the toggle row when secondary rows are hidden.
    pub show_all_label: String,
    /// Label for the toggle row when secondary rows are visible.
    pub hide_label: String,
}

impl FilterableMultiSelectState {
    /// Creates a new filterable multi-select state, starting with `show_all = false`
    /// unless there are zero primary items.
    #[must_use]
    pub fn new(title: impl Into<String>, entries: Vec<FilterableItem>) -> Self {
        let has_primary = entries.iter().any(|e| e.primary);
        Self {
            title: title.into(),
            entries,
            show_all: !has_primary,
            cursor: 0,
            show_all_label: "Show all clients".to_string(),
            hide_label: "Show installed clients only".to_string(),
        }
    }

    fn has_hidden_toggle(&self) -> bool {
        self.entries.iter().any(|e| !e.primary) && self.entries.iter().any(|e| e.primary)
    }

    /// Indices into `self.entries` that are currently visible.
    #[must_use]
    pub fn visible_indices(&self) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(idx, e)| (self.show_all || e.primary).then_some(idx))
            .collect()
    }

    fn row_count(&self) -> usize {
        self.visible_indices().len() + usize::from(self.has_hidden_toggle())
    }

    /// Returns IDs of all selected items across visible and hidden entries.
    #[must_use]
    pub fn selected_ids(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.item.selected)
            .map(|e| e.item.id.clone())
            .collect()
    }

    /// Flips `show_all` and keeps cursor in bounds.
    pub fn toggle_show_all(&mut self) {
        if !self.has_hidden_toggle() {
            return;
        }
        self.show_all = !self.show_all;
        let max_rows = self.row_count();
        if max_rows == 0 {
            self.cursor = 0;
        } else if self.cursor >= max_rows {
            self.cursor = max_rows - 1;
        }
    }

    /// Applies one [`KeyAction`] to the filterable multi-select state.
    pub fn handle_key(&mut self, action: KeyAction) -> StepOutcome<Vec<String>> {
        let rows = self.row_count();
        let vis = self.visible_indices();
        let on_toggle_row = self.has_hidden_toggle() && self.cursor == vis.len();
        match action {
            KeyAction::Up => {
                if rows > 0 {
                    self.cursor = if self.cursor == 0 {
                        rows - 1
                    } else {
                        self.cursor - 1
                    };
                }
                StepOutcome::Continue
            }
            KeyAction::Down => {
                if rows > 0 {
                    self.cursor = (self.cursor + 1) % rows;
                }
                StepOutcome::Continue
            }
            KeyAction::Toggle => {
                if on_toggle_row {
                    self.toggle_show_all();
                } else if let Some(&entry_idx) = vis.get(self.cursor)
                    && let Some(entry) = self.entries.get_mut(entry_idx)
                {
                    entry.item.selected = !entry.item.selected;
                }
                StepOutcome::Continue
            }
            KeyAction::ToggleAll => {
                let all_vis_selected = !vis.is_empty()
                    && vis
                        .iter()
                        .all(|&idx| self.entries.get(idx).is_some_and(|e| e.item.selected));
                for idx in vis {
                    if let Some(entry) = self.entries.get_mut(idx) {
                        entry.item.selected = !all_vis_selected;
                    }
                }
                StepOutcome::Continue
            }
            KeyAction::ToggleShowAll => {
                self.toggle_show_all();
                StepOutcome::Continue
            }
            KeyAction::Confirm => {
                if on_toggle_row {
                    self.toggle_show_all();
                    StepOutcome::Continue
                } else {
                    StepOutcome::Confirmed(self.selected_ids())
                }
            }
            KeyAction::Cancel => StepOutcome::Cancelled,
        }
    }

    /// Renders the filterable multi-select widget styled with the Rusty Theme
    /// (honoring `NO_COLOR`, `--no-color`, and `TERM=dumb`).
    #[must_use]
    pub fn render(&self) -> String {
        self.render_with_style(colors_enabled(), use_plain_ascii())
    }

    /// Renders the filterable multi-select widget with explicit color and ASCII-fallback flags.
    #[must_use]
    pub fn render_with_style(&self, use_color: bool, plain_ascii: bool) -> String {
        let sep = if plain_ascii { "-" } else { "—" };
        let hint = if plain_ascii {
            "  up/down move | Space toggle | a toggle all | s show all | Enter confirm | Esc cancel"
        } else {
            "  ↑/↓ move · Space toggle · a toggle all · s show all · Enter confirm · Esc cancel"
        };
        let mut out = String::new();
        out.push_str(&format!(
            "{}\r\n",
            paint_bold(use_color, RUST_GOLD, &self.title)
        ));
        let vis = self.visible_indices();
        for (row, &entry_idx) in vis.iter().enumerate() {
            let Some(entry) = self.entries.get(entry_idx) else {
                continue;
            };
            let item = &entry.item;
            let active = row == self.cursor;
            let pointer = if active {
                paint_bold(use_color, RUST_PRIMARY, ">")
            } else {
                " ".to_string()
            };
            let checkbox = if item.selected {
                paint(use_color, RUST_PRIMARY, "[x]")
            } else {
                paint(use_color, RUST_SAGE, "[ ]")
            };
            let label = if active {
                paint_bold(use_color, RUST_GOLD, &item.label)
            } else if item.selected {
                paint(use_color, RUST_GOLD, &item.label)
            } else {
                item.label.clone()
            };
            if item.description.is_empty() {
                out.push_str(&format!("  {pointer} {checkbox} {label}\r\n"));
            } else {
                let desc = paint(use_color, RUST_SAGE, &format!("{sep} {}", item.description));
                out.push_str(&format!("  {pointer} {checkbox} {label} {desc}\r\n"));
            }
        }
        if self.has_hidden_toggle() {
            let hidden_count = self.entries.iter().filter(|e| !e.primary).count();
            let active = self.cursor == vis.len();
            let pointer = if active {
                paint_bold(use_color, RUST_PRIMARY, ">")
            } else {
                " ".to_string()
            };
            let text = if self.show_all {
                self.hide_label.clone()
            } else {
                format!("{} (+{hidden_count} not found)", self.show_all_label)
            };
            let styled = if active {
                paint_bold(use_color, RUST_GOLD, &format!("[s] {text}"))
            } else {
                paint(use_color, RUST_SAGE, &format!("[s] {text}"))
            };
            out.push_str(&format!("  {pointer} {styled}\r\n"));
        }
        out.push_str(&format!("{}\r\n", paint(use_color, RUST_SAGE, hint)));
        out
    }
}

/// Runs an interactive filterable multi-select prompt (defaults to primary items only).
pub fn multi_select_filterable(title: &str, entries: Vec<FilterableItem>) -> Result<Vec<String>> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let _guard = RawModeGuard::enter()?;
    let mut stdout = io::stdout();
    let mut state = FilterableMultiSelectState::new(title, entries);
    let mut prev_lines = 0;

    loop {
        let frame = state.render();
        prev_lines = draw_frame(&mut stdout, &frame, prev_lines)?;
        let Some(action) = read_key_action()? else {
            continue;
        };
        match state.handle_key(action) {
            StepOutcome::Continue => {}
            StepOutcome::Confirmed(ids) => {
                writeln!(stdout)?;
                stdout.flush()?;
                return Ok(ids);
            }
            StepOutcome::Cancelled => {
                writeln!(stdout)?;
                stdout.flush()?;
                return Err(BeastError::Config("interactive selection cancelled".into()));
            }
        }
    }
}

/// Runs an interactive single-select prompt in the terminal.
pub fn select_one(title: &str, items: Vec<SelectItem>, default_index: usize) -> Result<String> {
    if items.is_empty() {
        return Err(BeastError::Config("no options available to select".into()));
    }
    let _guard = RawModeGuard::enter()?;
    let mut stdout = io::stdout();
    let mut state = SingleSelectState::new(title, items, default_index);
    let mut prev_lines = 0;

    loop {
        let frame = state.render();
        prev_lines = draw_frame(&mut stdout, &frame, prev_lines)?;
        let Some(action) = read_key_action()? else {
            continue;
        };
        match state.handle_key(action) {
            StepOutcome::Continue => {}
            StepOutcome::Confirmed(id) => {
                writeln!(stdout)?;
                stdout.flush()?;
                return Ok(id);
            }
            StepOutcome::Cancelled => {
                writeln!(stdout)?;
                stdout.flush()?;
                return Err(BeastError::Config("interactive selection cancelled".into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<SelectItem> {
        vec![
            SelectItem::new("search", "search", "Meta-search", true),
            SelectItem::new("fetch", "fetch", "Web fetch", false),
            SelectItem::new("map", "map", "Site map", false),
        ]
    }

    #[test]
    fn multi_select_navigation_toggle_and_toggle_all() {
        let mut state = MultiSelectState::new("Select tools", sample_items());
        assert_eq!(state.selected_ids(), vec!["search"]);

        // Wrap up from 0 -> 2
        assert_eq!(state.handle_key(KeyAction::Up), StepOutcome::Continue);
        assert_eq!(state.cursor, 2);

        // Toggle "map"
        assert_eq!(state.handle_key(KeyAction::Toggle), StepOutcome::Continue);
        assert_eq!(state.selected_ids(), vec!["search", "map"]);

        // Wrap down from 2 -> 0
        assert_eq!(state.handle_key(KeyAction::Down), StepOutcome::Continue);
        assert_eq!(state.cursor, 0);

        // Toggle all when partial -> all selected
        assert_eq!(
            state.handle_key(KeyAction::ToggleAll),
            StepOutcome::Continue
        );
        assert_eq!(state.selected_ids(), vec!["search", "fetch", "map"]);

        // Toggle all when all selected -> none selected
        assert_eq!(
            state.handle_key(KeyAction::ToggleAll),
            StepOutcome::Continue
        );
        assert!(state.selected_ids().is_empty());

        // Move to index 1, toggle, and confirm
        assert_eq!(state.handle_key(KeyAction::Down), StepOutcome::Continue);
        assert_eq!(state.handle_key(KeyAction::Toggle), StepOutcome::Continue);
        assert_eq!(
            state.handle_key(KeyAction::Confirm),
            StepOutcome::Confirmed(vec!["fetch".to_string()])
        );
    }

    #[test]
    fn multi_select_render_uses_rusty_theme_and_checkboxes() {
        let state = MultiSelectState::new("Step 2: Tools", sample_items());
        let rendered = state.render_with_style(true, false);
        assert!(rendered.contains("[x]"));
        assert!(rendered.contains("[ ]"));
        assert!(rendered.contains("199;77;51"));
        assert!(rendered.contains("199;150;77"));
        assert!(rendered.contains("131;151;148"));
        assert!(rendered.contains("Space toggle"));
    }

    #[test]
    fn single_select_navigation_and_confirm() {
        let mut state = SingleSelectState::new("Step 1: Mode", sample_items(), 0);
        assert_eq!(state.handle_key(KeyAction::Down), StepOutcome::Continue);
        assert_eq!(
            state.handle_key(KeyAction::Confirm),
            StepOutcome::Confirmed("fetch".to_string())
        );
        assert_eq!(state.handle_key(KeyAction::Cancel), StepOutcome::Cancelled);
        let rendered = state.render();
        assert!(rendered.contains("(*)"));
        assert!(rendered.contains("( )"));
    }

    #[test]
    fn render_with_no_color_and_plain_ascii_omits_ansi_and_unicode() {
        let state = MultiSelectState::new("Plain menu", sample_items());
        let plain = state.render_with_style(false, true);
        assert!(!plain.contains("\x1b["));
        assert!(!plain.contains('↑'));
        assert!(!plain.contains('—'));
        assert!(plain.contains("up/down move"));
        assert!(plain.contains("[x]"));
        assert!(plain.contains("[ ]"));
    }

    #[test]
    fn single_select_and_filterable_ascii_fallback_omit_ansi_and_unicode() {
        let single = SingleSelectState::new("Mode", sample_items(), 0);
        let single_plain = single.render_with_style(false, true);
        assert!(!single_plain.contains("\x1b["));
        assert!(!single_plain.contains('↑'));
        assert!(!single_plain.contains('·'));
        assert!(!single_plain.contains('—'));
        assert!(single_plain.contains("up/down move"));

        let entries = vec![
            FilterableItem {
                item: SelectItem::new("cursor", "Cursor", "IDE", true),
                primary: true,
            },
            FilterableItem {
                item: SelectItem::new("zed", "Zed", "Editor", false),
                primary: false,
            },
        ];
        let filterable = FilterableMultiSelectState::new("Clients", entries);
        let filt_plain = filterable.render_with_style(false, true);
        assert!(!filt_plain.contains("\x1b["));
        assert!(!filt_plain.contains('↑'));
        assert!(!filt_plain.contains('·'));
        assert!(!filt_plain.contains('—'));
        assert!(filt_plain.contains("up/down move"));
    }

    #[test]
    fn allow_local_roots_defaults_fail_closed_and_requires_opt_in() {
        let root = std::path::Path::new(r"C:\Users\dev\workspace");
        assert!(default_allow_local_roots().is_empty());

        let item = workspace_root_opt_in_item(root);
        assert!(!item.selected);
        assert!(item.description.contains("fail-closed"));

        assert!(resolve_install_allow_local_roots(Some(root), false).is_empty());
        assert!(resolve_install_allow_local_roots(None, true).is_empty());
        assert_eq!(
            resolve_install_allow_local_roots(Some(root), true),
            vec![root.to_path_buf()]
        );
    }
}
