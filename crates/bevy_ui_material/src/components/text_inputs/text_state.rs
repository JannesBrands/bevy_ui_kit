//! Edit state of a Material Design 3 text field.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) text-state items (`Md3TextFieldState`) live in this private submodule and are re-exported at the text-inputs facade with their restricted visibility"
)]

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::text::EditableText;
use bevy_ui_foundation::TextEditCore;
use bevy_ui_foundation::text::{
    grapheme_count, next_grapheme_boundary, prev_grapheme_boundary, truncate_graphemes,
};

use crate::core::events::{Md3TextChanged, Md3TextSubmitted};

use super::markers::Md3TextFieldVariant;

/// A pure text transformation applied to user edits.
///
/// Legacy text-only formatter: see [`Md3TextInputFormatter`] for the
/// selection-aware pipeline (WP-5/T9).
///
/// Formatters run in declaration order on typing, pasting, deleting,
/// `IME` commits, and native-buffer edits, but not on programmatic
/// [`Md3TextFieldState::set_value`] calls, matching `EditableText`'s
/// user-input-only pipeline.
pub type Md3TextFormatter = fn(&str) -> String;

/// Selection-aware editing types live in `super::editing_value`
/// (split for the line limit); re-exported here for the facade.
pub use super::editing_value::{
    Md3EditingValue, Md3KeyboardType, Md3TextInputAction, Md3TextInputFormatter,
    digits_only_editing, lowercase_editing, uppercase_editing,
};

/// Capitalization applied to inserted text, mirroring Flutter's
/// `TextCapitalization` (`services/text_input.dart:489-510`).
///
/// Alias of the foundation's
/// [`bevy_ui_foundation::TextCapitalization`]; the transform itself
/// lives in the foundation and runs on the Md3 insert path
/// (WP-8/T26, see `text_state_insert`).
pub type Md3TextCapitalization = bevy_ui_foundation::TextCapitalization;

