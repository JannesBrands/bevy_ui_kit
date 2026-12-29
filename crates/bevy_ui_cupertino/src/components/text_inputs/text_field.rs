//! `CupertinoTextField`: the builder, its marker components and spawning.

#[allow(
    unused_imports,
    reason = "the segment helper is named by the inline tests"
)]
use super::text_field_paint::value_text_segments;
use super::text_field_pointer::{
    on_text_field_magnifier_cancel, on_text_field_magnifier_drag_end, on_text_field_pointer_drag,
    on_text_field_pointer_press, on_text_field_secondary_press,
};
use super::text_field_stack::{
    CupertinoTextFieldScrollBinding, CupertinoTextFieldUndoController, TextFieldStackSpawn,
    spawn_text_field_stack, val_px,
};
use super::{
    Activate, AlignItems, BackgroundColor, BorderColor, BorderRadius, CARET_HEIGHT_BONUS_DP,
    CARET_WIDTH_DP, CLEAR_BUTTON_COLOR, ChildOf, Color, Commands, Component,
    CupertinoClearButtonMode, CupertinoColors, CupertinoDynamicColor, CupertinoIcon,
    CupertinoKeyboardType, CupertinoOverlayVisibilityMode, CupertinoSearchSuffixTapped,
    CupertinoTextAlign, CupertinoTextCapitalization, CupertinoTextColor, CupertinoTextDirection,
    CupertinoTextFieldState, CupertinoTextInputAction, CupertinoThemeData, Display, Entity,
    FlexDirection, FocusCause, FontSize, InputFocus, Justify, JustifyContent, Node, On, Pickable,
    PointerClick, PositionType, Query, ResMut, TEXT_FIELD_BACKGROUND_COLOR,
    TEXT_FIELD_BORDER_COLOR, TEXT_FIELD_BORDER_RADIUS_DP, TEXT_FIELD_BORDER_WIDTH_DP,
    TEXT_FIELD_CLEAR_BUTTON_PADDING_DP, TEXT_FIELD_CLEAR_ICON_SIZE_DP,
    TEXT_FIELD_LINE_HEIGHT_FACTOR, TEXT_FIELD_PADDING_DP, TEXT_FIELD_PREFIX_BOX_DP, TabIndex, Text,
    TextColor, TextFont, TextLayout, UiOpacity, UiRect, Val, solved_exact_on_backdrop,
};
use crate::components::actions::button_semantics;
use crate::components::shared::spawn_icon_text;
use crate::foundations::icons::CupertinoIconGlyph;
use accesskit::{Invalid, Role};
use bevy::text::{FontWeight, LetterSpacing};
use bevy_ui_foundation::TextInputFormatter;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{AutofillHint, AutofillHints, KeyboardScrollExempt};

// ---------------------------------------------------------------------------
// Text field entity markers
// ---------------------------------------------------------------------------

/// Container node that owns a [`CupertinoTextFieldState`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldRoot;

/// Bordered surface of a text field.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldSurface {
    /// Owning text field root.
    pub owner: Entity,
    /// Whether the surface paints no border and no background
    /// (`CupertinoTextField.borderless`).
    pub borderless: bool,
}

/// Authored border width of a bordered text-field surface, in dp.
///
/// Flutter's default side width is 0 (`_kDefaultRoundedBorderSide`,
/// `cupertino/text_field.dart`), which paints as a hairline of one
/// physical pixel; the visual sync turns an authored zero into that
/// hairline at the node's scale factor and leaves explicit widths
/// untouched.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoTextFieldBorderWidth(pub f32);

/// Value [`Text`] child of a text field or search field.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldValueText {
    /// Owning text field root.
    pub owner: Entity,
}

/// Placeholder [`Text`] child of a text field or search field.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldPlaceholderText {
    /// Owning text field root.
    pub owner: Entity,
}

/// Clear (x-mark) button of a text field or search field.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldClearButton {
    /// Owning text field root.
    pub owner: Entity,
}

/// Marks a clear button whose accessibility label was not explicitly
/// customised by the builder: the localization sync keeps it in step
/// with the effective [`CupertinoLocalizations::clear_button_label`]
/// while runtime localization scopes/resources change.
///
/// [`CupertinoLocalizations::clear_button_label`]: crate::foundations::localization::CupertinoLocalizations::clear_button_label
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct CupertinoTextFieldLocalizedClearLabel;

/// Blinking caret node of a text field, absolutely placed in the
/// field's stacked editing slot (WP-5, C04).
///
/// The caret blinks on the iOS keyframed cycle while the field is focused
/// (see [`CupertinoTextFieldState::caret_opacity`]). Its slot position
/// is owned by `super::text_field_scroll`: the value's start inset
/// plus the caret's glyph boundary from `TextLayoutInfo`, minus the
/// single-line scroll offset.
///
/// An empty field therefore parks the caret at the text start instead of
/// after the placeholder, and a long single-line value scrolls the caret
/// into view.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldCaret {
    /// Owning text field root.
    pub owner: Entity,
}

/// Leading overlay text child of a text field (shown per its
/// `prefix_mode`, C59).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldPrefixText {
    /// Owning text field root.
    pub owner: Entity,
}

/// Trailing overlay text child of a text field (shown per its
/// `suffix_mode`, winning the trailing slot over the clear button, C59).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldSuffixText {
    /// Owning text field root.
    pub owner: Entity,
}

/// One-shot marker requesting input focus for an `autofocus` field at
/// spawn; the visual sync consumes it on its first pass.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct CupertinoTextFieldAutofocusRequest;

/// Resolves a [`CupertinoTextAlign`] against a writing direction into a
/// Bevy [`Justify`]: logical `Start`/`End` flip in RTL, physical values
/// pass through.
pub(super) const fn text_justify(align: CupertinoTextAlign, rtl: bool) -> Justify {
    match align {
        CupertinoTextAlign::Start => {
            if rtl {
                Justify::Right
            } else {
                Justify::Left
            }
        }
        CupertinoTextAlign::End => {
            if rtl {
                Justify::Left
            } else {
                Justify::Right
            }
        }
        other => other.to_justify(),
    }
}

