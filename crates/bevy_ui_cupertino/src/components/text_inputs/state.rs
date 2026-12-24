//! Editable state of the Cupertino text field and search field.
//!
//! Also holds the enums and semantic events the field exchanges with the
//! selection toolbar, the keyboard engine, and the IME.

use super::toolbar_lifecycle::CupertinoTextSelectionFormFactor;
use super::{
    CARET_BLINK_CYCLE_SECS, Component, CupertinoIcon, Entity, EntityEvent,
    TEXT_FIELD_LINE_HEIGHT_FACTOR, TEXT_FIELD_MIN_HEIGHT_DP, TEXT_FIELD_PADDING_DP, f32_to_u32,
    ios_caret_opacity_at, u32_to_f32,
};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::theme::CupertinoTextDirection;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::text::{grapheme_count, truncate_graphemes};
use bevy_ui_foundation::text_edit::filter::{
    apply_text_capitalization, apply_text_formatters_to_insert, apply_text_formatters_to_value,
};
use bevy_ui_foundation::text_edit::{
    ComposingRange, FormattedTextValue, TextCapitalization, TextEditCore, TextInputFormatter,
};
use bevy_ui_foundation::{
    TextSelectionPolicy, apply_smart_punctuation, clear_ime_preedit_mirror,
    ime_mirror_composing_range, set_ime_preedit_mirror,
};

// ---------------------------------------------------------------------------
// Overlay visibility
// ---------------------------------------------------------------------------

/// Visibility of a text-field overlay (clear button, prefix, suffix).
///
/// Mirrors Flutter's `OverlayVisibilityMode` (`text_field.dart`). "Editing"
/// means the text entry is non-empty, not that the field owns keyboard focus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoOverlayVisibilityMode {
    /// The overlay never appears.
    #[default]
    Never,
    /// The overlay appears only while the text entry is not empty.
    WhileEditing,
    /// The overlay appears only while the text entry is empty.
    NotEditing,
    /// The overlay always appears.
    Always,
}

impl CupertinoOverlayVisibilityMode {
    /// Every mode in stable declaration order.
    pub const ALL: [Self; 4] = [
        Self::Never,
        Self::WhileEditing,
        Self::NotEditing,
        Self::Always,
    ];

    /// Resolves whether an overlay is visible for a text entry.
    #[must_use]
    pub const fn is_visible(self, has_text: bool) -> bool {
        match self {
            Self::Never => false,
            Self::WhileEditing => has_text,
            Self::NotEditing => !has_text,
            Self::Always => true,
        }
    }

    /// Stable semantic name (`"never"`, `"while_editing"`, ...).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::WhileEditing => "while_editing",
            Self::NotEditing => "not_editing",
            Self::Always => "always",
        }
    }
}

/// Clear-button visibility of a text field.
///
/// Alias of [`CupertinoOverlayVisibilityMode`]: Flutter uses one enum for the
/// clear button and for prefix/suffix overlays.
pub type CupertinoClearButtonMode = CupertinoOverlayVisibilityMode;

/// Horizontal alignment of edited and placeholder text, mirroring Flutter's
/// `TextAlign` (`text_field.dart`, C59).
///
/// Alias of the foundation's [`bevy_ui_foundation::UiTextAlign`]:
/// `Start`/`End` are logical (resolved against the field's direction),
/// `Left`/`Right` physical.
pub type CupertinoTextAlign = bevy_ui_foundation::UiTextAlign;

/// Capitalization applied to inserted text, mirroring Flutter's
/// `TextCapitalization` (`services/text_input.dart:489-510`).
///
/// Alias of the foundation's [`TextCapitalization`].
pub type CupertinoTextCapitalization = TextCapitalization;

/// Soft-keyboard type a host should present for a text field.
///
/// Mirrors the commonly used subset of Flutter's `TextInputType`
/// (`text_field.dart`, C59). Bevy has no platform keyboard-type API, so this is a
/// stored host hint: the keyboard/IME paths read it (see
/// [`CupertinoTextFieldState::keyboard_type`]) and hosts with a native IME map it
/// onto their platform configuration.
///
/// [`Self::Multiline`] is the only variant whose Enter key inserts a newline by
/// itself; the field's own line limits still decide whether newlines are accepted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoKeyboardType {
    /// Plain single-line text (the default).
    #[default]
    Text,
    /// Multiline text: Enter inserts a newline instead of submitting.
    Multiline,
    /// Numeric keypad entry.
    Number,
    /// Telephone keypad entry.
    Phone,
    /// Date/time-style entry.
    Datetime,
    /// Email-address entry.
    EmailAddress,
    /// URL entry.
    Url,
    /// Visible-password entry (text shown while typing, single line).
    VisiblePassword,
    /// No software keyboard (hardware/switch input only).
    None,
}

impl CupertinoKeyboardType {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 9] = [
        Self::Text,
        Self::Multiline,
        Self::Number,
        Self::Phone,
        Self::Datetime,
        Self::EmailAddress,
        Self::Url,
        Self::VisiblePassword,
        Self::None,
    ];

    /// Stable semantic name (`"text"`, `"multiline"`, ...).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Multiline => "multiline",
            Self::Number => "number",
            Self::Phone => "phone",
            Self::Datetime => "datetime",
            Self::EmailAddress => "email_address",
            Self::Url => "url",
            Self::VisiblePassword => "visible_password",
            Self::None => "none",
        }
    }

    /// Whether this keyboard type presents a newline (Return) key on
    /// mobile keyboards (Flutter's `TextInputType.multiline`).
    #[must_use]
    pub const fn is_multiline(self) -> bool {
        matches!(self, Self::Multiline)
    }
}

// ---------------------------------------------------------------------------
// Semantic events
// ---------------------------------------------------------------------------

/// Emitted whenever the text of a Cupertino text input changes.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoTextChanged {
    /// The text input entity.
    pub entity: Entity,
    /// The complete text value after the edit.
    pub text: String,
}

/// Emitted when the user submits a Cupertino text input (`Enter`).
///
/// Carries the submitted text, mirroring Flutter's
/// `onSubmitted(String)` (`cupertino/text_field.dart:687-694`,
/// `editable_text.dart:4019-4026` — invoked with `_value.text` after
/// `onEditingComplete`). WP-14/C52 added the payload; the former
/// entity-only event is gone.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CupertinoSubmitted {
    /// The text input entity.
    pub entity: Entity,
    /// The complete text value at submission.
    pub value: String,
}

/// Emitted when editing completes on a Cupertino text input, before
/// [`CupertinoSubmitted`].
///
/// Flutter's `onEditingComplete` (`cupertino/text_field.dart:684-685`,
/// `editable_text.dart:1492-1510,3977-3992`): the completion hook
/// fires first, then the submitted callback. A `VoidCallback` in
/// Flutter, so it carries no payload beyond the entity; hosts that
/// need the text observe [`CupertinoSubmitted`] or the state.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CupertinoEditingComplete {
    /// The text input entity.
    pub entity: Entity,
}

/// Emitted when the pointer presses outside a focused Cupertino text input.
///
/// Flutter's `onTapOutside` (`cupertino/text_field.dart:696-697`,
/// `editable_text.dart:1575-1617,5723-5727`): the tap-region callback receives
/// the pointer-down event.
///
/// This crate emits the notification only — it never unfocuses on its own
/// (Flutter's default unfocus lives in its tap-region plumbing); a host observer
/// that wants the default clears `InputFocus` itself.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CupertinoTapOutside {
    /// The text input entity that lost the press.
    pub entity: Entity,
}

/// What the IME action button (`Enter`) does in a Cupertino text field.
///
/// Mirrors the commonly used subset of Flutter's `TextInputAction`
/// (`services/text_input.dart:333-482`). The default ([`Self::Submit`]) preserves
/// the crate's historical behaviour and Flutter's unset-action inference
/// (`editable_text.dart:5440-5444`: `done` single-line, `newline` multiline):
/// single-line fields submit, multiline fields insert the break.
///
/// Explicit `Done`/`Go`/`Search`/`Send` always finalise (editing-complete, then
/// submitted with the value, `editable_text.dart:4019-4026`); `Next`/`Previous`
/// additionally traverse `InputFocus` over the `TabIndex` stops first
/// (`editable_text.dart:4011-4014`).
///
/// Focus is never dropped by finalising (Flutter's default unfocus is not
/// reproduced): hosts observe [`CupertinoEditingComplete`] and move focus
/// themselves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoTextInputAction {
    /// Historical default: submit on single-line fields, insert a
    /// newline on multiline fields.
    #[default]
    Submit,
    /// Finalise on Enter (Flutter `TextInputAction.done`).
    Done,
    /// Move focus to the next tab stop, then finalise (submit).
    Next,
    /// Move focus to the previous tab stop, then finalise (submit).
    Previous,
    /// Insert a line break on Enter (multiline fields). On a
    /// single-line field the break is dropped by the sanitiser and
    /// Enter finalises instead (Flutter `performAction` newline
    /// case, `editable_text.dart:3803-3809`).
    Newline,
    /// Search button (Flutter `TextInputAction.search`; the search
    /// field's fixed action, `search_field.dart:588`).
    Search,
    /// Go button (Flutter `TextInputAction.go`): finalises like `Done`.
    Go,
    /// Send button (Flutter `TextInputAction.send`): finalises like `Done`.
    Send,
}

impl CupertinoTextInputAction {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 8] = [
        Self::Submit,
        Self::Done,
        Self::Next,
        Self::Previous,
        Self::Newline,
        Self::Search,
        Self::Go,
        Self::Send,
    ];

    /// Stable semantic name (`"submit"`, `"done"`, `"next"`, ...).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Submit => "submit",
            Self::Done => "done",
            Self::Next => "next",
            Self::Previous => "previous",
            Self::Newline => "newline",
            Self::Search => "search",
            Self::Go => "go",
            Self::Send => "send",
        }
    }

    /// Traversal direction for `Next`/`Previous` (`Some(true)` =
    /// forward), `None` for non-traversing actions.
    #[must_use]
    pub const fn traverses(self) -> Option<bool> {
        match self {
            Self::Next => Some(true),
            Self::Previous => Some(false),
            _ => None,
        }
    }

    /// Whether Enter finalises (editing-complete + submitted)
    /// instead of inserting a break.
    #[must_use]
    pub const fn finalises_on_enter(self, multi_line: bool) -> bool {
        match self {
            Self::Submit | Self::Newline => !multi_line,
            Self::Next | Self::Previous | Self::Done | Self::Go | Self::Search | Self::Send => true,
        }
    }
}

/// Emitted when a search field's suffix (clear) icon is tapped while its
/// [`CupertinoTextFieldState::suffix_tap_clears_text`] is `false`.
///
/// This is the ECS-native stand-in for Flutter's custom `onSuffixTap`
/// (`search_field.dart:259-273,554`): components never store closures, so
/// a host that sets the custom tap behaviour observes this event on the
/// search-field root instead of the default clear.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoSearchSuffixTapped {
    /// The search field entity.
    pub entity: Entity,
}

/// One action offered by a [`crate::components::text_inputs::CupertinoTextSelectionToolbar`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoTextSelectionActionKind {
    /// Remove the selection and put it on the clipboard.
    #[default]
    Cut,
    /// Copy the selection to the clipboard.
    Copy,
    /// Insert the clipboard at the caret.
    Paste,
    /// Select the whole text.
    SelectAll,
    /// Undo the last edit (opt-in; not part of the default toolbar set).
    Undo,
    /// Redo the last undone edit (opt-in).
    Redo,
}

