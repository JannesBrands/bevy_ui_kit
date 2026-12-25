//! Insert-hint builders of [`Md3TextField`] (found-text-input
//! WP-8/T26), split out of `text_field.rs` for the file-size limit.
//!
//! These methods store the Flutter `EditableText` insert hints on
//! the builder state (see [`super::text_state::Md3TextFieldState`]).
//!
//! Smart dashes and quotes default on (forced off while obscured at
//! insert time), autocorrect and suggestions are stored host-IME
//! hints (Bevy exposes no such toggles), and capitalization
//! transforms inserted fragments on the headless insert path.

use bevy::ecs::system::EntityCommands;
use bevy_ui_foundation::{AutofillHint, AutofillHints};

use super::text_field::Md3TextField;

impl Md3TextField {
    /// Inserts [`AutofillHints`] on the spawned root when hints are set.
    pub(super) fn spawn_autofill_hints(&self, entity: &mut EntityCommands<'_>) {
        if !self.autofill_hints.is_empty() {
            entity.insert(AutofillHints(self.autofill_hints.clone()));
        }
    }

    /// Swaps Left/Right under RTL (visual arrows, WP-27-1/TXT-06).
    /// Default `false`: Flutter's arrow intents are logical even in
    /// RTL; set `true` only for the legacy visual behaviour.
    #[must_use]
    pub const fn visual_arrow_swap(mut self, swap: bool) -> Self {
        self.state.visual_arrow_swap = swap;
        self
    }

    /// Enables smart dashes on insert (WP-8/T26, Flutter
    /// `SmartDashesType.enabled`; default `true`, forced off while
    /// obscured via [`super::text_state::Md3TextFieldState::smart_dashes_enabled`]).
    #[must_use]
    pub const fn smart_dashes(mut self, smart_dashes: bool) -> Self {
        self.state.smart_dashes = smart_dashes;
        self
    }

    /// Enables smart quotes on insert (WP-8/T26, Flutter
    /// `SmartQuotesType.enabled`; default `true`, forced off while
    /// obscured via [`super::text_state::Md3TextFieldState::smart_quotes_enabled`]).
    #[must_use]
    pub const fn smart_quotes(mut self, smart_quotes: bool) -> Self {
        self.state.smart_quotes = smart_quotes;
        self
    }

    /// Stores the host-IME autocorrect hint (WP-8/T26, Flutter
    /// `autocorrect`; default `true`).
    ///
    /// Bevy exposes no autocorrect toggle, so this is a stored hint,
    /// read through
    /// [`super::text_state::Md3TextFieldState::autocorrect_enabled`].
    #[must_use]
    pub const fn autocorrect(mut self, autocorrect: bool) -> Self {
        self.state.autocorrect = autocorrect;
        self
    }

    /// Sets the autofill hints inserted as [`AutofillHints`] on the root
    /// when spawned (Flutter `autofillHints`); the first hint matters most.
    #[must_use]
    pub fn autofill_hints(mut self, hints: impl IntoIterator<Item = AutofillHint>) -> Self {
        self.autofill_hints = hints.into_iter().collect();
        self
    }

    /// Stores the host-IME suggestions hint (WP-8/T26, Flutter
    /// `enableSuggestions`; default `true`). Stored hint only, like
    /// [`Self::autocorrect`]; read through
    /// [`super::text_state::Md3TextFieldState::suggestions_enabled`].
    #[must_use]
    pub const fn enable_suggestions(mut self, enable_suggestions: bool) -> Self {
        self.state.enable_suggestions = enable_suggestions;
        self
    }

    /// Alias of [`Self::enable_suggestions`] (WP-8/T26).
    #[must_use]
    pub const fn suggestions(mut self, suggestions: bool) -> Self {
        self.state.enable_suggestions = suggestions;
        self
    }

    /// Sets the capitalization applied to inserted text (WP-8/T26,
    /// Flutter `textCapitalization`; default
    /// [`super::text_state::Md3TextCapitalization::None`]).
    #[must_use]
    pub const fn text_capitalization(
        mut self,
        capitalization: super::text_state::Md3TextCapitalization,
    ) -> Self {
        self.state.text_capitalization = capitalization;
        self
    }

    /// Alias of [`Self::text_capitalization`] (WP-8/T26).
    #[must_use]
    pub const fn capitalization(
        mut self,
        capitalization: super::text_state::Md3TextCapitalization,
    ) -> Self {
        self.state.text_capitalization = capitalization;
        self
    }
}
