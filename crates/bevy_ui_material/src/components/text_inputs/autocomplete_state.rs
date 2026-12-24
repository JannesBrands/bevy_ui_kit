//! Autocomplete state and pure navigation logic (md-inputs
//! WP-12/AC1+AC2).
//!
//! The state machine follows Flutter's `RawAutocomplete`: opening
//! highlights the first option. While open, arrows move without wrapping,
//! Page keys step four, and Ctrl chords jump to the ends. When closed,
//! arrow, Page, and Ctrl keys open at the first row. Escape closes only the
//! pane (text stays), and Enter selects the highlight (or the first option,
//! or submits the query when nothing matches).
//! Widget wiring (field, pane, observers) lives in
//! [`super::autocomplete`].

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;

/// Vertical direction the options pane opens toward.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3AutocompleteDirection {
    /// Below the field (default).
    #[default]
    Down,
    /// Above the field.
    Up,
}

/// Default options builder: case-insensitive substring match over
/// the option strings (WP-12/AC1). An empty query keeps every option.
#[must_use]
pub fn default_autocomplete_options_builder(text: &str, options: &[String]) -> Vec<usize> {
    if text.is_empty() {
        return (0..options.len()).collect();
    }
    let needle = text.to_lowercase();
    options
        .iter()
        .enumerate()
        .filter(|(_, option)| option.to_lowercase().contains(&needle))
        .map(|(index, _)| index)
        .collect()
}

/// Compares two options-builder pointers by code address (the
/// manual `PartialEq` cannot derive function-pointer equality
/// meaningfully; same handling as the date-picker predicates).
fn builder_eq(a: fn(&str, &[String]) -> Vec<usize>, b: fn(&str, &[String]) -> Vec<usize>) -> bool {
    core::ptr::fn_addr_eq(a, b)
}

/// Runtime state of an `Md3Autocomplete` (WP-12/AC1).
///
/// `highlighted` is a *position* into `filtered_indices` (the
/// visible list), matching Flutter's highlighted-option index within
/// the filtered options view.
#[derive(Component, Debug, Clone)]
pub struct Md3AutocompleteState {
    /// All selectable options (display strings; generic `T` and
    /// async builders are a documented follow-up, WP-12).
    pub options: Vec<String>,
    /// Indices into `options` currently shown in the pane.
    pub filtered_indices: Vec<usize>,
    /// Highlighted position within `filtered_indices`, if any.
    pub highlighted: Option<usize>,
    /// Whether the pane is logically open (visibility also needs
    /// field focus and a non-empty filter — see the sync system).
    pub is_open: bool,
    /// Set by a selection write-back: the next text change does not
    /// recompute the filter (WP-12 requery suppression).
    pub suppress_requery: bool,
    /// Direction the pane opens toward.
    pub open_direction: Md3AutocompleteDirection,
    /// Pane height cap in dp (default 200, WP-12/AC1).
    pub options_max_height: f32,
    /// Current query text (last recomputed field value).
    pub query: String,
    /// The inner text field entity.
    pub field: Entity,
    /// The options pane (overlay) entity.
    pub pane: Entity,
    /// Rows container inside the pane (margin-trick scroll target).
    pub(super) rows_container: Entity,
    /// Synchronous options builder mapping query + options to the
    /// filtered indices (default: [`default_autocomplete_options_builder`]).
    pub options_builder: fn(&str, &[String]) -> Vec<usize>,
    /// Set when the pane rows must be rebuilt next sync.
    pub(super) rows_dirty: bool,
}

impl PartialEq for Md3AutocompleteState {
    fn eq(&self, other: &Self) -> bool {
        self.options == other.options
            && self.filtered_indices == other.filtered_indices
            && self.highlighted == other.highlighted
            && self.is_open == other.is_open
            && self.suppress_requery == other.suppress_requery
            && self.open_direction == other.open_direction
            && self.options_max_height == other.options_max_height
            && self.query == other.query
            && self.field == other.field
            && self.pane == other.pane
            && self.rows_container == other.rows_container
            && builder_eq(self.options_builder, other.options_builder)
            && self.rows_dirty == other.rows_dirty
    }
}