impl CupertinoTextSelectionActionKind {
    /// The default toolbar actions in toolbar order.
    ///
    /// [`Self::Undo`]/[`Self::Redo`] exist for hosts that build a custom
    /// action list (`CupertinoTextSelectionToolbar::actions`); the
    /// stock four-button bar is unchanged.
    pub const ALL: [Self; 4] = [Self::Cut, Self::Copy, Self::Paste, Self::SelectAll];

    /// Button label (`"Cut"`, `"Copy"`, `"Paste"`, `"Select All"`,
    /// `"Undo"`, `"Redo"`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::SelectAll => "Select All",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
        }
    }

    /// Whether the central selection policy allows this action for the field.
    ///
    /// Found-text-input WP-3/T24 mirrors Flutter's default `ToolbarOptions`
    /// matrix (`editable_text.dart:960-981`). Undo/Redo are edits, so they follow
    /// the paste gate (`!read_only && !disabled`).
    ///
    /// Policy checks are flag-level: copy/cut additionally need a non-empty
    /// selection at activation time, which the keyboard helpers enforce.
    #[must_use]
    pub const fn allowed_by(self, policy: TextSelectionPolicy) -> bool {
        match self {
            Self::Cut => policy.can_cut,
            Self::Copy => policy.can_copy,
            Self::Paste | Self::Undo | Self::Redo => policy.can_paste,
            Self::SelectAll => policy.can_select_all,
        }
    }

    /// Matching `CupertinoIcons` glyph.
    #[must_use]
    pub const fn icon(self) -> CupertinoIcon {
        match self {
            Self::Cut => CupertinoIcon::Cut,
            Self::Copy => CupertinoIcon::Copy,
            Self::Paste => CupertinoIcon::Paste,
            Self::SelectAll => CupertinoIcon::Select,
            Self::Undo => CupertinoIcon::Undo,
            Self::Redo => CupertinoIcon::Redo,
        }
    }
}

/// Group-local event emitted when a toolbar action is activated.
///
/// The event target is the toolbar, not the individual button, so a host
/// observes one entity for the whole group.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoTextSelectionAction {
    /// The toolbar entity.
    pub entity: Entity,
    /// The activated action.
    pub action: CupertinoTextSelectionActionKind,
}

// ---------------------------------------------------------------------------
// Text field state
// ---------------------------------------------------------------------------

/// Editable state of a Cupertino text field or search field.
///
/// The value is UTF-8 and the caret ([`Self::cursor`]) is a grapheme-cluster
/// index, so edits never split a cluster: flag sequences, ZWJ emoji, and
/// combining-mark sequences are inserted, moved over, and deleted whole.
///
/// The caret is the moving focus end of a selection: when
/// [`Self::selection_anchor`] is set, the selection spans the anchor and the
/// caret (see [`Self::selection_range`]), and extending moves only the caret so
/// the selection can shrink back across the anchor.
///
/// [`Self::preedit`] holds IME composition text separately from the committed
/// value until a commit inserts it.
///
/// Mutating methods return the [`CupertinoTextChanged`] payload to trigger on
/// the widget entity. They refuse (return `None`) while the field is
/// [`Self::read_only`] or [`Self::disabled`], mirroring Flutter's `EditableText`
/// contract; [`Self::set_value`] is the programmatic controller write and
/// bypasses both flags.
///
/// With Bevy's native pipeline installed (`TextPlugin` + `TextInputPlugin`,
/// WP-11/A-03) this state is the *projection* of the native `EditableText`
/// editor. It is the crate equivalent of Flutter's `TextEditingController`
/// (`widgets/editable_text.dart:231`, which owns the value the widget edits
/// through).
///
/// Native edits pull into these fields (`super::native_projection`) and
/// programmatic writes here push into the native buffer. Without the native
/// pipeline the state machine itself is the editor (the headless fallback
/// engine in `super::keyboard`).
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity field state; flags track independent editing behaviours"
)]
pub struct CupertinoTextFieldState {
    /// Current text value.
    pub value: String,
    /// Hint shown while [`Self::value`] is empty.
    pub placeholder: String,
    /// Leading overlay text (for example an icon glyph).
    pub prefix: String,
    /// Trailing overlay text shown before the clear button.
    pub suffix: String,
    /// When the clear button appears.
    pub clear_button_mode: CupertinoOverlayVisibilityMode,
    /// When the leading overlay ([`Self::prefix`]) appears
    /// (Flutter `prefixMode`, default `always`).
    pub prefix_mode: CupertinoOverlayVisibilityMode,
    /// When the trailing overlay ([`Self::suffix`]) appears
    /// (Flutter `suffixMode`, default `always`). A visible suffix wins
    /// over the clear button; the clear button is the fallback only when
    /// no suffix is showing (`text_field.dart:1383-1391`, C59).
    pub suffix_mode: CupertinoOverlayVisibilityMode,
    /// Maximum number of rendered lines, or `None` for unlimited
    /// (Flutter `maxLines`, default `Some(1)`). Anything other than
    /// `Some(1)` (or [`Self::expands`]) makes the field multiline; see
    /// [`Self::is_multi_line`].
    pub max_lines: Option<usize>,
    /// Minimum number of lines the surface reserves height for
    /// (Flutter `minLines`, default `None` = one line). Debug-asserted
    /// to be `<= max_lines` when the builder sets both.
    pub min_lines: Option<usize>,
    /// Whether the field expands to fill its parent's height
    /// (Flutter `expands`, default `false`); an expanding field accepts
    /// newlines like a multiline one.
    pub expands: bool,
    /// Horizontal alignment of the value and placeholder text
    /// (Flutter `textAlign`, default `start`).
    pub text_align: CupertinoTextAlign,
    /// Explicit writing direction for the text, or `None` to inherit the
    /// theme's direction (Flutter `textDirection`).
    pub text_direction: Option<CupertinoTextDirection>,
    /// Whether Left/Right arrow intents swap under RTL (visual arrows;
    /// WP-27-1/TXT-06).
    ///
    /// Default `false`: Flutter's intents are *logical* — `ArrowLeft` always
    /// moves to the previous logical character, even in RTL (where that paints
    /// rightward). The keyboard dispatch only honours this host flag when a host
    /// explicitly opts into the legacy visual swap.
    pub visual_arrow_swap: bool,
    /// Stored soft-keyboard hint for the host IME (Flutter `keyboardType`,
    /// default `text`); see [`CupertinoKeyboardType`] and
    /// [`Self::resolved_keyboard_type`].
    ///
    /// Host-IME no-op in this crate (WP-14/C52 honest-docs pass): Bevy exposes no
    /// keyboard-type switch, so the flag only documents intent for a host that
    /// maps it onto its platform IME; the crate's own Enter dispatch keys off
    /// [`Self::is_multi_line`].
    pub keyboard_type: CupertinoKeyboardType,
    /// Whether the field requests input focus when spawned (Flutter
    /// `autofocus`); the visual sync honours the request once.
    pub autofocus: bool,
    /// Whether the caret is shown, or `None` for Flutter's default
    /// (shown unless the field is read-only).
    pub show_cursor: Option<bool>,
    /// Grapheme rendered once per cluster by a secure field
    /// (Flutter `obscuringCharacter`, default `•`).
    pub obscuring_character: char,
    /// Whether typed/pasted `--` becomes an en-dash and `---` an em-dash
    /// (Flutter `smartDashesType.enabled`, default `true`; read through
    /// [`Self::smart_dashes_enabled`], which forces it off on secure
    /// fields).
    pub smart_dashes: bool,
    /// Whether straight quotes are curled on insert (Flutter
    /// `smartQuotesType.enabled`, default `true`; read through
    /// [`Self::smart_quotes_enabled`], forced off on secure fields).
    pub smart_quotes: bool,
    /// Padding (logical px, all sides) kept around the caret when a
    /// single-line field scrolls it into view (Flutter
    /// `scrollPadding`, default `20`).
    ///
    /// Wired since WP-5 (C54): the horizontal caret-reveal pass in
    /// `super::text_field_scroll` inflates the caret rect by this
    /// amount on both sides before minimally scrolling, mirroring
    /// `EditableText.showCaretOnScreen`
    /// (`widgets/editable_text.dart:4644-4690`). Multiline fields do
    /// not scroll, so the value has no effect there.
    pub scroll_padding_dp: f32,
    /// Explicit caret colour, or `None` for the theme primary colour
    /// (Flutter `cursorColor`).
    pub cursor_color: Option<CupertinoDynamicColor>,
    /// Caret corner radius in logical pixels (Flutter `cursorRadius`,
    /// default `2`); painted on the caret node.
    pub cursor_radius_dp: f32,
    /// Explicit caret height in logical pixels, or `None` for the text
    /// line height (Flutter `cursorHeight`).
    pub cursor_height_dp: Option<f32>,
    /// Caret width in logical pixels (Flutter `cursorWidth`, default `2`).
    pub cursor_width_dp: f32,
    /// Minimum surface height in logical pixels beyond the content
    /// height (builder `min_height`, default
    /// [`TEXT_FIELD_MIN_HEIGHT_DP`] = `0`; C57 removed the invented
    /// 34 dp floor).
    pub min_height_dp: f32,
    /// Whether activating the suffix (clear) button clears the text
    /// (search fields only; default `true`). When `false` the activation
    /// emits `CupertinoSearchSuffixTapped` instead, mirroring Flutter's
    /// custom `onSuffixTap` replacing the default clear
    /// (`search_field.dart:554`).
    pub suffix_tap_clears_text: bool,
    /// Whether user edits are blocked while focus and selection stay available.
    pub read_only: bool,
    /// Whether the field rejects all interaction and emits no events.
    pub disabled: bool,
    /// Whether the field currently owns [`bevy::input_focus::InputFocus`].
    pub focused: bool,
    /// Whether the value renders as bullets.
    pub secure: bool,
    /// Current validation error message, if any.
    ///
    /// Found-text-input WP-26-3/TXT-09: the form-row sync writes the row's
    /// validated error here, and the accessibility sync publishes it as the
    /// node's `invalid` state at runtime. A plain field never validates itself,
    /// so this stays `None` unless a host or a
    /// [`super::CupertinoTextFormFieldRow`] sets it. Mirrors the Md3 field's
    /// `error_text` carriage.
    pub error: Option<String>,
    /// Whether the host IME may autocorrect (default `true`).
    ///
    /// A host-IME policy flag (Bevy `Ime` carries no toggle) read via
    /// [`Self::autocorrect_enabled`]; a [`Self::secure`] field never autocorrects
    /// whatever this says.
    ///
    /// Host-IME no-op in this crate (WP-14/C52): the crate has no dictionary, so
    /// nothing here autocorrects — the flag is stored for a host IME that reads
    /// it.
    pub autocorrect: bool,
    /// Whether dictation input is accepted (default `true`); host-IME
    /// policy via [`Self::dictation_enabled`]. Host-IME no-op in this
    /// crate (WP-14/C52), stored for a host IME that reads it.
    pub dictation: bool,
    /// Formatter chain applied to every user edit.
    ///
    /// Mirrors Flutter's `inputFormatters`
    /// (`cupertino/text_field.dart:280,702-703`): applied in order, before
    /// insert, in both the headless engine and the native pull (WP-14/C52; see
    /// the foundation `text_edit::filter` module).
    ///
    /// Programmatic [`Self::set_value`] writes bypass the chain, as in Flutter
    /// (`TextEditingController.value=` is not formatted).
    pub formatters: Vec<TextInputFormatter>,
    /// Capitalization applied to inserted text (Flutter
    /// `textCapitalization`, `cupertino/text_field.dart:250,578`;
    /// WP-14/F7): `None` by default, transformed on insert in both
    /// paths, never on [`Self::set_value`].
    pub text_capitalization: CupertinoTextCapitalization,
    /// What Enter does (Flutter `textInputAction`,
    /// `cupertino/text_field.dart:249,576`; WP-14/C52). The default
    /// preserves the historical dispatch (WP-5/C59): a single-line
    /// field submits and a multiline field inserts the break.
    pub text_input_action: CupertinoTextInputAction,
    /// Whether gaining focus selects the whole value (Flutter
    /// `selectAllOnFocus`, `cupertino/text_field.dart:293,757-758`;
    /// WP-14/F7). Applied by the visual sync on the focus edge.
    pub select_all_on_focus: bool,
    /// Explicit surface background, or `None` for the default
    /// decoration (Flutter `decoration` colour; re-audit C-13).
    pub background_color: Option<CupertinoDynamicColor>,
    /// Explicit surface border colour, or `None` for
    /// `TEXT_FIELD_BORDER_COLOR` (re-audit C-13).
    pub border_color: Option<CupertinoDynamicColor>,
    /// Caret (selection focus) position as a grapheme-cluster index into
    /// [`Self::value`]: `0` is before the first cluster and
    /// [`Self::grapheme_len`] is at the end. While a selection is being
    /// extended this is its moving end; the fixed end is
    /// [`Self::selection_anchor`].
    pub cursor: usize,
    /// Fixed end of the selection as a grapheme-cluster index into
    /// [`Self::value`], or `None` when no selection is being extended.
    /// The selection is the ordered span between this anchor and
    /// [`Self::cursor`] (see [`Self::selection_range`]); an anchor equal to
    /// the caret is an empty selection.
    pub selection_anchor: Option<usize>,
    /// IME composition (preedit) text, as last reported by
    /// `bevy::window::Ime::Preedit`.
    ///
    /// This is display-only composing text: it is not part of [`Self::value`]
    /// (and never counts against [`Self::max_chars`]) until an IME commit clears
    /// it and inserts the committed text.
    ///
    /// It is the mirror of the backing core's composing state (found-text-input
    /// WP-5/T17): the keyboard system drives it through
    /// [`Self::apply_ime_preedit`] / [`Self::cancel_ime_composing`], which keep
    /// mirror and core range in agreement; direct edits leave it untouched.
    pub preedit: String,
    /// Optional hard upper bound on the number of grapheme clusters.
    pub max_chars: Option<usize>,
    /// Whether the current selection was last changed by the keyboard.
    ///
    /// Flutter `SelectionChangedCause.keyboard`: while `true` the selection
    /// handles stay hidden even with a live selection
    /// (`cupertino/text_field.dart:1198-1213`, WP-19-1/CUP-18). Pointer
    /// placement, handle drags, and programmatic writes clear it; the keyboard
    /// engine sets it when a keystroke moved the caret or the selection anchor.
    pub selection_from_keyboard: bool,
    /// Whether the text magnifier loupe follows pointer drags.
    ///
    /// Flutter `magnifierConfiguration`, default on for `CupertinoTextField` on
    /// iOS/Android (`cupertino/text_field.dart:828-842,1049-1067,1594-1595`;
    /// WP-21-3/CUP-17). `false` mirrors `TextMagnifierConfiguration.disabled()`.
    ///
    /// Bevy has no platform switch to read, so the flag defaults on (the
    /// touch-drag path this crate models) and desktop hosts opt out explicitly.
    /// Selecting the desktop form factor below gates the loupe off entirely
    /// (WP-23-11/CUP-08, see [`Self::magnifier_effectively_enabled`]).
    ///
    /// Flutter's iOS magnifier configuration returns `null` on desktop platforms
    /// (`text_field.dart:1453-1471`). The loupe geometry and drag rules live in
    /// `super::text_field_magnifier`.
    pub magnifier_enabled: bool,
    /// Which text-selection chrome this field presents (WP-23-11/CUP-08).
    ///
    /// Either the mobile (iOS) selection toolbar with teardrop handles and
    /// magnifier, or the desktop (macOS-style) vertical 222 dp toolbar with
    /// zero-size handles and no magnifier.
    ///
    /// This mirrors Flutter's platform switch (`text_field.dart:1453-1471` for
    /// the handles/magnifier controls, and
    /// `adaptive_text_selection_toolbar.dart:198-212` for the toolbar variant).
    ///
    /// The crate never auto-detects the host OS (the foundation policy,
    /// `super::text_field_magnifier`), so the host opts in with
    /// `CupertinoTextField::selection_form_factor`; the default is mobile.
    ///
    /// The auto-spawned selection toolbar's lifecycle (`super::toolbar_lifecycle`)
    /// reads this flag, snaps the painted variant to it, and the handles/magnifier
    /// passes gate on it through [`Self::selection_is_desktop`].
    pub selection_form_factor: CupertinoTextSelectionFormFactor,
    /// Elapsed time in the current 1 s caret blink cycle, in milliseconds.
    pub caret_phase_ms: u32,
    /// Whether the caret opacity animates (iOS default `true` for
    /// `CupertinoTextField`); when `false` the caret is steadily visible.
    pub cursor_opacity_animates: bool,
    /// Persistent editing core backing every mutator (kept alive so undo
    /// history spans keystrokes); the pub fields are its mirror. A direct
    /// pub-field write diverging from it re-bases it through
    /// `sync_from_parts_preserving_history` (history preserved).
    pub(super) core: TextEditCore,
    /// Snapshot of the mirror at the last core sync:
    /// `(value buffer ptr, value len, cursor, selection anchor)`.
    ///
    /// [`Self::core_is_synced`] trusts it as an O(1) fast path (the core has no
    /// version counter of its own); any mismatch falls back to the full string
    /// comparison, so direct pub-field writes by assignment/push/clear still
    /// re-base the core.
    ///
    /// Residual: an in-place same-length mutation of `value` through its existing
    /// buffer (e.g. `replace_range` with an equal-length replacement) keeps
    /// ptr+len and is not detected — mutators remain the supported write path.
    pub(super) synced_snapshot: (usize, usize, usize, Option<usize>),
}