/// Keeps only ASCII digits, like `FilteringTextInputFormatter.digitsOnly`.
#[must_use]
pub fn digits_only(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Lowercases the text, like a case-normalising formatter.
#[must_use]
pub fn lowercase(text: &str) -> String {
    text.to_lowercase()
}

/// Uppercases the text, like `TextInputFormatter.withFunction` upper-casing.
#[must_use]
pub fn uppercase(text: &str) -> String {
    text.to_uppercase()
}

/// Edit state of a Material Design 3 text field.
///
/// All cursor and selection offsets are byte offsets into [`Self::value`]. They
/// are always snapped to extended grapheme-cluster boundaries (UAX #29), so
/// slicing the value never splits a combining sequence, a flag emoji, or a
/// `ZWJ` emoji sequence, even for multi-byte input.
///
/// Value-changing mutating methods return an [`Md3TextChanged`] payload when
/// the value changes. Cursor and selection moves return `()`. Returning the
/// event keeps the state machine headless and lets the caller trigger it through
/// `Commands` or `World`.
///
/// Editing delegates to one persistent grapheme-indexed
/// [`TextEditCore`]: before each operation the core is re-synced from the
/// pub byte-offset fields when they were written directly (undo history
/// preserved), and afterwards the fields are written back from the core.
///
/// The pub fields remain the writable compatibility surface.
///
/// The byte-offset pub fields are a documented adapter over the
/// core's grapheme coordinates: [`Self::cursor_grapheme`] and
/// [`Self::selection_grapheme_range`] expose the canonical indices
/// (the same units Cupertino and the foundation forms store
/// directly).
///
/// One lossy corner of the adapter: the pub [`Self::selection`] range
/// stores no direction, so when the core is re-synced from directly
/// written fields the anchor is derived as the endpoint opposite the
/// caret (the start when the caret sits at or past the range end, the
/// end otherwise).
///
/// A directly written selection whose caret sits strictly inside the
/// range therefore re-bases as a backward selection anchored at the
/// end, even if it was written as a forward one.
#[derive(Component, Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent Flutter properties (focused/error/read_only/enabled)"
)]
pub struct Md3TextFieldState {
    /// Container style of the field.
    pub variant: Md3TextFieldVariant,
    /// Whether the field currently owns input focus.
    pub focused: bool,
    /// Current text value.
    pub value: String,
    /// Cursor position as a byte offset into [`Self::value`], snapped to a
    /// grapheme-cluster boundary.
    pub cursor: usize,
    /// Optional selected byte range `(start, end)` with `start <= end`, snapped
    /// to grapheme-cluster boundaries.
    pub selection: Option<(usize, usize)>,
    /// Floating label shown above the value.
    pub label: String,
    /// Placeholder shown while the field is empty.
    pub placeholder: String,
    /// Helper text shown below the field.
    pub supporting_text: String,
    /// Validation message; any non-empty value puts the field into its error
    /// state.
    pub error_text: String,
    /// Whether the error decoration is active even without a message.
    ///
    /// Flutter treats an explicitly supplied empty `errorText` as an active
    /// error state that reserves space. `Md3TextField::error_text` sets this
    /// flag for an empty message; it is cleared by a non-empty message and can
    /// be toggled directly.
    pub error_decoration: bool,
    /// Leading text or icon label shown before the value.
    pub prefix: String,
    /// Trailing text or icon label shown after the value.
    pub suffix: String,
    /// Hard upper bound on the number of grapheme clusters.
    pub max_chars: Option<usize>,
    /// Whether user edits are blocked while focus, selection, and copy stay
    /// available.
    ///
    /// This is Flutter's `TextField.readOnly` / `EditableText.readOnly`
    /// (`text_field.dart:264`, `editable_text.dart`): the field can still own
    /// focus and change its selection, but typing, deleting, pasting, and `IME`
    /// composition do not mutate the value.
    ///
    /// Programmatic state calls such as [`Self::insert_str`] intentionally
    /// keep working, matching a controller write on a read-only Flutter
    /// field.
    pub read_only: bool,
    /// Platform `IME` composition string that is not yet part of the value.
    ///
    /// Mirror of the backing core's composing state (found-text-input
    /// WP-5/T17): the `IME` drains write it through
    /// [`Self::apply_ime_preedit`] / [`Self::cancel_ime_composing`];
    /// direct writes stay readable as the display splice source.
    pub ime_preedit: Option<String>,
    /// Text transformations applied to user edits, in order.
    pub formatters: Vec<Md3TextFormatter>,
    /// Independent `filled` override (WP-4/T1): `None` derives from
    /// [`Self::variant`], `Some(false)` un-fills a filled field.
    pub filled_override: Option<bool>,
    /// Independent border override (WP-4/T1): `None` derives from
    /// [`Self::variant`].
    pub border: Option<super::decoration::Md3InputBorder>,
    /// Floating-label behaviour (WP-4/T3).
    pub floating_label_behavior: super::decoration::Md3FloatingLabelBehavior,
    /// Character-counter mode (WP-4/T4, WP-5/T10): selects the
    /// counter text and the edit-time enforcement resolved by
    /// [`Self::effective_max_chars`].
    pub counter_mode: super::decoration::Md3CounterMode,
    /// Whether the field accepts focus and edits (WP-4/T6).
    ///
    /// Mirrors Flutter's `TextField.enabled` (`text_field.dart:1281`):
    /// a disabled field is not a tab stop and ignores caret motion.
    /// The builder's own `disabled` flag combines with this one (either
    /// disables the spawned shell).
    pub enabled: bool,
    /// Explicit caret visibility (WP-4/T6): `None` shows the caret
    /// while focused and not read-only, `Some(false)` hides it,
    /// `Some(true)` shows it even read-only.
    pub show_cursor: Option<bool>,
    /// Explicit caret height in logical pixels (WP-4/T6).
    pub cursor_height: Option<f32>,
    /// Explicit caret colour in the error state (WP-4/T6).
    pub cursor_error_color: Option<bevy::color::Color>,
    /// Explicit caret colour outside the error state (md-inputs
    /// WP-28-1/MAT-12; Flutter `cursorColor`). Moved from the builder
    /// so the caret paint pass can re-resolve the colour live when
    /// the field enters or leaves its error state.
    pub cursor_color: Option<bevy::color::Color>,
    /// Whether the input decoration is drawn (md-inputs
    /// WP-28-1/MAT-24; Flutter `decoration: null`,
    /// `text_field.dart:421-428`): `false` drops the border, fill,
    /// label, hint, affixes, supporting/error text, and counter (the
    /// editable value and caret stay). Default `true`.
    ///
    /// Decoration children are spawn-shaped (md-inputs WP-30-1/MAT-24):
    /// a field spawned with `false` mounts no label, placeholder,
    /// supporting/counter/footer, hover/notch, or affix children.
    ///
    /// Flipping this flag to `true` at runtime only restores the shell
    /// reserves/fill/border and bindings — it never creates missing
    /// children. Toggling `false`/`true` on a field spawned with the
    /// decoration enabled hides and restores all of them.
    pub decoration_enabled: bool,
    /// Host counter text overriding the generated counter
    /// (md-inputs WP-28-1/MAT-24; Flutter `InputDecoration.counterText`,
    /// `input_decorator.dart`).
    ///
    /// `Some` replaces the generated `count/max` text verbatim (an empty
    /// string paints an empty counter, as in Flutter) and is what
    /// assistive technology hears instead of the localized remaining
    /// text.
    pub counter_text_override: Option<String>,
    /// Whether a submitting `Enter` unfocuses the field
    /// (md-inputs WP-28-1/MAT-25; Flutter `_finalizeEditing`,
    /// `editable_text.dart:3994-4010`).
    ///
    /// This is the default action for `Done`/`Go`/`Search`/`Submit`-style
    /// actions when the host provides no editing-complete handler.
    /// `Next`/`Previous` keep their focus-traversal meaning regardless.
    ///
    /// Default `true`; hosts that keep editing after submit set `false`
    /// (the Flutter `onEditingComplete` escape hatch).
    pub unfocus_on_submit: bool,
    /// Whether a primary/secondary press outside the field
    /// unfocuses it (md-inputs WP-28-1/29-1/MAT-25).
    ///
    /// Mirrors Flutter's `EditableTextTapOutsideIntent`
    /// (`editable_text.dart:6958-6989`). On desktop platforms every
    /// outside pointer-down unfocuses; on mobile platforms touch keeps
    /// focus (WP-29-1 pointer-art gate) while mouse/stylus still
    /// unfocuses.
    ///
    /// The [`super::selection::Md3TextFieldTapOutside`] notification
    /// fires either way; set `false` to keep the historical
    /// notification-only behaviour and unfocus (or not) from the
    /// observer, mirroring a host-supplied `onTapOutside`.
    ///
    /// Default `true`.
    pub unfocus_on_tap_outside: bool,
    /// Whether gaining focus selects the whole value
    /// (md-inputs WP-28-1/MAT-25; Flutter `selectAllOnFocus`,
    /// `editable_text.dart:1859-1867,5028-5048`).
    ///
    /// Flutter defaults to `true` on web/desktop platforms and `false`
    /// on mobile; this crate targets desktop/web hosts and applies the
    /// same conditions Flutter does (selection enabled, single-line
    /// only — see `should_select_all_on_focus`).
    ///
    /// Pointer-origin focus keeps the caret the press placed (the
    /// pointer observers sync `focused` synchronously, so no focus edge
    /// reaches the visual sync).
    ///
    /// Default `true`.
    pub select_all_on_focus: bool,
    /// Explicit selection-toolbar visibility override from a secondary
    /// tap (md-inputs WP-29-1/MAT-25).
    ///
    /// Mirrors Flutter's `toggleToolbar()`/`showToolbar()`
    /// (`widgets/text_selection.dart:2910-2933`): `None` follows the
    /// selection, `Some(true)` keeps the anchored toolbar open even
    /// with a collapsed caret at the press point, and `Some(false)`
    /// keeps it closed until the next selection.
    pub selection_toolbar_override: Option<bool>,
    /// Selection-aware formatter pipeline (WP-5/T9).
    pub editing_formatters: Vec<Md3TextInputFormatter>,
    /// Whether the value renders masked (WP-5/T8, Flutter
    /// `obscureText`): the raw value is kept, display is masked, and
    /// copy/cut are refused.
    pub obscure_text: bool,
    /// Masking character (WP-5/T8, Flutter `obscuringCharacter`).
    pub obscuring_character: char,
    /// Maximum line count (WP-5/T8, Flutter `maxLines`, default 1).
    pub max_lines: usize,
    /// Minimum line count (WP-5/T8, Flutter `minLines`, default 1):
    /// lines the field reserves height for even while the content is
    /// shorter (md-inputs WP-23-13/MAT-04).
    pub min_lines: usize,
    /// Whether `min_lines` was set explicitly (builder or direct
    /// write through the builder). Flutter locks the field height to
    /// `maxLines` exactly while `minLines` is unset
    /// (`editable_text.dart:1265-1296`); the `max_lines` builder
    /// mirrors that by raising `min_lines` to match until this flag
    /// is set.
    pub min_lines_explicit: bool,
    /// Whether the field fills its parent's height (WP-23-13/MAT-04,
    /// Flutter `expands`, `text_field.dart:520-521`, default `false`).
    ///
    /// Flutter requires null `minLines`/`maxLines` here
    /// (`editable_text.dart:956-957`); this crate's `usize` bounds
    /// resolve expands as `(1, ∞)` in
    /// [`Self::visible_line_bounds`], so builder order never matters
    /// and direct writes stay normalised.
    ///
    /// An expanding field accepts line breaks and its spawned shell
    /// takes the parent height.
    pub expands: bool,
    /// Stored keyboard-type hint (WP-5/T8).
    pub keyboard_type: Md3KeyboardType,
    /// Stored text-input action (WP-5/T8).
    pub text_input_action: Md3TextInputAction,
    /// Whether typed/pasted `--` becomes an en-dash and `---` an
    /// em-dash (WP-8/T26, Flutter `SmartDashesType.enabled`,
    /// `editable_text.dart:861,946-947`; default `true`, read through
    /// [`Self::smart_dashes_enabled`], which forces it off while the
    /// field is obscured).
    pub smart_dashes: bool,
    /// Whether straight quotes are curled on insert (WP-8/T26,
    /// Flutter `SmartQuotesType.enabled`, `editable_text.dart:862,948-949`;
    /// default `true`, read through [`Self::smart_quotes_enabled`],
    /// which forces it off while obscured).
    pub smart_quotes: bool,
    /// Whether the host IME may autocorrect (WP-8/T26, Flutter
    /// `autocorrect`, `editable_text.dart:860,945`).
    ///
    /// Default `true`, read through [`Self::autocorrect_enabled`], forced
    /// off while obscured.
    ///
    /// Stored hint only: Bevy's `Ime` exposes no autocorrect toggle and
    /// `EditableText` has no such field, so nothing in this crate
    /// applies dictionary correction — a host IME that reads the flag
    /// owns the behaviour.
    pub autocorrect: bool,
    /// Whether the host IME may show suggestions (WP-8/T26, Flutter
    /// `enableSuggestions`, `material/text_field.dart:278,507-508`;
    /// default `true`, read through [`Self::suggestions_enabled`],
    /// forced off while obscured). Stored hint only, like
    /// [`Self::autocorrect`]: Bevy has no suggestions surface to
    /// forward it to.
    pub enable_suggestions: bool,
    /// Capitalization applied to inserted text (WP-8/T26, Flutter
    /// `textCapitalization`, `editable_text.dart:891`; default
    /// [`Md3TextCapitalization::None`]). Applied on the user-insert
    /// paths (typing, paste, `IME` commits) with the caret context,
    /// never on programmatic [`Self::set_value`] writes.
    pub text_capitalization: Md3TextCapitalization,
    /// Whether Left/Right arrow intents swap under RTL (visual
    /// arrows; WP-27-1/TXT-06).
    ///
    /// Default `false`: Flutter's intents are *logical* — `ArrowLeft`
    /// always moves to the previous logical character, even in RTL
    /// (where that paints rightward) — and the keyboard dispatch only
    /// honours this host flag when a host explicitly opts into the
    /// legacy visual swap.
    pub visual_arrow_swap: bool,
    /// Persistent grapheme-indexed editing core (value, caret, anchor,
    /// and undo/redo history) backing every edit operation.
    pub(super) core: TextEditCore,
    /// Grapheme index of the obscured field's briefly revealed latest
    /// character (WP-23-13/MAT-05), if a reveal is armed.
    pub(super) obscure_reveal_grapheme: Option<usize>,
    /// Seconds the armed reveal has been showing; advanced by the
    /// visual sync's clock (`advance_obscure_reveal`).
    pub(super) obscure_reveal_elapsed_secs: f32,
}

// Equality compares the pub fields only, exactly as the field surface
// reads: the private core is derived editing state plus undo
// bookkeeping, mirroring `FormFieldState` in the foundation crate.
impl PartialEq for Md3TextFieldState {
    fn eq(&self, other: &Self) -> bool {
        self.variant == other.variant
            && self.focused == other.focused
            && self.value == other.value
            && self.cursor == other.cursor
            && self.selection == other.selection
            && self.label == other.label
            && self.placeholder == other.placeholder
            && self.supporting_text == other.supporting_text
            && self.error_text == other.error_text
            && self.error_decoration == other.error_decoration
            && self.prefix == other.prefix
            && self.suffix == other.suffix
            && self.max_chars == other.max_chars
            && self.read_only == other.read_only
            && self.ime_preedit == other.ime_preedit
            && self.formatters == other.formatters
            && self.filled_override == other.filled_override
            && self.border == other.border
            && self.floating_label_behavior == other.floating_label_behavior
            && self.counter_mode == other.counter_mode
            && self.enabled == other.enabled
            && self.show_cursor == other.show_cursor
            && self.cursor_height == other.cursor_height
            && self.cursor_error_color == other.cursor_error_color
            && self.cursor_color == other.cursor_color
            && self.decoration_enabled == other.decoration_enabled
            && self.counter_text_override == other.counter_text_override
            && self.unfocus_on_submit == other.unfocus_on_submit
            && self.unfocus_on_tap_outside == other.unfocus_on_tap_outside
            && self.select_all_on_focus == other.select_all_on_focus
            && self.selection_toolbar_override == other.selection_toolbar_override
            && self.editing_formatters == other.editing_formatters
            && self.obscure_text == other.obscure_text
            && self.obscuring_character == other.obscuring_character
            && self.max_lines == other.max_lines
            && self.min_lines == other.min_lines
            && self.expands == other.expands
            && self.keyboard_type == other.keyboard_type
            && self.text_input_action == other.text_input_action
            && self.smart_dashes == other.smart_dashes
            && self.smart_quotes == other.smart_quotes
            && self.autocorrect == other.autocorrect
            && self.enable_suggestions == other.enable_suggestions
            && self.text_capitalization == other.text_capitalization
            && self.visual_arrow_swap == other.visual_arrow_swap
    }
}