/// Navigation keys the autocomplete handles (WP-12/AC2 pure core).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutocompleteNavKey {
    /// Moves the highlight down one row, opening the pane at the first row
    /// when it is closed.
    Down,
    /// Moves the highlight up one row, opening the pane at the first row
    /// when it is closed.
    Up,
    /// Steps the highlight four rows down; when the pane is closed, opens it
    /// at the first row.
    PageDown,
    /// Steps the highlight four rows up; when the pane is closed, opens it
    /// at the first row.
    PageUp,
    /// Jumps the highlight to the last row while the pane is open; when it
    /// is closed, opens the pane at the first row.
    CtrlDown,
    /// Jumps the highlight to the first row, opening the pane there when it
    /// is closed.
    CtrlUp,
    /// Jump to the first row (WP-18/F-04).
    ///
    /// Matches the upstream `ListBox` Home key
    /// (`bevy_ui_widgets-0.20.1/src/list.rs:98-99,150-153`) and Flutter's
    /// first-option intent (`autocomplete.dart:562-564` in the Flutter
    /// checkout). Only honoured while the pane is open, so a closed pane
    /// keeps the text field's caret-home behaviour.
    Home,
    /// Jump to the last row (WP-18/F-04).
    ///
    /// See [`Self::Home`] (upstream `list.rs:99,154-157`, Flutter
    /// `autocomplete.dart:566-568`).
    End,
    /// Select the highlighted option, or submit the query when none matches.
    Enter,
    /// Close the pane, keeping the query text.
    Escape,
}

/// Outcome of one navigation key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutocompleteNavOutcome {
    /// The key did not belong to the autocomplete (or nothing to do).
    Ignored,
    /// The pane opened (highlight on the first option).
    Opened,
    /// The highlight moved (or clamped in place).
    Moved,
    /// Select the option at the contained *options* index.
    Selected(usize),
    /// No option to select: submit the query text.
    SubmitQuery,
    /// The pane closed (Escape).
    Closed,
}

impl Md3AutocompleteState {
    /// Recomputes the filtered list for `query`: the builder maps
    /// the query over `options`, the highlight lands on the first
    /// match, and the pane opens when anything matches.
    pub fn recompute(&mut self, query: &str) {
        self.query.clone_from(&query.to_owned());
        self.filtered_indices = (self.options_builder)(query, &self.options);
        self.highlighted = (!self.filtered_indices.is_empty()).then_some(0);
        self.is_open = !self.filtered_indices.is_empty();
        self.rows_dirty = true;
    }

    /// Returns the highlighted option index (into `options`).
    #[must_use]
    pub fn highlighted_option(&self) -> Option<usize> {
        self.highlighted
            .and_then(|position| self.filtered_indices.get(position).copied())
    }

