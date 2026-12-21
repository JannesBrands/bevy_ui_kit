//! Builder and visual shell of a Material Design 3 text field.

mod theme_methods;

use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{
    FontSize, Justify, LineBreak, TextColor, TextFont, TextLayout, TextReadWriteMode,
};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Display, FlexDirection, JustifyContent,
    Node, PositionType, UiRect, UiTransform, Val, Val2,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy::ui_widgets::TextInput;
use bevy_ui_foundation::KeyboardScrollExempt;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::interaction::{Md3InteractionState, Md3PointerCursor, Md3TouchGestureState};
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeColorAlpha, ThemeTextColor,
};

use super::interaction::{on_clear_action_activate, on_clear_action_click};
use super::labels::{Md3BuiltInLabel, md3_builtin_label};
use super::markers::{
    Md3NativeTextInput, Md3TextFieldClearButton, Md3TextFieldCounterText, Md3TextFieldHoverLayer,
    Md3TextFieldLabelText, Md3TextFieldSupportingText, Md3TextFieldValueText, Md3TextFieldVariant,
    clear_button_node, clear_button_visibility,
};
use super::motion::{
    FOOTER_HEIGHT_DP, FOOTER_TOP_GAP_DP, LABEL_ROW_HEIGHT_DP, Md3TextFieldMotion, hint_target,
    label_is_floating, label_visual,
};
use super::text_state::{Md3TextFieldState, Md3TextFormatter, native_editable_text};
use super::visual_sync::sync_a11y_text_geometry;

/// Builder for a Material Design 3 text field.
///
/// The builder owns a complete [`Md3TextFieldState`] and can either produce that
/// state for a custom backend ([`Self::build`]) or spawn the default `bevy_ui`
/// visual shell ([`Self::spawn`]).
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options (disabled/clear/dense/collapsed)"
)]
pub struct Md3TextField {
    /// Builder-owned field state; `pub(super)` so the split-off
    /// builder impls (`text_field_insert_hints`) can store hints on it.
    pub(super) state: Md3TextFieldState,
    disabled: bool,
    clear_button: bool,
    cursor_width_dp: f32,
    cursor_radius_dp: f32,
    is_dense: bool,
    is_collapsed: bool,
    content_padding: Option<UiRect>,
    min_width_dp: Option<f32>,
    max_width_dp: Option<f32>,
    prefix_icon: Option<crate::core::assets::Md3IconId>,
    suffix_icon: Option<crate::core::assets::Md3IconId>,
    // `pub(super)` so the split-off slot setters (`text_field_defaults`)
    // can store the WP-28-1 entity slots.
    pub(super) prefix_entity: Option<Entity>,
    pub(super) suffix_entity: Option<Entity>,
    autofocus: bool,
    tab_index_value: i32,
    /// `pub(super)` so the split-off setters (`selection.rs`)
    /// can store the WP-11/M02 flags (`selection_toolbar_enabled`
    /// defaults on since WP-29-1/MAT-25; `selection_toolbar(false)`
    /// opts out).
    pub(super) selection_handles_enabled: bool,
    pub(super) selection_toolbar_enabled: bool,
    /// Spawn the supporting/counter footer even when empty (default
    /// `true`, B25-05); see [`Md3TextField::footer_always_spawned`].
    always_footer: bool,
}

// `Color` only implements `PartialEq`, but every stored colour is a finite
// value, so the builder keeps the `Eq` marker of its public API.
impl Eq for Md3TextField {}

