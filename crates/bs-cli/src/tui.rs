#![forbid(unsafe_code)]
//! Minimal interactive terminal UI widgets styled with the Rusty Theme.

use std::io::{self, Write};

use bs_core::error::{BeastError, Result};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

/// Rusty Theme primary accent (`#c74d33`).
pub const RUST_PRIMARY: &str = "\x1b[38;2;199;77;51m";
/// Rusty Theme secondary gold accent (`#c7964d`).
pub const RUST_GOLD: &str = "\x1b[38;2;199;150;77m";
/// Rusty Theme muted sage accent (`#839794`).
pub const RUST_SAGE: &str = "\x1b[38;2;131;151;148m";
/// ANSI bold sequence.
pub const BOLD: &str = "\x1b[1m";
/// ANSI reset sequence.
pub const RESET: &str = "\x1b[0m";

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
            KeyAction::Confirm => StepOutcome::Confirmed(self.selected_ids()),
            KeyAction::Cancel => StepOutcome::Cancelled,
        }
    }

    /// Renders the multi-select widget as a string styled with the Rusty Theme.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{RUST_GOLD}{BOLD}{}{RESET}\r\n", self.title));
        for (idx, item) in self.items.iter().enumerate() {
            let active = idx == self.cursor;
            let pointer = if active {
                format!("{RUST_PRIMARY}{BOLD}>{RESET}")
            } else {
                " ".to_string()
            };
            let checkbox = if item.selected {
                format!("{RUST_PRIMARY}[x]{RESET}")
            } else {
                format!("{RUST_SAGE}[ ]{RESET}")
            };
            let label = if active {
                format!("{RUST_GOLD}{BOLD}{}{RESET}", item.label)
            } else if item.selected {
                format!("{RUST_GOLD}{}{RESET}", item.label)
            } else {
                item.label.clone()
            };
            if item.description.is_empty() {
                out.push_str(&format!("  {pointer} {checkbox} {label}\r\n"));
            } else {
                out.push_str(&format!(
                    "  {pointer} {checkbox} {label} {RUST_SAGE}— {}{RESET}\r\n",
                    item.description
                ));
            }
        }
        out.push_str(&format!(
            "{RUST_SAGE}  ↑/↓ move · Space toggle · a toggle all · Enter confirm · Esc cancel{RESET}\r\n"
        ));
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
            KeyAction::Toggle | KeyAction::ToggleAll => StepOutcome::Continue,
        }
    }

    /// Renders the single-select widget styled with the Rusty Theme.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{RUST_GOLD}{BOLD}{}{RESET}\r\n", self.title));
        for (idx, item) in self.items.iter().enumerate() {
            let active = idx == self.cursor;
            let pointer = if active {
                format!("{RUST_PRIMARY}{BOLD}>{RESET}")
            } else {
                " ".to_string()
            };
            let bullet = if active {
                format!("{RUST_PRIMARY}(*){RESET}")
            } else {
                format!("{RUST_SAGE}( ){RESET}")
            };
            let label = if active {
                format!("{RUST_GOLD}{BOLD}{}{RESET}", item.label)
            } else {
                item.label.clone()
            };
            if item.description.is_empty() {
                out.push_str(&format!("  {pointer} {bullet} {label}\r\n"));
            } else {
                out.push_str(&format!(
                    "  {pointer} {bullet} {label} {RUST_SAGE}— {}{RESET}\r\n",
                    item.description
                ));
            }
        }
        out.push_str(&format!(
            "{RUST_SAGE}  ↑/↓ move · Enter confirm · Esc cancel{RESET}\r\n"
        ));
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
        KeyCode::Enter => Some(KeyAction::Confirm),
        KeyCode::Esc | KeyCode::Char('q') => Some(KeyAction::Cancel),
        _ => None,
    };
    Ok(action)
}

fn draw_frame(stdout: &mut io::Stdout, frame: &str, prev_lines: usize) -> Result<usize> {
    if prev_lines > 0 {
        write!(stdout, "\x1b[{prev_lines}A\r\x1b[J")?;
    }
    write!(stdout, "{frame}")?;
    stdout.flush()?;
    Ok(frame.matches('\n').count())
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
        let rendered = state.render();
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
}