impl Eq for Md3TextFieldState {}

/// Defaults to [`Md3TextFieldState::new`] so a hand-spawned state is an
/// enabled field (the derived `Default` would have left `enabled=false`,
/// which the runtime derivation now reads as disabled).
impl Default for Md3TextFieldState {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3TextFieldState {
    /// Creates an empty filled text field.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            variant: Md3TextFieldVariant::Filled,
            focused: false,
            value: String::new(),
            cursor: 0,
            selection: None,
            label: String::new(),
            placeholder: String::new(),
            supporting_text: String::new(),
            error_text: String::new(),
            error_decoration: false,
            prefix: String::new(),
            suffix: String::new(),
            max_chars: None,
            read_only: false,
            ime_preedit: None,
            formatters: Vec::new(),
            filled_override: None,
            border: None,
            floating_label_behavior: super::decoration::Md3FloatingLabelBehavior::Auto,
            counter_mode: super::decoration::Md3CounterMode::Limit,
            enabled: true,
            show_cursor: None,
            cursor_height: None,
            cursor_error_color: None,
            cursor_color: None,
            decoration_enabled: true,
            counter_text_override: None,
            unfocus_on_submit: true,
            unfocus_on_tap_outside: true,
            select_all_on_focus: true,
            selection_toolbar_override: None,
            editing_formatters: Vec::new(),
            obscure_text: false,
            obscuring_character: '\u{2022}',
            max_lines: 1,
            min_lines: 1,
            min_lines_explicit: false,
            expands: false,
            keyboard_type: Md3KeyboardType::Text,
            text_input_action: Md3TextInputAction::Submit,
            // WP-8/T26: Flutter defaults (`editable_text.dart:863,891,946-949`).
            smart_dashes: true,
            smart_quotes: true,
            autocorrect: true,
            enable_suggestions: true,
            text_capitalization: Md3TextCapitalization::None,
            visual_arrow_swap: false,
            core: TextEditCore::new(),
            obscure_reveal_grapheme: None,
            obscure_reveal_elapsed_secs: 0.0,
        }
    }

    /// Creates an empty text field with an initial value.
    ///
    /// The cursor is placed at the end of the value.
    #[must_use]
    pub fn with_value(value: impl Into<String>) -> Self {
        let value = value.into();
        let mut state = Self::new();
        state.cursor = value.len();
        state.value = value;
        state.sync_core_from_fields();
        state
    }

    /// Returns `true` when the error decoration is enabled.
    ///
    /// This is true for a non-empty [`Self::error_text`] and for an explicitly
    /// enabled [`Self::error_decoration`] without a message.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        self.error_decoration || !self.error_text.is_empty()
    }

    /// Returns the number of grapheme clusters in the value.
    ///
    /// Material counts `maxLength` in user-perceived characters, so a family
    /// emoji or a combining sequence counts as one.
    #[must_use]
    pub fn char_count(&self) -> usize {
        grapheme_count(&self.value)
    }

    /// Returns `true` when the value reached [`Self::max_chars`].
    #[must_use]
    pub fn is_at_limit(&self) -> bool {
        self.max_chars.is_some_and(|max| self.char_count() >= max)
    }

    /// Returns the number of grapheme clusters that still fit, or `None` when
    /// the field has no limit.
    #[must_use]
    pub fn remaining_chars(&self) -> Option<usize> {
        self.max_chars
            .map(|max| max.saturating_sub(self.char_count()))
    }

    /// Returns `true` when the value is past [`Self::max_chars`]
    /// (md-inputs WP-5/T10): Flutter's intrinsic-error condition
    /// (`length > maxLength`, `text_field.dart:1180-1184`).
    #[must_use]
    pub fn is_over_limit(&self) -> bool {
        self.max_chars.is_some_and(|max| self.char_count() > max)
    }

    /// Returns the grapheme limit user edits must respect right now
    /// (md-inputs WP-5/T10): `None` means no edit-time truncation.
    ///
    /// Derived from [`Self::counter_mode`] and the composing state so
    /// every user-edit path (typing, paste, `IME` commits, native
    /// buffer pulls, and the native `EditableText::max_characters`
    /// projection) enforces one rule without changing the shared
    /// `*_in` helper signatures:
    ///
    /// - `EnforcementNone` never truncates user edits.
    /// - `TruncateAfterCompositionEnds` suspends the limit while
    ///   `composing` is true (the caller passes the live composition
    ///   state — the headless preedit mirror or the native buffer's
    ///   compose range).
    /// - Every other mode enforces [`Self::max_chars`] at all times.
    ///
    /// Programmatic writes ([`Self::set_value`]) deliberately do not
    /// consult this helper: they truncate to [`Self::max_chars`] in
    /// every mode (the documented WP-5/T10 simplification).
    #[must_use]
    pub const fn effective_max_chars(&self, composing: bool) -> Option<usize> {
        match self.counter_mode {
            super::decoration::Md3CounterMode::EnforcementNone => None,
            super::decoration::Md3CounterMode::TruncateAfterCompositionEnds if composing => None,
            _ => self.max_chars,
        }
    }

    /// Returns the effective filled flag (WP-4/T1): the explicit
    /// override wins, otherwise the legacy variant decides.
    #[must_use]
    pub const fn effective_filled(&self) -> bool {
        match self.filled_override {
            Some(filled) => filled,
            None => self.variant.is_filled(),
        }
    }

    /// Returns the effective border type (WP-4/T1): the explicit
    /// override wins, otherwise filled fields use an underline and
    /// outlined fields a full outline.
    #[must_use]
    pub const fn effective_border(&self) -> super::decoration::Md3InputBorder {
        match self.border {
            Some(border) => border,
            None => {
                if self.variant.is_outlined() {
                    super::decoration::Md3InputBorder::Outline
                } else {
                    super::decoration::Md3InputBorder::Underline
                }
            }
        }
    }

    /// Returns the Material character counter text, for example `3/8`.
    ///
    /// `Limit`/`EnforcementNone`/`TruncateAfterCompositionEnds` show
    /// `count/max` only with a limit; `CountOnly` always shows the
    /// bare count (WP-4/T4, WP-5/T10).
    ///
    /// This is the *visual* counter; assistive technology hears the
    /// localized remaining text instead (WP-5/T32, see
    /// `decoration::semantic_counter_text`).
    #[must_use]
    pub fn counter_text(&self) -> Option<String> {
        // md-inputs WP-28-1/MAT-24: a host override (`counterText`)
        // replaces the generated counter verbatim, empty included.
        if let Some(override_text) = &self.counter_text_override {
            return Some(override_text.clone());
        }
        match self.counter_mode {
            super::decoration::Md3CounterMode::CountOnly => Some(format!("{}", self.char_count())),
            super::decoration::Md3CounterMode::Limit
            | super::decoration::Md3CounterMode::EnforcementNone
            | super::decoration::Md3CounterMode::TruncateAfterCompositionEnds => self
                .max_chars
                .map(|max| format!("{}/{}", self.char_count(), max)),
        }
    }

    /// Sets the character limit and truncates an overlong value immediately.
    pub fn set_max_chars(&mut self, max_chars: Option<usize>) {
        self.max_chars = max_chars;
        self.truncate_to_limit();
    }

    /// Returns the normalised selection range.
    #[must_use]
    pub const fn selection_range(&self) -> Option<(usize, usize)> {
        self.selection
    }

    /// Returns the selected text, or `None` when nothing is selected.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        let (start, end) = self.selection?;
        self.value.get(start..end)
    }

    /// Returns the caret position in grapheme clusters: the
    /// canonical coordinate of the backing [`TextEditCore`], derived
    /// from the pub byte-offset [`Self::cursor`] (which stays the
    /// writable surface). Reads the pub fields directly, so it is
    /// correct even after direct writes the core has not synced yet.
    #[must_use]
    pub fn cursor_grapheme(&self) -> usize {
        grapheme_index_of_byte(&self.value, self.cursor)
    }

    /// Returns the selection range in grapheme clusters, derived
    /// from the pub byte-offset [`Self::selection`] exactly like
    /// [`Self::cursor_grapheme`] derives the caret. `None` when
    /// nothing is selected.
    #[must_use]
    pub fn selection_grapheme_range(&self) -> Option<(usize, usize)> {
        self.selection.map(|(start, end)| {
            (
                grapheme_index_of_byte(&self.value, start),
                grapheme_index_of_byte(&self.value, end),
            )
        })
    }

    /// Selects everything in the field.
    pub fn select_all(&mut self) {
        self.sync_core_from_fields();
        self.core.select_all();
        self.sync_fields_from_core();
    }

    /// Places the cursor at `cursor` and clears the selection.
    ///
    /// The offset is clamped to the value length and snapped down to the
    /// nearest grapheme-cluster boundary.
    pub fn set_cursor(&mut self, cursor: usize) {
        self.sync_core_from_fields();
        let grapheme = self.core.grapheme_index_of_byte(cursor);
        self.core.set_cursor(grapheme);
        self.sync_fields_from_core();
    }

    /// Selects the range between `anchor` and `focus`.
    ///
    /// Both offsets are clamped and snapped to grapheme-cluster boundaries; the
    /// stored range is always ordered. An empty range clears the selection.
    pub fn set_selection(&mut self, anchor: usize, focus: usize) {
        self.sync_core_from_fields();
        let anchor_grapheme = self.core.grapheme_index_of_byte(anchor);
        let focus_grapheme = self.core.grapheme_index_of_byte(focus);
        self.core.set_selection(anchor_grapheme, focus_grapheme);
        self.sync_fields_from_core();
    }

    /// Selects the grapheme range between `anchor` and `focus` (the
    /// core's native coordinates; see [`Self::cursor_grapheme`]).
    ///
    /// Direction is preserved exactly: the anchor is stored as given,
    /// unlike the byte-offset fields where a directly written selection
    /// re-bases its anchor opposite the caret on the next sync (the
    /// documented lossy corner of the adapter at the type level).
    pub fn set_selection_grapheme(&mut self, anchor: usize, focus: usize) {
        self.sync_core_from_fields();
        self.core.set_selection(anchor, focus);
        self.sync_fields_from_core();
    }

    /// Places the caret at grapheme `grapheme` and clears the selection.
    pub fn set_cursor_grapheme(&mut self, grapheme: usize) {
        self.sync_core_from_fields();
        self.core.set_cursor(grapheme);
        self.sync_fields_from_core();
    }

    /// Returns the selection anchor in grapheme clusters, derived from
    /// the pub byte-offset fields exactly like [`Self::cursor_grapheme`]
    /// derives the caret.
    ///
    /// The anchor is the endpoint opposite the caret (the start when the
    /// caret sits at or past the range end, the end otherwise). `None`
    /// when nothing is selected. A backward selection written through
    /// [`Self::set_selection_grapheme`] therefore reads back lossily
    /// after a direct field write re-syncs the core — the documented
    /// adapter corner.
    #[must_use]
    pub fn selection_anchor_grapheme(&self) -> Option<usize> {
        self.selection.map(|(start, end)| {
            let anchor_byte = if self.cursor >= end { start } else { end };
            grapheme_index_of_byte(&self.value, anchor_byte)
        })
    }

    /// The `(anchor, focus)` grapheme selection published to
    /// assistive technology (found-text-input WP-9/T28): the stored
    /// anchor when selected, else the caret for both ends (a
    /// degenerate selection, mirroring the foundation form bridge).
    #[must_use]
    pub fn a11y_text_selection_graphemes(&self) -> (usize, usize) {
        let caret = self.cursor_grapheme();
        self.selection_anchor_grapheme()
            .map_or((caret, caret), |anchor| (anchor, caret))
    }

    /// Returns `true` while an `IME` composition is in progress.
    #[must_use]
    pub const fn is_composing(&self) -> bool {
        self.ime_preedit.is_some() || self.core.is_composing()
    }

    // The line-contract and obscured-reveal methods (MAT-04/MAT-05)
    // live in `text_state_lines_reveal` (split for the line limit).

    // The user-insert paths (`insert_char` / `insert_str` /
    // `commit_ime`, with the WP-8/T26 smart-punctuation and
    // capitalization preparation) live in `text_state_insert`
    // (split for the line limit).

    /// Replaces the complete value, enforcing [`Self::max_chars`].
    ///
    /// The cursor moves to the end and any selection is cleared. Returns `None`
    /// when the value is unchanged.
    ///
    /// Programmatic writes truncate to [`Self::max_chars`] in *every*
    /// counter mode — including `EnforcementNone`, where user edits
    /// may exceed the limit (md-inputs WP-5/T10, documented
    /// simplification: Flutter's controller write is only filtered by
    /// the `LengthLimitingTextInputFormatter` on edits, but this
    /// crate's programmatic surface truncates).
    ///
    /// The native pull path is a user edit, not a programmatic write,
    /// and uses `Self::set_value_with_limit` with the effective limit
    /// instead.
    #[must_use]
    pub fn set_value(
        &mut self,
        entity: Entity,
        value: impl Into<String>,
    ) -> Option<Md3TextChanged> {
        self.set_value_with_limit(entity, value, self.max_chars)
    }

    /// Replaces the complete value under an explicit grapheme limit
    /// (md-inputs WP-5/T10): the native pull path passes
    /// [`Self::effective_max_chars`] for the buffer's composing
    /// state, so an `EnforcementNone` (or still-composing) pull keeps
    /// its overlong text while every enforced pull truncates.
    pub(super) fn set_value_with_limit(
        &mut self,
        entity: Entity,
        value: impl Into<String>,
        max_chars: Option<usize>,
    ) -> Option<Md3TextChanged> {
        let changed = set_value_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
            max_chars,
            value.into(),
        );
        if !changed {
            return None;
        }
        self.clear_ime_composition();
        self.selection_toolbar_override = None;
        // Programmatic writes never reveal (Flutter resets the
        // pending reveal ticks on controller changes,
        // `editable_text.dart:3573`); the native-pull caller re-arms
        // explicitly for its user edit after this returns.
        self.clear_obscure_reveal();
        Some(self.changed_event(entity))
    }

    /// Clears the value, the selection, and the `IME` composition.
    ///
    /// Returns `None` when the field was already empty.
    #[must_use]
    pub fn clear(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        let changed = clear_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
        );
        self.clear_ime_composition();
        self.clear_obscure_reveal();
        if changed {
            self.selection_toolbar_override = None;
        }
        changed.then(|| self.changed_event(entity))
    }

    /// Builds the [`Md3TextSubmitted`] payload for the current value.
    ///
    /// Submitting clears a pending `IME` composition so the platform keyboard is
    /// closed consistently.
    #[must_use]
    pub fn submit(&mut self, entity: Entity) -> Md3TextSubmitted {
        self.clear_ime_composition();
        Md3TextSubmitted {
            entity,
            value: self.value.clone(),
        }
    }

    /// Returns `true` when [`Self::undo`] would restore a previous value.
    ///
    /// Reads the core directly: a pending field sync transfers the
    /// recorded stacks verbatim, so the answer is the same before and
    /// after the next mutator syncs.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.core.can_undo()
    }

    /// Returns `true` when [`Self::redo`] would replay an undone value.
    /// See [`Self::can_undo`] for why no sync is needed for this read.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.core.can_redo()
    }

    /// Restores the value, cursor, and selection from before the last edit.
    ///
    /// Every value-changing edit (`insert_char`, `insert_str`, `backspace`,
    /// `delete_forward`, `commit_ime`, `clear`, and `set_value`) records one
    /// undo step; direct field writes and cursor-only moves do not. Returns
    /// `None` when there is nothing to undo.
    #[must_use]
    pub fn undo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        let changed = undo_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
        );
        if !changed {
            return None;
        }
        self.clear_ime_composition();
        self.clear_obscure_reveal();
        self.selection_toolbar_override = None;
        Some(self.changed_event(entity))
    }

    /// Replays the most recently undone edit.
    ///
    /// Returns `None` when there is nothing to redo. A fresh edit clears the
    /// redo stack.
    #[must_use]
    pub fn redo(&mut self, entity: Entity) -> Option<Md3TextChanged> {
        let changed = redo_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
        );
        if !changed {
            return None;
        }
        self.clear_ime_composition();
        self.clear_obscure_reveal();
        self.selection_toolbar_override = None;
        Some(self.changed_event(entity))
    }

    /// Builds the [`Md3TextChanged`] payload for the current value.
    #[must_use]
    pub fn changed_event(&self, entity: Entity) -> Md3TextChanged {
        Md3TextChanged {
            entity,
            value: self.value.clone(),
        }
    }

    /// Truncates the value so it satisfies [`Self::max_chars`].
    ///
    /// Call this after assigning [`Self::value`] directly. This is a
    /// programmatic write: it truncates to the raw limit in every
    /// counter mode (md-inputs WP-5/T10), unlike the user-edit paths
    /// which consult [`Self::effective_max_chars`].
    pub fn truncate_to_limit(&mut self) {
        truncate_to_limit_in(
            &mut self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
            self.max_chars,
        );
        self.selection_toolbar_override = None;
    }

    /// Returns the value with a pending `IME` preedit spliced at the
    /// caret/selection for display (WP-5/T10, Flutter composing range
    /// `editable_text.dart:329-339`).
    ///
    /// The preedit replaces the selected span, or inserts at the caret
    /// when collapsed. Obscured fields mask the composed text (WP-5/T8),
    /// briefly revealing the latest entered grapheme while a reveal is
    /// armed (MAT-05, see `Self::refresh_obscure_reveal`).
    #[must_use]
    pub fn display_text(&self) -> String {
        let composed = self.ime_preedit.as_ref().map_or_else(
            || self.value.clone(),
            |preedit| {
                let clamped = self.cursor.min(self.value.len());
                let (start, end) = self.selection.unwrap_or((clamped, clamped));
                let start = start.min(self.value.len());
                let end = end.min(self.value.len());
                if start > end
                    || !self.value.is_char_boundary(start)
                    || !self.value.is_char_boundary(end)
                {
                    let mut text = String::with_capacity(self.value.len() + preedit.len());
                    text.push_str(&self.value);
                    text.push_str(preedit);
                    return text;
                }
                let mut text = String::with_capacity(self.value.len() + preedit.len());
                text.push_str(&self.value[..start]);
                text.push_str(preedit);
                text.push_str(&self.value[end..]);
                text
            },
        );
        if self.obscure_text {
            // MAT-05: the latest entered grapheme echoes briefly
            // (Flutter `editable_text.dart:6109-6116`). The reveal
            // index addresses the committed value, so it applies only
            // with no composition spliced ahead of it; while composing
            // the whole display stays masked.
            let reveal = if self.ime_preedit.is_none() {
                self.obscure_reveal()
            } else {
                None
            };
            super::editing_value::masked_with_reveal(&composed, self.obscuring_character, reveal)
        } else {
            composed
        }
    }

    /// Snapshots the current editing value for the formatter pipeline.
    pub(super) fn editing_snapshot(&self) -> Md3EditingValue {
        Md3EditingValue {
            text: self.value.clone(),
            cursor: self.cursor,
            selection: self.selection,
        }
    }

    /// Runs the selection-aware formatter pipeline (WP-5/T9) after a
    /// user edit, writing any formatted result back through the core
    /// so cursor/selection stay snapped.
    pub(super) fn finish_edit(&mut self, old: &Md3EditingValue, changed: bool) {
        if !changed {
            return;
        }
        self.selection_toolbar_override = None;
        if !self.editing_formatters.is_empty() {
            let mut new = self.editing_snapshot();
            for formatter in &self.editing_formatters {
                new = formatter(old, &new);
            }
            if new != self.editing_snapshot() {
                self.value = new.text;
                // WP-5/T10: the formatter result is a user edit — truncate to
                // the effective (not the raw) limit so `EnforcementNone`
                // fields keep formatter-produced overlong text.
                let effective = self.effective_max_chars(false);
                truncate_to_limit_in(
                    &mut self.core,
                    &mut self.value,
                    &mut self.cursor,
                    &mut self.selection,
                    effective,
                );
                let selection = new.selection;
                let cursor = new.cursor;
                self.set_cursor(cursor);
                if let Some((start, end)) = selection {
                    self.set_selection(start, end);
                }
            }
        }
        // MAT-05: judge the reveal on the final (formatted) value, as
        // Flutter does (`editable_text.dart:3763-3773` reads the value
        // after formatting). Runs on every user edit path that ends
        // here (typing, paste, `IME` commit, deletes), formatter or not.
        let before_caret = grapheme_index_of_byte(&old.text, old.cursor);
        self.refresh_obscure_reveal(grapheme_count(&old.text), before_caret);
    }

    /// Runs the formatter pipeline over `text`, in declaration order.
    pub(super) fn format_text(&self, text: &str) -> String {
        format_with(&self.formatters, text)
    }

    /// Re-syncs the persistent core from the pub byte-offset fields
    /// when they were written directly, carrying the recorded
    /// undo/redo history over unchanged.
    pub(super) fn sync_core_from_fields(&mut self) {
        sync_core_from_fields_in(&mut self.core, &self.value, self.cursor, self.selection);
    }

    /// Writes the core's editing state back into the pub fields and
    /// retires a secondary-tap toolbar override (md-inputs WP-30-1/MAT-32:
    /// any cursor/selection move hides a stale `showToolbar()` toggle).
    pub(super) fn sync_fields_from_core(&mut self) {
        sync_fields_from_core_in(
            &self.core,
            &mut self.value,
            &mut self.cursor,
            &mut self.selection,
        );
        self.selection_toolbar_override = None;
    }
}