/// Links a spawned form-row field back to its [`crate::components::text_inputs::CupertinoTextFormFieldRow`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFormFieldLink {
    /// Owning form row entity.
    pub row: Entity,
}

/// Explicit accessibility label of a text or search field root.
///
/// Inserted by the builders when `.accessibility_label(...)` is used
/// (and by the form row, from its row label); the accessibility sync
/// system reads it as the node's label, falling back to the field's
/// placeholder when absent.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) struct CupertinoTextFieldAccessibilityLabel(pub String);

/// Default accessibility label of the clear (x-mark) button.
///
/// The builder or localization sync may override it on the spawned button.
pub(super) const CLEAR_BUTTON_ACCESSIBILITY_LABEL: &str = "Clear";

/// Builds the initial semantics properties for a text or search field
/// root (WP-5/A-07).
///
/// Role is [`Role::TextInput`] for a text field and [`Role::SearchInput`]
/// for a search field (the MD3 meta mapping). The label is the explicit
/// builder label when set and non-empty, else the placeholder; an
/// explicit label additionally exposes the placeholder via the
/// properties' `placeholder_text` (published as AccessKit's
/// `placeholder`).
///
/// The value is the masked display text
/// ([`CupertinoTextFieldState::display_text`] renders secure fields as
/// bullets, so a secure secret never reaches the node) together with its
/// per-grapheme `character_lengths` and `(anchor, focus)` selection
/// (found-text-input WP-9/T28).
///
/// The read-only flag withholds the editing actions, mirroring Flutter's
/// `isReadOnly`, and a validation error sets the `invalid` state. The
/// foundation sync derives the `Focus`/text actions for enabled fields and
/// marks disabled ones.
pub(super) fn text_field_semantics(
    role: Role,
    state: &CupertinoTextFieldState,
    explicit_label: Option<&str>,
) -> bevy_ui_foundation::SemanticsProperties {
    let explicit_label = explicit_label.filter(|label| !label.is_empty());
    let mut properties = bevy_ui_foundation::SemanticsProperties::new(role);
    match explicit_label {
        Some(label) => {
            properties.label = Some(label.to_owned());
            if !state.placeholder.is_empty() {
                properties.placeholder_text = Some(state.placeholder.clone());
            }
        }
        None if !state.placeholder.is_empty() => {
            properties.label = Some(state.placeholder.clone());
        }
        None => {}
    }
    let value = state.display_text();
    // WP-9/T28: per-grapheme lengths + selection over the published
    // display text (bullets for secure fields), so AT selection
    // positions index the same clusters the handler sets; the sync
    // system keeps them current afterwards.
    properties.character_lengths = bevy_ui_foundation::text::grapheme_byte_lengths(&value);
    let grapheme_len = properties.character_lengths.len();
    let cursor = state.cursor.min(grapheme_len);
    let anchor = state
        .selection_anchor
        .map_or(cursor, |anchor| anchor.min(grapheme_len));
    properties.text_selection = Some((anchor, cursor));
    if !value.is_empty() {
        properties.value = Some(value);
    }
    if state.read_only {
        properties.read_only = Some(true);
    }
    if state.disabled {
        properties.disabled = Some(true);
    }
    // WP-26-3/TXT-09: a validation error publishes `invalid` (the
    // runtime sync keeps it current; Flutter's `wrapWithSemantics`
    // publishes `semanticsValidationResult` the same way,
    // `form.dart:844,874`).
    if state.error.is_some() {
        properties.invalid = Some(Invalid::True);
    }
    properties
}

// ---------------------------------------------------------------------------
// Text field builder
// ---------------------------------------------------------------------------

/// Builder for an iOS-style [`CupertinoTextField`].
///
/// ```ignore
/// CupertinoTextField::new()
///     .placeholder("Name")
///     .clear_button_mode(CupertinoClearButtonMode::WhileEditing)
///     .spawn(commands, parent, theme);
/// ```
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity text-field option flags (borderless/flex plus WP-31 host-IME hints)"
)]
pub struct CupertinoTextField {
    pub(super) state: CupertinoTextFieldState,
    prefix_icon: Option<CupertinoIcon>,
    suffix_icon: Option<CupertinoIcon>,
    border_radius_dp: f32,
    border_width_dp: f32,
    pub(super) borderless: bool,
    pub(super) flex: bool,
    accessibility_label: Option<String>,
    clear_button_label: Option<String>,
    scroll_padding_rect: Option<UiRect>,
    enable_ime_personalized_learning: bool,
    scribble_enabled: bool,
    autofill_hints: Vec<AutofillHint>,
}