    /// Applies one navigation key (WP-12/AC2 state machine).
    pub fn handle_nav_key(&mut self, key: AutocompleteNavKey) -> AutocompleteNavOutcome {
        let count = self.filtered_indices.len();
        if count == 0 {
            return match key {
                AutocompleteNavKey::Enter => AutocompleteNavOutcome::SubmitQuery,
                _ => AutocompleteNavOutcome::Ignored,
            };
        }
        let last = count - 1;
        let position = self.highlighted.unwrap_or(0);
        match key {
            AutocompleteNavKey::Escape => {
                if self.is_open {
                    self.is_open = false;
                    AutocompleteNavOutcome::Closed
                } else {
                    AutocompleteNavOutcome::Ignored
                }
            }
            AutocompleteNavKey::Enter => {
                let chosen = self
                    .highlighted_option()
                    .or_else(|| self.filtered_indices.first().copied());
                match chosen {
                    Some(index) => {
                        self.is_open = false;
                        AutocompleteNavOutcome::Selected(index)
                    }
                    None => AutocompleteNavOutcome::SubmitQuery,
                }
            }
            AutocompleteNavKey::Down | AutocompleteNavKey::CtrlDown => {
                if !self.is_open {
                    self.is_open = true;
                    self.highlighted = Some(0);
                    self.rows_dirty = true;
                    return AutocompleteNavOutcome::Opened;
                }
                self.highlighted = Some(if matches!(key, AutocompleteNavKey::CtrlDown) {
                    last
                } else {
                    position.saturating_add(1).min(last)
                });
                AutocompleteNavOutcome::Moved
            }
            AutocompleteNavKey::Up | AutocompleteNavKey::CtrlUp => {
                if !self.is_open {
                    self.is_open = true;
                    self.highlighted = Some(0);
                    self.rows_dirty = true;
                    return AutocompleteNavOutcome::Opened;
                }
                self.highlighted = Some(if matches!(key, AutocompleteNavKey::CtrlUp) {
                    0
                } else {
                    position.saturating_sub(1)
                });
                AutocompleteNavOutcome::Moved
            }
            AutocompleteNavKey::PageDown => {
                if !self.is_open {
                    self.is_open = true;
                    self.highlighted = Some(0);
                    self.rows_dirty = true;
                    return AutocompleteNavOutcome::Opened;
                }
                self.highlighted = Some(position.saturating_add(4).min(last));
                AutocompleteNavOutcome::Moved
            }
            AutocompleteNavKey::PageUp => {
                if !self.is_open {
                    self.is_open = true;
                    self.highlighted = Some(0);
                    self.rows_dirty = true;
                    return AutocompleteNavOutcome::Opened;
                }
                self.highlighted = Some(position.saturating_sub(4));
                AutocompleteNavOutcome::Moved
            }
            // WP-18/F-04: Home/End follow the upstream ListBox keys
            // only while the pane is open (the listbox interaction
            // mode); a closed pane ignores them so the field keeps
            // its caret Home/End behaviour (Flutter binds first/last
            // to Ctrl/Meta+Arrows instead, `autocomplete.dart:404-410`).
            AutocompleteNavKey::Home if self.is_open => {
                self.highlighted = Some(0);
                AutocompleteNavOutcome::Moved
            }
            AutocompleteNavKey::End if self.is_open => {
                self.highlighted = Some(last);
                AutocompleteNavOutcome::Moved
            }
            AutocompleteNavKey::Home | AutocompleteNavKey::End => AutocompleteNavOutcome::Ignored,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AutocompleteNavKey, AutocompleteNavOutcome, Md3AutocompleteDirection, Md3AutocompleteState,
        default_autocomplete_options_builder,
    };
    use bevy::ecs::entity::Entity;

    fn state_with(options: &[&str]) -> Md3AutocompleteState {
        Md3AutocompleteState {
            options: options.iter().map(|option| (*option).to_owned()).collect(),
            filtered_indices: Vec::new(),
            highlighted: None,
            is_open: false,
            suppress_requery: false,
            open_direction: Md3AutocompleteDirection::Down,
            options_max_height: 200.0,
            query: String::new(),
            field: Entity::PLACEHOLDER,
            pane: Entity::PLACEHOLDER,
            rows_container: Entity::PLACEHOLDER,
            options_builder: default_autocomplete_options_builder,
            rows_dirty: false,
        }
    }

    #[test]
    fn open_highlights_first_and_arrows_clamp_without_wrapping() {
        let mut state = state_with(&["Apple", "Banana", "Cherry"]);
        state.recompute("");
        assert!(state.is_open);
        assert_eq!(
            state.highlighted,
            Some(0),
            "open starts at the first option"
        );
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Down),
            AutocompleteNavOutcome::Moved
        );
        assert_eq!(state.highlighted, Some(1));
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Down),
            AutocompleteNavOutcome::Moved
        );
        assert_eq!(state.highlighted, Some(2));
        // Clamp at the end (no wrap).
        state.handle_nav_key(AutocompleteNavKey::Down);
        assert_eq!(state.highlighted, Some(2));
        state.handle_nav_key(AutocompleteNavKey::Up);
        assert_eq!(state.highlighted, Some(1));
        state.handle_nav_key(AutocompleteNavKey::Up);
        state.handle_nav_key(AutocompleteNavKey::Up);
        assert_eq!(state.highlighted, Some(0), "clamps at the first option");
    }

    #[test]
    fn page_and_ctrl_chords_jump() {
        let options: Vec<String> = (0..12).map(|index| format!("opt{index}")).collect();
        let refs: Vec<&str> = options.iter().map(String::as_str).collect();
        let mut state = state_with(&refs);
        state.recompute("");
        state.handle_nav_key(AutocompleteNavKey::PageDown);
        assert_eq!(state.highlighted, Some(4), "PageDown steps four");
        state.handle_nav_key(AutocompleteNavKey::PageDown);
        assert_eq!(state.highlighted, Some(8));
        state.handle_nav_key(AutocompleteNavKey::PageDown);
        assert_eq!(state.highlighted, Some(11), "PageDown clamps at the end");
        state.handle_nav_key(AutocompleteNavKey::PageUp);
        assert_eq!(state.highlighted, Some(7), "PageUp steps four back");
        state.handle_nav_key(AutocompleteNavKey::CtrlDown);
        assert_eq!(state.highlighted, Some(11), "Ctrl+Down jumps to last");
        state.handle_nav_key(AutocompleteNavKey::CtrlUp);
        assert_eq!(state.highlighted, Some(0), "Ctrl+Up jumps to first");
    }

    #[test]
    fn escape_closes_only_the_pane() {
        let mut state = state_with(&["Apple", "Banana"]);
        state.recompute("a");
        assert!(state.is_open);
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Escape),
            AutocompleteNavOutcome::Closed
        );
        assert!(!state.is_open);
        assert_eq!(state.query, "a", "query text survives Escape");
        // Escape on a closed pane is ignored.
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Escape),
            AutocompleteNavOutcome::Ignored
        );
        // Down reopens at the first option.
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Down),
            AutocompleteNavOutcome::Opened
        );
        assert_eq!(state.highlighted, Some(0));
    }

    #[test]
    fn enter_selects_highlight_or_first_else_submits() {
        let mut state = state_with(&["Apple", "Apricot", "Banana"]);
        state.recompute("ap");
        assert_eq!(state.filtered_indices, vec![0, 1]);
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Enter),
            AutocompleteNavOutcome::Selected(0),
            "Enter selects the highlighted first match"
        );
        assert!(!state.is_open, "selection closes the pane");

        // No highlight (closed with matches): Enter falls back to first.
        let mut state = state_with(&["Apple", "Banana"]);
        state.recompute("");
        state.handle_nav_key(AutocompleteNavKey::Escape);
        state.highlighted = None;
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Enter),
            AutocompleteNavOutcome::Selected(0),
            "Enter with no highlight selects the first option"
        );

        // No matches at all: Enter submits the query.
        let mut state = state_with(&["Apple"]);
        state.recompute("zzz");
        assert_eq!(state.filtered_indices, Vec::<usize>::new());
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Enter),
            AutocompleteNavOutcome::SubmitQuery
        );
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Down),
            AutocompleteNavOutcome::Ignored
        );
    }

    #[test]
    fn home_and_end_jump_only_while_open() {
        // WP-18/F-04: upstream ListBox Home/End (list.rs:150-157 in
        // bevy_ui_widgets 0.20.1) jump to the ends; Flutter's
        // highlight-first/last intents (autocomplete.dart:562-568)
        // clamp the same way. Closed pane: ignored, so the field
        // keeps caret Home/End.
        let options: Vec<String> = (0..5).map(|index| format!("opt{index}")).collect();
        let refs: Vec<&str> = options.iter().map(String::as_str).collect();
        let mut state = state_with(&refs);
        state.recompute("");
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::End),
            AutocompleteNavOutcome::Moved
        );
        assert_eq!(state.highlighted, Some(4), "End jumps to the last row");
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Home),
            AutocompleteNavOutcome::Moved
        );
        assert_eq!(state.highlighted, Some(0), "Home jumps to the first row");

        state.handle_nav_key(AutocompleteNavKey::Escape);
        assert!(!state.is_open);
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::End),
            AutocompleteNavOutcome::Ignored,
            "End on a closed pane stays with the text field"
        );
        assert_eq!(
            state.handle_nav_key(AutocompleteNavKey::Home),
            AutocompleteNavOutcome::Ignored,
            "Home on a closed pane stays with the text field"
        );
        assert_eq!(state.highlighted, Some(0), "closed-pane keys do not move");
    }

    #[test]
    fn default_builder_is_case_insensitive_contains() {
        let options = vec!["Apple".to_owned(), "banana".to_owned(), "GRAPE".to_owned()];
        assert_eq!(
            default_autocomplete_options_builder("", &options),
            vec![0, 1, 2]
        );
        assert_eq!(
            default_autocomplete_options_builder("AP", &options),
            vec![0, 2]
        );
        assert_eq!(
            default_autocomplete_options_builder("zzz", &options),
            Vec::<usize>::new()
        );
    }
}