/// Builds the native [`EditableText`] buffer mirroring a Material text value.
///
/// `value` is the buffer representation (masked for obscured fields,
/// md-inputs WP-1/T01); `allow_newlines` follows the effective multiline
/// mode and is re-synced per frame by [`sync_native_text_input_system`],
/// as is the grapheme limit (handed over as a character limit and
/// re-applied grapheme-wise on the pull path).
pub(crate) fn native_editable_text(
    value: &str,
    max_chars: Option<usize>,
    allow_newlines: bool,
) -> EditableText {
    let mut editable = EditableText::new(value);
    // WP-5/T8: multiline fields let the native editor accept breaks.
    editable.allow_newlines = allow_newlines;
    editable.max_characters = max_chars;
    // Found-text WP-7/T29: Bevy expresses the native caret reveal
    // margin as a viewport fraction (0.0..=0.5 per edge), not
    // Flutter's absolute 20px `scrollPadding`; 0.2 is Bevy's own
    // default step, pinned here so the native viewport keeps the
    // caret off the edges the way the headless 20px reveal does.
    editable.cursor_margin = bevy::math::Vec2::splat(0.2);
    editable
}

/// Seeds the native editor's letter tracking (logical pixels).
///
/// Bevy's editor layout (`update_editable_text_styles` in `bevy_ui`)
/// syncs the editor styles from `TextFont`/`LineHeight`/`TextLayout`
/// only — it never reads the [`LetterSpacing`] component, so a field
/// rendered through the native editor (the full `TextInputPlugin`
/// pipeline) would lose the `bodyLarge` tracking the span pipeline
/// applies. Seeding the editor style set once at spawn survives:
/// the style sync inserts the other properties into the same set
/// without removing this one.
pub(crate) fn seed_editor_letter_tracking(editable: &mut EditableText, tracking_px: f32) {
    editable
        .editor_mut()
        .edit_styles()
        .insert(parley::StyleProperty::LetterSpacing(tracking_px));
}