impl Default for CupertinoTextField {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoTextField {
    /// Creates an empty bordered text field.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: CupertinoTextFieldState::new(),
            prefix_icon: None,
            suffix_icon: None,
            border_radius_dp: TEXT_FIELD_BORDER_RADIUS_DP,
            border_width_dp: TEXT_FIELD_BORDER_WIDTH_DP,
            borderless: false,
            flex: false,
            accessibility_label: None,
            clear_button_label: None,
            scroll_padding_rect: None,
            enable_ime_personalized_learning: true,
            scribble_enabled: true,
            autofill_hints: Vec::new(),
        }
    }

    /// Creates a text field without border or background, as used inside
    /// [`crate::components::text_inputs::CupertinoTextFormFieldRow`] (`CupertinoTextField.borderless`).
    #[must_use]
    pub fn borderless() -> Self {
        Self {
            borderless: true,
            ..Self::new()
        }
    }

    /// Sets the initial value.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.state.set_value(value);
        self
    }

    /// Sets the placeholder hint.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.state.placeholder = placeholder.into();
        self
    }

    /// Sets the accessibility label announced by assistive technology.
    ///
    /// Defaults to the placeholder; an explicit label is kept in sync
    /// from a `CupertinoTextFieldAccessibilityLabel` marker on the
    /// root, so later placeholder edits do not overwrite it.
    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the leading overlay text.
    ///
    /// A lone known `CupertinoIcons` glyph (for example
    /// `CupertinoIcon::Person.glyph()`) is spawned as a marked
    /// [`CupertinoIconGlyph`] so it paints in the icon font; use
    /// [`Self::prefix_icon`] to keep the exact icon when several
    /// icons share one codepoint.
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.state.prefix = prefix.into();
        self.prefix_icon = None;
        self
    }

    /// Sets the trailing overlay text.
    ///
    /// A lone known `CupertinoIcons` glyph is spawned as a marked
    /// [`CupertinoIconGlyph`], as with [`Self::prefix`]; use
    /// [`Self::suffix_icon`] to keep the exact icon.
    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.state.suffix = suffix.into();
        self.suffix_icon = None;
        self
    }

    /// Sets the leading overlay as a typed Cupertino icon, spawned
    /// as a marked [`CupertinoIconGlyph`] in the icon font.
    #[must_use]
    pub fn prefix_icon(mut self, icon: CupertinoIcon) -> Self {
        icon.glyph().clone_into(&mut self.state.prefix);
        self.prefix_icon = Some(icon);
        self
    }

    /// Sets the trailing overlay as a typed Cupertino icon, spawned
    /// as a marked [`CupertinoIconGlyph`] in the icon font.
    #[must_use]
    pub fn suffix_icon(mut self, icon: CupertinoIcon) -> Self {
        icon.glyph().clone_into(&mut self.state.suffix);
        self.suffix_icon = Some(icon);
        self
    }

    /// Sets the clear-button visibility mode.
    #[must_use]
    pub const fn clear_button_mode(mut self, mode: CupertinoClearButtonMode) -> Self {
        self.state.clear_button_mode = mode;
        self
    }

    /// Blocks user edits while keeping focus and submission available.
    #[must_use]
    pub const fn read_only(mut self, read_only: bool) -> Self {
        self.state.read_only = read_only;
        self
    }

    /// Disables the field: no focus, no edits, no events.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.state.disabled = disabled;
        self
    }

    /// Renders the value as bullets.
    #[must_use]
    pub const fn secure(mut self, secure: bool) -> Self {
        self.state.secure = secure;
        self
    }

    /// Swaps Left/Right under RTL (visual arrows, WP-27-1/TXT-06).
    /// Default `false`: Flutter's arrow intents are logical even
    /// in RTL.
    #[must_use]
    pub const fn visual_arrow_swap(mut self, swap: bool) -> Self {
        self.state.visual_arrow_swap = swap;
        self
    }

    /// Sets the validation error shown by a form row (found-text-input
    /// WP-26-3/TXT-09): a present error publishes the node's
    /// `invalid` state from the first frame. A form row overwrites
    /// this from its own validation result at runtime.
    #[must_use]
    pub fn error_text(mut self, text: impl Into<String>) -> Self {
        self.state.error = Some(text.into());
        self
    }

    /// Sets whether the host IME may autocorrect (default `true`; a secure
    /// field never autocorrects — see
    /// [`CupertinoTextFieldState::autocorrect_enabled`]).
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

    /// Sets whether dictation input is accepted (default `true`).
    #[must_use]
    pub const fn dictation(mut self, dictation: bool) -> Self {
        self.state.dictation = dictation;
        self
    }

    /// Caps the number of grapheme clusters.
    #[must_use]
    pub const fn max_chars(mut self, max: usize) -> Self {
        self.state.max_chars = Some(max);
        self
    }

    /// Overrides the corner radius in logical pixels.
    #[must_use]
    pub const fn border_radius(mut self, radius_dp: f32) -> Self {
        self.border_radius_dp = radius_dp.max(0.0);
        self
    }

    /// Overrides the minimum height in logical pixels (default `0`, the
    /// content height; Flutter sets no minimum).
    #[must_use]
    pub const fn min_height(mut self, height_dp: f32) -> Self {
        self.state.min_height_dp = height_dp.max(0.0);
        self
    }

    /// Overrides the border width in logical pixels (default `0.0`, the
    /// Flutter `_kDefaultRoundedBorderSide` width; `1.0` restores the
    /// former hairline).
    #[must_use]
    pub const fn border_width(mut self, width_dp: f32) -> Self {
        self.border_width_dp = width_dp.max(0.0);
        self
    }

    /// Sets when the leading overlay appears (Flutter `prefixMode`).
    #[must_use]
    pub const fn prefix_mode(mut self, mode: CupertinoOverlayVisibilityMode) -> Self {
        self.state.prefix_mode = mode;
        self
    }

    /// Sets when the trailing overlay appears (Flutter `suffixMode`); a
    /// visible suffix wins over the clear button.
    #[must_use]
    pub const fn suffix_mode(mut self, mode: CupertinoOverlayVisibilityMode) -> Self {
        self.state.suffix_mode = mode;
        self
    }

    /// Sets the maximum line count (`Some(1)` default, `None` =
    /// unlimited). Anything but exactly one line makes Enter insert a
    /// newline instead of submitting.
    #[must_use]
    pub fn max_lines(mut self, max_lines: Option<usize>) -> Self {
        // WP-30-1/TXT-31: `maxLines` must be positive in Flutter
        // (asserted); hosts passing `Some(0)` are clamped to the
        // single-line value instead of tripping the assert/state.
        let max_lines = max_lines.map(|lines| lines.max(1));
        debug_assert!(
            self.state
                .min_lines
                .zip(max_lines)
                .is_none_or(|(min, max)| min <= max),
            "minLines can't be greater than maxLines (Flutter assert)"
        );
        self.state.max_lines = max_lines;
        self
    }

    /// Sets the minimum reserved line count (Flutter `minLines`; a
    /// `Some(0)` is clamped to `Some(1)`).
    #[must_use]
    pub fn min_lines(mut self, min_lines: Option<usize>) -> Self {
        let min_lines = min_lines.map(|lines| lines.max(1));
        debug_assert!(
            self.state
                .max_lines
                .zip(min_lines)
                .is_none_or(|(max, min)| min <= max),
            "minLines can't be greater than maxLines (Flutter assert)"
        );
        self.state.min_lines = min_lines;
        self
    }

    /// Sets whether the field expands to its parent's height (Flutter
    /// `expands`); expanding fields accept newlines.
    #[must_use]
    pub const fn expands(mut self, expands: bool) -> Self {
        self.state.expands = expands;
        self
    }

    /// Sets the horizontal text alignment (Flutter `textAlign`).
    #[must_use]
    pub const fn text_align(mut self, align: CupertinoTextAlign) -> Self {
        self.state.text_align = align;
        self
    }

    /// Sets the explicit writing direction (Flutter `textDirection`);
    /// unset inherits the theme direction at spawn.
    #[must_use]
    pub const fn text_direction(mut self, direction: CupertinoTextDirection) -> Self {
        self.state.text_direction = Some(direction);
        self
    }

    /// Stores the soft-keyboard hint for the host IME (Flutter
    /// `keyboardType`). Host-IME no-op in this crate (WP-14/C52):
    /// stored for a host that maps it onto its platform IME; the
    /// effective type derives in
    /// [`CupertinoTextFieldState::resolved_keyboard_type`].
    #[must_use]
    pub const fn keyboard_type(mut self, keyboard_type: CupertinoKeyboardType) -> Self {
        self.state.keyboard_type = keyboard_type;
        self
    }

    /// Sets what Enter does (Flutter `textInputAction`,
    /// `cupertino/text_field.dart:249,576`; WP-14/C52): `Next` /
    /// `Previous` traverse focus, the finalising actions emit
    /// editing-complete then submitted with the value.
    #[must_use]
    pub const fn text_input_action(mut self, action: CupertinoTextInputAction) -> Self {
        self.state.text_input_action = action;
        self
    }

    /// Appends one formatter to the `inputFormatters` chain
    /// (Flutter `cupertino/text_field.dart:280,702-703`; WP-14/C52).
    /// Formatters run in order on every user edit in both the
    /// headless engine and the native pull.
    #[must_use]
    pub fn input_formatter(mut self, formatter: TextInputFormatter) -> Self {
        self.state.formatters.push(formatter);
        self
    }

    /// Replaces the `inputFormatters` chain (WP-14/C52).
    #[must_use]
    pub fn input_formatters(
        mut self,
        formatters: impl IntoIterator<Item = TextInputFormatter>,
    ) -> Self {
        self.state.formatters = formatters.into_iter().collect();
        self
    }

    /// Sets capitalization for inserted text (Flutter
    /// `textCapitalization`, `cupertino/text_field.dart:250,578`;
    /// WP-14/F7).
    #[must_use]
    pub const fn text_capitalization(
        mut self,
        capitalization: CupertinoTextCapitalization,
    ) -> Self {
        self.state.text_capitalization = capitalization;
        self
    }

    /// Selects the whole value when the field gains focus (Flutter
    /// `selectAllOnFocus`, `cupertino/text_field.dart:293,757-758`;
    /// WP-14/F7).
    #[must_use]
    pub const fn select_all_on_focus(mut self, select: bool) -> Self {
        self.state.select_all_on_focus = select;
        self
    }

    /// Overrides the surface background (Flutter `decoration`
    /// colour; re-audit C-13). Unset keeps the default decoration,
    /// including its disabled shade.
    #[must_use]
    pub const fn background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.state.background_color = Some(color);
        self
    }

    /// Overrides the surface border colour (re-audit C-13). Unset
    /// keeps [`TEXT_FIELD_BORDER_COLOR`].
    #[must_use]
    pub const fn border_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.state.border_color = Some(color);
        self
    }

    /// Requests input focus when the field spawns (Flutter `autofocus`).
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.state.autofocus = autofocus;
        self
    }

    /// Sets caret visibility (Flutter `showCursor`); `None` restores the
    /// default (shown unless read-only).
    #[must_use]
    pub const fn show_cursor(mut self, show_cursor: Option<bool>) -> Self {
        self.state.show_cursor = show_cursor;
        self
    }

    /// Sets the grapheme a secure field renders per cluster (Flutter
    /// `obscuringCharacter`, default `•`).
    #[must_use]
    pub const fn obscuring_character(mut self, character: char) -> Self {
        self.state.obscuring_character = character;
        self
    }

    /// Enables smart-dash curling on insert (`--`/`---`).
    #[must_use]
    pub const fn smart_dashes(mut self, smart_dashes: bool) -> Self {
        self.state.smart_dashes = smart_dashes;
        self
    }

    /// Enables smart-quote curling on insert.
    #[must_use]
    pub const fn smart_quotes(mut self, smart_quotes: bool) -> Self {
        self.state.smart_quotes = smart_quotes;
        self
    }

    /// Sets the padding kept around the caret when a single-line
    /// field scrolls it into view, in logical pixels (Flutter
    /// `scrollPadding`, default `20`): the caret rect inflated by
    /// this amount on both sides stays inside the viewport
    /// (`widgets/editable_text.dart:4644-4690`, WP-5/C54).
    ///
    /// Uniform form of [`Self::scroll_padding_edges`]: it also
    /// records the padding as an all-edges rect, so the two
    /// builders share one storage and the last call wins.
    #[must_use]
    pub const fn scroll_padding(mut self, padding_dp: f32) -> Self {
        let padding_dp = padding_dp.max(0.0);
        self.state.scroll_padding_dp = padding_dp;
        self.scroll_padding_rect = Some(UiRect::all(Val::Px(padding_dp)));
        self
    }

    /// Sets per-edge scroll padding around the caret (Flutter's
    /// `EdgeInsets scrollPadding`, WP-31/TXT-05).
    ///
    /// The rect is stored verbatim on the builder
    /// ([`Self::scroll_padding_rect`]) and wired into the existing
    /// caret-reveal scroll pass, which reads the state's uniform
    /// `scroll_padding_dp`. At spawn the effective padding is derived as
    /// the larger of the active axis pair (left/right single-line,
    /// top/bottom multiline; see [`Self::effective_scroll_padding_dp`]),
    /// so asymmetric insets widen the reveal on both sides rather than
    /// narrowing either one.
    ///
    /// Pixel values are the scroll currency (non-`Px`/negative edges
    /// derive as `0`, matching the crate's `val_px` policy); the last call
    /// between this and [`Self::scroll_padding`] wins.
    ///
    /// Flutter's `selectionHeightStyle`/`selectionWidthStyle` are
    /// deliberately not offered: Bevy/Parley has no selection-box
    /// style projection, so builders for them would fake an
    /// effect (documented omission, TXT-05).
    #[must_use]
    pub fn scroll_padding_edges(mut self, padding: UiRect) -> Self {
        self.scroll_padding_rect = Some(padding);
        self.state.scroll_padding_dp = self.effective_scroll_padding_dp();
        self
    }

    /// The stored per-edge scroll padding rect, when either scroll
    /// builder was called (WP-31/TXT-05).
    #[must_use]
    pub const fn scroll_padding_rect(&self) -> Option<UiRect> {
        self.scroll_padding_rect
    }

    /// The uniform padding the caret-reveal pass consumes: when a
    /// rect is stored, the larger of the active axis pair's pixel
    /// edges (`left`/`right` single-line, `top`/`bottom`
    /// multiline); otherwise the `scroll_padding` scalar
    /// (sanitised). Re-derived at spawn, so builder call order
    /// against `max_lines`/`expands` does not matter.
    #[must_use]
    pub fn effective_scroll_padding_dp(&self) -> f32 {
        match self.scroll_padding_rect {
            Some(rect) if self.state.is_multi_line() => val_px(rect.top).max(val_px(rect.bottom)),
            Some(rect) => val_px(rect.left).max(val_px(rect.right)),
            None => {
                let padding = self.state.scroll_padding_dp;
                positive_or(padding, 0.0)
            }
        }
    }

    /// State cloned for spawn, with the derived effective scroll
    /// padding folded into `scroll_padding_dp` so the existing
    /// caret-reveal pass (the uniform-padding consumer) sees
    /// per-edge rects without a second storage path.
    fn spawned_state(&self) -> CupertinoTextFieldState {
        let mut state = self.state.clone();
        state.scroll_padding_dp = self.effective_scroll_padding_dp();
        state
    }

    /// Sets whether the host IME may use personalized learning
    /// (Flutter `enableIMEPersonalizedLearning`, default `true`;
    /// WP-31/TXT-05). Stored builder hint only: Bevy's `Ime`
    /// carries no such toggle, so a host IME that reads it must
    /// honour it itself (the `keyboard_type` precedent).
    #[must_use]
    pub const fn enable_ime_personalized_learning(mut self, enabled: bool) -> Self {
        self.enable_ime_personalized_learning = enabled;
        self
    }

    /// Whether personalized IME learning stays enabled on the
    /// stored builder hint (default `true`; see
    /// [`Self::enable_ime_personalized_learning`]).
    #[must_use]
    pub const fn ime_personalized_learning_enabled(&self) -> bool {
        self.enable_ime_personalized_learning
    }

    /// Sets whether Pencil scribble input is accepted (Flutter
    /// `scribbleEnabled`, default `true`; WP-31/TXT-05). Stored
    /// builder hint only: Bevy has no scribble projection, so a
    /// host platform layer that reads it must honour it itself.
    #[must_use]
    pub const fn scribble_enabled(mut self, enabled: bool) -> Self {
        self.scribble_enabled = enabled;
        self
    }

    /// Whether scribble input stays enabled on the stored builder
    /// hint (default `true`; see [`Self::scribble_enabled`]).
    #[must_use]
    pub const fn is_scribble_enabled(&self) -> bool {
        self.scribble_enabled
    }

    /// Sets the caret colour (Flutter `cursorColor`); unset uses the
    /// theme primary colour.
    #[must_use]
    pub const fn cursor_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.state.cursor_color = Some(color);
        self
    }

    /// Sets the caret corner radius in logical pixels (Flutter
    /// `cursorRadius`, default `2`).
    #[must_use]
    pub const fn cursor_radius(mut self, radius_dp: f32) -> Self {
        self.state.cursor_radius_dp = radius_dp.max(0.0);
        self
    }

    /// Sets the caret height in logical pixels (Flutter `cursorHeight`);
    /// `None` restores the line-height derivation.
    #[must_use]
    pub fn cursor_height(mut self, height_dp: Option<f32>) -> Self {
        self.state.cursor_height_dp = height_dp.map(|height| height.max(0.0));
        self
    }

    /// Sets the caret width in logical pixels (Flutter `cursorWidth`,
    /// default `2`).
    #[must_use]
    pub const fn cursor_width(mut self, width_dp: f32) -> Self {
        self.state.cursor_width_dp = width_dp.max(0.0);
        self
    }

    /// Sets the clear button's accessibility label (Flutter
    /// `clearButtonSemanticLabel`); unset uses the English `Clear`
    /// default.
    #[must_use]
    pub fn clear_button_label(mut self, label: impl Into<String>) -> Self {
        self.clear_button_label = Some(label.into());
        self
    }

    /// Sets whether the caret opacity animates (iOS default `true`;
    /// `false` holds the caret steadily visible while focused).
    #[must_use]
    pub const fn cursor_opacity_animates(mut self, animates: bool) -> Self {
        self.state.cursor_opacity_animates = animates;
        self
    }

    /// Lets the field grow inside a row layout (used by the form row).
    #[must_use]
    pub const fn flex(mut self, flex: bool) -> Self {
        self.flex = flex;
        self
    }

    /// Returns the configured state.
    #[must_use]
    pub const fn state(&self) -> &CupertinoTextFieldState {
        &self.state
    }

    /// Returns a copy of the configured state.
    #[must_use]
    pub fn build(&self) -> CupertinoTextFieldState {
        self.state.clone()
    }

    /// Spawns the field under `parent` and returns the root entity.
    ///
    /// The root owns the [`CupertinoTextFieldState`]; the bordered surface,
    /// value/placeholder texts, and clear button are descendants carrying
    /// owner links so the sync systems can address them.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the field subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let mut root_node = Node {
            flex_direction: FlexDirection::Column,
            ..Node::default()
        };
        if self.flex {
            root_node.flex_grow = 1.0;
            root_node.min_width = Val::Px(0.0);
        } else {
            root_node.width = Val::Percent(100.0);
        }
        if self.state.expands {
            root_node.height = Val::Percent(100.0);
        }
        // Body text size comes from the theme's text style (Flutter
        // `themeData.textTheme.textStyle`, C60), scaled once here; the
        // visual sync keeps it in step on theme changes.
        let font_size_dp = theme.scaled_style_size(&theme.text_theme.text);
        // Body and placeholder tracking come from the same bound
        // style: Flutter merges the field style onto
        // `textTheme.textStyle` (`cupertino/text_field.dart:1493-1505`),
        // whose tracking is -0.41 (`cupertino/text_theme.dart:23`).
        let justify = text_justify(
            self.state.text_align,
            self.state.resolved_text_direction(theme.direction).is_rtl(),
        );

        let root = commands
            .spawn((
                root_node,
                CupertinoTextFieldRoot,
                // WP-7 follow-up: caret/arrow keys stay with the field
                // while focus is inside it (foundation keyboard
                // scrolling skips exempt subtrees).
                KeyboardScrollExempt,
                self.spawned_state(),
                text_field_semantics(
                    Role::TextInput,
                    &self.state,
                    self.accessibility_label.as_deref(),
                ),
                ChildOf(parent),
            ))
            .id();
        if !self.autofill_hints.is_empty() {
            commands
                .entity(root)
                .insert(AutofillHints(self.autofill_hints.clone()));
        }
        if let Some(label) = self
            .accessibility_label
            .as_deref()
            .filter(|label| !label.is_empty())
        {
            commands
                .entity(root)
                .insert(CupertinoTextFieldAccessibilityLabel(label.to_owned()));
        }
        if self.state.autofocus {
            commands
                .entity(root)
                .insert(CupertinoTextFieldAutofocusRequest);
        }
        // WP-14/C54: a disabled field is not a tab stop (Flutter
        // `canRequestFocus == false`); the visual sync keeps
        // TabIndex in step when `disabled` flips at runtime.
        if !self.state.disabled {
            commands.entity(root).insert(TabIndex(0));
        }
        // WP-14/F7: the undo-controller handle (history lives on the
        // persistent core behind the root state).
        commands
            .entity(root)
            .insert(CupertinoTextFieldUndoController { owner: root });
        let border_width = if self.borderless {
            0.0
        } else {
            self.border_width_dp
        };
        let mut surface_node = Node {
            // RTL spawn: prefix/text/suffix order mirrors; the caret and
            // text justification already resolve logical alignment from
            // the same direction (see `text_justify` above).
            flex_direction: crate::components::shared::rtl_row_direction(
                self.state.resolved_text_direction(theme.direction),
            ),
            align_items: AlignItems::Center,
            min_height: Val::Px(self.state.surface_min_height_dp(font_size_dp)),
            border: UiRect::all(Val::Px(border_width)),
            border_radius: BorderRadius::all(Val::Px(self.border_radius_dp)),
            ..Node::default()
        };
        if self.state.expands {
            surface_node.flex_grow = 1.0;
        }
        let surface = commands
            .spawn((
                surface_node,
                BorderColor::all(
                    theme.resolved_color(&solved_exact_on_backdrop(
                        &TEXT_FIELD_BORDER_COLOR,
                        &self
                            .state
                            .background_color
                            .unwrap_or(TEXT_FIELD_BACKGROUND_COLOR),
                    )),
                ),
                BackgroundColor(theme.resolved_color(&TEXT_FIELD_BACKGROUND_COLOR)),
                CupertinoTextFieldSurface {
                    owner: root,
                    borderless: self.borderless,
                },
                ChildOf(root),
            ))
            .id();
        if !self.borderless {
            commands
                .entity(surface)
                .insert(CupertinoTextFieldBorderWidth(border_width));
        }
        commands
            .entity(surface)
            .observe(on_text_field_click)
            .observe(on_text_field_activate)
            .observe(on_text_field_pointer_press)
            .observe(on_text_field_secondary_press)
            .observe(on_text_field_pointer_drag)
            // WP-21-3/CUP-17: drags stamp the magnifier gesture in
            // the drag observer above; drag end/cancel hides it.
            .observe(on_text_field_magnifier_drag_end)
            .observe(on_text_field_magnifier_cancel);

        if !self.state.prefix.is_empty() {
            let prefix = spawn_text_node(
                commands,
                surface,
                self.state.prefix.clone(),
                &theme.text_theme.text,
                font_size_dp,
                Node {
                    min_width: Val::Px(TEXT_FIELD_PREFIX_BOX_DP),
                    display: if self.state.prefix_visible() {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    ..Node::default()
                },
            );
            commands.entity(prefix).insert((
                CupertinoTextFieldPrefixText { owner: root },
                CupertinoTextColor(CupertinoColors::SECONDARY_LABEL),
                TextColor(theme.resolved_color(&CupertinoColors::SECONDARY_LABEL)),
                TextLayout::justify(Justify::Center),
            ));
            // A lone known CupertinoIcons glyph (typed via
            // `prefix_icon` or passed as a string) must paint in the
            // icon font, not the ambient text font.
            let prefix_icon = self
                .prefix_icon
                .or_else(|| CupertinoIcon::from_glyph(&self.state.prefix));
            if let Some(icon) = prefix_icon {
                commands.entity(prefix).insert(CupertinoIconGlyph(icon));
            }
        }

        // The editable slot is a stack (WP-5, C04/C05): the
        // placeholder is an absolute underlay on the value's slot,
        // the value flows inside its internal scroll viewport
        // (horizontal on single-line fields, vertical on multiline
        // fields — WP-28-1/TXT-04 rest), and the caret is absolute in
        // the slot — see `super::text_field_stack`. Suffix/clear stay
        // aligned to the trailing edge of the surface row.
        let scroll_view = spawn_text_field_stack(
            commands,
            TextFieldStackSpawn {
                surface,
                owner: root,
                theme,
                state: &self.state,
                font_size_dp,
                justify,
                // Bevy's border-box layout insets content by the
                // border; Flutter measures the padding from the
                // outer edge, so an explicit border width comes off
                // the content insets here (the resolved hairline
                // case is compensated by the visual sync instead).
                padding: UiRect::all(Val::Px((TEXT_FIELD_PADDING_DP - border_width).max(0.0))),
                // The translucent placeholder blends over the field
                // background in Flutter's sRGB compositing; solve
                // it against that surface (white measured 220
                // against Flutter's 197 unsolved).
                placeholder_color: solved_exact_on_backdrop(
                    &CupertinoColors::PLACEHOLDER_TEXT,
                    &self
                        .state
                        .background_color
                        .unwrap_or(TEXT_FIELD_BACKGROUND_COLOR),
                ),
            },
        );
        // WP-14/F7: expose the value scroll view as the
        // `scrollController` binding for every field (horizontal
        // single-line viewport, vertical multiline viewport).
        commands
            .entity(root)
            .insert(CupertinoTextFieldScrollBinding {
                owner: root,
                scroll_view,
            });

        if !self.state.suffix.is_empty() {
            let suffix = spawn_text_node(
                commands,
                surface,
                self.state.suffix.clone(),
                &theme.text_theme.text,
                font_size_dp,
                Node {
                    display: if self.state.suffix_visible() {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    ..Node::default()
                },
            );
            commands.entity(suffix).insert((
                CupertinoTextFieldSuffixText { owner: root },
                CupertinoTextColor(CupertinoColors::SECONDARY_LABEL),
                TextColor(theme.resolved_color(&CupertinoColors::SECONDARY_LABEL)),
                TextLayout::justify(justify),
            ));
            // Suffix symmetry of the prefix glyph marking above.
            let suffix_icon = self
                .suffix_icon
                .or_else(|| CupertinoIcon::from_glyph(&self.state.suffix));
            if let Some(icon) = suffix_icon {
                commands.entity(suffix).insert(CupertinoIconGlyph(icon));
            }
        }

        if self.state.clear_button_mode != CupertinoOverlayVisibilityMode::Never {
            let _ = spawn_clear_button(
                commands,
                surface,
                root,
                TEXT_FIELD_CLEAR_ICON_SIZE_DP,
                UiRect::horizontal(Val::Px(TEXT_FIELD_CLEAR_BUTTON_PADDING_DP)),
                theme,
                CupertinoIcon::ClearThickCircled,
                // The translucent clear glyph blends over the field
                // surface (or the scaffold when borderless).
                solved_exact_on_backdrop(
                    &CLEAR_BUTTON_COLOR,
                    &(if self.borderless {
                        theme.scaffold_background_color
                    } else {
                        self.state
                            .background_color
                            .unwrap_or(TEXT_FIELD_BACKGROUND_COLOR)
                    }),
                ),
                self.clear_button_label
                    .as_deref()
                    .unwrap_or(CLEAR_BUTTON_ACCESSIBILITY_LABEL),
                self.clear_button_label.is_none(),
            );
        }

        root
    }
}