impl Md3TextField {
    /// Creates a text field builder with a floating label.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        let mut state = Md3TextFieldState::new();
        state.label = label.into();
        Self {
            state,
            disabled: false,
            clear_button: false,
            cursor_width_dp: 2.0,
            cursor_radius_dp: 1.0,
            is_dense: false,
            is_collapsed: false,
            content_padding: None,
            min_width_dp: None,
            max_width_dp: None,
            prefix_icon: None,
            suffix_icon: None,
            prefix_entity: None,
            suffix_entity: None,
            autofocus: false,
            tab_index_value: 0,
            selection_handles_enabled: false,
            selection_toolbar_enabled: true,
            always_footer: true,
        }
    }

    /// Sets the independent border type (WP-4/T1).
    #[must_use]
    pub const fn border(mut self, border: super::decoration::Md3InputBorder) -> Self {
        self.state.border = Some(border);
        self
    }

    /// Sets when the label floats (WP-4/T3).
    #[must_use]
    pub const fn floating_label_behavior(
        mut self,
        behavior: super::decoration::Md3FloatingLabelBehavior,
    ) -> Self {
        self.state.floating_label_behavior = behavior;
        self
    }

    /// Sets the character-counter mode (WP-4/T4, WP-5/T10).
    ///
    /// `EnforcementNone` lets user edits exceed [`Self::max_chars`]
    /// (the counter turns error-coloured and assistive technology
    /// announces the localized remaining text); programmatic writes
    /// through the state keep truncating — see
    /// `Md3TextFieldState::set_value`.
    #[must_use]
    pub const fn counter_mode(mut self, mode: super::decoration::Md3CounterMode) -> Self {
        self.state.counter_mode = mode;
        self
    }

    /// Enables or disables the field (WP-4/T6, Flutter `enabled`).
    ///
    /// A disabled field drops its tab stop; the separate
    /// [`Self::disabled`] builder flag combines with this one.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.state.enabled = enabled;
        self
    }

    // The decoration metric/constraint builders (`is_dense`,
    // `is_collapsed`, `content_padding`, `min_width`, `max_width`)
    // live in `theme_methods` (split for the line limit).

    /// Sets the prefix icon glyph slot (WP-4/T5, min 48 dp wide).
    #[must_use]
    pub fn prefix_icon(mut self, icon: crate::core::assets::Md3IconId) -> Self {
        self.prefix_icon = Some(icon);
        self
    }

    /// Sets the suffix icon glyph slot (WP-4/T5, min 48 dp wide).
    #[must_use]
    pub fn suffix_icon(mut self, icon: crate::core::assets::Md3IconId) -> Self {
        self.suffix_icon = Some(icon);
        self
    }

    /// Sets explicit caret visibility (WP-4/T6, Flutter `showCursor`).
    #[must_use]
    pub const fn show_cursor(mut self, show: bool) -> Self {
        self.state.show_cursor = Some(show);
        self
    }

    /// Sets the caret height in logical pixels (WP-4/T6).
    #[must_use]
    pub const fn cursor_height(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp >= 0.0 {
            self.state.cursor_height = Some(height_dp);
        }
        self
    }

    /// Overrides the caret colour while the field is in error
    /// (WP-4/T6, Flutter `cursorErrorColor`).
    #[must_use]
    pub const fn cursor_error_color(mut self, color: Color) -> Self {
        self.state.cursor_error_color = Some(color);
        self
    }

    /// Masks the displayed value (WP-5/T8, Flutter `obscureText`); the
    /// raw value is kept and copy/cut are refused.
    #[must_use]
    pub const fn obscure_text(mut self, obscure: bool) -> Self {
        self.state.obscure_text = obscure;
        self
    }

    /// Sets the masking character (WP-5/T8).
    #[must_use]
    pub const fn obscuring_character(mut self, ch: char) -> Self {
        self.state.obscuring_character = ch;
        self
    }

    // The line-contract builders (`max_lines` / `min_lines` /
    // `expands`, WP-23-13/MAT-04) live in `text_field_lines`
    // (split for the line limit).

    /// Sets the stored keyboard-type hint (WP-5/T8).
    #[must_use]
    pub const fn keyboard_type(mut self, kind: super::text_state::Md3KeyboardType) -> Self {
        self.state.keyboard_type = kind;
        self
    }

    /// Sets the Enter-key action (WP-5/T8/T10).
    #[must_use]
    pub const fn text_input_action(
        mut self,
        action: super::text_state::Md3TextInputAction,
    ) -> Self {
        self.state.text_input_action = action;
        self
    }

    // The WP-8/T26 insert-hint builders (`smart_dashes`,
    // `smart_quotes`, `autocorrect`, `enable_suggestions`/
    // `suggestions`, `text_capitalization`/`capitalization`) live in
    // `text_field_insert_hints` (split for the line limit).

    /// Appends one selection-aware formatter (WP-5/T9).
    #[must_use]
    pub fn input_editing_formatter(
        mut self,
        formatter: super::text_state::Md3TextInputFormatter,
    ) -> Self {
        self.state.editing_formatters.push(formatter);
        self
    }

    /// Requests focus at spawn (WP-5/T10, Flutter `autofocus`).
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    /// Sets the tab-navigation index (WP-5/T10, Flutter `tabIndex`).
    #[must_use]
    pub const fn tab_index(mut self, index: i32) -> Self {
        self.tab_index_value = index;
        self
    }

    /// Sets the initial value; the cursor is placed at the end.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.state.value = value.into();
        self.state.cursor = self.state.value.len();
        self.state.truncate_to_limit();
        self
    }

    /// Sets the floating label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.state.label = label.into();
        self
    }

    /// Sets the placeholder shown while the field is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.state.placeholder = placeholder.into();
        self
    }

    /// Crate-internal: keeps the placeholder visible while the field
    /// is empty even before the label floats (the dropdown-menu hint
    /// contract, B5/B10). Plain text fields keep Flutter's
    /// hint-only-after-float behaviour.
    #[must_use]
    pub(crate) const fn hint_always_visible(mut self, visible: bool) -> Self {
        self.state.hint_always_visible = visible;
        self
    }

    /// Crate-internal: spawns the supporting/counter footer row even
    /// when no supporting, counter, or error text exists yet (the
    /// default, so a validation error that appears later has a node
    /// to render into, B25-05). Hosts that own their supporting line
    /// outside the field (the dropdown-menu trigger) pass `false` to
    /// keep the legacy spawn-only footer.
    #[must_use]
    pub(crate) const fn footer_always_spawned(mut self, always: bool) -> Self {
        self.always_footer = always;
        self
    }

    /// Sets the supporting helper text.
    #[must_use]
    pub fn supporting_text(mut self, text: impl Into<String>) -> Self {
        self.state.supporting_text = text.into();
        self
    }

    /// Sets the validation error text and enables the error state.
    ///
    /// An empty string still enables the error decoration, matching Flutter's
    /// reserved-space behaviour.
    #[must_use]
    pub fn error_text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        self.state.error_decoration = text.is_empty();
        self.state.error_text = text;
        self
    }

    /// Sets the leading prefix content.
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.state.prefix = prefix.into();
        self
    }

    /// Sets the trailing suffix content.
    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.state.suffix = suffix.into();
        self
    }

    /// Enforces a hard upper bound on the number of grapheme clusters.
    ///
    /// An existing value is truncated immediately (a programmatic
    /// write, so this applies in every counter mode). Under
    /// [`super::decoration::Md3CounterMode::EnforcementNone`] user
    /// edits may later exceed the bound again (md-inputs WP-5/T10).
    #[must_use]
    pub fn max_chars(mut self, max_chars: usize) -> Self {
        self.state.set_max_chars(Some(max_chars));
        self
    }

    /// Disables the field.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keeps the field focusable but blocks user edits.
    ///
    /// Flutter separates `readOnly: true` from `enabled: false`
    /// (`text_field.dart:264, 523-529`): a read-only field still owns focus and
    /// allows cursor movement and selection, but typing, deleting, and `IME`
    /// composition are ignored.
    #[must_use]
    pub const fn read_only(mut self, read_only: bool) -> Self {
        self.state.read_only = read_only;
        self
    }

    /// Shows a clear trailing action while the field holds text.
    ///
    /// The action mirrors the common Material `suffixIcon` clear affordance: it
    /// is visible while the field is focused, enabled, writable, and non-empty,
    /// and clears the value without dropping focus. Flutter has no built-in
    /// clear button on `TextField`, so this is an explicit opt-in.
    #[must_use]
    pub const fn clear_button(mut self, clear_button: bool) -> Self {
        self.clear_button = clear_button;
        self
    }

    /// Sets the caret width in device-independent pixels.
    ///
    /// Flutter's `TextField.cursorWidth` defaults to `2.0`; non-finite or
    /// negative values keep the default.
    #[must_use]
    pub const fn cursor_width(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp >= 0.0 {
            self.cursor_width_dp = width_dp;
        }
        self
    }

    /// Sets the caret corner radius in device-independent pixels.
    ///
    /// Flutter derives `cursorRadius` from the caret width by default; the
    /// crate paints a `1 dp` rounded rule.
    #[must_use]
    pub const fn cursor_radius(mut self, radius_dp: f32) -> Self {
        if radius_dp.is_finite() && radius_dp >= 0.0 {
            self.cursor_radius_dp = radius_dp;
        }
        self
    }

    /// Overrides the caret colour.
    ///
    /// Without an override the caret paints [`SemanticToken::Primary`]. An
    /// explicit colour detaches the caret from the theme binding so the
    /// override survives the colour sync.
    #[must_use]
    pub const fn cursor_color(mut self, color: Color) -> Self {
        self.state.cursor_color = Some(color);
        self
    }

    /// Appends one text formatter to the user-edit pipeline.
    ///
    /// Formatters run in declaration order on typing, pasting, deleting, `IME`
    /// commits, and native-buffer edits. See [`Md3TextFormatter`].
    #[must_use]
    pub fn input_formatter(mut self, formatter: Md3TextFormatter) -> Self {
        self.state.formatters.push(formatter);
        self
    }

    /// Replaces the formatter pipeline.
    #[must_use]
    pub fn input_formatters(
        mut self,
        formatters: impl IntoIterator<Item = Md3TextFormatter>,
    ) -> Self {
        self.state.formatters = formatters.into_iter().collect();
        self
    }

    /// Returns the configured state.
    #[must_use]
    pub const fn state(&self) -> &Md3TextFieldState {
        &self.state
    }

    /// Returns `true` when the builder marks the field as disabled.
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Consumes the builder and returns the text field state.
    #[must_use]
    pub fn build(mut self) -> Md3TextFieldState {
        self.state.truncate_to_limit();
        self.state
    }

    /// Spawns the default `bevy_ui` visual shell below `parent`.
    ///
    /// The returned entity owns the [`Md3TextFieldState`], an
    /// [`Md3InteractionState`], the theme role markers, and the label / value /
    /// supporting-text children. The state can be edited directly; use the
    /// state's mutating methods to receive the semantic change events. The value
    /// child additionally mirrors the text into a native [`TextInput`] buffer
    /// (see [`Md3NativeTextInput`]).
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        // WP-13/X3 spawn snapshot: RTL mirrors the content/footer rows
        // and right-justifies the value text (entity order is kept;
        // RowReverse produces the mirrored visual order).
        let rtl = theme.direction.is_rtl();
        let scheme = theme.color_scheme();
        let error = self.state.is_error();
        // WP-4/T1 + WP-27-1: `filled` and the border type resolve
        // independently; widget state wins, then the effective
        // input-decoration theme, then the legacy variant derivation.
        let input_theme = theme.effective_input_decoration_theme();
        let filled = super::decoration::resolve_filled(&self.state, input_theme.as_ref());
        let border_type = super::decoration::resolve_border_type(&self.state, input_theme.as_ref());
        let outlined = border_type.is_outline();

        // Material Design 3: the filled container sits on
        // `SurfaceContainerHighest` with a bottom-only indicator line, the
        // outlined container stays transparent with a complete outline.
        // Disabled fields instead use the `onSurface` tints and drop the
        // semantic fill marker so theme sync cannot restore the enabled tone.
        let disabled = self.disabled || !self.state.enabled;
        // md-inputs WP-28-1/MAT-24: `decoration: null` — the bare
        // editable without border/fill/padding or any decoration
        // child (Flutter mounts no `InputDecorator` at all).
        let decoration = self.state.decoration_enabled;
        // Bake the builder flag into the spawned state so `enabled` is
        // the single runtime source of truth afterwards: the visual sync
        // derives the markers/tab stop from it every frame (a runtime
        // `enabled = false` flip then disables the live field).
        let mut spawned_state = self.state.clone();
        if disabled {
            spawned_state.enabled = false;
        }
        spawned_state.floating_label_behavior = super::decoration::themed_floating_behavior(
            spawned_state.floating_label_behavior,
            input_theme.as_ref(),
        );
        // WP-24-5: fill role + outline radius resolve in
        // `decoration` (line-limit split); the token binding below
        // keeps scheme repaint, the visual sync owns the border.
        let background_token =
            super::decoration::input_fill_token(theme, error, filled && !disabled);
        let outline_radius_dp = super::decoration::input_outline_radius_dp(theme);
        // WP-27-1: the spawn border resolves through the same themed
        // resolver as the visual sync (state spec > subset property >
        // M3 state default), so a themed spec paints from frame one.
        let (border_token, border, border_radius) = super::decoration::themed_spawn_border(
            &self.state,
            disabled,
            input_theme.as_ref(),
            filled,
            outline_radius_dp,
        );
        // Flutter's M3 InputDecorator defaults: disabled fill is `onSurface`
        // at 4 %; the filled active indicator is `onSurface` at 38 %, while the
        // outlined border is `onSurface` at 12 %; label/hint/helper/prefix/
        // suffix text is `onSurface` at 38 %
        // (`input_decorator.dart` › `_InputDecoratorDefaultsM3` fillColor,
        // activeIndicatorBorder, outlineBorder, labelStyle, hintStyle,
        // helperStyle, prefixIconColor, suffixIconColor).
        let disabled_content = scheme.on_surface.with_alpha(0.38);
        let disabled_border = if outlined {
            scheme.on_surface.with_alpha(0.12)
        } else {
            disabled_content
        };
        let fill = if !decoration {
            Color::NONE
        } else if disabled {
            if filled {
                scheme.on_surface.with_alpha(0.04)
            } else {
                Color::NONE
            }
        } else {
            background_token.map_or(Color::NONE, |token| scheme.color(token))
        };

        // WP-4/T12: the placeholder is the a11y label fallback when no
        // label is set; lengths/hint/counter ride along in the meta.
        let a11y_label = if self.state.label.is_empty() {
            self.state.placeholder.clone()
        } else {
            self.state.label.clone()
        };
        let mut a11y = Md3A11yMeta::new(Md3A11yRole::TextInput).with_label(a11y_label);
        a11y.current_length = Some(self.state.char_count());
        a11y.max_length = self.state.max_chars;
        a11y.placeholder_text =
            (!self.state.placeholder.is_empty()).then(|| self.state.placeholder.clone());
        // md-inputs WP-5/T32: spawn-time semantics counter is the
        // localized remaining text; the live region follows the
        // initial focus + limit (the visual sync owns it afterwards).
        // md-inputs WP-28-1/MAT-24: no decoration, no counter semantics.
        if decoration {
            a11y.counter_text =
                super::decoration::semantic_counter_text(&self.state, &theme.locale);
            a11y.live = super::decoration::counter_live_region(&self.state);
        }
        if error && !self.state.error_text.is_empty() {
            a11y.error_hint = Some(self.state.error_text.clone());
        }
        if disabled {
            a11y = a11y.with_disabled();
        }
        // md-inputs WP-1/T01: the spawn-time a11y value is the masked
        // representation for obscured fields, never the raw value.
        let a11y_value = super::editing_value::masked_if_obscured(
            &self.state.value,
            self.state.obscure_text,
            self.state.obscuring_character,
        );
        // WP-9/T28: spawn-time grapheme geometry (shared helper).
        let (anchor, caret) = self.state.a11y_text_selection_graphemes();
        sync_a11y_text_geometry(&mut a11y, &a11y_value, anchor, caret, self.state.read_only);
        if !a11y_value.is_empty() {
            a11y = a11y.with_value_text(a11y_value);
        }

        // WP-27-1: shell layout resolves in `decoration` (split for
        // the line limit): builder padding/bounds win, themed
        // content padding/constraints/density fill the gaps.
        let shell = super::decoration::shell_layout(
            input_theme.as_ref(),
            filled,
            border_type,
            self.is_dense,
            self.is_collapsed,
            self.content_padding,
            self.min_width_dp,
            self.max_width_dp,
            self.state.label.is_empty(),
        );
        let shell_padding = shell.padding;
        let shell_min_width = shell.min_width_dp.map_or(Val::Auto, Val::Px);
        let shell_max_width = shell.max_width_dp.map_or(Val::Auto, Val::Px);
        // B25-01: the field entity is the plain column wrapper; the
        // decorated container below paints border/fill. The border
        // colour component stays mirrored on the wrapper (it paints
        // nothing without a border width) beside the container.
        let spawn_border_color = BorderColor::all(if !decoration {
            Color::NONE
        } else if disabled {
            disabled_border
        } else {
            scheme.color(border_token)
        });

        let mut entity = parent.spawn((
            spawned_state,
            // Generic cursor marker alongside the text-field state the
            // backend's cursor resolution already matches.
            Md3PointerCursor,
            Md3TextFieldMotion::spawned(&self.state),
            // WP-7 follow-up: caret/arrow keys stay with the field while
            // focus is inside it (foundation keyboard scrolling skips
            // exempt subtrees).
            KeyboardScrollExempt,
            Md3TouchGestureState::default(),
            super::markers::Md3TextClickLatch::default(),
            Md3InteractionState {
                disabled,
                error,
                ..Md3InteractionState::default()
            },
            a11y,
            PickingInteraction::default(),
            // Mirrored on the container child (B25-01); the wrapper
            // copy drives the width/height reserves restored by the
            // visual sync on a runtime decoration flip.
            super::markers::Md3TextFieldShellStyle {
                padding: shell_padding,
                border_radius,
                min_width: shell_min_width,
                max_width: shell_max_width,
                min_height: shell.min_height,
                max_height: shell.max_height,
            },
            Node {
                // WP-4/T2: width is constraint-driven (auto) with
                // explicit min/max builder overrides. Height floor
                // (md-inputs WP-4/T29): Flutter's `minContainerHeight`
                // is `kMinInteractiveDimension` = 48 dp
                // (`input_decorator.dart:1117-1119`, `constants.dart:27`);
                // a labelled shell keeps the 56 dp floor its label row
                // already covers, a label-less filled/underline shell
                // drops to 48 dp. An outlined shell keeps 56 dp even
                // without a label: Flutter's outlined `contentHeight`
                // (20 dp top + 12 dp bottom padding around the input
                // line, `input_decorator.dart:1105-1122`) already
                // reaches 56 dp, so the 48 dp minimum never governs it
                // (this also keeps the dropdown trigger box at 56 dp).
                // Dense/collapsed stay automatic.
                // MAT-04: an expanding field fills the parent height.
                // MAT-24: `decoration: null` drops the InputDecorator
                // shell reserves (min/max height, corner radius).
                height: if self.state.expands {
                    Val::Percent(100.0)
                } else {
                    Val::Auto
                },
                // md-inputs WP-30-1/MAT-24: the bare `decoration: null`
                // path also drops the decoration width constraints.
                min_width: if decoration {
                    shell_min_width
                } else {
                    Val::Auto
                },
                max_width: if decoration {
                    shell_max_width
                } else {
                    Val::Auto
                },
                max_height: if decoration {
                    shell.max_height
                } else {
                    Val::Auto
                },
                min_height: if decoration {
                    shell.min_height
                } else {
                    Val::Auto
                },
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                // B25-01: padding/border/radius live on the decorated
                // container child; the wrapper itself is undecorated
                // so the footer row below it stays outside the box.
                padding: UiRect::ZERO,
                border: UiRect::ZERO,
                border_radius: BorderRadius::ZERO,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            spawn_border_color,
        ));
        if !disabled {
            if decoration {
                entity.insert(ThemeBorderColor::new(border_token));
            }
            // WP-4/T6: a disabled field is not a tab stop.
            entity.insert((TabIndex(self.tab_index_value), Md3FocusRing::new()));
        }
        // B25-01: the fill token binding lives on the decorated
        // container (spawned below), not on this wrapper.
        if disabled {
            entity.insert(Md3Disabled);
        }
        // WP-5/T10: autofocus moves InputFocus once the spawn lands.
        if self.autofocus && !disabled {
            let focus_entity = entity.id();
            entity
                .commands()
                .queue(move |world: &mut bevy::ecs::world::World| {
                    if let Some(mut focus) = world.get_resource_mut::<InputFocus>() {
                        focus.set(focus_entity, FocusCause::Navigated);
                    }
                });
        }

        let text_scale = theme.effective_text_scale();
        let font_size = 16.0 * text_scale;
        // MAT-04: the value row reserves one 20 dp line per minimum
        // visible line (spawn-shaped, like the scroll wrapper below).
        let value_row_min_height = super::editing_value::value_row_min_height_dp(
            self.state.min_lines,
            self.state.max_lines,
            self.state.expands,
            text_scale,
        );
        let small_font_size = 12.0 * text_scale;
        let label = self.state.label.clone();
        // Flutter draws the label inline (full size, on the value line) while
        // the field is blurred and empty, and floats it above the container
        // once focused or filled (`_RenderDecoration.labelShouldWithdraw`).
        let float = if label_is_floating(&self.state) {
            1.0
        } else {
            0.0
        };
        let (label_font_size_base, label_offset) = label_visual(float, font_size);
        // WP-27-1: themed text-style sizes (`labelStyle` when inline,
        // `floatingLabelStyle` once floated, `hintStyle`, the affix
        // styles, and `helperStyle`/`errorStyle`/`counterStyle` for
        // the footer) override the builder sizes field-wise.
        let super::decoration::Md3ThemedFontSizes {
            label: label_font_size,
            hint: hint_font_size,
            prefix: prefix_font_size,
            suffix: suffix_font_size,
            supporting: supporting_font_size,
            counter: counter_font_size,
        } = super::decoration::themed_font_sizes(
            input_theme.as_ref(),
            error,
            float,
            font_size,
            small_font_size,
            label_font_size_base,
            text_scale,
        );
        let themed_colors =
            super::decoration::themed_text_colors(input_theme.as_ref(), error, float);
        let hint_opacity = hint_target(&self.state);
        // The native editor mirror always carries the real value; the hint is a
        // separate node (Bevy's `TextInputPlugin` rewrites the editor's `Text`
        // every frame and would erase a placeholder painted there).
        let display = self.state.display_text();
        let placeholder_text = if decoration && display.is_empty() {
            self.state.placeholder.clone()
        } else {
            String::new()
        };
        let supporting = if error {
            self.state.error_text.clone()
        } else {
            self.state.supporting_text.clone()
        };
        let counter = self.state.counter_text();
        let supporting_present = !supporting.is_empty();
        // WP-1/T4 (Flutter `input_decorator.dart:378-386`): an empty error
        // string with `error_decoration` still reserves the footer row.
        let footer_present =
            supporting_present || counter.is_some() || (error && self.state.error_decoration);
        // B25-05: with the decoration on, spawn the footer row (and
        // its supporting node) even when empty, initially hidden, so
        // a validation/forced error appearing after spawn renders
        // instead of only landing in the state. Hosts that own their
        // supporting line outside the field (the dropdown-menu
        // trigger) opt out via `footer_always_spawned(false)`.
        let spawn_footer = decoration && (self.always_footer || footer_present);
        let spawn_supporting = spawn_footer && (supporting_present || self.always_footer);
        let supporting_justify = if supporting_present || counter.is_some() {
            JustifyContent::SpaceBetween
        } else {
            JustifyContent::End
        };
        // The entered text always stays `OnSurface`; only the label, the
        // indicator/outline, and the supporting text switch to `Error`. A
        // focused label resolves to `Primary`, and the counter keeps
        // `OnSurfaceVariant` even in the error state.
        let display_token = if self.state.value.is_empty() {
            SemanticToken::OnSurfaceVariant
        } else {
            SemanticToken::OnSurface
        };
        // Spawn is never hovered; the visual sync re-resolves the same
        // tokens on hover/focus changes (md-inputs WP-4/T16).
        let label_token = super::decoration::label_token(&self.state, disabled, false);
        let supporting_token = if error {
            SemanticToken::Error
        } else {
            SemanticToken::OnSurfaceVariant
        };
        // md-inputs WP-5/T10: spawn resolves the same counter token
        // as the visual sync (error-coloured once past an
        // `EnforcementNone` limit) instead of a hardcoded resting role.
        let counter_token = super::decoration::counter_token(&self.state, disabled);
        let content_color = if disabled {
            disabled_content
        } else {
            scheme.color(display_token)
        };
        // The hint keeps the label-fade alpha; the value itself is opaque.
        let placeholder_color = themed_colors.hint.map_or_else(
            || content_color.with_alpha(content_color.alpha() * hint_opacity),
            |color| color.with_alpha(color.alpha() * hint_opacity),
        );
        let label_color = themed_colors.label.unwrap_or_else(|| {
            if disabled {
                disabled_content
            } else {
                scheme.color(label_token)
            }
        });
        let supporting_color = themed_colors.supporting.unwrap_or_else(|| {
            if disabled {
                disabled_content
            } else {
                scheme.color(supporting_token)
            }
        });
        let counter_color = themed_colors.counter.unwrap_or_else(|| {
            if disabled {
                disabled_content
            } else {
                scheme.color(counter_token)
            }
        });
        let prefix = self.state.prefix.clone();
        let suffix = self.state.suffix.clone();
        let value_present = !self.state.value.is_empty();
        // WP-4/T5: affixes always spawn; visibility follows the float
        // state and is re-synced by the visual sync.
        let affixes_visible = super::decoration::affix_visible(&self.state);
        let affix_display = if affixes_visible {
            Display::Flex
        } else {
            Display::None
        };
        // md-inputs WP-4/T16: the suffix icon follows the error state
        // (`error`/`onErrorContainer` hovered) while the prefix icon
        // keeps `onSurfaceVariant` (Flutter `prefixIconColor` /
        // `suffixIconColor`, `input_decorator.dart:6015-6035`).
        // WP-27-1: themed affix colours and icon minima (resolved in
        // `decoration`, split for the line limit).
        let (prefix_token, suffix_token, prefix_icon_min_width, suffix_icon_min_width) =
            super::decoration::themed_affix(input_theme.as_ref(), &self.state, disabled, error);
        let prefix_color = themed_colors.prefix.unwrap_or_else(|| {
            if disabled {
                disabled_content
            } else {
                scheme.color(prefix_token)
            }
        });
        let suffix_color = themed_colors.suffix.unwrap_or_else(|| {
            if disabled {
                disabled_content
            } else {
                scheme.color(suffix_token)
            }
        });
        // The native `TextInput` mirror keeps the buffer representation
        // (without a pending IME preedit, masked for obscured fields —
        // md-inputs WP-1/T01) and inherits the grapheme limit, so a host
        // that drives it directly cannot exceed the Material contract.
        let native_value = super::editing_value::masked_if_obscured(
            &self.state.value,
            self.state.obscure_text,
            self.state.obscuring_character,
        );
        // md-inputs WP-5/T10: the native buffer inherits the
        // effective limit (`None` under `EnforcementNone` / while
        // composing), re-synced per frame by the native sync.
        let native_max_chars = self.state.effective_max_chars(self.state.is_composing());
        let read_only = disabled || self.state.read_only;
        let owner = entity.id();
        // WP-11/M02: the value entity anchors the selection
        // toolbar portal; captured out of the children closure.
        let mut value_entity = Entity::PLACEHOLDER;

        entity.with_children(|child| {
            // B25-01: column wrapper + decorated container. The
            // container carries border/fill/padding/radius and the
            // label/value rows; the footer row spawned after the
            // container block is its sibling below it, inside the
            // wrapper column (Flutter `InputDecorator`).
            child
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    width: Val::Percent(100.0),
                    ..Node::default()
                })
                .with_children(|wrap| {
                    let mut container = wrap.spawn((
                        super::markers::Md3TextFieldContainer { owner },
                        super::markers::Md3TextFieldShellStyle {
                            padding: shell_padding,
                            border_radius,
                            min_width: shell_min_width,
                            max_width: shell_max_width,
                            min_height: shell.min_height,
                            max_height: shell.max_height,
                        },
                        Node {
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            padding: if decoration {
                                shell_padding
                            } else {
                                UiRect::ZERO
                            },
                            border: if decoration { border } else { UiRect::ZERO },
                            border_radius: if decoration {
                                border_radius
                            } else {
                                BorderRadius::ZERO
                            },
                            min_height: if decoration {
                                shell.min_height
                            } else {
                                Val::Auto
                            },
                            max_height: if decoration {
                                shell.max_height
                            } else {
                                Val::Auto
                            },
                            ..Node::default()
                        },
                        BackgroundColor(fill),
                        spawn_border_color,
                    ));
                    if !disabled && decoration {
                        container.insert(ThemeBorderColor::new(border_token));
                    }
                    if decoration && let Some(token) = background_token {
                        container.insert(ThemeBackgroundColor::new(token));
                    }
                    container.with_children(|child| {
                        // Flutter blends the desktop hover tint over the *filled* container
                        // only (`_getHoverColor`, `input_decorator.dart:2137-2142`); the
                        // layer sits behind the label and value so the text stays readable.
                        if decoration && filled && !disabled {
                            let neg = |value: Val| match value {
                                Val::Px(px) => Val::Px(-px),
                                other => other,
                            };
                            child.spawn((
                                Md3TextFieldHoverLayer { owner },
                                Node {
                                    position_type: PositionType::Absolute,
                                    // Compensate the container padding so the tint covers
                                    // the full filled surface, not just the content box.
                                    left: neg(shell_padding.left),
                                    right: neg(shell_padding.right),
                                    top: neg(shell_padding.top),
                                    bottom: neg(shell_padding.bottom),
                                    border_radius: BorderRadius::px(4.0, 4.0, 0.0, 0.0),
                                    ..Node::default()
                                },
                                BackgroundColor(Color::NONE),
                                Pickable::IGNORE,
                            ));
                        }
                        // WP-4/T1 outlined notch: three top-border segments with a
                        // label-width gap, only while the label floats onto the
                        // border (spawn snapshot; `input_decorator.dart:1580` gap).
                        if decoration
                            && outlined
                            && !label.is_empty()
                            && label_is_floating(&self.state)
                        {
                            let pad_left = match shell_padding.left {
                                Val::Px(px) => px,
                                _ => 0.0,
                            };
                            let label_width =
                                crate::usize_to_f32(label.chars().count()) * label_font_size * 0.6;
                            let notch_token = if error {
                                SemanticToken::Error
                            } else {
                                SemanticToken::Outline
                            };
                            let notch_color = if disabled {
                                disabled_border
                            } else {
                                scheme.color(notch_token)
                            };
                            let notch = child
                                .spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(0.0),
                                        right: Val::Px(0.0),
                                        top: Val::Px(0.0),
                                        height: Val::Px(1.0),
                                        flex_direction: FlexDirection::Row,
                                        ..Node::default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .id();
                            let segment = |commands: &mut bevy::ecs::system::Commands,
                                           width: Val,
                                           grow: f32,
                                           color: Color| {
                                let entity = commands
                                    .spawn((
                                        super::markers::Md3TextFieldNotchSegment,
                                        Node {
                                            width,
                                            height: Val::Px(1.0),
                                            flex_grow: grow,
                                            ..Node::default()
                                        },
                                        BackgroundColor(color),
                                        ChildOf(notch),
                                        Pickable::IGNORE,
                                    ))
                                    .id();
                                if !disabled && color != Color::NONE {
                                    commands
                                        .entity(entity)
                                        .insert(ThemeBackgroundColor::new(notch_token));
                                }
                                entity
                            };
                            let mut commands = child.commands();
                            segment(&mut commands, Val::Px(pad_left + 4.0), 0.0, notch_color);
                            segment(&mut commands, Val::Px(label_width + 8.0), 0.0, Color::NONE);
                            segment(&mut commands, Val::Auto, 1.0, notch_color);
                        }
                        if decoration && !label.is_empty() {
                            let label_entity = child
                                .spawn((
                                    Md3TextFieldLabelText,
                                    Text::new(label),
                                    TextFont {
                                        font_size: FontSize::Px(label_font_size),
                                        ..TextFont::default()
                                    },
                                    TextColor(label_color),
                                    // Flutter's floating-label layout box is
                                    // `4 + 0.75 * label font size` (22 dp for the gallery's
                                    // 24 dp label style). Fixing the row keeps the label,
                                    // value and helper on Flutter's raster independently of
                                    // Bevy's font line metrics.
                                    Node {
                                        height: Val::Px(LABEL_ROW_HEIGHT_DP * text_scale),
                                        ..Node::default()
                                    },
                                    UiTransform::from_translation(Val2::px(0.0, label_offset)),
                                ))
                                .id();
                            if !disabled && themed_colors.label.is_none() {
                                child
                                    .commands()
                                    .entity(label_entity)
                                    .insert(ThemeTextColor::new(label_token));
                            }
                        }
                        let content_row = child
                            .spawn(Node {
                                flex_direction: if rtl {
                                    FlexDirection::RowReverse
                                } else {
                                    FlexDirection::Row
                                },
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(4.0),
                                min_height: Val::Px(value_row_min_height),
                                ..Node::default()
                            })
                            .id();
                        child
                            .commands()
                            .entity(content_row)
                            .with_children(|content| {
                                // md-inputs WP-28-1/MAT-24: a pre-spawned prefix
                                // entity slot wins over the string/icon affix
                                // (spawn extracted to `markers` for the line limit).
                                if decoration
                                    && (self.prefix_entity.is_some()
                                        || !prefix.is_empty()
                                        || self.prefix_icon.is_some())
                                {
                                    super::markers::spawn_text_field_affix(
                                        content,
                                        content_row,
                                        owner,
                                        true,
                                        self.prefix_entity,
                                        &prefix,
                                        self.prefix_icon.as_ref(),
                                        prefix_font_size,
                                        prefix_color,
                                        themed_colors.prefix.is_none().then_some(prefix_token),
                                        prefix_icon_min_width,
                                        affix_display,
                                        disabled,
                                    );
                                }
                                // Found-text WP-7/T29 + WP-28-1/TXT-04 rest: every
                                // value lives in an internal foundation scroll
                                // view. Single-line fields scroll horizontally
                                // with `NoWrap` (Flutter `maxLines: 1` text never
                                // wraps, `widgets/text.dart:666-677`); multiline
                                // fields scroll vertically inside a viewport capped
                                // to `max_lines` visible lines so macOS Home/End/
                                // Page can jump the field viewport
                                // (`editable_text.dart:5651-5687`). The wrapper is
                                // spawn-shaped: a runtime `max_lines` flip only
                                // re-syncs the line-break policy (visual sync),
                                // mirroring Cupertino.
                                let multiline = self.state.effective_multiline();
                                let single_line = !multiline;
                                let max_height = if multiline {
                                    let (_, maximum) = self.state.visible_line_bounds();
                                    (maximum != usize::MAX).then(|| {
                                        crate::usize_to_f32(maximum)
                                            * super::motion::VALUE_ROW_HEIGHT_DP
                                            * text_scale
                                    })
                                } else {
                                    None
                                };
                                let scroll_view = {
                                    let mut commands = content.commands();
                                    super::markers::spawn_value_scroll_view(
                                        &mut commands,
                                        content_row,
                                        owner,
                                        multiline,
                                        max_height,
                                    )
                                };
                                let value_parent = scroll_view;
                                let value_node = Node {
                                    width: Val::Percent(100.0),
                                    flex_shrink: 0.0,
                                    ..Node::default()
                                };
                                let mut value_commands = content.commands();
                                let mut value_text = value_commands.spawn((
                                    Md3TextFieldValueText,
                                    Md3NativeTextInput::new(owner, native_value.clone()),
                                    Text::new(display),
                                    TextFont {
                                        font_size: FontSize::Px(font_size),
                                        ..TextFont::default()
                                    },
                                    TextColor(content_color),
                                    value_node,
                                    ChildOf(value_parent),
                                    TextInput,
                                    native_editable_text(
                                        &native_value,
                                        native_max_chars,
                                        multiline,
                                    ),
                                ));
                                value_entity = value_text.id();
                                if !disabled {
                                    value_text.insert((
                                        ThemeTextColor::new(display_token),
                                        ThemeColorAlpha::new(1.0),
                                    ));
                                }
                                if read_only {
                                    value_text.insert(TextReadWriteMode::ReadOnly);
                                }
                                value_text.insert(TextLayout::new(
                                    if rtl { Justify::Right } else { Justify::Left },
                                    if single_line {
                                        LineBreak::NoWrap
                                    } else {
                                        LineBreak::WordBoundary
                                    },
                                ));
                                // The hint sits after the (empty) editor in the flow: the
                                // caret stays at the content start and the hint is painted
                                // over the same x position. The sync system blanks it as
                                // soon as a value exists. The bare `decoration: null` path
                                // omits the node entirely (md-inputs WP-30-1/MAT-24).
                                if decoration {
                                    let mut placeholder_commands = content.commands();
                                    super::markers::spawn_text_field_placeholder(
                                        &mut placeholder_commands,
                                        scroll_view,
                                        placeholder_text,
                                        hint_font_size,
                                        placeholder_color,
                                        hint_opacity,
                                        disabled,
                                        themed_colors.hint.is_none(),
                                        rtl,
                                    );
                                }
                                // WP-5/T7 + found-text WP-7/T15: selection
                                // highlight pool (positioned by the caret system
                                // over the selected span, one block per line).
                                super::markers::spawn_selection_pool(
                                    content,
                                    owner,
                                    font_size,
                                    // WP-26-11/MAT-01: themed selection colour wins.
                                    theme
                                        .text_selection_theme
                                        .and_then(|t| t.selection_color)
                                        .unwrap_or_else(|| {
                                            scheme.color(SemanticToken::Primary).with_alpha(0.4)
                                        }),
                                );
                                // WP-11/M02: opt-in foundation selection
                                // handles, positioned by the caret paint pass
                                // beside the selection pool.
                                if self.selection_handles_enabled {
                                    super::selection::spawn_md3_selection_handles(
                                        &mut content.commands(),
                                        content_row,
                                        owner,
                                        theme
                                            .text_selection_theme
                                            .and_then(|t| t.selection_handle_color),
                                    );
                                }
                                // WP-4/T6 + md-inputs WP-28-1/MAT-12: the caret
                                // colour resolves through the shared chain
                                // (error state defaults to `scheme.error`); the
                                // caret paint pass re-resolves it live.
                                let (caret_color, caret_token) =
                                    super::decoration::resolve_caret_color(
                                        &self.state,
                                        &scheme,
                                        theme.text_selection_theme.and_then(|t| t.cursor_color),
                                        input_theme.as_ref(),
                                    );
                                super::markers::spawn_text_field_caret(
                                    content,
                                    owner,
                                    self.cursor_width_dp,
                                    self.state.cursor_height.unwrap_or(font_size),
                                    self.cursor_radius_dp,
                                    caret_color,
                                    caret_token,
                                );
                                // md-inputs WP-28-1/MAT-24: a pre-spawned suffix
                                // entity slot wins over the string/icon affix.
                                if decoration
                                    && (self.suffix_entity.is_some()
                                        || !suffix.is_empty()
                                        || self.suffix_icon.is_some())
                                {
                                    super::markers::spawn_text_field_affix(
                                        content,
                                        content_row,
                                        owner,
                                        false,
                                        self.suffix_entity,
                                        &suffix,
                                        self.suffix_icon.as_ref(),
                                        suffix_font_size,
                                        suffix_color,
                                        themed_colors.suffix.is_none().then_some(suffix_token),
                                        suffix_icon_min_width,
                                        affix_display,
                                        disabled,
                                    );
                                }
                                if self.clear_button {
                                    let clear_visible = !disabled
                                        && !self.state.read_only
                                        && self.state.focused
                                        && value_present;
                                    let clear_color = if disabled {
                                        disabled_content
                                    } else {
                                        scheme.color(SemanticToken::OnSurfaceVariant)
                                    };
                                    let mut clear = content.spawn((
                                        Md3TextFieldClearButton { owner },
                                        UiWidgetButton,
                                        PickingInteraction::default(),
                                        TabIndex(0),
                                        Md3FocusRing::new(),
                                        Md3A11yMeta::new(Md3A11yRole::Button).with_label(
                                            md3_builtin_label(
                                                &theme.locale,
                                                Md3BuiltInLabel::Clear,
                                            ),
                                        ),
                                        clear_button_node(clear_visible),
                                        BackgroundColor(Color::NONE),
                                        clear_button_visibility(clear_visible),
                                    ));
                                    clear.observe(on_clear_action_click);
                                    clear.observe(on_clear_action_activate);
                                    clear.with_children(|glyph| {
                                        glyph.spawn((
                                            Text::new("\u{2715}"),
                                            TextFont {
                                                font_size: FontSize::Px(small_font_size),
                                                ..TextFont::default()
                                            },
                                            TextColor(clear_color),
                                        ));
                                    });
                                }
                            });
                    });
                    if spawn_footer {
                        wrap.spawn((
                            super::markers::Md3TextFieldFooterRow,
                            Node {
                                // Hidden until supporting/error/counter
                                // text exists (B25-05 always-spawn seam);
                                // the decoration sync owns the toggle.
                                display: if footer_present {
                                    Display::Flex
                                } else {
                                    Display::None
                                },
                                width: Val::Percent(100.0),
                                flex_direction: if rtl {
                                    FlexDirection::RowReverse
                                } else {
                                    FlexDirection::Row
                                },
                                align_items: AlignItems::Center,
                                justify_content: supporting_justify,
                                column_gap: Val::Px(8.0),
                                margin: UiRect::top(Val::Px(FOOTER_TOP_GAP_DP * text_scale)),
                                min_height: Val::Px(FOOTER_HEIGHT_DP * text_scale),
                                ..Node::default()
                            },
                        ))
                        .with_children(|row| {
                            if spawn_supporting {
                                let supporting_entity = row
                                    .spawn((
                                        Md3TextFieldSupportingText,
                                        Text::new(supporting),
                                        TextFont {
                                            font_size: FontSize::Px(supporting_font_size),
                                            ..TextFont::default()
                                        },
                                        TextColor(supporting_color),
                                    ))
                                    .id();
                                if !disabled && themed_colors.supporting.is_none() {
                                    row.commands()
                                        .entity(supporting_entity)
                                        .insert(ThemeTextColor::new(supporting_token));
                                }
                            }
                            if let Some(counter) = counter {
                                let counter_entity = row
                                    .spawn((
                                        Md3TextFieldCounterText,
                                        Text::new(counter),
                                        TextFont {
                                            font_size: FontSize::Px(counter_font_size),
                                            ..TextFont::default()
                                        },
                                        TextColor(counter_color),
                                    ))
                                    .id();
                                if !disabled && themed_colors.counter.is_none() {
                                    row.commands()
                                        .entity(counter_entity)
                                        .insert(ThemeTextColor::new(counter_token));
                                }
                            }
                        });
                    }
                });
        });
        // WP-11/M02: opt-in anchored selection toolbar (portal
        // above the value text, policy-filtered at spawn).
        if self.selection_toolbar_enabled {
            super::selection::spawn_md3_anchored_toolbar(
                &mut entity.commands(),
                owner,
                value_entity,
                theme,
                self.state.obscure_text,
                self.state.read_only,
                disabled,
            );
        }
        super::text_field_pointer::attach_text_field_observers(&mut entity);
        entity.id()
    }
}
#[cfg(test)]
mod tests {
    use crate::components::text_inputs::{Md3TextField, Md3TextFieldState, Md3TextFieldVariant};
    use bevy::ecs::entity::Entity;