/// Returns the grapheme-cluster index of `byte` in `value`, snapped
/// down exactly like [`TextEditCore::grapheme_index_of_byte`]: a byte
/// inside a cluster maps to that cluster's start index, a byte past
/// the end maps to the grapheme length. Computed over a floored char
/// prefix so no cloned probe core is needed.
pub(super) fn grapheme_index_of_byte(value: &str, byte: usize) -> usize {
    let floored = value.floor_char_boundary(byte.min(value.len()));
    grapheme_count(&value[..floored])
}

/// Returns `true` when `core` already represents the MD3 byte-offset
/// fields (`value`, byte `cursor`, byte `selection`).
///
/// The anchor is the selection endpoint opposite the caret (the start
/// when the caret sits at or past the end, the end otherwise),
/// matching the derivation the former snapshot adapter used, so a
/// caret strictly inside a directly written selection maps to the
/// same core state that adapter built.
///
/// Interior byte offsets snap down to their cluster, so they compare
/// equal to the snapped core position.
fn core_is_synced(
    core: &TextEditCore,
    value: &str,
    cursor: usize,
    selection: Option<(usize, usize)>,
) -> bool {
    if core.value() != value {
        return false;
    }
    if grapheme_index_of_byte(value, cursor) != core.cursor() {
        return false;
    }
    let expected_anchor = selection.map(|(start, end)| {
        let anchor_byte = if cursor >= end { start } else { end };
        grapheme_index_of_byte(value, anchor_byte)
    });
    expected_anchor == core.anchor()
}

/// Re-syncs the persistent `core` from the MD3 byte-offset fields
/// when they were written directly, preserving the recorded
/// undo/redo history (see
/// [`TextEditCore::sync_from_parts_preserving_history`]).
pub(super) fn sync_core_from_fields_in(
    core: &mut TextEditCore,
    value: &str,
    cursor: usize,
    selection: Option<(usize, usize)>,
) {
    if core_is_synced(core, value, cursor, selection) {
        return;
    }
    let cursor_grapheme = grapheme_index_of_byte(value, cursor);
    let anchor = selection.map(|(start, end)| {
        let anchor_byte = if cursor >= end { start } else { end };
        grapheme_index_of_byte(value, anchor_byte)
    });
    core.sync_from_parts_preserving_history(value.to_owned(), cursor_grapheme, anchor);
}

/// Writes the persistent core back into the MD3 byte-offset fields,
/// converting the caret and both selection endpoints through
/// [`TextEditCore::byte_index_of_grapheme`]. An empty core selection
/// (no anchor, or the anchor on the caret) becomes `None`.
pub(super) fn sync_fields_from_core_in(
    core: &TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
) {
    core.value().clone_into(value);
    *cursor = core.byte_index_of_grapheme(core.cursor());
    *selection = core.selection_range().map(|(start, end)| {
        (
            core.byte_index_of_grapheme(start),
            core.byte_index_of_grapheme(end),
        )
    });
}

/// Returns `value` with the selected byte range removed, plus the
/// byte cursor resting at the selection start (or at `cursor` when
/// nothing is selected). The caller passes fields already normalised
/// through the core, so the range lies on grapheme boundaries.
pub(super) fn selection_removed_in(
    value: &str,
    cursor: usize,
    selection: Option<(usize, usize)>,
) -> (String, usize) {
    match selection {
        Some((start, end)) => {
            let mut post_value = value.to_owned();
            post_value.replace_range(start..end, "");
            (post_value, start)
        }
        None => (value.to_owned(), cursor),
    }
}

/// Runs the formatter pipeline over `text`, in declaration order.
pub(super) fn format_with(formatters: &[Md3TextFormatter], text: &str) -> String {
    let mut formatted = text.to_owned();
    for formatter in formatters {
        formatted = formatter(&formatted);
    }
    formatted
}