/// Mirror snapshot taken at a core sync (see
/// [`CupertinoTextFieldState::synced_snapshot`]).
fn mirror_snapshot(
    value: &str,
    cursor: usize,
    anchor: Option<usize>,
) -> (usize, usize, usize, Option<usize>) {
    (value.as_ptr() as usize, value.len(), cursor, anchor)
}

impl Default for CupertinoTextFieldState {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoTextFieldState {
    /// Creates an empty enabled text field.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: String::new(),
            placeholder: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            clear_button_mode: CupertinoOverlayVisibilityMode::Never,
            prefix_mode: CupertinoOverlayVisibilityMode::Always,
            suffix_mode: CupertinoOverlayVisibilityMode::Always,
            max_lines: Some(1),
            min_lines: None,
            expands: false,
            text_align: CupertinoTextAlign::Start,
            text_direction: None,
            visual_arrow_swap: false,
            keyboard_type: CupertinoKeyboardType::Text,
            autofocus: false,
            show_cursor: None,
            obscuring_character: '\u{2022}',
            smart_dashes: true,
            smart_quotes: true,
            scroll_padding_dp: 20.0,
            cursor_color: None,
            cursor_radius_dp: 2.0,
            cursor_height_dp: None,
            cursor_width_dp: 2.0,
            min_height_dp: TEXT_FIELD_MIN_HEIGHT_DP,
            suffix_tap_clears_text: true,
            read_only: false,
            disabled: false,
            focused: false,
            secure: false,
            error: None,
            autocorrect: true,
            dictation: true,
            formatters: Vec::new(),
            text_capitalization: CupertinoTextCapitalization::None,
            text_input_action: CupertinoTextInputAction::Submit,
            select_all_on_focus: false,
            background_color: None,
            border_color: None,
            cursor: 0,
            selection_anchor: None,
            preedit: String::new(),
            max_chars: None,
            selection_from_keyboard: false,
            magnifier_enabled: true,
            selection_form_factor: CupertinoTextSelectionFormFactor::Mobile,
            caret_phase_ms: 0,
            cursor_opacity_animates: true,
            core: TextEditCore::new(),
            synced_snapshot: (0, 0, 0, None),
        }
    }

    /// Creates a field prefilled with `value` and the caret at its end.
    ///
    /// The persistent core starts synced with the pub fields (its own
    /// copy of the value, as with every mirrored state), so reads such
    /// as [`Self::selected_text`] take the clone-free synced path from
    /// the outset instead of diverging until the first mutator.
    #[must_use]
    pub fn with_value(value: impl Into<String>) -> Self {
        let value = value.into();
        let core = TextEditCore::with_value(value.clone());
        let cursor = core.cursor();
        let synced_snapshot = mirror_snapshot(&value, cursor, None);
        Self {
            value,
            cursor,
            core,
            synced_snapshot,
            ..Self::new()
        }
    }

    /// Number of Unicode scalar values in the value.
    ///
    /// This is the legacy scalar count; caret (`cursor`), `max_chars`, and
    /// the secure display all count grapheme clusters — see
    /// [`Self::grapheme_len`].
    #[must_use]
    pub fn char_len(&self) -> usize {
        self.value.chars().count()
    }

    /// Number of grapheme clusters in the value.
    #[must_use]
    pub fn grapheme_len(&self) -> usize {
        grapheme_count(&self.value)
    }

    /// Returns `true` while the value is non-empty.
    #[must_use]
    pub const fn has_text(&self) -> bool {
        !self.value.is_empty()
    }

    /// Whether the clear button is currently visible.
    #[must_use]
    pub const fn clear_button_visible(&self) -> bool {
        self.clear_button_mode.is_visible(self.has_text())
    }

    /// Whether the field accepts newlines: the field expands, or `max_lines` is
    /// neither `Some(1)` nor `Some(0)` (Flutter's multiline `EditableText`).
    ///
    /// Enter inserts a newline on a multiline field and submits on a
    /// single-line one (C59); IME commits and pastes keep `\n` only here.
    #[must_use]
    pub const fn is_multi_line(&self) -> bool {
        self.expands || !matches!(self.max_lines, Some(1 | 0))
    }

    /// The effective keyboard type (WP-14/C48): Flutter infers
    /// `multiline` from `maxLines != 1` when no type is supplied
    /// (`cupertino/text_field.dart:337-338`); this crate stores an
    /// explicit hint instead of an unset state, so the simplified
    /// inference is: a multiline field whose stored type is the
    /// `Text` default resolves to `Multiline`. An explicitly stored
    /// non-`Text` type always wins.
    #[must_use]
    pub const fn resolved_keyboard_type(&self) -> CupertinoKeyboardType {
        match self.keyboard_type {
            CupertinoKeyboardType::Text if self.is_multi_line() => CupertinoKeyboardType::Multiline,
            other => other,
        }
    }

    /// Sets the per-stack undo/redo snapshot cap (the
    /// `undoController` handle of WP-14/F7; `0` = unbounded, default
    /// [`bevy_ui_foundation::DEFAULT_HISTORY_LIMIT`]). The history
    /// itself is driven by [`Self::undo`]/[`Self::redo`]/
    /// [`Self::can_undo`]/[`Self::can_redo`] on the persistent core.
    pub fn set_undo_history_limit(&mut self, limit: usize) {
        self.reconciled_core().set_history_limit(limit);
    }

    /// Whether the leading overlay is currently showing: a non-empty
    /// prefix whose `prefix_mode` matches the text state.
    #[must_use]
    pub const fn prefix_visible(&self) -> bool {
        !self.prefix.is_empty() && self.prefix_mode.is_visible(self.has_text())
    }

    /// Whether the trailing user overlay is currently showing: a
    /// non-empty suffix whose `suffix_mode` matches the text state.
    #[must_use]
    pub const fn suffix_visible(&self) -> bool {
        !self.suffix.is_empty() && self.suffix_mode.is_visible(self.has_text())
    }

    /// Whether the clear button shows after the suffix-or-clear fallback
    /// (`text_field.dart:1383-1391`): the clear mode wants it visible and
    /// no user suffix is currently winning the trailing slot.
    #[must_use]
    pub const fn effective_clear_button_visible(&self) -> bool {
        self.clear_button_visible() && !self.suffix_visible()
    }

    /// The field's writing direction: its explicit [`Self::text_direction`]
    /// when set, else the ambient (theme) direction.
    #[must_use]
    pub const fn resolved_text_direction(
        &self,
        ambient: CupertinoTextDirection,
    ) -> CupertinoTextDirection {
        match self.text_direction {
            Some(direction) => direction,
            None => ambient,
        }
    }

    /// Whether the caret is shown at all (Flutter `showCursor`): the
    /// explicit flag when set, else shown unless read-only. Focus and
    /// disabled still gate the painted caret on top of this.
    #[must_use]
    pub const fn show_cursor_effective(&self) -> bool {
        match self.show_cursor {
            Some(shown) => shown,
            None => !self.read_only,
        }
    }

    /// Whether smart dashes are in effect: the [`Self::smart_dashes`]
    /// flag, forced off while [`Self::secure`] (Flutter disables both
    /// smart transforms on obscured fields).
    #[must_use]
    pub const fn smart_dashes_enabled(&self) -> bool {
        self.smart_dashes && !self.secure
    }

    /// Whether smart quotes are in effect: the [`Self::smart_quotes`]
    /// flag, forced off while [`Self::secure`].
    #[must_use]
    pub const fn smart_quotes_enabled(&self) -> bool {
        self.smart_quotes && !self.secure
    }

    /// Minimum surface height (logical px) for a body font of
    /// `font_size_dp`: the builder minimum, raised to cover
    /// [`Self::min_lines`] lines (plus vertical padding) when more than
    /// one line is reserved. The default single-line field reserves
    /// nothing beyond its content (C57).
    #[must_use]
    pub fn surface_min_height_dp(&self, font_size_dp: f32) -> f32 {
        let base = positive_or(self.min_height_dp, 0.0);
        let lines_height = match self.min_lines {
            Some(lines) if lines > 1 => {
                let line_dp = if font_size_dp.is_finite() && font_size_dp > 0.0 {
                    font_size_dp * TEXT_FIELD_LINE_HEIGHT_FACTOR
                } else {
                    0.0
                };
                let lines_f = u32_to_f32(u32::try_from(lines).unwrap_or(u32::MAX));
                lines_f.mul_add(line_dp, 2.0 * TEXT_FIELD_PADDING_DP)
            }
            _ => 0.0,
        };
        base.max(lines_height)
    }

    /// Text rendered by the field: one bullet per grapheme cluster when
    /// [`Self::secure`], else the value.
    #[must_use]
    pub fn display_text(&self) -> String {
        if self.secure {
            self.obscuring_character
                .to_string()
                .repeat(self.grapheme_len())
        } else {
            self.value.clone()
        }
    }

    /// Whether a non-empty selection exists (the anchor is set and differs
    /// from the caret).
    ///
    /// Clone-free: a direct index comparison against the fields, with the same
    /// clamping to [`Self::grapheme_len`] that `TextEditCore::from_parts` applied
    /// (a stale out-of-range index from a direct pub-field write normalizes to
    /// the end instead of reading as a selection).
    ///
    /// Equal indices short-circuit without the length scan: clamping preserves
    /// equality.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        let Some(anchor) = self.selection_anchor else {
            return false;
        };
        if anchor == self.cursor {
            return false;
        }
        self.selection_range().is_some()
    }

    /// The ordered `(start, end)` selection range in grapheme clusters,
    /// clamped to [`Self::grapheme_len`]; `None` when there is no selection.
    ///
    /// Clone-free equivalent of the edit-core query: the range is the
    /// ordered span between the clamped anchor and caret, computed
    /// straight from the pub fields (one grapheme-length scan for the
    /// clamp, no value clone).
    #[must_use]
    pub fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.selection_anchor?;
        let len = self.grapheme_len();
        let anchor = anchor.min(len);
        let cursor = self.cursor.min(len);
        (anchor != cursor).then_some((anchor.min(cursor), anchor.max(cursor)))
    }

    /// The selected substring of the raw [`Self::value`], or `""` when none.
    ///
    /// A [`Self::secure`] field never exposes its raw selection here: it reports
    /// one bullet per selected grapheme cluster (mirroring the masked display),
    /// so callers can render/measure a secure selection without ever receiving
    /// the secret. The clipboard helpers in `super::keyboard` additionally refuse
    /// secure copy/cut outright.
    ///
    /// Clone-free in the normal (synced) path, mirroring
    /// `FormFieldState::selected_text`: every mutator ends with the pub fields
    /// synced from the persistent core (and [`Self::with_value`] starts synced),
    /// so the core's byte offsets are valid for [`Self::value`] itself.
    ///
    /// Only the selected substring is allocated; the whole value is never cloned
    /// into a transient core.
    ///
    /// This `&self` read cannot run the `&mut self` `reconciled_core` sync, so a
    /// diverged field set (direct pub-field writes) resolves against the fields
    /// instead: the already clone-free [`Self::selection_range`] plus byte offsets
    /// computed on the field string itself, still without cloning the value.
    ///
    /// The secure branch returns before any slicing, so the secret is never
    /// materialised on that path either.
    #[must_use]
    pub fn selected_text(&self) -> String {
        let Some((start, end)) = self.selection_range() else {
            return String::new();
        };
        if self.secure {
            return self.obscuring_character.to_string().repeat(end - start);
        }
        if self.core_is_synced() {
            // The core holds the same string as `value`, so its byte
            // offsets slice this field directly (lifetime-correct).
            self.value
                .get(self.core.byte_index_of_grapheme(start)..self.core.byte_index_of_grapheme(end))
                .unwrap_or_default()
                .to_owned()
        } else {
            // Diverged fields: offsets on the field string itself, no
            // transient-core clone of the whole value.
            let start_byte = truncate_graphemes(&self.value, start).len();
            let end_byte = truncate_graphemes(&self.value, end).len();
            self.value
                .get(start_byte..end_byte)
                .unwrap_or_default()
                .to_owned()
        }
    }

    /// Whether autocorrection is in effect for this field: the
    /// [`Self::autocorrect`] flag, forced off while [`Self::secure`]
    /// (password fields never autocorrect).
    #[must_use]
    pub const fn autocorrect_enabled(&self) -> bool {
        self.autocorrect && !self.secure
    }

    /// Whether dictation input is accepted: the [`Self::dictation`] flag.
    #[must_use]
    pub const fn dictation_enabled(&self) -> bool {
        self.dictation
    }

    /// Returns `true` when the pub fields still match the persistent
    /// core.
    ///
    /// The core only ever holds clamped caret/anchor values, so a
    /// stale out-of-range pub index also counts as diverged. Every
    /// mutator ends synced (`sync_fields_from_core`), so this is the
    /// steady state outside direct pub-field writes.
    pub(super) fn core_is_synced(&self) -> bool {
        // O(1) fast path: the mirror snapshot taken at the last sync
        // still matches the pub fields exactly (ptr+len+caret+anchor)
        // and the core's caret/anchor agree — the core only changes
        // through mutators, which re-snapshot on the way out. Any
        // mismatch (direct field writes included) falls through to
        // the full comparison below.
        let (ptr, len, cursor, anchor) = self.synced_snapshot;
        if len > 0
            && ptr == self.value.as_ptr() as usize
            && len == self.value.len()
            && cursor == self.cursor
            && anchor == self.selection_anchor
            && self.core.cursor() == self.cursor
            && self.core.anchor() == self.selection_anchor
        {
            return true;
        }
        self.core.value() == self.value
            && self.core.cursor() == self.cursor
            && self.core.anchor() == self.selection_anchor
    }

    /// The persistent core, reconciled with the pub fields.
    ///
    /// A direct pub-field write since the last mutator re-bases the core (value,
    /// caret, anchor clamped like `from_parts`) through
    /// [`TextEditCore::sync_from_parts_preserving_history`], so the recorded
    /// undo/redo stacks survive the re-base instead of being dropped by a fresh
    /// `from_parts` core — matching the foundation `FormFieldState` sync.
    ///
    /// Cost: the synced check is O(1) on the snapshot fast path (full O(n)
    /// comparison only after a snapshot mismatch) and the diverged path clones
    /// the value once into the core (the documented diverged path); the normal
    /// mutator path never clones the value.
    ///
    /// Blink phase, focus, and [`Self::preedit`] are not part of the core.
    pub(super) fn reconciled_core(&mut self) -> &mut TextEditCore {
        if !self.core_is_synced() {
            self.core.sync_from_parts_preserving_history(
                self.value.clone(),
                self.cursor,
                self.selection_anchor,
            );
        }
        &mut self.core
    }

    /// Mirrors the persistent core's editing state back into the pub fields.
    pub(super) fn sync_fields_from_core(&mut self) {
        self.core.value().clone_into(&mut self.value);
        self.cursor = self.core.cursor();
        self.selection_anchor = self.core.anchor();
        self.synced_snapshot = mirror_snapshot(&self.value, self.cursor, self.selection_anchor);
    }

    /// Selects the whole value: the anchor becomes `0` and the caret moves
    /// to [`Self::grapheme_len`].
    pub fn select_all(&mut self) {
        self.reconciled_core().select_all();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Clears the selection anchor, leaving the caret where it is.
    pub fn clear_selection(&mut self) {
        self.reconciled_core().clear_selection();
        self.sync_fields_from_core();
    }

    /// Deletes the selected grapheme clusters, if any.
    ///
    /// On success the caret rests at the selection start and the anchor is
    /// cleared; returns `true` only when a selection was deleted. This local
    /// mutator emits no [`CupertinoTextChanged`]; a cutting caller stamps it.
    #[must_use]
    pub fn delete_selection(&mut self) -> bool {
        let deleted = self.reconciled_core().delete_selection();
        self.sync_fields_from_core();
        if deleted {
            self.caret_phase_ms = 0;
        }
        deleted
    }

    /// Builds the change payload for the current value.
    pub(super) fn changed(&self, entity: Entity) -> CupertinoTextChanged {
        CupertinoTextChanged {
            entity,
            text: self.value.clone(),
        }
    }

    /// Builds the submission payload for the current value (Flutter's
    /// `onSubmitted(_value.text)`, `editable_text.dart:4026`).
    pub(super) fn submitted(&self, entity: Entity) -> CupertinoSubmitted {
        CupertinoSubmitted {
            entity,
            value: self.value.clone(),
        }
    }

    /// Builds the editing-complete event for this field (fired
    /// before [`Self::submitted`], `editable_text.dart:3979-3992`).
    pub(super) const fn editing_complete(entity: Entity) -> CupertinoEditingComplete {
        CupertinoEditingComplete { entity }
    }

    /// Formatter-facing snapshot of the current value (grapheme
    /// coordinates, composing flag included for the length
    /// formatter's composition exemption).
    pub(super) fn formatted_snapshot(&self) -> FormattedTextValue {
        FormattedTextValue::new(
            self.value.clone(),
            self.cursor,
            self.selection_anchor,
            self.is_composing(),
        )
    }

    /// The character logically before the insertion point (the selection
    /// start when a selection is being replaced, else the caret), used as
    /// context for smart-quote curling.
    fn char_before_caret(&self) -> Option<char> {
        let index = match self.selection_range() {
            Some((start, _)) => start,
            None => self.cursor.min(self.grapheme_len()),
        };
        truncate_graphemes(&self.value, index).chars().next_back()
    }

    /// Prepares user-entered text (typing, IME commits, pastes) for
    /// insertion, mirroring Flutter's input pipeline (C59):
    ///
    /// * control characters are stripped, except that a multiline field
    ///   (see [`Self::is_multi_line`]) keeps newlines (`\r\n` and a lone
    ///   `\r` normalise to `\n`) — a single-line field drops them, as the
    ///   paste path always did;
    /// * smart dashes/quotes curl the text when enabled (see
    ///   [`Self::smart_dashes_enabled`]/[`Self::smart_quotes_enabled`]).
    ///
    /// The transform is deliberately simple: quotes curl by their
    /// neighbours, `--`/`---` become en/em dashes inside the inserted
    /// string (a `--` typed as two separate keystrokes does not merge).
    /// Programmatic writes through [`Self::set_value`] bypass this.
    fn prepare_insert(&self, text: &str) -> String {
        self.prepare_insert_with_context(text, self.char_before_caret())
    }

    /// Sanitises a whole-buffer pull from the native editor (WP-11/A-03).
    ///
    /// The same pipeline as [`Self::prepare_insert`] but without an
    /// insertion-point context, so smart quotes curl by the pulled text's own
    /// neighbours (a leading quote opens) instead of by the pre-edit caret.
    ///
    /// The native pull phase (`super::native_projection`) runs every adopted
    /// buffer value through here so native typing, pastes, and IME commits obey
    /// the same single-line/smart-punctuation contract as the headless engine.
    pub(super) fn sanitize_native_pull(&self, text: &str) -> String {
        let sanitized = self.prepare_insert_with_context(text, None);
        // WP-14/C52: the same formatter chain the headless insert
        // runs, over the whole pulled candidate (Flutter formats
        // the whole new `TextEditingValue`), plus capitalization.
        // Capitalization on this path sees the whole candidate —
        // the native buffer carries no insert fragment — which is
        // idempotent for words/sentences/characters once applied.
        let capitalized = apply_text_capitalization(&sanitized, self.text_capitalization, None);
        if self.formatters.is_empty() {
            return capitalized;
        }
        let old = self.formatted_snapshot();
        let candidate = FormattedTextValue::new(capitalized, old.cursor, old.anchor, old.composing);
        apply_text_formatters_to_value(&self.formatters, &old, candidate).text
    }

    /// Shared insert preparation; `before` is the character logically
    /// before the insertion point (smart-quote opening context).
    fn prepare_insert_with_context(&self, text: &str, before: Option<char>) -> String {
        let multiline = self.is_multi_line();
        let mut cleaned = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '\r' => {
                    if multiline && chars.peek() != Some(&'\n') {
                        cleaned.push('\n');
                    }
                }
                '\n' => {
                    if multiline {
                        cleaned.push('\n');
                    }
                }
                c if c.is_control() => {}
                c => cleaned.push(c),
            }
        }
        // WP-8/T26: the smart-punctuation transform lives in the
        // foundation (`text_smart_punct`), shared with the Md3
        // insert pipeline; the secure gating stays here.
        apply_smart_punctuation(
            &cleaned,
            self.smart_dashes_enabled(),
            self.smart_quotes_enabled(),
            before,
        )
    }

    /// Applies one `Ime::Preedit` update (found-text-input WP-5/T17).
    ///
    /// `text` becomes the display-only composing string and the backing core
    /// records a collapsed composing range at the caret, so [`Self::preedit`] is
    /// the mirror of the core's composing state rather than a second model.
    ///
    /// `_cursor` is Bevy's preedit cursor `(anchor, focus)` byte offsets inside
    /// `text`; while composing, the caret stays at the insertion point (the
    /// preedit is outside the value, so a caret inside it has no coordinate here)
    /// and the commit rests it after the committed text.
    ///
    /// An empty `text` cancels the composition.
    pub fn apply_ime_preedit(&mut self, text: &str, _cursor: Option<(usize, usize)>) {
        self.preedit.clear();
        self.preedit.push_str(text);
        if text.is_empty() {
            clear_ime_preedit_mirror(&mut self.core);
        } else {
            let caret = self.reconciled_core().cursor();
            set_ime_preedit_mirror(&mut self.core, caret);
        }
    }

    /// Discards the active composition (`Ime::Disabled`/cancel): the
    /// preedit mirror and the core composing range clear; the value
    /// and selection are untouched.
    pub fn cancel_ime_composing(&mut self) {
        self.preedit.clear();
        clear_ime_preedit_mirror(&mut self.core);
    }

    /// Returns the composing range in grapheme clusters: the core's
    /// collapsed range at the caret while a preedit is present
    /// (synthesised at the pub caret for preedits written directly),
    /// else `None`.
    #[must_use]
    pub fn composing_range(&self) -> Option<ComposingRange> {
        ime_mirror_composing_range(&self.core, self.cursor, !self.preedit.is_empty())
    }

    /// Value/caret/selection signature latched by an explicit
    /// macOS scroll hold (WP-27-1/TXT-04): the caret-scroll pass
    /// computes the same signature from its snapshot and stands
    /// the caret reveal down while it is unchanged.
    #[must_use]
    pub fn scroll_signature(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.value.hash(&mut hasher);
        self.cursor.hash(&mut hasher);
        self.selection_anchor.hash(&mut hasher);
        self.preedit.hash(&mut hasher);
        hasher.finish()
    }

    /// Returns `true` while an `IME` composition is in progress (the
    /// preedit mirror or the core composing range is active).
    #[must_use]
    pub const fn is_composing(&self) -> bool {
        !self.preedit.is_empty() || self.core.is_composing()
    }

    /// Inserts `text` at the caret, honouring [`Self::max_chars`].
    ///
    /// The text first passes the insert preparation (newline policy
    /// plus smart punctuation), so typed text, IME commits, and pastes
    /// all behave alike. An active selection is replaced (its clusters
    /// free capacity first); a rejected insert leaves the selection
    /// untouched.
    pub fn insert_str(&mut self, entity: Entity, text: &str) -> Option<CupertinoTextChanged> {
        self.insert_str_timed(entity, text, None)
    }

    /// Timed form of [`Self::insert_str`]: `now_ms` feeds the
    /// 500 ms undo-coalescing window on the unformatted path
    /// (WP-27-1/TXT-07; the formatted path records its one step
    /// through `set_value` either way). The plain signature above
    /// remains the timeless compatibility form.
    pub fn insert_str_at(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: u64,
    ) -> Option<CupertinoTextChanged> {
        self.insert_str_timed(entity, text, Some(now_ms))
    }

    /// Shared insert implementation for [`Self::insert_str`] and
    /// [`Self::insert_str_at`].
    ///
    /// Runs the insert preparation, capitalization, and formatter chain, then
    /// applies the result to the core. `now_ms` is the optional timestamp for the
    /// undo-coalescing window.
    fn insert_str_timed(
        &mut self,
        entity: Entity,
        text: &str,
        now_ms: Option<u64>,
    ) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled || text.is_empty() {
            return None;
        }
        let prepared = self.prepare_insert(text);
        if prepared.is_empty() {
            return None;
        }
        // WP-14/C52+F7: capitalization applies to the inserted
        // fragment (with its caret context), then the formatter
        // chain formats the whole candidate value. Both steps run
        // before the core insert, so a rejected edit leaves the
        // selection and history untouched.
        let prepared = apply_text_capitalization(
            &prepared,
            self.text_capitalization,
            self.char_before_caret(),
        );
        if prepared.is_empty() {
            return None;
        }
        if self.formatters.is_empty() {
            let max_chars = self.max_chars;
            let core = self.reconciled_core();
            let changed = match now_ms {
                Some(now_ms) => core.insert_str_at(&prepared, max_chars, now_ms),
                None => core.insert_str(&prepared, max_chars),
            };
            self.sync_fields_from_core();
            return changed.then(|| {
                self.caret_phase_ms = 0;
                self.changed(entity)
            });
        }
        // Formatted path: build the candidate, run the chain, and
        // apply the result as ONE undo step (set_value snapshots the
        // pre-edit value+selection, so undo restores both — the
        // WP-14 acceptance criterion), then restore the formatted
        // caret/selection on top.
        let old = self.formatted_snapshot();
        let formatted = apply_text_formatters_to_insert(&self.formatters, &old, &prepared);
        let mut final_text = formatted.text.clone();
        if let Some(max) = self.max_chars {
            let keep_len = truncate_graphemes(&final_text, max).len();
            final_text.truncate(keep_len);
        }
        if final_text == old.text {
            return None;
        }
        let cursor = formatted.cursor.min(grapheme_count(&final_text));
        let anchor = formatted
            .anchor
            .map(|anchor| anchor.min(grapheme_count(&final_text)));
        // One core binding: a second `reconciled_core()` call here
        // would re-sync the stale pub fields over the new value.
        let core = self.reconciled_core();
        core.set_value(final_text);
        match anchor {
            Some(anchor) => core.set_selection(anchor, cursor),
            None => core.set_cursor(cursor),
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
        Some(self.changed(entity))
    }

    /// Inserts one character at the caret.
    pub fn insert_char(&mut self, entity: Entity, ch: char) -> Option<CupertinoTextChanged> {
        let mut buffer = [0_u8; 4];
        self.insert_str(entity, ch.encode_utf8(&mut buffer))
    }

    /// Timed form of [`Self::insert_char`]; see [`Self::insert_str_at`].
    pub fn insert_char_at(
        &mut self,
        entity: Entity,
        ch: char,
        now_ms: u64,
    ) -> Option<CupertinoTextChanged> {
        let mut buffer = [0_u8; 4];
        self.insert_str_at(entity, ch.encode_utf8(&mut buffer), now_ms)
    }

    /// Deletes the active selection, or otherwise the grapheme cluster
    /// before the caret.
    pub fn backspace(&mut self, entity: Entity) -> Option<CupertinoTextChanged> {
        self.backspace_timed(entity, None)
    }

    /// Timed form of [`Self::backspace`]; see [`Self::insert_str_at`].
    pub fn backspace_at(&mut self, entity: Entity, now_ms: u64) -> Option<CupertinoTextChanged> {
        self.backspace_timed(entity, Some(now_ms))
    }

    /// Shared backspace implementation for [`Self::backspace`] and
    /// [`Self::backspace_at`].
    ///
    /// `now_ms` is the optional timestamp for the undo-coalescing window.
    fn backspace_timed(
        &mut self,
        entity: Entity,
        now_ms: Option<u64>,
    ) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        let core = self.reconciled_core();
        let changed = match now_ms {
            Some(now_ms) => core.backspace_at(now_ms),
            None => core.backspace(),
        };
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }

    /// Deletes the active selection, or otherwise the grapheme cluster
    /// after the caret.
    pub fn delete_forward(&mut self, entity: Entity) -> Option<CupertinoTextChanged> {
        self.delete_forward_timed(entity, None)
    }

    /// Timed form of [`Self::delete_forward`]; see
    /// [`Self::insert_str_at`].
    pub fn delete_forward_at(
        &mut self,
        entity: Entity,
        now_ms: u64,
    ) -> Option<CupertinoTextChanged> {
        self.delete_forward_timed(entity, Some(now_ms))
    }

    /// Shared forward-delete implementation for [`Self::delete_forward`] and
    /// [`Self::delete_forward_at`].
    ///
    /// `now_ms` is the optional timestamp for the undo-coalescing window.
    fn delete_forward_timed(
        &mut self,
        entity: Entity,
        now_ms: Option<u64>,
    ) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        let core = self.reconciled_core();
        let changed = match now_ms {
            Some(now_ms) => core.delete_forward_at(now_ms),
            None => core.delete_forward(),
        };
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }

    /// Clears the value and returns the change payload when anything was removed.
    pub fn clear(&mut self, entity: Entity) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled || self.value.is_empty() {
            return None;
        }
        let changed = self.reconciled_core().clear();
        self.sync_fields_from_core();
        changed.then(|| self.changed(entity))
    }

    /// Replaces the whole value (the programmatic controller write).
    ///
    /// The caret moves to the end of the new value and any selection is
    /// cleared. Like every content-mutating core operation, the replacement
    /// is recorded in the undo history.
    pub fn set_value(&mut self, value: impl Into<String>) {
        self.reconciled_core().set_value(value.into());
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret one grapheme cluster left.
    ///
    /// With an active selection it collapses to the selection start
    /// without stepping further; an anchor on the caret steps normally.
    pub fn move_cursor_left(&mut self) {
        self.reconciled_core().move_left();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret one grapheme cluster right.
    ///
    /// With an active selection the caret instead collapses to the
    /// selection end and the anchor is cleared, without stepping further.
    pub fn move_cursor_right(&mut self) {
        self.reconciled_core().move_right();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret to the start, clearing any selection.
    pub fn move_cursor_home(&mut self) {
        self.reconciled_core().move_home();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret to the end, clearing any selection.
    pub fn move_cursor_end(&mut self) {
        self.reconciled_core().move_end();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Extends the selection one grapheme cluster to the left.
    ///
    /// The anchor is set to the caret first when unset, then stays fixed
    /// while the caret (the focus) moves, shrinking across the anchor.
    pub fn extend_cursor_left(&mut self) {
        self.reconciled_core().extend_left();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Extends the selection one grapheme cluster to the right.
    ///
    /// The anchor is set to the caret first when unset, then stays fixed
    /// while the caret (the focus) moves, shrinking across the anchor.
    pub fn extend_cursor_right(&mut self) {
        self.reconciled_core().extend_right();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Extends the selection to the start of the value.
    ///
    /// The anchor is set to the caret first when unset, then stays fixed
    /// while the caret moves home.
    pub fn extend_cursor_home(&mut self) {
        self.reconciled_core().extend_home();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Extends the selection to the end of the value.
    ///
    /// The anchor is set to the caret first when unset, then stays fixed
    /// while the caret moves to the end.
    pub fn extend_cursor_end(&mut self) {
        self.reconciled_core().extend_end();
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret to the previous word boundary, skipping whitespace,
    /// punctuation, and symbols. With `extend_selection` the anchor stays
    /// fixed; otherwise the selection collapses to the caret (the focus)
    /// before the move.
    pub fn move_cursor_word_left(&mut self, extend_selection: bool) {
        // WP-26-3/TXT-26: a secure field's `_nextWordBoundary()` is
        // the document boundary (`editable_text.dart:5572-5573`);
        // the caret never reveals the secret's word edges.
        if self.secure {
            self.reconciled_core()
                .move_word_left_secure(extend_selection);
        } else {
            self.reconciled_core().move_word_left(extend_selection);
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret to the next word boundary, skipping whitespace,
    /// punctuation, and symbols. With `extend_selection` the anchor stays
    /// fixed; otherwise the selection collapses to the caret (the focus)
    /// before the move.
    pub fn move_cursor_word_right(&mut self, extend_selection: bool) {
        if self.secure {
            self.reconciled_core()
                .move_word_right_secure(extend_selection);
        } else {
            self.reconciled_core().move_word_right(extend_selection);
        }
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Moves the caret to the previous/next line break (found-text WP-2).
    pub fn move_to_line_break(&mut self, forward: bool, extend: bool) {
        self.reconciled_core().move_to_line_break(forward, extend);
        self.sync_fields_from_core();
        self.caret_phase_ms = 0;
    }

    /// Deletes to the previous/next word boundary (found-text WP-2).
    ///
    /// A secure field deletes to the document boundary instead
    /// (WP-26-3/TXT-26; Flutter's `_nextWordBoundary()` under
    /// `obscureText`, `editable_text.dart:5572-5573,5779-5785`).
    pub fn delete_to_word_boundary(
        &mut self,
        entity: Entity,
        forward: bool,
    ) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        let changed = if self.secure {
            self.reconciled_core()
                .delete_to_word_boundary_secure(forward)
        } else {
            self.reconciled_core().delete_to_word_boundary(forward)
        };
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }

    /// Deletes to the previous/next line break (found-text WP-2).
    pub fn delete_to_line_break(
        &mut self,
        entity: Entity,
        forward: bool,
    ) -> Option<CupertinoTextChanged> {
        if self.read_only || self.disabled {
            return None;
        }
        let changed = self.reconciled_core().delete_to_line_break(forward);
        self.sync_fields_from_core();
        changed.then(|| {
            self.caret_phase_ms = 0;
            self.changed(entity)
        })
    }

    /// Updates the focus flag; a disabled field never reports focus.
    /// Gaining focus restarts the caret blink at full opacity.
    pub const fn set_focused(&mut self, focused: bool) {
        let focused = focused && !self.disabled;
        if focused && !self.focused {
            self.caret_phase_ms = 0;
        }
        self.focused = focused;
    }

    /// Caret opacity right now: `0.0` unfocused/disabled, steadily `1.0`
    /// under Reduced Motion or when [`Self::cursor_opacity_animates`] is
    /// off, otherwise the iOS keyframed blink at the current phase.
    #[must_use]
    pub fn caret_opacity(&self, reduced_motion: bool) -> f32 {
        if !self.focused || self.disabled || !self.show_cursor_effective() {
            0.0
        } else if reduced_motion || !self.cursor_opacity_animates {
            1.0
        } else {
            ios_caret_opacity_at(u32_to_f32(self.caret_phase_ms) / 1000.0)
        }
    }

    /// Advances the caret blink phase by `dt_secs`; reports whether the
    /// phase changed. Held steady while unfocused, under Reduced Motion,
    /// or when opacity animation is disabled.
    #[must_use]
    pub fn advance_caret(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if !self.focused
            || self.disabled
            || !self.show_cursor_effective()
            || reduced_motion
            || !self.cursor_opacity_animates
            || !dt_secs.is_finite()
            || dt_secs <= 0.0
        {
            return false;
        }
        let cycle_ms = f32_to_u32(CARET_BLINK_CYCLE_SECS * 1000.0);
        let advance_ms = f32_to_u32(dt_secs * 1000.0);
        if advance_ms == 0 {
            return false;
        }
        self.caret_phase_ms = (self.caret_phase_ms + advance_ms) % cycle_ms.max(1);
        true
    }

    /// Restarts the caret blink at full opacity (focus gain, edits, and
    /// caret moves all do this in Flutter).
    pub const fn reset_caret_blink(&mut self) {
        self.caret_phase_ms = 0;
    }
}

/// Steps home, right to `start`, then extends right to `end`.
///
/// Shared by the `state`, `text_field`, and `keyboard` test modules
/// (`pub(crate)` because those modules are siblings of this one).
#[cfg(test)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible to the sibling text-input test modules"
)]
pub(crate) fn select_range(state: &mut CupertinoTextFieldState, start: usize, end: usize) {
    state.move_cursor_home();
    for _ in 0..start {
        state.move_cursor_right();
    }
    for _ in start..end {
        state.extend_cursor_right();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 🇺🇸 — one grapheme cluster made of two regional-indicator scalars.
    const FLAG_US: &str = "\u{1f1fa}\u{1f1f8}";
    /// 👨‍👩‍👧‍👦 — one grapheme cluster joined by ZWJ scalars.
    const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    /// `e` + combining acute — one grapheme cluster made of two scalars.
    const E_ACUTE: &str = "e\u{301}";

    #[test]
    fn direct_field_write_divergence_rebases_the_core_on_next_mutator() {
        // Divergence case: a direct pub-field assignment (new buffer,
        // new length) must re-base the core on the next mutator —
        // the snapshot fast path must not paper over it (the old
        // full-comparison path cloned the diverged value in).
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("hello");
        state.value = "goodbye world".to_owned();
        state.cursor = 0;
        state.selection_anchor = None;

        assert!(state.insert_str(entity, "X").is_some());
        assert_eq!(
            state.value, "Xgoodbye world",
            "mutator operated on the directly-written value"
        );
        assert_eq!(state.cursor, 1);
        // And the synced fast path is armed again afterwards.
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "goodbye world");
    }

    #[test]
    fn flag_emoji_is_one_cluster_for_caret_and_backspace() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value(FLAG_US);
        assert_eq!(state.grapheme_len(), 1);
        assert_eq!(state.char_len(), 2);
        assert_eq!(state.cursor, 1);

        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "");
        assert_eq!(state.cursor, 0);
        assert!(state.backspace(entity).is_none());
    }

    #[test]
    fn zwj_family_is_deleted_whole_and_skipped_whole() {
        let entity = Entity::PLACEHOLDER;
        let value = format!("a{FAMILY}b");
        let mut state = CupertinoTextFieldState::with_value(&value);
        assert_eq!(state.grapheme_len(), 3);
        assert_eq!(state.cursor, 3);

        state.move_cursor_left();
        assert_eq!(state.cursor, 2);
        state.move_cursor_left();
        assert_eq!(state.cursor, 1, "one step left crosses the whole family");
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, format!("{FAMILY}b"));

        let mut state = CupertinoTextFieldState::with_value(&value);
        state.move_cursor_home();
        state.move_cursor_right();
        assert_eq!(state.cursor, 1);
        assert!(state.delete_forward(entity).is_some());
        assert_eq!(state.value, "ab");
        assert_eq!(state.cursor, 1);
    }

    #[test]
    fn combining_sequence_is_one_cluster_for_edits_and_secure_display() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value(E_ACUTE);
        assert_eq!(state.grapheme_len(), 1);
        assert_eq!(state.char_len(), 2);
        assert_eq!(state.cursor, 1);

        state.secure = true;
        assert_eq!(state.display_text(), "\u{2022}");

        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "", "backspace removes base and mark together");
        assert_eq!(state.cursor, 0);
    }

    #[test]
    fn insert_truncation_never_splits_a_cluster() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::new();
        state.max_chars = Some(2);
        let flags = format!("{FLAG_US}{FLAG_US}{FLAG_US}");
        assert!(state.insert_str(entity, &flags).is_some());
        assert_eq!(state.value, format!("{FLAG_US}{FLAG_US}"));
        assert_eq!(state.grapheme_len(), 2);
        assert_eq!(state.cursor, 2);
        assert!(state.insert_str(entity, FLAG_US).is_none());
    }

    #[test]
    fn secure_display_counts_one_bullet_per_cluster() {
        let value = format!("{FLAG_US}{FAMILY}{E_ACUTE}");
        let mut state = CupertinoTextFieldState::with_value(value);
        state.secure = true;
        assert_eq!(
            state.display_text(),
            "\u{2022}\u{2022}\u{2022}",
            "three clusters render three bullets regardless of scalar count"
        );
        assert_eq!(state.grapheme_len(), 3);
    }

    #[test]
    fn ascii_editing_is_unchanged() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("abc");
        assert_eq!(state.cursor, 3);
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "ab");
        assert_eq!(state.cursor, 2);

        state.move_cursor_left();
        assert_eq!(state.cursor, 1);
        assert!(state.delete_forward(entity).is_some());
        assert_eq!(state.value, "a");
        state.move_cursor_end();
        assert_eq!(state.cursor, 1);
        state.move_cursor_home();
        assert_eq!(state.cursor, 0);
        assert!(state.insert_str(entity, "xy").is_some());
        assert_eq!(state.value, "xya");
        assert_eq!(state.cursor, 2);
    }

    /// Asserts anchor, caret, range, selected text, and `has_selection`.
    fn assert_selection(
        state: &CupertinoTextFieldState,
        anchor: Option<usize>,
        cursor: usize,
        range: Option<(usize, usize)>,
        text: &str,
    ) {
        assert_eq!(state.selection_anchor, anchor);
        assert_eq!(state.cursor, cursor);
        assert_eq!(state.selection_range(), range);
        assert_eq!(state.selected_text(), text);
        assert_eq!(state.has_selection(), range.is_some());
    }

    #[test]
    fn plain_moves_collapse_selection_without_stepping() {
        let mut state = CupertinoTextFieldState::with_value("abcdef");
        select_range(&mut state, 1, 3);
        assert_selection(&state, Some(1), 3, Some((1, 3)), "bc");
        state.move_cursor_left();
        assert_selection(&state, None, 1, None, "");
        select_range(&mut state, 1, 3);
        state.move_cursor_right();
        assert_selection(&state, None, 3, None, "");
    }

    #[test]
    fn extending_back_across_the_anchor_shrinks_from_the_other_side() {
        let mut state = CupertinoTextFieldState::with_value("abcd");
        select_range(&mut state, 2, 2);
        state.extend_cursor_left();
        state.extend_cursor_left();
        assert_selection(&state, Some(2), 0, Some((0, 2)), "ab");
        state.extend_cursor_right();
        assert_selection(&state, Some(2), 1, Some((1, 2)), "b");
        state.extend_cursor_right();
        assert_selection(&state, Some(2), 2, None, "");
        state.extend_cursor_right();
        assert_selection(&state, Some(2), 3, Some((2, 3)), "c");
        state.extend_cursor_left();
        state.extend_cursor_left();
        assert_selection(&state, Some(2), 1, Some((1, 2)), "b");

        // Extending at a boundary sets an empty anchor plain moves clear.
        let mut state = CupertinoTextFieldState::with_value("ab");
        state.extend_cursor_right();
        assert_selection(&state, Some(2), 2, None, "");
        state.move_cursor_left();
        assert_selection(&state, None, 1, None, "");
    }

    #[test]
    fn select_all_and_selected_text_cover_zwj_and_combining_clusters() {
        let value = format!("a{FAMILY}{E_ACUTE}b");
        let mut state = CupertinoTextFieldState::with_value(value.clone());
        assert_eq!(state.grapheme_len(), 4);
        assert_selection(&state, None, 4, None, "");
        state.select_all();
        assert_selection(&state, Some(0), 4, Some((0, 4)), &value);
        state.clear_selection();
        assert_selection(&state, None, 4, None, "");
        select_range(&mut state, 1, 2);
        assert_eq!(state.selected_text(), FAMILY);
        state.extend_cursor_right();
        assert_eq!(state.selected_text(), format!("{FAMILY}{E_ACUTE}"));
        state.extend_cursor_left();
        assert_selection(&state, Some(1), 2, Some((1, 2)), FAMILY);
        let mut empty = CupertinoTextFieldState::new();
        empty.select_all();
        assert_selection(&empty, Some(0), 0, None, "");
    }

    #[test]
    fn delete_selection_reports_and_places_the_caret_at_the_start() {
        let mut state = CupertinoTextFieldState::with_value("abcdef");
        select_range(&mut state, 1, 4);
        assert!(state.delete_selection());
        assert_eq!(state.value, "aef");
        assert_selection(&state, None, 1, None, "");
        assert!(!state.delete_selection());
        assert_eq!(state.value, "aef");
        assert_eq!(state.cursor, 1);
        let mut fresh = CupertinoTextFieldState::with_value("abc");
        assert!(!fresh.delete_selection());
        assert_eq!(fresh.value, "abc");
        assert_selection(&fresh, None, 3, None, "");
    }

    #[test]
    fn backspace_and_delete_forward_delete_the_selection_first() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("abcdef");
        select_range(&mut state, 1, 4);
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "aef");
        assert_selection(&state, None, 1, None, "");
        select_range(&mut state, 1, 3);
        assert!(state.delete_forward(entity).is_some());
        assert_eq!(state.value, "a");
        assert_selection(&state, None, 1, None, "");
        // Focus at the start must not preempt the selection delete.
        let mut state = CupertinoTextFieldState::with_value("ab");
        state.extend_cursor_left();
        state.extend_cursor_left();
        assert_selection(&state, Some(2), 0, Some((0, 2)), "ab");
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, "");
        assert_selection(&state, None, 0, None, "");
    }

    #[test]
    fn insert_replaces_the_selection_and_frees_max_chars_capacity() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("abcdef");
        select_range(&mut state, 1, 4);
        assert!(state.insert_str(entity, "XY").is_some());
        assert_eq!(state.value, "aXYef");
        assert_selection(&state, None, 3, None, "");
        select_range(&mut state, 1, 2);
        assert!(state.insert_char(entity, 'z').is_some());
        assert_eq!(state.value, "azYef");
        assert_eq!(state.cursor, 2);
        let mut state = CupertinoTextFieldState::with_value(format!("a{FAMILY}b"));
        select_range(&mut state, 1, 2);
        assert!(state.insert_str(entity, E_ACUTE).is_some());
        assert_eq!(state.value, format!("a{E_ACUTE}b"));
        assert_selection(&state, None, 2, None, "");
        let mut state = CupertinoTextFieldState::with_value("abc");
        state.max_chars = Some(3);
        select_range(&mut state, 0, 2);
        assert!(state.insert_str(entity, "de").is_some());
        assert_eq!(state.value, "dec");
        assert_eq!(state.cursor, 2);
    }

    #[test]
    fn word_moves_skip_punctuation_and_whitespace() {
        // hello(0..5) ,(5) two spaces(6..8) world(8..13) !(13) foo(16..19).
        let mut state = CupertinoTextFieldState::with_value("hello,  world!  foo");
        for expected in [16, 8, 0, 0] {
            state.move_cursor_word_left(false);
            assert_eq!(state.cursor, expected);
        }
        for expected in [5, 13, 19, 19] {
            state.move_cursor_word_right(false);
            assert_eq!(state.cursor, expected);
        }
        assert_eq!(state.selection_anchor, None);
    }

    #[test]
    fn word_moves_extend_or_collapse_to_the_focus_then_move() {
        let mut state = CupertinoTextFieldState::with_value("hello,  world!  foo");
        state.move_cursor_word_left(true);
        assert_selection(&state, Some(19), 16, Some((16, 19)), "foo");
        state.move_cursor_word_left(true);
        assert_selection(&state, Some(19), 8, Some((8, 19)), "world!  foo");
        state.move_cursor_word_right(true);
        assert_selection(&state, Some(19), 13, Some((13, 19)), "!  foo");
        // extend=false collapses to the focus (8), then moves by a word.
        state.move_cursor_word_left(true);
        state.move_cursor_word_left(false);
        assert_selection(&state, None, 0, None, "");
        state.move_cursor_word_right(true);
        assert_selection(&state, Some(0), 5, Some((0, 5)), "hello");
        state.move_cursor_word_right(false);
        assert_selection(&state, None, 13, None, "");
    }

    #[test]
    fn clear_and_set_value_clear_the_selection() {
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("abc");
        state.select_all();
        assert!(state.clear(entity).is_some());
        assert_eq!(state.value, "");
        assert_selection(&state, None, 0, None, "");
        let mut state = CupertinoTextFieldState::with_value("abc");
        state.select_all();
        state.set_value("xy");
        assert_eq!(state.value, "xy");
        assert_selection(&state, None, 2, None, "");
        let mut state = CupertinoTextFieldState::with_value("abcd");
        select_range(&mut state, 1, 2);
        state.move_cursor_end();
        assert_selection(&state, None, 4, None, "");
    }

    #[test]
    fn secure_display_is_unaffected_by_selection_on_the_raw_value() {
        let entity = Entity::PLACEHOLDER;
        let value = format!("{FLAG_US}{FAMILY}{E_ACUTE}");
        let mut state = CupertinoTextFieldState::with_value(value);
        state.secure = true;
        state.select_all();
        assert_eq!(state.display_text(), "\u{2022}\u{2022}\u{2022}");
        // Ranges still address the raw value, but `selected_text` is masked:
        // a secure field never exposes its raw selection.
        assert_eq!(state.selection_range(), Some((0, 3)));
        assert_eq!(state.selected_text(), "\u{2022}\u{2022}\u{2022}");
        assert!(
            !state.autocorrect_enabled(),
            "secure forces autocorrect off"
        );
        select_range(&mut state, 1, 2);
        assert_eq!(state.selected_text(), "\u{2022}");
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.value, format!("{FLAG_US}{E_ACUTE}"));
        assert_eq!(state.display_text(), "\u{2022}\u{2022}");
        assert_selection(&state, None, 1, None, "");
    }

    #[test]
    fn single_line_insert_strips_newlines_and_multiline_keeps_them() {
        // Flutter `maxLines: 1` default (`text_field.dart`): paste/IME text
        // loses its line breaks; a multiline field normalises CRLF to LF.
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::new();
        assert!(!state.is_multi_line(), "default maxLines is one line");
        assert!(state.insert_str(entity, "a\nb\r\nc\td").is_some());
        assert_eq!(state.value, "abcd");
        assert!(
            state.insert_str(entity, "\n").is_none(),
            "newline alone inserts nothing"
        );

        let mut state = CupertinoTextFieldState::new();
        state.max_lines = None;
        assert!(state.is_multi_line());
        assert!(state.insert_str(entity, "a\r\nb\rc\n").is_some());
        assert_eq!(state.value, "a\nb\nc\n");

        let mut state = CupertinoTextFieldState::new();
        state.max_lines = Some(3);
        assert!(state.is_multi_line());
        state.expands = true;
        state.max_lines = Some(1);
        assert!(state.is_multi_line(), "expands fields accept newlines");
    }

    #[test]
    fn smart_dashes_and_quotes_curl_on_insert() {
        // Flutter smart dashes/quotes (`text_field.dart` defaults enabled);
        // secure fields force them off.
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::new();
        assert!(state.smart_dashes_enabled() && state.smart_quotes_enabled());
        assert!(state.insert_str(entity, "\"don't\" -- wait---").is_some());
        assert_eq!(
            state.value,
            "\u{201c}don\u{2019}t\u{201d} \u{2013} wait\u{2014}"
        );

        let mut state = CupertinoTextFieldState::new();
        state.smart_quotes = false;
        state.smart_dashes = false;
        assert!(state.insert_str(entity, "\"a\"--b").is_some());
        assert_eq!(state.value, "\"a\"--b");

        let mut state = CupertinoTextFieldState::new();
        state.secure = true;
        assert!(!state.smart_dashes_enabled() && !state.smart_quotes_enabled());
        assert!(state.insert_str(entity, "\"--\"").is_some());
        assert_eq!(state.value, "\"--\"", "secure inserts stay verbatim");
    }

    #[test]
    fn overlay_modes_and_suffix_fallback_resolve() {
        // Flutter `text_field.dart:1383-1391`: a visible suffix wins the
        // trailing slot; the clear button only falls back.
        use CupertinoOverlayVisibilityMode::{Always, Never, NotEditing, WhileEditing};
        let mut state = CupertinoTextFieldState::with_value("x");
        state.suffix = "S".to_owned();
        state.clear_button_mode = WhileEditing;
        assert!(state.suffix_visible());
        assert!(state.clear_button_visible());
        assert!(
            !state.effective_clear_button_visible(),
            "visible suffix suppresses the clear fallback"
        );
        state.suffix_mode = Never;
        assert!(!state.suffix_visible());
        assert!(state.effective_clear_button_visible());

        let mut state = CupertinoTextFieldState::new();
        state.prefix = "P".to_owned();
        state.prefix_mode = Always;
        assert!(state.prefix_visible());
        state.prefix_mode = NotEditing;
        assert!(
            state.prefix_visible(),
            "empty text shows a not-editing prefix"
        );
        state.set_value("y");
        assert!(!state.prefix_visible());
    }

    #[test]
    fn obscuring_character_and_cursor_gates() {
        let mut state = CupertinoTextFieldState::with_value("ab");
        state.secure = true;
        state.obscuring_character = '*';
        assert_eq!(state.display_text(), "**");
        assert!(state.show_cursor_effective(), "default shows the caret");
        state.read_only = true;
        assert!(
            !state.show_cursor_effective(),
            "read-only hides it by default"
        );
        state.show_cursor = Some(true);
        assert!(state.show_cursor_effective());
        state.set_focused(true);
        assert_eq!(state.caret_opacity(false), 1.0);
        state.show_cursor = Some(false);
        assert_eq!(state.caret_opacity(false), 0.0);
    }

    #[test]
    fn surface_min_height_covers_min_lines_only() {
        let mut state = CupertinoTextFieldState::new();
        assert_eq!(
            state.surface_min_height_dp(17.0),
            0.0,
            "no invented floor (C57)"
        );
        state.min_lines = Some(3);
        // 3 lines * 17 * 1.2 + 2*7 padding.
        let expected = 3.0_f32.mul_add(17.0 * TEXT_FIELD_LINE_HEIGHT_FACTOR, 14.0);
        assert!(
            (state.surface_min_height_dp(17.0) - expected).abs() < 1e-3,
            "3 lines at 17pt*1.2 plus padding"
        );
        state.min_height_dp = 90.0;
        assert_eq!(state.surface_min_height_dp(17.0), 90.0);
    }

    #[test]
    fn keyboard_type_names_and_multiline_flag() {
        assert!(CupertinoKeyboardType::Multiline.is_multiline());
        assert!(!CupertinoKeyboardType::Text.is_multiline());
        assert_eq!(CupertinoKeyboardType::EmailAddress.name(), "email_address");
        assert_eq!(CupertinoKeyboardType::ALL.len(), 9);
    }

    #[test]
    fn resolved_keyboard_type_infers_multiline_from_max_lines() {
        // Flutter infers multiline from `maxLines != 1`
        // (`cupertino/text_field.dart:337-338`; re-audit C-48).
        let mut state = CupertinoTextFieldState::new();
        assert_eq!(
            state.resolved_keyboard_type(),
            CupertinoKeyboardType::Text,
            "single-line default stays text"
        );
        state.max_lines = Some(3);
        assert_eq!(
            state.resolved_keyboard_type(),
            CupertinoKeyboardType::Multiline,
            "multiline field infers the multiline keyboard"
        );
        state.keyboard_type = CupertinoKeyboardType::EmailAddress;
        assert_eq!(
            state.resolved_keyboard_type(),
            CupertinoKeyboardType::EmailAddress,
            "an explicitly stored non-text type wins"
        );
    }

    #[test]
    fn formatter_chain_rejects_filters_and_undo_restores_selection() {
        // WP-14/C52 acceptance: DigitsOnly + LengthLimit reject
        // correctly, and undoing a formatted insert restores the
        // pre-edit selection. Flutter chain order:
        // `inputFormatters` then the appended length limiter
        // (`cupertino/text_field.dart:1478-1485`).
        use bevy_ui_foundation::MaxLengthEnforcement;
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("1294");
        state.formatters = vec![
            TextInputFormatter::DigitsOnly,
            TextInputFormatter::LengthLimiting {
                max_length: 4,
                enforcement: MaxLengthEnforcement::Enforced,
            },
        ];
        // Letters-only insert at the end: the chain formats the
        // whole candidate (`formatEditUpdate` semantics), so
        // digits-only makes it equal the old value -> rejected,
        // no history step.
        assert!(state.insert_str(entity, "xy").is_none());
        assert_eq!(state.value, "1294");
        assert!(!state.can_undo(), "a rejected insert records no step");

        // Select "29" (1..3) and replace it with "x9y": digits-only
        // keeps "9" ("1294" -> "194", 3 clusters, under the limit).
        // Undo restores value AND selection.
        select_range(&mut state, 1, 3);
        assert!(state.insert_str(entity, "x9y").is_some());
        assert_eq!(state.value, "194");
        assert_eq!(state.cursor, 2);
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "1294");
        assert_eq!(
            state.selection_range(),
            Some((1, 3)),
            "undo of a formatted insert restores the pre-edit selection"
        );

        // At the length limit with a collapsed caret, an enforced
        // LengthLimiting insert keeps the old value entirely.
        let mut at_limit = CupertinoTextFieldState::with_value("1234");
        at_limit.formatters = vec![TextInputFormatter::LengthLimiting {
            max_length: 4,
            enforcement: MaxLengthEnforcement::Enforced,
        }];
        assert!(at_limit.insert_str(entity, "5").is_none());
        assert_eq!(at_limit.value, "1234");
    }

    /// Uppercases every formatted candidate (test formatter).
    fn uppercase_all(_old: &FormattedTextValue, new: &FormattedTextValue) -> FormattedTextValue {
        FormattedTextValue::new(
            new.text.to_uppercase(),
            new.cursor,
            new.anchor,
            new.composing,
        )
    }

    #[test]
    fn transpose_runs_through_the_formatter_helper() {
        // WP-27-1/TXT-04 rest: with a formatter chain the swap is
        // computed on a probe core and run through the whole-value
        // formatter helper before applying as one undo step (the
        // raw swap of "aB" is "Ba"; formatted it is "BA").
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::with_value("aB");
        state.formatters = vec![TextInputFormatter::Custom(uppercase_all)];
        assert!(state.transpose_characters(entity).is_some());
        assert_eq!(
            state.value, "BA",
            "formatter uppercases the transposed value"
        );
        assert_eq!(state.cursor, 2);
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "aB", "transpose is one undo step");

        // Without formatters the plain core swap stands.
        let mut state = CupertinoTextFieldState::with_value("aB");
        assert!(state.transpose_characters(entity).is_some());
        assert_eq!(state.value, "Ba");
    }

    #[test]
    fn timed_insert_and_backspace_split_the_burst_after_500ms() {
        // WP-27-1/TXT-07: the `*_at` forms feed the core's 500 ms
        // window; the plain forms stay timeless.
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::new();
        assert!(state.insert_char_at(entity, 'a', 0).is_some());
        assert!(state.insert_char_at(entity, 'b', 100).is_some());
        assert!(state.insert_char_at(entity, 'c', 700).is_some());
        assert_eq!(state.value, "abc");
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "ab", "post-pause insert is its own step");
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "", "in-window burst is one step");

        let mut state = CupertinoTextFieldState::with_value("abcd");
        assert!(state.backspace_at(entity, 0).is_some());
        assert!(state.backspace_at(entity, 100).is_some());
        assert!(state.backspace_at(entity, 700).is_some());
        assert_eq!(state.value, "a");
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "ab");
        assert!(state.undo(entity).is_some());
        assert_eq!(state.value, "abcd");
    }

    #[test]
    fn capitalization_transforms_inserts_with_caret_context() {
        // WP-14/F7: Words capitalizes inserted word initials only;
        // a mid-word insert keeps its case (Flutter
        // `text_input.dart:489-510` keyboard-flag behaviour).
        let entity = Entity::PLACEHOLDER;
        let mut state = CupertinoTextFieldState::new();
        state.text_capitalization = CupertinoTextCapitalization::Words;
        assert!(state.insert_str(entity, "hello world").is_some());
        assert_eq!(state.value, "Hello World");
        state.move_cursor_home();
        assert!(state.insert_str(entity, "big ").is_some());
        assert_eq!(state.value, "Big Hello World");

        let mut midword = CupertinoTextFieldState::with_value("xy");
        midword.move_cursor_home();
        midword.move_cursor_right();
        midword.text_capitalization = CupertinoTextCapitalization::Characters;
        assert!(midword.insert_str(entity, "a").is_some());
        assert_eq!(
            midword.value, "xAy",
            "characters mode uppercases the insert"
        );
    }

    #[test]
    fn submitted_carries_the_value() {
        // WP-14/C52: `onSubmitted(String)` payload
        // (`cupertino/text_field.dart:687-694`).
        let mut state = CupertinoTextFieldState::with_value("query");
        let submitted = state.submitted(Entity::PLACEHOLDER);
        assert_eq!(submitted.value, "query");
        state.set_value("next");
        assert_eq!(state.submitted(Entity::PLACEHOLDER).value, "next");
        assert_eq!(
            CupertinoTextFieldState::editing_complete(Entity::PLACEHOLDER).entity,
            Entity::PLACEHOLDER
        );
    }
}