    const fn placeholder_entity() -> Entity {
        Entity::PLACEHOLDER
    }

    #[test]
    fn filled_and_outlined_builders_configure_state() {
        let filled = Md3TextField::new("Name").build();
        assert_eq!(filled.variant, Md3TextFieldVariant::Filled);
        assert_eq!(filled.label, "Name");

        let outlined = Md3TextField::new("Name")
            .variant(Md3TextFieldVariant::Outlined)
            .value("Ada")
            .placeholder("Your name")
            .supporting_text("Required")
            .prefix("Dr.")
            .suffix("PhD")
            .build();
        assert_eq!(outlined.variant, Md3TextFieldVariant::Outlined);
        assert_eq!(outlined.value, "Ada");
        assert_eq!(outlined.cursor, 3);
        assert_eq!(outlined.placeholder, "Your name");
        assert_eq!(outlined.supporting_text, "Required");
        assert_eq!(outlined.prefix, "Dr.");
        assert_eq!(outlined.suffix, "PhD");
    }

    #[test]
    fn error_state_and_submit_payload() {
        let entity = placeholder_entity();
        let builder_state = Md3TextField::new("Email")
            .error_text("Invalid address")
            .build();
        assert!(builder_state.is_error());
        assert_eq!(builder_state.error_text, "Invalid address");

        let mut state = Md3TextFieldState::with_value("a@b");
        let submitted = state.submit(entity);
        assert_eq!(submitted.entity, entity);
        assert_eq!(submitted.value, "a@b");

        let changed = state.changed_event(entity);
        assert_eq!(changed.entity, entity);
        assert_eq!(changed.value, "a@b");
    }