/// Applies a formatted final value after a structural core edit
/// already recorded the single undo step for the operation.
fn finish_structural_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    final_value: String,
    final_cursor_byte: usize,
) {
    if core.value() == final_value {
        let grapheme = core.grapheme_index_of_byte(final_cursor_byte);
        // Only reposition when a formatter/limit actually shifted the
        // caret from the core's rest position: an unconditional
        // `set_cursor` here would close the core's undo-coalescing
        // group after every keystroke (found-text-input WP-4), while
        // a real caret shift is a jump that should break the group.
        if core.cursor() != grapheme {
            core.set_cursor(grapheme);
        }
    } else {
        let grapheme = grapheme_index_of_byte(&final_value, final_cursor_byte);
        core.sync_from_parts_preserving_history(final_value, grapheme, None);
    }
    sync_fields_from_core_in(core, value, cursor, selection);
}

/// Re-bases the core onto a final value without recording an undo
/// step (the formatted result equals the before-value), preserving
/// the redo stack.
fn rebase_to_final_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    final_value: String,
    final_cursor_byte: usize,
) {
    let grapheme = grapheme_index_of_byte(&final_value, final_cursor_byte);
    core.sync_from_parts_preserving_history(final_value, grapheme, None);
    sync_fields_from_core_in(core, value, cursor, selection);
}

/// Applies one pure core movement (cursor/selection motion) between the
/// field re-sync brackets, shared by both text states' inherent movement
/// methods — the `*_in` family alongside [`insert_char_in`]. State-specific
/// hooks (the search highlight reset) run in the callers after this
/// returns.
pub(super) fn apply_core_movement_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    op: impl FnOnce(&mut TextEditCore),
) {
    sync_core_from_fields_in(core, value, *cursor, *selection);
    op(core);
    sync_fields_from_core_in(core, value, cursor, selection);
}

/// Shared single-character insert for both text states.
///
/// The candidate is built from the selection-free value, run through
/// `formatters` (empty for search), and judged against `max_chars`
/// as a whole candidate (a combining character may merge without
/// growing the grapheme count).
///
/// Returns whether a change event should be emitted: a rejected
/// insert — over the limit, or filtered out by the formatters without
/// a selection — changes nothing (value and selection are kept, the
/// core's reject-at-limit policy) and does not emit. Exactly one undo
/// step is recorded when the final value differs from the before-value.
#[allow(
    clippy::too_many_arguments,
    reason = "one shared insert over the core plus the four pub-field destinations and hooks"
)]
pub(super) fn insert_char_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    max_chars: Option<usize>,
    formatters: &[Md3TextFormatter],
    ch: char,
    now_ms: Option<u64>,
) -> bool {
    sync_core_from_fields_in(core, value, *cursor, *selection);
    sync_fields_from_core_in(core, value, cursor, selection);
    let before_value = value.clone();
    let replaced = selection.is_some();
    let (post_value, cursor_del) = selection_removed_in(value, *cursor, *selection);
    let mut candidate = String::with_capacity(post_value.len() + ch.len_utf8());
    candidate.push_str(&post_value[..cursor_del]);
    candidate.push(ch);
    candidate.push_str(&post_value[cursor_del..]);
    let raw_prefix = format!("{}{ch}", &post_value[..cursor_del]);
    let candidate = format_with(formatters, &candidate);
    let within_limit = max_chars.is_none_or(|max| grapheme_count(&candidate) <= max);
    if !within_limit {
        // T19: a reject at the limit keeps value and selection,
        // exactly like `TextEditCore::insert_str` — Flutter's
        // `LengthLimitingTextInputFormatter` returns the old value
        // unchanged at the maximum
        // (`services/text_formatter.dart:578-602`). The fields were
        // already synced from the core above, so returning here
        // leaves the widget state untouched.
        return false;
    }
    if candidate == post_value && !replaced {
        return false;
    }
    let prefix = format_with(formatters, &raw_prefix);
    let final_cursor_byte =
        truncate_graphemes(&candidate, grapheme_index_of_byte(&candidate, prefix.len())).len();
    if candidate == before_value {
        rebase_to_final_in(core, value, cursor, selection, candidate, final_cursor_byte);
        return true;
    }
    if replaced {
        core.delete_selection();
    } else {
        let mut buffer = [0_u8; 4];
        let text = ch.encode_utf8(&mut buffer);
        match now_ms {
            Some(now_ms) => {
                core.insert_str_at(text, None, now_ms);
            }
            None => {
                core.insert_str(text, None);
            }
        }
    }
    finish_structural_in(core, value, cursor, selection, candidate, final_cursor_byte);
    true
}

/// Shared string insert for both text states (paste / `IME` commit).
///
/// Line breaks are stripped for single-line input. When `allow_newlines` is
/// `true`, `\n` is kept and only `\r` is dropped. The inserted text is
/// truncated to the budget left after a selection replacement, then the
/// formatter pipeline and the grapheme limit run over the whole candidate.
///
/// Returns whether the value changed (a selection deletion alone
/// counts), recording one undo step exactly when the final value
/// differs from the before-value.
#[allow(
    clippy::too_many_arguments,
    reason = "one shared insert over the core plus the four pub-field destinations and hooks"
)]
pub(super) fn insert_str_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    max_chars: Option<usize>,
    formatters: &[Md3TextFormatter],
    text: &str,
    allow_newlines: bool,
    now_ms: Option<u64>,
) -> bool {
    sync_core_from_fields_in(core, value, *cursor, *selection);
    sync_fields_from_core_in(core, value, cursor, selection);
    let before_value = value.clone();
    let replaced = selection.is_some();
    let (post_value, cursor_del) = selection_removed_in(value, *cursor, *selection);
    let cleaned: String = if allow_newlines {
        // WP-5/T8: multiline fields keep `\n` (`\r` dropped).
        text.chars().filter(|ch| *ch != '\r').collect()
    } else {
        text.chars()
            .filter(|ch| !matches!(*ch, '\n' | '\r'))
            .collect()
    };
    if cleaned.is_empty() {
        if replaced {
            core.delete_selection();
            sync_fields_from_core_in(core, value, cursor, selection);
        }
        return replaced;
    }
    let available = max_chars.map_or(usize::MAX, |max| {
        max.saturating_sub(grapheme_count(&post_value))
    });
    let inserted = truncate_graphemes(&cleaned, available).to_owned();
    if inserted.is_empty() {
        // T19: no budget remains once the selection is credited —
        // keep value and selection (the core's reject-at-limit
        // policy shared with `insert_char_in` above).
        return false;
    }
    let mut intermediate = post_value.clone();
    intermediate.insert_str(cursor_del, &inserted);
    let raw_prefix = format!("{}{inserted}", &post_value[..cursor_del]);
    let mut final_value = format_with(formatters, &intermediate);
    if let Some(max) = max_chars {
        let truncated_len = truncate_graphemes(&final_value, max).len();
        final_value.truncate(truncated_len);
    }
    let prefix = format_with(formatters, &raw_prefix);
    let final_cursor_byte = truncate_graphemes(
        &final_value,
        grapheme_index_of_byte(&final_value, prefix.len()),
    )
    .len();
    let changed = final_value != post_value || replaced;
    if !changed {
        rebase_to_final_in(
            core,
            value,
            cursor,
            selection,
            final_value,
            final_cursor_byte,
        );
        return false;
    }
    if final_value == before_value {
        rebase_to_final_in(
            core,
            value,
            cursor,
            selection,
            final_value,
            final_cursor_byte,
        );
        return true;
    }
    if replaced {
        core.delete_selection();
    } else {
        match now_ms {
            Some(now_ms) => {
                core.insert_str_at(&inserted, None, now_ms);
            }
            None => {
                core.insert_str(&inserted, None);
            }
        }
    }
    finish_structural_in(
        core,
        value,
        cursor,
        selection,
        final_value,
        final_cursor_byte,
    );
    true
}

/// Shared backward/forward deletion for both text states.
///
/// With `reformat` (text field) the formatter pipeline and the
/// grapheme limit re-apply to the result; search passes empty
/// formatters and `reformat = false`. Returns `false` when nothing
/// was deleted (caret at the start/end without a selection).
#[allow(
    clippy::too_many_arguments,
    reason = "one shared delete over the core plus the four pub-field destinations and hooks"
)]
pub(super) fn delete_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    max_chars: Option<usize>,
    formatters: &[Md3TextFormatter],
    backward: bool,
    reformat: bool,
    now_ms: Option<u64>,
) -> bool {
    sync_core_from_fields_in(core, value, *cursor, *selection);
    sync_fields_from_core_in(core, value, cursor, selection);
    let before_value = value.clone();
    let (post_value, cursor_del) = if selection.is_some() {
        selection_removed_in(value, *cursor, *selection)
    } else if backward {
        if *cursor == 0 {
            return false;
        }
        let previous = prev_grapheme_boundary(value, *cursor);
        let mut post_value = value.clone();
        post_value.replace_range(previous..*cursor, "");
        (post_value, previous)
    } else {
        if *cursor >= value.len() {
            return false;
        }
        let next = next_grapheme_boundary(value, *cursor);
        let mut post_value = value.clone();
        post_value.replace_range(*cursor..next, "");
        (post_value, *cursor)
    };
    let final_value = if reformat {
        let mut formatted = format_with(formatters, &post_value);
        if let Some(max) = max_chars {
            let truncated_len = truncate_graphemes(&formatted, max).len();
            formatted.truncate(truncated_len);
        }
        formatted
    } else {
        post_value
    };
    let final_cursor_byte = truncate_graphemes(
        &final_value,
        grapheme_index_of_byte(&final_value, cursor_del),
    )
    .len();
    if final_value == before_value {
        rebase_to_final_in(
            core,
            value,
            cursor,
            selection,
            final_value,
            final_cursor_byte,
        );
    } else {
        match (backward, now_ms) {
            (true, Some(now_ms)) => {
                core.backspace_at(now_ms);
            }
            (true, None) => {
                core.backspace();
            }
            (false, Some(now_ms)) => {
                core.delete_forward_at(now_ms);
            }
            (false, None) => {
                core.delete_forward();
            }
        }
        finish_structural_in(
            core,
            value,
            cursor,
            selection,
            final_value,
            final_cursor_byte,
        );
    }
    true
}