/// Spawns the blinking caret node of a text or search field
/// (hidden until the field is focused; `super::text_field_scroll`
/// positions it absolutely in the stack from the caret's glyph
/// boundary whenever layout metrics exist, WP-5/C04).
///
/// Width, radius, and colour come from the owner's state (Flutter
/// `cursorWidth`/`cursorRadius`/`cursorColor`); the height is the
/// state's explicit `cursor_height` or the body line height derived from
/// `font_size_dp` (the caret step system re-derives it from the laid-out
/// line height once layout exists, C58).
///
/// `padding` is the value's insets: the spawn position is the text start
/// (left/top inset), which the scroll system refines per frame.
pub(super) fn spawn_caret(
    commands: &mut Commands,
    parent: Entity,
    owner: Entity,
    theme: &CupertinoThemeData,
    state: &CupertinoTextFieldState,
    font_size_dp: f32,
    padding: UiRect,
) -> Entity {
    // iOS prototype height (`_computeCaretPrototype`): the explicit
    // cursor height or the preferred line height, plus 2 dp; the
    // caret-scroll pass re-derives it from the laid-out line height.
    let height_dp = state
        .cursor_height_dp
        .unwrap_or(font_size_dp * TEXT_FIELD_LINE_HEIGHT_FACTOR)
        .mul_add(1.0, CARET_HEIGHT_BONUS_DP);
    let width_dp = positive_or(state.cursor_width_dp, CARET_WIDTH_DP);
    let color = state.cursor_color.map_or_else(
        || theme.resolved_primary_color(),
        |color| theme.resolved_color(&color),
    );
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(val_px(padding.left)),
                top: Val::Px(val_px(padding.top)),
                width: Val::Px(width_dp),
                height: Val::Px(height_dp.max(0.0)),
                flex_shrink: 0.0,
                display: Display::None,
                border_radius: BorderRadius::all(Val::Px(state.cursor_radius_dp.max(0.0))),
                ..Node::default()
            },
            BackgroundColor(color),
            UiOpacity(0.0),
            CupertinoTextFieldCaret { owner },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Spawns the clear (x-mark) button of a text or search field and