    /// MAT-04 builder contract: `min_lines(0)`/`max_lines(0)` clamp
    /// to 1 (Flutter asserts `minLines > 0`), `expands` stores on the
    /// state for the spawn/sync geometry, and defaults stay
    /// single-line (`text_field.dart:513-521`).
    #[test]
    fn line_builders_clamp_and_store_expands() {
        let clamped = Md3TextField::new("Name").min_lines(0).max_lines(0).build();
        assert_eq!(clamped.min_lines, 1);
        assert_eq!(clamped.max_lines, 1);
        assert!(!clamped.expands);

        let expanded = Md3TextField::new("Name").expands(true).build();
        assert!(expanded.expands);
        assert!(expanded.effective_multiline());
        assert_eq!(expanded.visible_line_bounds(), (1, usize::MAX));

        let reserved = Md3TextField::new("Name").max_lines(4).min_lines(2).build();
        assert_eq!(reserved.visible_line_bounds(), (2, 4));
    }

    #[test]
    fn direct_value_assignment_can_be_truncated() {
        let mut state = Md3TextFieldState::new();
        state.max_chars = Some(4);
        state.value = "abcdef".to_owned();
        state.cursor = state.value.len();
        state.selection = Some((2, 6));
        state.truncate_to_limit();
        assert_eq!(state.value, "abcd");
        assert_eq!(state.cursor, 4);
        assert_eq!(state.selection, None);
    }
}