/// Shared whole-value replacement for both text states: truncates
/// the incoming value to the grapheme limit and returns `false`
/// (changing nothing) when it equals the current value.
#[allow(
    clippy::too_many_arguments,
    reason = "one shared setter over the core plus the four pub-field destinations and hooks"
)]
pub(super) fn set_value_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    max_chars: Option<usize>,
    incoming: String,
) -> bool {
    let incoming = match max_chars {
        Some(max) => truncate_graphemes(&incoming, max).to_owned(),
        None => incoming,
    };
    if *value == incoming {
        return false;
    }
    sync_core_from_fields_in(core, value, *cursor, *selection);
    core.set_value(incoming);
    sync_fields_from_core_in(core, value, cursor, selection);
    true
}

/// Shared undo: syncs, delegates to the core, writes fields back.
pub(super) fn undo_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
) -> bool {
    sync_core_from_fields_in(core, value, *cursor, *selection);
    let changed = core.undo();
    sync_fields_from_core_in(core, value, cursor, selection);
    changed
}

/// Shared redo: syncs, delegates to the core, writes fields back.
pub(super) fn redo_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
) -> bool {
    sync_core_from_fields_in(core, value, *cursor, *selection);
    let changed = core.redo();
    sync_fields_from_core_in(core, value, cursor, selection);
    changed
}

/// Shared clear: syncs, delegates to the core, writes fields back.
/// Returns `true` when the value was non-empty.
pub(super) fn clear_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
) -> bool {
    sync_core_from_fields_in(core, value, *cursor, *selection);
    let changed = core.clear();
    sync_fields_from_core_in(core, value, cursor, selection);
    changed
}

/// Shared limit truncation for direct field writes: truncates the
/// value, re-snaps the cursor, drops an out-of-range selection, and
/// re-bases the core without recording an undo step.
pub(super) fn truncate_to_limit_in(
    core: &mut TextEditCore,
    value: &mut String,
    cursor: &mut usize,
    selection: &mut Option<(usize, usize)>,
    max_chars: Option<usize>,
) {
    let Some(max) = max_chars else {
        return;
    };
    if grapheme_count(value) <= max {
        return;
    }
    *value = truncate_graphemes(value, max).to_owned();
    *cursor = truncate_graphemes(value, grapheme_index_of_byte(value, *cursor)).len();
    if selection.is_some_and(|(start, end)| end > value.len() || start >= end) {
        *selection = None;
    }
    sync_core_from_fields_in(core, value, *cursor, *selection);
}

#[cfg(test)]
mod tests {
    use crate::components::text_inputs::Md3TextFieldState;
    use bevy::ecs::entity::Entity;

    const fn placeholder_entity() -> Entity {
        Entity::PLACEHOLDER
    }

    #[test]
    fn insertion_backspace_and_cursor_movement_respect_utf8() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        assert!(state.insert_char(entity, 'a').is_some());
        assert!(state.insert_char(entity, 'é').is_some());
        assert!(state.insert_char(entity, 'b').is_some());
        assert_eq!(state.value, "aéb");
        assert_eq!(state.cursor, 4);