/// returns `(button, icon)`.
///
/// A text field passes [`CupertinoIcon::ClearThickCircled`] in
/// [`CLEAR_BUTTON_COLOR`] (`0x33…`, Flutter `_kClearButtonColor`); a
/// search field passes its configurable suffix icon in its item colour
/// (C58).
#[allow(
    clippy::too_many_arguments,
    reason = "clear-button spawn mirrors the icon/label/owner fields shared by text and search fields"
)]
pub(super) fn spawn_clear_button(
    commands: &mut Commands,
    parent: Entity,
    owner: Entity,
    icon_size_dp: f32,
    margin: UiRect,
    theme: &CupertinoThemeData,
    icon: CupertinoIcon,
    color: CupertinoDynamicColor,
    label: &str,
    localized_label: bool,
) -> (Entity, Entity) {
    let button = commands
        .spawn((
            Node {
                width: Val::Px(icon_size_dp),
                height: Val::Px(icon_size_dp),
                margin,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            CupertinoTextFieldClearButton { owner },
            // Named button node so assistive technology announces the
            // icon-only control (the label defaults to the English
            // `Clear`; the localization sync keeps it in step with the
            // effective `CupertinoLocalizations.clearButtonLabel`).
            button_semantics(Some(label), false),
            ChildOf(parent),
        ))
        .id();
    if localized_label {
        commands
            .entity(button)
            .insert(CupertinoTextFieldLocalizedClearLabel);
    }
    commands
        .entity(button)
        .observe(on_clear_button_click)
        .observe(on_clear_button_activate);
    let icon_entity = spawn_icon_text(commands, button, icon, icon_size_dp, color, theme);
    (button, icon_entity)
}

/// Spawns a plain text node with a given font size, letter spacing,
/// and layout node.
/// Callers must insert the resolved [`TextColor`] alongside the
/// [`CupertinoTextColor`] binding at spawn: under a `UiOpacity` ancestor
/// the required default white would be captured as the base colour and
/// permanently override the theme-sync pass (the white-on-white toolbar
/// label bug).
pub(super) fn spawn_text_node(
    commands: &mut Commands,
    parent: Entity,
    content: impl Into<String>,
    style: &crate::foundations::theme::CupertinoTextStyle,
    font_size_dp: f32,
    node: Node,
) -> Entity {
    // WP-26-5/CUP-F01: the bound style's font handle, slant,
    // features, variations, weight, and tracking ride the spawn
    // (the size stays the caller's already-scaled derivation).
    commands
        .spawn((
            Text::new(content),
            TextFont {
                font: style.font_source(),
                font_size: FontSize::Px(font_size_dp),
                weight: FontWeight(style.font_weight),
                style: style.font_style.unwrap_or_default(),
                font_features: style.font_features.clone().unwrap_or_default(),
                font_variations: style.resolved_font_variations(),
                ..TextFont::default()
            },
            LetterSpacing::Px(style.letter_spacing),
            node,
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

// ---------------------------------------------------------------------------
// Text field observers and systems
// ---------------------------------------------------------------------------

/// Focuses a text field when its surface is clicked.
pub(super) fn on_text_field_click(
    click: On<PointerClick>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    mut states: Query<&mut CupertinoTextFieldState>,
    mut focus: Option<ResMut<InputFocus>>,
) {
    if click.button != bevy::picking::pointer::PointerButton::Primary {
        return;
    }
    let Ok(surface) = surfaces.get(click.entity) else {
        return;
    };
    focus_text_field(surface.owner, &mut states, focus.as_deref_mut());
}

/// Focuses a text field when its surface receives an accessibility or keyboard
/// activation.
pub(super) fn on_text_field_activate(
    activate: On<Activate>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    mut states: Query<&mut CupertinoTextFieldState>,
    mut focus: Option<ResMut<InputFocus>>,
) {
    let Ok(surface) = surfaces.get(activate.entity) else {
        return;
    };
    focus_text_field(surface.owner, &mut states, focus.as_deref_mut());
}

/// Moves input focus to `owner` unless the field is disabled.
pub(super) fn focus_text_field(
    owner: Entity,
    states: &mut Query<&mut CupertinoTextFieldState>,
    focus: Option<&mut InputFocus>,
) {
    let Ok(mut state) = states.get_mut(owner) else {
        return;
    };
    if state.disabled {
        return;
    }
    state.focused = true;
    if let Some(focus) = focus {
        focus.set(owner, FocusCause::Pressed);
    }
}

/// Clears the owning text field when its clear button is clicked.
fn on_clear_button_click(
    click: On<PointerClick>,
    buttons: Query<&CupertinoTextFieldClearButton>,
    mut states: Query<&mut CupertinoTextFieldState>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(click.entity) else {
        return;
    };
    clear_text_field(button.owner, &mut states, &mut commands);
}

/// Clears the owning text field when its clear button is activated.
fn on_clear_button_activate(
    activate: On<Activate>,
    buttons: Query<&CupertinoTextFieldClearButton>,
    mut states: Query<&mut CupertinoTextFieldState>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    clear_text_field(button.owner, &mut states, &mut commands);
}

/// Clears `owner` and emits [`crate::components::text_inputs::CupertinoTextChanged`] when text was removed.
///
/// Search fields whose suffix tap is customised
/// ([`CupertinoTextFieldState::suffix_tap_clears_text`] `false`) emit
/// [`CupertinoSearchSuffixTapped`] instead of clearing, mirroring
/// Flutter's `onSuffixTap` replacing the default clear.
fn clear_text_field(
    owner: Entity,
    states: &mut Query<&mut CupertinoTextFieldState>,
    commands: &mut Commands,
) {
    let custom_tap = states
        .get(owner)
        .is_ok_and(|state| !state.suffix_tap_clears_text);
    if custom_tap {
        commands.trigger(CupertinoSearchSuffixTapped { entity: owner });
        return;
    }
    let Ok(mut state) = states.get_mut(owner) else {
        return;
    };
    if let Some(changed) = state.clear(owner) {
        commands.trigger(changed);
    }
}

#[cfg(test)]
mod tests {
    use super::super::state::select_range;
    use super::super::text_field_paint::CupertinoTextFieldSpanKind;
    use super::*;

    #[test]
    fn segments_split_selection_and_mask_secure_and_preedit() {
        type Kind = CupertinoTextFieldSpanKind;
        let mut state = CupertinoTextFieldState::with_value("hello world");
        assert_eq!(
            value_text_segments(&state),
            ("hello world".to_owned(), Vec::new()),
            "no selection stays single-span"
        );
        select_range(&mut state, 6, 11);
        assert_eq!(
            value_text_segments(&state),
            (
                "hello ".to_owned(),
                vec![("world".to_owned(), Kind::Selection)],
            ),
            "selection to the end leaves no after span"
        );
        state.secure = true;
        state.preedit = "ab".to_owned();
        assert_eq!(
            value_text_segments(&state),
            (
                "\u{2022}".repeat(6),
                vec![
                    ("\u{2022}".repeat(5), Kind::Selection),
                    ("\u{2022}\u{2022}".to_owned(), Kind::Preedit),
                ],
            ),
            "secure splits bullets and masks the preedit"
        );
        let mut state = CupertinoTextFieldState::with_value("abc");
        state.preedit = "xy".to_owned();
        assert_eq!(
            value_text_segments(&state),
            ("abc".to_owned(), vec![("xy".to_owned(), Kind::Preedit)])
        );
    }

    /// WP-30-1/TXT-31: `maxLines: 0` is clamped to the single-line
    /// value instead of tripping the debug assert, and the state stays
    /// single-line.
    #[test]
    fn max_lines_zero_clamps_to_single_line() {
        let field = CupertinoTextField::new().max_lines(Some(0));
        assert_eq!(field.state().max_lines, Some(1));
        assert!(!field.state().is_multi_line());
        let field = CupertinoTextField::new().min_lines(Some(0));
        assert_eq!(field.state().min_lines, Some(1));
        let mut state = CupertinoTextFieldState::new();
        state.max_lines = Some(0);
        assert!(!state.is_multi_line(), "direct Some(0) reads single-line");
    }
}