        state.move_cursor_left();
        assert_eq!(state.cursor, 3);
        state.move_cursor_left();
        assert_eq!(state.cursor, 1);
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "éb");
        assert_eq!(state.cursor, 0);

        state.move_cursor_end();
        assert_eq!(state.cursor, 3);
        assert!(state.delete_forward(entity).is_none());

        state.set_cursor(1);
        assert_eq!(state.cursor, 0);
        assert_eq!(state.value, "éb");
    }

    #[test]
    fn max_chars_is_strictly_enforced() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        state.max_chars = Some(3);

        for ch in ['a', 'b', 'c'] {
            assert!(state.insert_char(entity, ch).is_some());
        }
        assert_eq!(state.value, "abc");
        assert!(state.is_at_limit());
        assert_eq!(state.remaining_chars(), Some(0));
        assert!(state.insert_char(entity, 'd').is_none());
        assert_eq!(state.value, "abc");

        assert!(state.insert_str(entity, "def").is_none());
        state.selection = Some((1, 3));
        assert!(state.insert_str(entity, "xy").is_some());
        assert_eq!(state.value, "axy");
        assert_eq!(state.cursor, 3);

        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "ax");
        assert!(!state.is_at_limit());
        assert_eq!(state.remaining_chars(), Some(1));
        assert_eq!(state.counter_text(), Some("2/3".to_owned()));
    }

    #[test]
    fn reject_at_limit_keeps_value_and_selection() {
        // T19 parity with the foundation core (see
        // `reject_at_full_budget_keeps_value_and_selection` in
        // `bevy_ui_foundation::text_edit`): Flutter's
        // `LengthLimitingTextInputFormatter` returns the old value
        // unchanged when already at the maximum
        // (`services/text_formatter.dart:578-602`), instead of
        // deleting the selection and rejecting the insert.
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("abcd");
        state.max_chars = Some(3);
        state.set_selection(3, 4);
        assert_eq!(state.selected_text(), Some("d"));
        assert!(
            state.insert_char(entity, 'x').is_none(),
            "the over-limit candidate is rejected whole"
        );
        assert_eq!(state.value, "abcd");
        assert_eq!(
            state.selection,
            Some((3, 4)),
            "the selection survives the reject"
        );
        assert!(
            state.insert_str(entity, "xy").is_none(),
            "no budget remains after crediting the selection"
        );
        assert_eq!(state.value, "abcd");
        assert_eq!(state.selection, Some((3, 4)));
        assert!(!state.can_undo(), "a reject records no history");
    }

    #[test]
    fn grapheme_accessors_translate_the_byte_pub_fields() {
        // The pub fields stay byte offsets (the writable adapter
        // surface); the grapheme accessors expose the backing
        // core's cluster coordinates, counting the combining
        // sequence `e` + U+0301 as one cluster.
        let mut state = Md3TextFieldState::with_value("e\u{301}x");
        assert_eq!(state.cursor_grapheme(), 2, "caret byte 4 is cluster 2");
        state.set_selection(3, 4);
        assert_eq!(state.selection, Some((3, 4)));
        assert_eq!(
            state.selection_grapheme_range(),
            Some((1, 2)),
            "bytes 3..4 cover the second cluster only"
        );
        assert_eq!(state.cursor_grapheme(), 2);
        // Direct pub writes are read from the fields, not the
        // not-yet-synced core.
        state.cursor = 0;
        state.selection = None;
        assert_eq!(state.cursor_grapheme(), 0);
        assert_eq!(state.selection_grapheme_range(), None);
    }

    #[test]
    fn selection_replacement_and_selected_text() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("hello");
        state.set_selection(1, 4);
        assert_eq!(state.selection, Some((1, 4)));
        assert_eq!(state.selected_text(), Some("ell"));
        assert_eq!(state.cursor, 4);
        assert!(state.insert_char(entity, 'a').is_some());
        assert_eq!(state.value, "hao");
        assert_eq!(state.cursor, 2);

        state.select_all();
        assert_eq!(state.selection, Some((0, 3)));
        assert_eq!(state.selected_text(), Some("hao"));
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "");
        assert_eq!(state.cursor, 0);

        assert!(state.set_value(entity, "document").is_some());
        state.set_selection(0, 4);
        state.move_cursor_left();
        assert_eq!(state.selection, None);
        assert_eq!(state.cursor, 0);
    }

    #[test]
    fn ime_preedit_is_separate_until_committed() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        assert!(state.insert_char(entity, 'a').is_some());
        state.set_ime_preedit("に");
        assert!(state.is_composing());
        assert_eq!(state.value, "a");
        assert_eq!(state.display_text(), "aに");

        assert!(state.commit_ime(entity, "に").is_some());
        assert_eq!(state.value, "aに");
        assert!(!state.is_composing());
        assert!(!state.is_error());

        state.max_chars = Some(3);
        assert!(state.commit_ime(entity, "xxxx").is_some());
        assert_eq!(state.value, "aにx");
        assert!(state.commit_ime(entity, "y").is_none());
    }

    /// MAT-04: `expands` makes the field multiline and unbounded
    /// regardless of the stored `usize` bounds (Flutter
    /// `editable_text.dart:956-957,1375`); defaults stay single-line.
    #[test]
    fn expands_field_is_multiline_and_unbounded() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        assert!(!state.expands);
        assert!(!state.effective_multiline());
        assert_eq!(state.visible_line_bounds(), (1, 1));

        state.expands = true;
        assert!(state.effective_multiline());
        assert!(state.enter_inserts_newline());
        assert_eq!(state.visible_line_bounds(), (1, usize::MAX));
        assert!(state.insert_char(entity, '\n').is_some());
        assert_eq!(state.value, "\n");
        assert_eq!(state.visible_line_count(), 2);

        // min/max growth clamp on a bounded field.
        let mut bounded = Md3TextFieldState::with_value("a\nb\nc\nd\ne");
        bounded.min_lines = 2;
        bounded.max_lines = 4;
        assert_eq!(bounded.visible_line_count(), 4);
        bounded.value = "a".to_owned();
        assert_eq!(bounded.visible_line_count(), 2);
    }

    /// MAT-05 reveal lifecycle (Flutter `_kObscureShowLatestCharCursorTicks`
    /// = 3 ticks of 500 ms, `editable_text.dart:115,3763-3773,4932-4940`):
    /// a focused single-grapheme user insert reveals the grapheme at
    /// the pre-edit caret in `display_text` only; three 500 ms ticks
    /// expire it; deletes, multi-grapheme inserts, programmatic
    /// writes, and unfocused edits never reveal.
    #[test]
    fn obscured_latest_char_reveal_lifecycle() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("secret");
        state.obscure_text = true;
        state.focused = true;
        state.cursor = state.value.len();
        assert_eq!(state.display_text(), "••••••");

        assert!(state.insert_char(entity, 't').is_some());
        assert_eq!(state.value, "secrett");
        assert_eq!(
            state.display_text(),
            "••••••t",
            "the just-typed grapheme echoes"
        );
        assert!(!state.advance_obscure_reveal(0.5));
        assert_eq!(state.display_text(), "••••••t", "tick 1 of 3");
        assert!(!state.advance_obscure_reveal(0.5));
        assert_eq!(state.display_text(), "••••••t", "tick 2 of 3");
        assert!(state.advance_obscure_reveal(0.5), "tick 3 expires it");
        assert_eq!(state.display_text(), "•••••••");

        // Mid-field insert reveals the inserted grapheme, not the last.
        state.set_cursor(2);
        assert!(state.insert_char(entity, 'x').is_some());
        assert_eq!(state.value, "sexcrett");
        assert_eq!(state.display_text(), "••x•••••");

        // A delete clears the pending reveal.
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.display_text(), "•••••••");

        // A multi-grapheme insert never reveals.
        assert!(state.insert_str(entity, "yz").is_some());
        assert_eq!(state.display_text(), "•••••••••");

        // Programmatic writes never reveal (and clear a pending one).
        state.set_cursor(state.value.len());
        assert!(state.insert_char(entity, 'q').is_some());
        assert_eq!(state.display_text(), "•••••••••q");
        assert!(state.set_value(entity, "abc").is_some());
        assert_eq!(state.display_text(), "•••");

        // Unfocused edits never arm the reveal.
        state.focused = false;
        state.set_cursor(state.value.len());
        assert!(state.insert_char(entity, 'z').is_some());
        assert_eq!(state.display_text(), "••••");
    }

    #[test]
    fn undo_and_redo_restore_value_cursor_and_selection() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        assert!(!state.can_undo());
        assert!(state.insert_str(entity, "hello").is_some());
        assert!(state.can_undo());
        state.set_selection(0, 5);
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "");

        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "hello");
        assert_eq!(state.selection, Some((0, 5)));
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "");
        assert!(state.undo(entity).is_none());

        assert!(state.redo(entity).is_some());
        assert_eq!(state.value, "hello");
        state.move_cursor_end();
        assert!(state.insert_char(entity, '!').is_some());
        assert!(!state.can_redo(), "a fresh edit clears the redo stack");
        assert_eq!(state.value, "hello!");
    }

    #[test]
    fn undo_survives_external_pub_field_write() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::with_value("ab");
        assert!(state.insert_char(entity, 'c').is_some());
        assert!(state.insert_char(entity, 'd').is_some());
        assert_eq!(state.value, "abcd");

        // Direct pub writes diverge the fields from the persistent
        // core: the next mutator re-bases the core onto them while
        // preserving the recorded history.
        state.value = "e\u{301}x".to_owned();
        state.cursor = state.value.len();
        state.selection = Some((0, 4));
        assert!(state.can_undo(), "history survives diverged fields");

        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "");
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "e\u{301}x");
        assert_eq!(state.selection, Some((0, 4)));
        assert_eq!(state.cursor, 4);
        assert!(
            state.undo(entity).is_some(),
            "the snapshot recorded before the grouped `c`/`d` typing burst is still there"
        );
        assert_eq!(state.value, "ab");
        assert_eq!(state.cursor, 2);
        assert_eq!(state.selection, None);
    }

    #[test]
    fn cursor_movement_and_deletion_use_grapheme_clusters() {
        let entity = placeholder_entity();
        // `a` + family emoji (one ZWJ cluster) + `b`.
        let mut state = Md3TextFieldState::with_value("a👨‍👩‍👦b");
        let family_end = state.value.len() - 1;
        assert_eq!(state.char_count(), 3);

        state.move_cursor_left();
        assert_eq!(state.cursor, family_end);
        state.move_cursor_left();
        assert_eq!(state.cursor, 1, "the whole ZWJ sequence is one step");
        state.move_cursor_right();
        assert_eq!(state.cursor, family_end);
        state.move_cursor_right();
        assert_eq!(state.cursor, state.value.len());

        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "a👨‍👩‍👦");
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "a");
        assert_eq!(state.cursor, 1);

        // A regional-indicator flag pair and a combining sequence are each
        // one cluster for movement, counting, and deletion.
        assert!(state.insert_str(entity, "🇫🇷e\u{301}").is_some());
        assert_eq!(state.char_count(), 3);
        state.move_cursor_left();
        assert_eq!(state.cursor, "a🇫🇷".len());
        assert!(
            state.backspace(entity).is_some(),
            "deletes the flag cluster"
        );
        assert_eq!(state.value, "ae\u{301}");
        state.move_cursor_end();
        assert!(
            state.backspace(entity).is_some(),
            "deletes the combining cluster"
        );
        assert_eq!(state.value, "a");
        assert!(state.delete_forward(entity).is_none());
        state.move_cursor_home();
        assert!(state.delete_forward(entity).is_some());
        assert_eq!(state.value, "");
        assert!(state.backspace(entity).is_none());
        assert!(state.insert_str(entity, "🇫🇷").is_some());
        assert!(
            state.backspace(entity).is_some(),
            "deletes the whole flag pair"
        );
        assert_eq!(state.value, "");

        // Extending the selection also steps by cluster.
        let mut state = Md3TextFieldState::with_value("a🇫🇷b");
        state.move_cursor_left();
        state.extend_selection_left();
        assert_eq!(state.selected_text(), Some("🇫🇷"));
    }

    #[test]
    fn grapheme_limit_and_cursor_snapping_cover_combining_marks() {
        let entity = placeholder_entity();
        let mut state = Md3TextFieldState::new();
        state.set_max_chars(Some(2));
        assert!(state.insert_str(entity, "👨‍👩‍👦ab").is_some());
        assert_eq!(state.value, "👨‍👩‍👦a");
        assert_eq!(state.char_count(), 2);
        assert_eq!(state.counter_text(), Some("2/2".to_owned()));
        assert!(state.insert_str(entity, "e\u{301}").is_none());

        // Interior offsets snap down to the containing cluster's start.
        let mut state = Md3TextFieldState::with_value("e\u{301}x");
        state.set_cursor(1);
        assert_eq!(state.cursor, 0, "between base and combining mark");
        state.set_cursor(2);
        assert_eq!(state.cursor, 0, "inside the combining mark's bytes");
        state.set_cursor(3);
        assert_eq!(state.cursor, 3, "the cluster end is a boundary");
        state.set_selection(1, 6);
        assert_eq!(state.selection, Some((0, 4)));
        assert_eq!(state.selected_text(), Some("e\u{301}x"));
    }

    #[test]
    fn word_movement_matches_ascii_editor_semantics() {
        let mut state = Md3TextFieldState::with_value("foo bar baz");
        assert_eq!(state.cursor, 11);
        state.move_cursor_word_left();
        assert_eq!(state.cursor, 8);
        state.move_cursor_word_left();
        assert_eq!(state.cursor, 4);
        state.move_cursor_word_left();
        assert_eq!(state.cursor, 0);
        state.move_cursor_word_left();
        assert_eq!(state.cursor, 0);
        state.move_cursor_word_right();
        assert_eq!(state.cursor, 3);
        state.move_cursor_word_right();
        assert_eq!(state.cursor, 7);
        state.move_cursor_word_right();
        assert_eq!(state.cursor, 11);
        state.move_cursor_word_right();
        assert_eq!(state.cursor, 11);

        state.set_cursor(11);
        state.extend_selection_word_left();
        assert_eq!(state.selected_text(), Some("baz"));
        state.extend_selection_word_left();
        assert_eq!(state.selected_text(), Some("bar baz"));
    }
}
