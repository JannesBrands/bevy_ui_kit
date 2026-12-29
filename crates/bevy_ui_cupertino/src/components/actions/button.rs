//! `CupertinoButton`: the button component, its size and variant
//! styles, press-fade state, and pointer and focus observers.

use bevy::color::Alpha as _;

use super::button_pointer::point_inside_inflated;
use super::button_solve::{resolve_press_slop_button, solved_against_scaffold, tinted_background};
use super::{
    AlignItems, BackgroundColor, ChildOf, Commands, Component, ComputedNode, CupertinoBgColor,
    CupertinoColors, CupertinoDynamicColor, CupertinoIcon, CupertinoIconColor, CupertinoIconGlyph,
    CupertinoTextColor, CupertinoThemeData, EasingCurve, Entity, EntityEvent, FontSize, FontWeight,
    GestureActivated, GestureDetector, GestureLongPressed, GestureTapCancelled, GestureTapDown,
    GestureTapUp, InteractionDisabled, IntoUiElement, JustifyContent, Node, On, Pickable,
    PointerDragEnd, PointerMove, PointerOut, PointerPress, Query, Role, Styled, TabIndex, Text,
    TextColor, TextFont, TimedCurve, UiGlobalTransform, UiOpacity, UiRect, Val,
};
use crate::components::content::CupertinoWidgetContent;
use crate::components::shared::apply_text_style_decorations;
use crate::foundations::theme::{
    CupertinoFocusHalo, CupertinoFocusHaloColor, CupertinoFocusHaloExactColor,
};
use bevy::ecs::system::Res;
use bevy::input_focus::{AutoFocus, FocusGained, FocusLost};
use bevy::picking::cursor::EntityCursor;
use bevy::picking::pointer::PointerButton;
use bevy::text::LetterSpacing;
use bevy::ui::UiScale;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{MouseCursor, SemanticsProperties};

// ── Shared geometry ─────────────────────────────────────────────────────

// WP-9/C-12: the per-size button maps (`kCupertinoButtonPadding`,
// `kCupertinoButtonSizeBorderRadius`, `kCupertinoButtonMinSize`) and
// the tap-move slop live canonically in
// [`crate::foundations::constants`]; this module re-exports them so the
// historical `components::actions` paths resolve to the same constants
// (single source of truth, no duplicate definitions).
pub use crate::foundations::constants::{
    CUPERTINO_BUTTON_BORDER_RADIUS_DP, CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
    CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP, CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP,
    CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_MIN_SIZE_DP, CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
    CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP,
};

/// Opacity a Cupertino button fades to while held.
pub const CUPERTINO_BUTTON_PRESSED_OPACITY: f32 = 0.4;

/// Duration of the press fade in seconds (`kFadeOutDuration`, 120 ms).
pub const CUPERTINO_BUTTON_PRESS_FADE_SECS: f32 = 0.12;

/// Duration of the release fade back to full opacity in seconds
/// (`kFadeInDuration`, 180 ms).
pub const CUPERTINO_BUTTON_RELEASE_FADE_SECS: f32 = 0.18;

/// Base duration of Flutter's button opacity controller (200 ms).
///
/// Flutter composes the press/release `animateTo` curves over a 200 ms
/// controller whose value is additionally shaped by `Curves.decelerate`
/// (`button.dart:342-349`): each leg's value is
/// `decelerate(inner_curve(progress))` (see
/// [`CupertinoButtonState::advance`]).
///
/// The per-leg durations (120 ms press / 180 ms release) override the
/// 200 ms base in `animateTo`, so this constant stays for parity with
/// the Flutter source rather than as a fade duration.
pub const CUPERTINO_BUTTON_CONTROLLER_SECS: f32 = 0.2;

// ── Activation event ────────────────────────────────────────────────────

/// Emitted when a Cupertino button or context-menu action is activated.
///
/// The event is entity-scoped: it is triggered on the activated widget, so
/// `On<CupertinoActivated>` observers only fire for the entity they watch.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActivated {
    /// The activated button or action entity.
    pub entity: Entity,
}

// ── CupertinoButton ─────────────────────────────────────────────────────

/// Size style of a [`CupertinoButton`] (Flutter's `CupertinoButtonSize`,
/// `button.dart:501-505` / `constants.dart:62-88`).
///
/// Padding, corner radius, minimum size, and (for `Small`) the text style
/// derive from the size. Every variant defaults to `Large`, like
/// Flutter's `sizeStyle` default on all three constructors
/// (`button.dart:76,113,144`); `Medium` stays available as an explicit
/// [`CupertinoButton::size`] opt-in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoButtonSize {
    /// Compact capsule: padding 12x6, radius 40, min 28, `actionSmall` text.
    Small,
    /// Capsule: padding 15x10, radius 40, min 32.
    Medium,
    /// Regular: padding 20x16, radius 12, min 44.
    #[default]
    Large,
}

impl CupertinoButtonSize {
    /// Every size in declaration order.
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Default content padding of the size
    /// (`kCupertinoButtonPadding`: small 12x6, medium 15x10, large 20x16).
    #[must_use]
    pub const fn padding(self) -> UiRect {
        match self {
            Self::Small => UiRect::axes(
                Val::Px(CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP),
                Val::Px(CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP),
            ),
            Self::Medium => UiRect::axes(
                Val::Px(CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP),
                Val::Px(CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP),
            ),
            Self::Large => UiRect::axes(
                Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP),
                Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP),
            ),
        }
    }

    /// Default corner radius of the size
    /// (`kCupertinoButtonSizeBorderRadius`: 40/40/12).
    #[must_use]
    pub const fn border_radius(self) -> f32 {
        match self {
            Self::Small | Self::Medium => CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
            Self::Large => CUPERTINO_BUTTON_BORDER_RADIUS_DP,
        }
    }

    /// Default minimum edge (both axes) of the size
    /// (`kCupertinoButtonMinSize`: 28/32/44).
    #[must_use]
    pub const fn default_min_size(self) -> f32 {
        match self {
            Self::Small => CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
            Self::Medium => CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP,
            Self::Large => CUPERTINO_BUTTON_MIN_SIZE_DP,
        }
    }

    /// Size derived from a variant when no size was chosen explicitly.
    ///
    /// `Large` for every variant (Flutter's `sizeStyle` default,
    /// `button.dart:113` — a tinted button is 20x16 padding, radius 12,
    /// min 44 unless the host opts into `Medium` explicitly).
    #[must_use]
    pub const fn derived_for_variant(variant: CupertinoButtonVariant) -> Self {
        match variant {
            CupertinoButtonVariant::Plain
            | CupertinoButtonVariant::Tinted
            | CupertinoButtonVariant::Filled => Self::Large,
        }
    }
}

/// Alignment of a button's content inside its box (Flutter's `alignment`,
/// default `Alignment.center`, `button.dart:238`).
///
/// Bevy/Taffy has no fractional alignments, so the nine anchor positions
/// map onto `justify_content` (main axis) x `align_items` (cross axis)
/// pairs for the detector's row layout.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoButtonAlignment {
    /// Centered on both axes (Flutter's default).
    #[default]
    Center,
    /// Centered vertically, at the start edge.
    CenterLeft,
    /// Centered vertically, at the end edge.
    CenterRight,
    /// Top edge, centered horizontally.
    TopCenter,
    /// Bottom edge, centered horizontally.
    BottomCenter,
    /// Top-start corner.
    TopLeft,
    /// Top-end corner.
    TopRight,
    /// Bottom-start corner.
    BottomLeft,
    /// Bottom-end corner.
    BottomRight,
}

impl CupertinoButtonAlignment {
    /// Cross-axis alignment of the content.
    #[must_use]
    pub const fn align_items(self) -> AlignItems {
        match self {
            Self::Center | Self::CenterLeft | Self::CenterRight => AlignItems::Center,
            Self::TopCenter | Self::TopLeft | Self::TopRight => AlignItems::FlexStart,
            Self::BottomCenter | Self::BottomLeft | Self::BottomRight => AlignItems::FlexEnd,
        }
    }

    /// Main-axis alignment of the content.
    #[must_use]
    pub const fn justify_content(self) -> JustifyContent {
        match self {
            Self::Center | Self::TopCenter | Self::BottomCenter => JustifyContent::Center,
            Self::CenterLeft | Self::TopLeft | Self::BottomLeft => JustifyContent::FlexStart,
            Self::CenterRight | Self::TopRight | Self::BottomRight => JustifyContent::FlexEnd,
        }
    }
}

/// Live-text-scale binding of a button's label entity (WP-3, C-03).
///
/// Spawned on the label child only (explicit
/// [`CupertinoWidgetContent`] replaces the label and carries no
/// marker).
///
/// The carried [`CupertinoButtonSize`] selects the bound theme text
/// style — `action` (17 pt) for every size except `Small`, which binds
/// `actionSmall` (15 pt), mirroring Flutter's button text-style
/// derivation (`cupertino/button.dart:501-505` +
/// `cupertino/text_theme.dart`).
///
/// `sync_cupertino_button_fonts_system` can then re-derive the label
/// size from the style's base size at the resolved subtree scale on
/// every Dynamic Type change, never back-dividing an already-scaled
/// `TextFont` size.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoButtonLabel {
    /// Size style selecting the bound `action`/`actionSmall` style.
    pub size: CupertinoButtonSize,
}

/// Emitted when a [`CupertinoButton`] gains or loses keyboard focus
/// (Flutter's `onFocusChange`, `button.dart:268`).
///
/// The event is entity-scoped (triggered on the button root) and
/// fires when the button root itself enters or leaves
/// [`bevy::input_focus::InputFocus`]. It is the Bevy-side counterpart
/// of Flutter's `ValueChanged<bool>` callback field — hosts observe
/// the event instead of passing a closure.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoButtonFocusChanged {
    /// The button entity.
    pub entity: Entity,
    /// `true` when the button gained focus, `false` when it lost it.
    pub focused: bool,
}

/// Emitted once per hold phase on a long press.
///
/// Fires when a held [`CupertinoButton`] with
/// [`CupertinoButton::on_long_press`] enabled passes the long-press
/// deadline (Flutter's `onLongPress`, `button.dart:206-231`), and
/// suppresses the tap activation for that press.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoButtonLongPress {
    /// The button entity.
    pub entity: Entity,
}

/// Visual emphasis of a [`CupertinoButton`], mirroring Flutter's private
/// `_CupertinoButtonStyle`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoButtonVariant {
    /// No background or border; primary foreground colour.
    #[default]
    Plain,
    /// Translucent primary-coloured background; primary foreground colour.
    Tinted,
    /// Solid primary background; contrasting foreground colour.
    Filled,
}

impl CupertinoButtonVariant {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Plain, Self::Tinted, Self::Filled];

    /// Returns the default content padding of the variant.
    ///
    /// Padding derives from the button size, not the variant (Flutter
    /// has no per-variant padding), and every variant defaults to the
    /// large `iOS` 17 padding (`20 x 16 dp`,
    /// `kCupertinoButtonPadding[large]`, `constants.dart:62-68`).
    #[must_use]
    pub const fn default_padding(self) -> UiRect {
        match self {
            Self::Plain | Self::Tinted | Self::Filled => UiRect::axes(
                Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP),
                Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP),
            ),
        }
    }

    /// Returns `true` when the variant paints a background container.
    #[must_use]
    pub const fn is_contained(self) -> bool {
        !matches!(self, Self::Plain)
    }
}

/// A Cupertino button and its builder.
///
/// The component stays on the spawned root entity, so hosts (and tests) can
/// read the resolved variant, padding, and colours back from the ECS.
/// The root entity is also the focus target (Flutter's `focusNode`
/// maps to the returned entity, which hosts drive through
/// `InputFocus` directly).
///
/// ```ignore
/// CupertinoButton::filled("Save").spawn(&mut commands, parent, &theme);
/// ```
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Flutter-parity builder flags"
)]
pub struct CupertinoButton {
    /// Visual emphasis.
    pub variant: CupertinoButtonVariant,
    /// Visible label.
    pub label: String,
    /// Optional leading icon glyph.
    pub icon: Option<CupertinoIcon>,
    /// Arbitrary child content (Flutter's `child: Widget`,
    /// `cupertino/button.dart:172`).
    ///
    /// `None` (the default) renders the legacy `label`/`icon` pair,
    /// `Some` replaces both at spawn (WP-11, C11).
    pub content: Option<CupertinoWidgetContent>,
    /// Whether the button rejects pointer, keyboard, and semantic input.
    pub disabled: bool,
    /// Size style deriving padding/radius/minimum/font defaults.
    pub size: CupertinoButtonSize,
    /// Minimum width and height in logical pixels (legacy field).
    ///
    /// Kept as the sync source for [`Self::minimum_size`]: when
    /// `minimum_size` is `None`, the effective minimum is
    /// `(min_size, min_size)`, and [`Self::size`] keeps this field at
    /// the size's default minimum while it is untouched. An explicit
    /// [`Self::minimum_size`] wins over both.
    pub min_size: f32,
    /// Explicit non-square minimum size `(width, height)`, or `None`
    /// for the legacy square [`Self::min_size`] (Flutter's
    /// `minimumSize`, `button.dart:216-231`).
    pub minimum_size: Option<(f32, f32)>,
    /// Corner radius in logical pixels.
    pub border_radius: f32,
    /// Content padding.
    pub padding: UiRect,
    /// Content alignment inside the button box (default centered).
    pub alignment: CupertinoButtonAlignment,
    /// Opacity while held, or `None` for no press fade (Flutter's
    /// nullable `pressedOpacity`, default 0.4; `None` pins the fade
    /// target at 1.0 so custom effects can own the press visual).
    pub pressed_opacity: Option<f32>,
    /// Tap-move slop in logical pixels.
    ///
    /// Unless [`Self::press_slop`] was called explicitly
    /// ([`Self::press_slop_explicit`]), spawn resolves this from the
    /// theme's effective target platform
    /// (`cupertino_button_default_press_slop`, 70 dp on mobile,
    /// 0 = exact bounds on desktop; Flutter's `tapMoveSlop()`,
    /// `button.dart:301-308`, reads the runtime platform per event).
    /// The field's pre-spawn value is the compile-time default
    /// [`CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP`].
    ///
    /// With a positive slop the press survives excursions within the
    /// bounds inflated by this many pixels and re-presses on return;
    /// an explicit [`Self::press_slop`] builder call overrides the
    /// default.
    pub press_slop: f32,
    /// Whether [`Self::press_slop`] was set explicitly (builder call
    /// or direct field write followed by [`Self::press_slop`]
    /// semantics): spawn then keeps the field value instead of
    /// resolving the platform default from the theme.
    pub press_slop_explicit: bool,
    /// Whether a long press emits [`CupertinoButtonLongPress`]
    /// (Flutter registers the long-press recognizer only when
    /// `onLongPress` is set).
    pub on_long_press: bool,
    /// Background used while disabled (contained variants and explicit fills).
    pub disabled_color: CupertinoDynamicColor,
    /// Explicit background override.
    pub background: Option<CupertinoDynamicColor>,
    /// Explicit foreground override.
    pub foreground: Option<CupertinoDynamicColor>,
    /// Explicit focus-outline colour (Flutter's `focusColor`,
    /// `button.dart:259`).
    ///
    /// `None` derives the halo from the resolved background (or
    /// `activeBlue` for plain buttons) exactly like Flutter's
    /// `_effectiveFocusOutlineColor` (`button.dart:490-499`).
    pub focus_color: Option<CupertinoDynamicColor>,
    /// Whether the button claims input focus at spawn (Flutter's
    /// `autofocus`, `button.dart:271`).
    pub autofocus: bool,
    /// Explicit mouse cursor (Flutter's `mouseCursor`,
    /// `button.dart:290`); `None` keeps Flutter's default resolution
    /// (defer, except the web click cursor on enabled buttons).
    pub mouse_cursor: Option<MouseCursor>,
}

impl CupertinoButton {
    /// Creates a plain button with a text label.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            variant: CupertinoButtonVariant::Plain,
            label: label.into(),
            icon: None,
            content: None,
            disabled: false,
            size: CupertinoButtonSize::Large,
            min_size: CUPERTINO_BUTTON_MIN_SIZE_DP,
            minimum_size: None,
            border_radius: CUPERTINO_BUTTON_BORDER_RADIUS_DP,
            padding: CupertinoButtonVariant::Plain.default_padding(),
            alignment: CupertinoButtonAlignment::Center,
            pressed_opacity: Some(CUPERTINO_BUTTON_PRESSED_OPACITY),
            press_slop: CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP,
            press_slop_explicit: false,
            on_long_press: false,
            disabled_color: CupertinoColors::QUATERNARY_SYSTEM_FILL,
            background: None,
            foreground: None,
            focus_color: None,
            autofocus: false,
            mouse_cursor: None,
        }
    }

    /// Creates a filled button with a text label.
    #[must_use]
    pub fn filled(label: impl Into<String>) -> Self {
        Self::new(label).variant(CupertinoButtonVariant::Filled)
    }

    /// Creates a tinted button with a text label.
    #[must_use]
    pub fn tinted(label: impl Into<String>) -> Self {
        Self::new(label).variant(CupertinoButtonVariant::Tinted)
    }

    /// Sets the visual emphasis and its matching default padding.
    ///
    /// The padding is only reset when it still equals the previous variant's
    /// default, so an explicit [`Self::padding`] survives a variant change.
    #[must_use]
    pub fn variant(mut self, variant: CupertinoButtonVariant) -> Self {
        let padding_was_default = self.padding == self.variant.default_padding();
        if padding_was_default {
            self.padding = variant.default_padding();
        }
        self.variant = variant;
        // Size derivation (documented on [`CupertinoButtonSize`]): with
        // untouched geometry the size follows the variant (every
        // variant derives `Large`, Flutter's `sizeStyle` default).
        let derived = CupertinoButtonSize::derived_for_variant(variant);
        if padding_was_default
            && self.size != derived
            && self.min_size.to_bits() == self.size.default_min_size().to_bits()
            && self.border_radius.to_bits() == self.size.border_radius().to_bits()
        {
            self.size = derived;
            self.min_size = derived.default_min_size();
            self.border_radius = derived.border_radius();
        }
        if variant.is_contained() && self.disabled_color == CupertinoColors::QUATERNARY_SYSTEM_FILL
        {
            self.disabled_color = CupertinoColors::TERTIARY_SYSTEM_FILL;
        }
        self
    }

    /// Sets the size style and its derived defaults.
    ///
    /// Padding, corner radius, and the legacy square `min_size` follow
    /// the size while they still hold the previous size's defaults, so
    /// explicit overrides of any of them survive a size change. The
    /// `Small` size also selects the theme's `action_small` text style
    /// at spawn. An explicit [`Self::minimum_size`] is unaffected.
    #[must_use]
    pub fn size(mut self, size: CupertinoButtonSize) -> Self {
        if self.padding == self.size.padding() {
            self.padding = size.padding();
        }
        if self.border_radius.to_bits() == self.size.border_radius().to_bits() {
            self.border_radius = size.border_radius();
        }
        if self.min_size.to_bits() == self.size.default_min_size().to_bits() {
            self.min_size = size.default_min_size();
        }
        self.size = size;
        self
    }

    /// Sets the explicit non-square minimum size (Flutter's
    /// `minimumSize`); `None` restores the legacy square `min_size`.
    ///
    /// The explicit value wins over the size-derived minimum.
    #[must_use]
    pub const fn minimum_size(mut self, minimum_size: Option<(f32, f32)>) -> Self {
        self.minimum_size = minimum_size;
        self
    }

    /// Effective `(width, height)` minimum.
    ///
    /// It is the explicit [`Self::minimum_size`] when set, else the
    /// legacy square [`Self::min_size`] (which [`Self::size`] keeps
    /// synced to the size default while untouched).
    #[must_use]
    pub const fn effective_minimum_size(&self) -> (f32, f32) {
        match self.minimum_size {
            Some(minimum) => minimum,
            None => (self.min_size, self.min_size),
        }
    }

    /// Sets the content alignment (default centered).
    #[must_use]
    pub const fn alignment(mut self, alignment: CupertinoButtonAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets the tap-move slop in logical pixels, overriding the
    /// platform default ([`CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP`]:
    /// 70 dp on iOS/Android, 0 = exact desktop bounds).
    ///
    /// Pass `0.0` for exact-bounds behaviour on mobile or
    /// [`CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP`] (70 dp) on desktop.
    #[must_use]
    pub const fn press_slop(mut self, press_slop: f32) -> Self {
        self.press_slop = press_slop;
        self.press_slop_explicit = true;
        self
    }

    /// Enables or disables long-press emission
    /// ([`CupertinoButtonLongPress`]).
    #[must_use]
    pub const fn on_long_press(mut self, enabled: bool) -> Self {
        self.on_long_press = enabled;
        self
    }

    /// Sets the leading icon glyph.
    #[must_use]
    pub const fn icon(mut self, icon: CupertinoIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets arbitrary child content (Flutter's `child`, WP-11/C11),
    /// replacing the `label`/`icon` rendering at spawn.
    ///
    /// The label string remains the accessibility label unless the
    /// content is text, whose string takes over the semantics label.
    #[must_use]
    pub fn content(mut self, content: CupertinoWidgetContent) -> Self {
        self.content = Some(content);
        self
    }

    /// Sets the disabled state.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the minimum width and height in logical pixels.
    #[must_use]
    pub const fn min_size(mut self, min_size: f32) -> Self {
        self.min_size = min_size;
        self
    }

    /// Sets the corner radius in logical pixels.
    #[must_use]
    pub const fn border_radius(mut self, border_radius: f32) -> Self {
        self.border_radius = border_radius;
        self
    }

    /// Sets the content padding.
    #[must_use]
    pub const fn padding(mut self, padding: UiRect) -> Self {
        self.padding = padding;
        self
    }

    /// Sets the opacity while held; `None` disables the press fade
    /// (Flutter's nullable `pressedOpacity`).
    #[must_use]
    pub const fn pressed_opacity(mut self, pressed_opacity: Option<f32>) -> Self {
        self.pressed_opacity = pressed_opacity;
        self
    }

    /// Effective press-fade target: the configured pressed opacity, or
    /// 1.0 when the fade is disabled (`pressed_opacity == None`).
    #[must_use]
    pub const fn pressed_opacity_or_full(&self) -> f32 {
        match self.pressed_opacity {
            Some(opacity) => opacity,
            None => 1.0,
        }
    }

    /// Sets the disabled background.
    #[must_use]
    pub const fn disabled_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.disabled_color = color;
        self
    }

    /// Sets an explicit background.
    #[must_use]
    pub const fn background(mut self, color: CupertinoDynamicColor) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets an explicit foreground (label and icon) colour.
    #[must_use]
    pub const fn foreground(mut self, color: CupertinoDynamicColor) -> Self {
        self.foreground = Some(color);
        self
    }

    /// Sets the explicit focus-outline colour (Flutter's `focusColor`).
    ///
    /// Painted verbatim while the button holds keyboard focus
    /// (`button.dart:490-491`); without it the halo derives from the
    /// resolved background (or `activeBlue`).
    #[must_use]
    pub const fn focus_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.focus_color = Some(color);
        self
    }

    /// Requests input focus when the button spawns (Flutter's
    /// `autofocus`); a disabled button never claims focus.
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    /// Sets the explicit mouse cursor requested while the pointer
    /// hovers the button (Flutter's `mouseCursor`).
    #[must_use]
    pub const fn mouse_cursor(mut self, cursor: MouseCursor) -> Self {
        self.mouse_cursor = Some(cursor);
        self
    }

    /// Resolves the mouse cursor stamped at spawn.
    ///
    /// An explicit [`Self::mouse_cursor`] wins; otherwise Flutter's
    /// default applies (`button.dart:521-533` + `button.dart:287-290`):
    /// disabled buttons defer, enabled buttons show the click cursor
    /// on web and defer on native platforms. [`MouseCursor::Defer`]
    /// stamps nothing, so the platform/foundation cursor resolution
    /// stays in charge.
    #[must_use]
    pub const fn effective_mouse_cursor(&self) -> MouseCursor {
        if let Some(cursor) = self.mouse_cursor {
            return cursor;
        }
        if self.disabled {
            return MouseCursor::Defer;
        }
        if cfg!(target_family = "wasm") {
            MouseCursor::click()
        } else {
            MouseCursor::Defer
        }
    }

    /// Resolves the background binding painted by this button.
    ///
    /// Plain enabled buttons have no container; tinted buttons use the primary
    /// colour at 18 % (light) / 26 % (dark) alpha; filled buttons use the
    /// primary colour itself. Disabled contained buttons fall back to
    /// [`Self::disabled_color`].
    ///
    /// The tinted and disabled fills are translucent: their alphas
    /// are re-solved against the theme's scaffold colour (the
    /// assumed backdrop) so Bevy's linear blend lands on Flutter's
    /// sRGB blend over the page background. The alpha-only solves
    /// keep the foreground RGB verbatim, so an explicit host colour
    /// keeps its hue; a theme-derived tinted fill instead uses the
    /// exact colour+alpha solve (its RGB is adjusted to land
    /// byte-exactly). Solving per appearance quadrant re-solves
    /// on a light/dark switch through ordinary binding resolution.
    #[must_use]
    pub fn resolved_background(&self, theme: &CupertinoThemeData) -> Option<CupertinoDynamicColor> {
        if self.disabled {
            return if self.variant.is_contained() || self.background.is_some() {
                Some(solved_against_scaffold(
                    &self.disabled_color,
                    theme,
                    |fg, bg, _| {
                        fg.with_alpha(bevy_ui_foundation::srgb_matched_alpha(fg, bg, fg.alpha()))
                    },
                ))
            } else {
                None
            };
        }
        let base = self.background.or(match self.variant {
            CupertinoButtonVariant::Plain => None,
            CupertinoButtonVariant::Tinted | CupertinoButtonVariant::Filled => {
                Some(theme.primary_color)
            }
        });
        // Flutter forces the tinted alpha (0.18 light / 0.26 dark) on
        // the background whenever the style is tinted, explicit `color`
        // included (`button.dart:469-483`); other styles keep the
        // explicit colour's own alpha.
        match base {
            Some(color) if self.variant == CupertinoButtonVariant::Tinted => {
                Some(tinted_background(&color, theme, self.background.is_none()))
            }
            other => other,
        }
    }

    /// Resolves the foreground binding painted by this button.
    ///
    /// An explicit [`Self::foreground`] wins in every state (Flutter's
    /// `foregroundColor ?? ...`). Otherwise filled buttons use the contrasting
    /// colour, plain and tinted buttons the primary colour, and disabled
    /// buttons the secondary label colour.
    ///
    /// Disabled deviation from Flutter's tuple order
    /// (`button.dart:484-488`): filled buttons keep the contrasting
    /// colour there, and plain/tinted fall back to `tertiaryLabel` —
    /// measured effective contrast over the painted disabled surface
    /// is 1.73 / ~1.6 / ~1.1 (audit F02), unreadable.
    ///
    /// Disabled buttons therefore paint `SECONDARY_LABEL` on every
    /// variant (>= 2.5:1 over the disabled fill in light and dark),
    /// while the disabled background stays the muted tertiary fill.
    #[must_use]
    pub const fn resolved_foreground(&self, theme: &CupertinoThemeData) -> CupertinoDynamicColor {
        if let Some(foreground) = self.foreground {
            return foreground;
        }
        if self.disabled {
            return CupertinoColors::SECONDARY_LABEL;
        }
        match self.variant {
            CupertinoButtonVariant::Filled => theme.primary_contrasting_color,
            CupertinoButtonVariant::Plain | CupertinoButtonVariant::Tinted => theme.primary_color,
        }
    }

    /// Spawns the button under `parent` and returns its root entity.
    ///
    /// The root is a [`GestureDetector`] surface carrying [`Self`] and
    /// [`CupertinoButtonState`]. Colour bindings are attached instead of
    /// only resolved colours, so theme changes re-resolve them; the
    /// resolved colours are seeded alongside so the first frame paints
    /// correctly even before the foundations sync runs.
    ///
    /// [`crate::foundation::UiOpacity`] is attached at rest at `1.0`
    /// (the press fade then just rewrites it in place).
    ///
    /// The theme plugin orders opacity propagation after the
    /// theme-colour sync (`OpacityPropagationSet` edge in
    /// `CupertinoThemePlugin`), and propagation recaptures its base
    /// when a theme rewrite lands a new authored colour, so an idle
    /// button no longer risks freezing a not-yet-resolved seed colour
    /// as its dimming base.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let mut detector = GestureDetector::new().opaque();
        let (min_width, min_height) = self.effective_minimum_size();
        detector = detector
            .min_size_px(min_width, min_height)
            .padding_rect(self.padding)
            .rounded(self.border_radius)
            .align_items(self.alignment.align_items())
            .justify_content(self.alignment.justify_content())
            .gap(4.0);
        let root = detector.spawn_into(commands, Some(parent));

        // WP-11/C11: explicit content replaces the label/icon pair;
        // text content also supplies the semantics label.
        let semantics_label = self
            .content
            .as_ref()
            .and_then(CupertinoWidgetContent::semantic_label)
            .or(Some(self.label.as_str()));
        let mut entity = commands.entity(root);
        entity.insert((
            resolve_press_slop_button(self, theme),
            CupertinoButtonState::default(),
            // At rest the press fade's mirror sits at full opacity; the
            // fade step rewrites this component in place while fading.
            UiOpacity(1.0),
            button_semantics(semantics_label, self.disabled),
        ));
        stamp_button_focus_and_cursor(self, &mut entity, theme);
        if let Some(background) = self.resolved_background(theme) {
            entity.insert((
                CupertinoBgColor(background),
                BackgroundColor(theme.resolved_color(&background)),
            ));
        }

        let foreground = self.resolved_foreground(theme);
        let resolved_foreground = theme.resolved_color(&foreground);
        // Small buttons use the `actionSmall` text style (15 pt);
        // every other size uses `action` (17 pt)
        // (`button.dart:501-505` + `text_theme.dart`).
        let text_style = if self.size == CupertinoButtonSize::Small {
            &theme.text_theme.action_small
        } else {
            &theme.text_theme.action
        };
        let font_size = theme.scaled_style_size(text_style);
        let font_weight = text_style.font_weight;
        // The label tracking rides along with the bound action style
        // (`actionTextStyle` -0.41 / `actionSmallTextStyle` -0.23,
        // `cupertino/button.dart:503-504` + `cupertino/text_theme.dart:38,53`).
        let letter_spacing = text_style.letter_spacing;

        // WP-11/C11: explicit content (Flutter's `child`) replaces
        // the legacy icon+label pair; without it the pair spawns
        // exactly as before.
        if let Some(content) = &self.content {
            // WP-26-5/CUP-F01: explicit text content binds the whole
            // action style (slant/features/font/decorations ride it);
            // the foreground binding stays variant-derived.
            let _ =
                content.spawn_into_styled(commands, root, theme, text_style, font_size, foreground);
        } else {
            if let Some(icon) = self.icon {
                spawn_leading_icon(commands, root, icon, font_size, foreground, theme);
            }

            let label = commands
                .spawn((
                    Text::new(self.label.clone()),
                    CupertinoButtonLabel { size: self.size },
                    // WP-8/C-10: the bound action style's font handle
                    // (Flutter's `fontFamily` on `actionTextStyle`,
                    // `cupertino/text_theme.dart:38`); a default style
                    // keeps the ambient font. WP-24-7/CUP-F01: the
                    // style's slant, OpenType features, and
                    // variable-font axes ride the same `TextFont`
                    // (Flutter's `fontStyle`/`fontFeatures`/
                    // `fontVariations`, `painting/text_style.dart:632,820-845`).
                    TextFont {
                        font: text_style.font_source(),
                        font_size: FontSize::Px(font_size),
                        weight: FontWeight(font_weight),
                        style: text_style.font_style.unwrap_or_default(),
                        font_features: text_style.font_features.clone().unwrap_or_default(),
                        font_variations: text_style.resolved_font_variations(),
                        ..TextFont::default()
                    },
                    LetterSpacing::Px(letter_spacing),
                    // Flutter clamps the label paragraph to the
                    // height the button offers and paints from its
                    // top (`button.dart:595-605` Align + constrained
                    // paragraph); the 100% cap stops flex centring
                    // from shifting the overflowing line box up.
                    Node {
                        max_height: Val::Percent(100.0),
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                    ChildOf(root),
                ))
                .insert((
                    CupertinoTextColor(foreground),
                    TextColor(resolved_foreground),
                ))
                .id();
            // WP-8/C-10: the style's line-height ratio and decoration
            // (`TextStyle.height` / `TextStyle.decoration`) land as
            // Bevy components on the label; the WP-3/WP-26-5 font
            // sync re-projects them from the effective style on
            // every gated pass, so they track live style edits.
            // WP-24-7/CUP-F01: decoration colours and the background
            // colour ride the same projection.
            apply_text_style_decorations(commands, label, text_style, theme);
        }

        commands.entity(root).observe(on_button_pointer_press);
        commands.entity(root).observe(on_button_tap_down);
        commands.entity(root).observe(on_button_tap_up);
        commands.entity(root).observe(on_button_pointer_drag_end);
        commands.entity(root).observe(on_button_tap_cancelled);
        commands.entity(root).observe(on_button_pointer_out);
        commands.entity(root).observe(on_button_pointer_move);
        commands.entity(root).observe(on_button_activated);
        commands.entity(root).observe(on_button_long_press);
        commands.entity(root).observe(on_button_focus_gained);
        commands.entity(root).observe(on_button_focus_lost);

        root
    }
}

/// Stamps the spawn-time focus/cursor projection of `button` onto its
/// root (CUP-04).
///
/// Disabled buttons get [`InteractionDisabled`] only; enabled buttons
/// become the tab stop carrying the keyboard-only focus halo.
///
/// An explicit `focus_color` paints verbatim
/// ([`CupertinoFocusHaloExactColor`]); otherwise the halo basis is the
/// resolved background (plain buttons fall back to `activeBlue`),
/// matching Flutter's `_effectiveFocusOutlineColor`
/// (`button.dart:490-499`) — plus `autofocus` focus claim and the
/// resolved mouse cursor.
///
/// The existing `Outline` paint sync owns the ring, so a focus change
/// never shifts layout.
fn stamp_button_focus_and_cursor(
    button: &CupertinoButton,
    entity: &mut bevy::ecs::system::EntityCommands<'_>,
    theme: &CupertinoThemeData,
) {
    if button.disabled {
        entity.insert(InteractionDisabled);
    } else {
        let basis = button
            .resolved_background(theme)
            .unwrap_or(CupertinoColors::ACTIVE_BLUE);
        // The directional marker rides the enabled branch
        // (WP-22-9/F-08): enabled buttons become geometric
        // arrow-navigation candidates for the foundation feed /
        // `AutoDirectionalNavigator`, disabled ones never do.
        entity.insert((
            TabIndex(0),
            CupertinoFocusHalo,
            bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default(),
        ));
        match button.focus_color {
            Some(color) => {
                entity.insert(CupertinoFocusHaloExactColor(color));
            }
            None => {
                entity.insert(CupertinoFocusHaloColor(basis));
            }
        }
        if button.autofocus {
            entity.insert(AutoFocus);
        }
    }
    if let Some(icon) = button.effective_mouse_cursor().system() {
        entity.insert(EntityCursor::System(icon));
    }
}

/// Spawns the button's optional leading icon glyph at its explicit
/// local size (`font_size * 1.2`).
///
/// The size follows Flutter's `IconTheme.of(context).copyWith(size:)`
/// merge (`cupertino/button.dart:506-511`; WP-28-1/CUP-F06): the
/// explicit size wins over an ambient `icon_theme.size`, and the
/// theme's font variations and opacity dimming apply to `foreground`.
///
/// The button font sync owns live re-resolution of this glyph.
fn spawn_leading_icon(
    commands: &mut Commands,
    root: Entity,
    icon: CupertinoIcon,
    font_size: f32,
    foreground: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) {
    let icon_binding = theme.icon_theme.dimmed_color(foreground);
    commands
        .spawn((
            Text::new(icon.glyph()),
            CupertinoIconGlyph(icon),
            TextFont {
                font_size: FontSize::Px(theme.icon_theme.resolved_size(font_size * 1.2, theme)),
                font_variations: theme.icon_theme.font_variations(),
                ..TextFont::default()
            },
            Node::default(),
            Pickable::IGNORE,
            ChildOf(root),
        ))
        .insert((
            CupertinoIconColor(icon_binding),
            TextColor(theme.resolved_color(&icon_binding)),
        ));
}

/// Foundation semantics preset for a button-like entity (WP-15,
/// SEM-01).
///
/// It is `Role::Button` plus the optional label and disabled flag
/// as [`SemanticsProperties`], so the node content is built by the
/// foundation's single implementation.
///
/// Shared across the component groups (dialog and action-sheet actions, list
/// tiles, expansion headers, text-selection toolbar buttons, the navigation
/// back button) so every button-like surface announces role + label + disabled
/// identically.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn button_semantics(label: Option<&str>, disabled: bool) -> SemanticsProperties {
    let mut properties = SemanticsProperties::new(Role::Button);
    if let Some(label) = label {
        properties = properties.label(label);
    }
    if disabled {
        properties = properties.disabled(true);
    }
    properties
}

// ── Button press state ──────────────────────────────────────────────────

/// A queued press/release fade waiting for the running fade to finish.
///
/// Flutter's `_animate` (`button.dart:426-447`) is a no-op while the
/// controller is animating; its `TickerFuture.then` re-reads the held
/// state on completion and starts the leg for the then-current target.
/// This single slot is that re-read: the latest target requested while
/// a fade runs replaces any earlier queued target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CupertinoButtonPendingFade {
    /// Opacity the queued fade heads to.
    pub target: f32,
    /// Queued leg duration in seconds (120 ms press / 180 ms release).
    pub duration_secs: f32,
    /// Inner leg curve (the [`EasingCurve::Decelerate`] shell is
    /// applied over it in [`CupertinoButtonState::advance`]).
    pub curve: EasingCurve,
}

/// Press/fade state of a [`CupertinoButton`].
///
/// The state machine is pure ECS data: pointer observers start a fade and
/// [`crate::components::actions::step_cupertino_button_fades_system`]
/// advances [`Self::opacity`] toward [`Self::target_opacity`].
///
/// [`crate::foundation::UiOpacity`] is kept in sync for the opacity
/// propagation primitive. A target requested while a fade is running is
/// queued in [`Self::pending_fade`] and starts only once the running
/// fade completes (Flutter's `_animate`/`ticker.then`,
/// `button.dart:426-447`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent press/hold/long-press lifecycle flags mirroring Flutter's button state"
)]
pub struct CupertinoButtonState {
    /// `true` while the primary pointer holds the button.
    pub pressed: bool,
    /// `true` while the pointer is inside the button bounds.
    pub inside: bool,
    /// Current opacity in `0.0..=1.0`.
    pub opacity: f32,
    /// Active press/release fade (120 ms press fade, 180 ms release fade).
    ///
    /// Its `curve` is the inner `animateTo` curve; the rendered
    /// [`Self::opacity`] composes `Curves.decelerate` over it.
    pub fade: TimedCurve,
    /// Target queued behind the running fade, if any (see the type
    /// docs); promoted by [`Self::advance`] at fade completion.
    pub pending_fade: Option<CupertinoButtonPendingFade>,
    /// `true` while the pointer is held down (the tap is in progress),
    /// even when a slop excursion has temporarily un-pressed the button.
    ///
    /// Cleared by release/cancel; gates the slop re-press.
    pub held: bool,
    /// `true` once this hold phase emitted
    /// [`CupertinoButtonLongPress`]; suppresses the click activation
    /// belonging to this hold and any repeat long-press emission.
    ///
    /// The flag is *not* cleared by [`Self::release`]/[`Self::cancel`]:
    /// the click `GestureActivated` for the hold can only be recognised
    /// (and consumed) while it is still set.
    ///
    /// It is cleared by that consumption, by the tap-cancelled observer
    /// (no click follows a cancelled tap), by the pointer drag-end
    /// observer (the press fully ended; any follow-up click was already
    /// dispatched), or by the next press ([`Self::press`]).
    ///
    /// A keyboard/semantic activation after the hold therefore fires
    /// exactly once the token is gone.
    pub long_press_emitted: bool,
}

impl Default for CupertinoButtonState {
    fn default() -> Self {
        Self {
            pressed: false,
            inside: true,
            opacity: 1.0,
            fade: TimedCurve::settled_at(1.0),
            pending_fade: None,
            held: false,
            long_press_emitted: false,
        }
    }
}

/// Rendered value of a button fade leg.
///
/// Flutter composes each `animateTo` leg under the controller's outer
/// `Curves.decelerate` (`button.dart:342-349`), so the leg
/// interpolates by `decelerate(inner.ease(progress))`.
///
/// The endpoints are the leg's own `from`/`to` (a completed leg renders
/// exactly its target).
fn decelerate_composed_value(fade: &TimedCurve) -> f32 {
    if fade.is_complete() || fade.duration_secs <= 0.0 {
        return fade.to;
    }
    let outer = EasingCurve::Decelerate.ease(fade.curve.ease(fade.progress()));
    (fade.to - fade.from).mul_add(outer, fade.from)
}

impl CupertinoButtonState {
    /// Accrues muted fade time without writing opacity, promoting a
    /// queued fade, or reporting completion (WP-27-3/C-L16, ANIM-15).
    ///
    /// The running leg's clock keeps running while the button sits
    /// under a disabled `TickerMode` gate; the resume step applies the
    /// accrued delta and promotes any queued leg exactly like a
    /// resumed Flutter ticker.
    pub fn advance_muted(&mut self, delta_secs: f32, reduced_motion: bool) {
        if !self.active_fade_in_flight() {
            return;
        }
        if reduced_motion || !delta_secs.is_finite() {
            self.fade.accrue_muted(
                0.0,
                true,
                crate::foundation::motion::ReducedMotionStyle::Snap,
            );
        } else if delta_secs > 0.0 {
            self.fade.accrue_muted(
                delta_secs,
                false,
                crate::foundation::motion::ReducedMotionStyle::Snap,
            );
        }
    }

    /// Returns `true` while the active leg itself is still in flight
    /// (a queued leg alone does not count until it is promoted).
    const fn active_fade_in_flight(&self) -> bool {
        !self.fade.is_complete() && self.opacity.to_bits() != self.fade.to.to_bits()
    }

    /// Returns `true` while a fade is still in flight, queued leg
    /// included.
    #[must_use]
    pub const fn is_fading(&self) -> bool {
        self.active_fade_in_flight() || self.pending_fade.is_some()
    }

    /// Opacity the active fade is heading to.
    #[must_use]
    pub const fn target_opacity(&self) -> f32 {
        self.fade.to
    }

    /// Opacity the queued fade will head to once the running fade
    /// completes, or `None` when no target is queued.
    #[must_use]
    pub const fn pending_target_opacity(&self) -> Option<f32> {
        match self.pending_fade {
            Some(pending) => Some(pending.target),
            None => None,
        }
    }

    /// Starts a fade from the current opacity to `target`.
    ///
    /// While a fade is running the running leg is *not* replaced
    /// (Flutter's `_animate` returns early while animating,
    /// `button.dart:427-429`): the request is queued in
    /// [`Self::pending_fade`] — latest target wins, and a request for
    /// the running leg's own target clears the queue — and
    /// [`Self::advance`] promotes it when the running leg completes.
    ///
    /// At rest the fade starts immediately, as before.
    fn start_fade(&mut self, target: f32, duration: f32, curve: EasingCurve) {
        let target = target.clamp(0.0, 1.0);
        if self.active_fade_in_flight() {
            self.pending_fade = if target.to_bits() == self.fade.to.to_bits() {
                None
            } else {
                Some(CupertinoButtonPendingFade {
                    target,
                    duration_secs: duration.max(0.0),
                    curve,
                })
            };
            return;
        }
        self.pending_fade = None;
        self.fade = TimedCurve::new(self.opacity, target, duration.max(0.0), curve);
    }

    /// Starts the press fade toward `pressed_opacity`.
    pub fn press(&mut self, pressed_opacity: f32) {
        if self.pressed {
            return;
        }
        self.pressed = true;
        self.held = true;
        self.inside = true;
        self.start_fade(
            pressed_opacity,
            CUPERTINO_BUTTON_PRESS_FADE_SECS,
            EasingCurve::EmphasizedCubic,
        );
    }

    /// Ends the press and returns `true` when the release is a valid
    /// press release.
    ///
    /// The release is valid when the pointer is still inside and the
    /// press is live; a slop excursion that un-pressed the button
    /// makes the release inert.
    ///
    /// The return value only reports the press validity for
    /// pure-state callers: the *activation* itself is emitted solely
    /// from the `GestureActivated` observer (F-14), never from the
    /// release.
    ///
    /// [`Self::long_press_emitted`] deliberately survives the release
    /// (see its documentation): the click activation belonging to
    /// this hold still has to be recognised and consumed, and only
    /// then may a later keyboard/semantic activation fire.
    #[must_use]
    pub fn release(&mut self) -> bool {
        let was_held = self.pressed || self.held;
        if !was_held {
            return false;
        }
        let activated = self.inside && self.pressed;
        self.pressed = false;
        self.held = false;
        self.start_fade(
            1.0,
            CUPERTINO_BUTTON_RELEASE_FADE_SECS,
            EasingCurve::EaseOutCubic,
        );
        activated
    }

    /// Cancels the press (drag-away or pointer cancel) and restores
    /// opacity.
    ///
    /// Like [`Self::release`], this does not clear
    /// [`Self::long_press_emitted`] (see its documentation); the
    /// tap-cancelled observer clears it because no click activation
    /// follows a cancelled tap.
    pub fn cancel(&mut self) {
        let was_held = self.pressed || self.held;
        if !was_held {
            return;
        }
        self.pressed = false;
        self.held = false;
        self.start_fade(
            1.0,
            CUPERTINO_BUTTON_RELEASE_FADE_SECS,
            EasingCurve::EaseOutCubic,
        );
    }

    /// Updates the inside/outside flag while held (exact-bounds mode).
    pub fn set_inside(&mut self, inside: bool, pressed_opacity: f32) {
        self.set_inside_with_slop(inside, pressed_opacity, 0.0);
    }

    /// Updates the inside/outside flag while held, with tap-move slop.
    ///
    /// `inside` is computed against the bounds inflated by `press_slop`
    /// (the caller inflates). Moving outside un-presses and fades back;
    /// with a positive slop the hold stays alive (`held`) so moving back
    /// inside re-presses (Flutter's `_handleTapMove` re-held-down flip,
    /// `button.dart:392-416`). With zero slop the tap is abandoned, as
    /// before.
    pub fn set_inside_with_slop(&mut self, inside: bool, pressed_opacity: f32, press_slop: f32) {
        if self.inside == inside {
            return;
        }
        self.inside = inside;
        if inside {
            if self.held && !self.pressed && press_slop > 0.0 {
                self.pressed = true;
                self.start_fade(
                    pressed_opacity,
                    CUPERTINO_BUTTON_PRESS_FADE_SECS,
                    EasingCurve::EmphasizedCubic,
                );
            }
        } else if self.pressed {
            self.pressed = false;
            if press_slop <= 0.0 {
                self.held = false;
            }
            self.start_fade(
                1.0,
                CUPERTINO_BUTTON_RELEASE_FADE_SECS,
                EasingCurve::EaseOutCubic,
            );
        }
    }

    /// Advances the active fade by `delta_secs`.
    ///
    /// The press fade (120 ms) uses `Curves.easeInOutCubicEmphasized` and the
    /// release/cancel fade (180 ms) uses `Curves.easeOutCubic` as the
    /// inner `animateTo` curves, mirroring Flutter's `_animate`
    /// (`button.dart:426-447`).
    ///
    /// Both legs are then composed under the
    /// controller's outer `Curves.decelerate` (`button.dart:342-349`):
    /// the rendered opacity interpolates by
    /// `decelerate(inner(progress))`, not by `inner(progress)` alone
    /// (the `decelerate_composed_value` helper below).
    ///
    /// When the running leg completes, a queued target
    /// ([`Self::pending_fade`]) is promoted in the same call and the
    /// leftover delta carries into it, so a press released mid-fade
    /// first finishes dimming to the pressed opacity and only then
    /// fades back — Flutter's `ticker.then` re-check
    /// (`button.dart:441-446`).
    ///
    /// Under reduced motion (or an infinite delta, the no-clock
    /// signal) the whole queue snaps through.
    ///
    /// Returns `true` when the opacity changed. A zero-duration fade — or any
    /// fade under reduced motion — snaps to its target immediately.
    #[must_use]
    pub fn advance(&mut self, delta_secs: f32, reduced_motion: bool) -> bool {
        let before = self.opacity;
        // An infinite delta is how the step system signals "no clock": snap
        // to the target, exactly like reduced motion.
        let snap = reduced_motion || delta_secs == f32::INFINITY;
        let mut remaining = positive_or(delta_secs, 0.0);
        loop {
            if !self.active_fade_in_flight() {
                // Settled leg: promote a queued target (started at this
                // leg's endpoint) or stop. A queued target equal to the
                // settled endpoint is dropped, like Flutter's re-check.
                let Some(pending) = self.pending_fade.take() else {
                    break;
                };
                if pending.target.to_bits() == self.fade.to.to_bits()
                    && self.opacity.to_bits() == self.fade.to.to_bits()
                {
                    break;
                }
                self.fade = TimedCurve::new(
                    self.opacity,
                    pending.target,
                    pending.duration_secs,
                    pending.curve,
                );
                self.opacity = decelerate_composed_value(&self.fade);
                continue;
            }
            let elapsed_before = self.fade.elapsed_secs;
            let _ = self.fade.step(remaining, snap);
            self.opacity = decelerate_composed_value(&self.fade);
            if !self.fade.is_complete() {
                break;
            }
            if !snap {
                let consumed = (self.fade.elapsed_secs - elapsed_before).max(0.0);
                remaining = (remaining - consumed).max(0.0);
            }
            // Completed: loop to promote any queued leg (with the
            // leftover delta above, or snapped under reduced motion).
        }
        self.opacity.to_bits() != before.to_bits()
    }
}

// ── Button observers ────────────────────────────────────────────────────

/// Translates Bevy focus gain into [`CupertinoButtonFocusChanged`]
/// (Flutter's `onFocusChange(true)`).
///
/// The gain is reported for the button root itself; a propagated gain
/// from a focusable descendant (buttons spawn none) does not re-report
/// the root.
fn on_button_focus_gained(
    gained: On<FocusGained>,
    buttons: Query<&CupertinoButton>,
    mut commands: Commands,
) {
    if buttons.get(gained.entity).is_ok() {
        commands.trigger(CupertinoButtonFocusChanged {
            entity: gained.entity,
            focused: true,
        });
    }
}

/// Translates Bevy focus loss into [`CupertinoButtonFocusChanged`]
/// (Flutter's `onFocusChange(false)`).
fn on_button_focus_lost(
    lost: On<FocusLost>,
    buttons: Query<&CupertinoButton>,
    mut commands: Commands,
) {
    if buttons.get(lost.entity).is_ok() {
        commands.trigger(CupertinoButtonFocusChanged {
            entity: lost.entity,
            focused: false,
        });
    }
}

/// Starts the press fade eagerly on the raw pointer press (CUP-21).
///
/// The foundation's deferred `GestureTapDown` only flushes when its
/// arena-lite settles (release, long-press start, or the 100 ms press
/// deadline in `gesture_pending.rs`), so a fade keyed on it lags the
/// physical press by up to 100 ms.
///
/// Flutter's button fades on tap-down
/// (`button.dart:372-380`) without that wait; the raw `PointerPress`
/// is the eager equivalent.
///
/// [`CupertinoButtonState::press`]'s already-pressed guard
/// makes the later deferred tap-down a no-op, so exactly one fade
/// starts per hold either way (hosts driving `GestureTapDown`
/// directly keep working through the observer below).
fn on_button_pointer_press(
    press: On<PointerPress>,
    buttons: Query<&CupertinoButton>,
    mut states: Query<&mut CupertinoButtonState>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let Ok(button) = buttons.get(press.entity) else {
        return;
    };
    if button.disabled {
        return;
    }
    if let Ok(mut state) = states.get_mut(press.entity) {
        state.long_press_emitted = false;
        state.press(button.pressed_opacity_or_full());
    }
}

/// Starts the press fade and arms a fresh release.
fn on_button_tap_down(
    down: On<GestureTapDown>,
    buttons: Query<&CupertinoButton>,
    mut states: Query<&mut CupertinoButtonState>,
) {
    let Ok(button) = buttons.get(down.entity) else {
        return;
    };
    if button.disabled {
        return;
    }
    if let Ok(mut state) = states.get_mut(down.entity) {
        state.long_press_emitted = false;
        state.press(button.pressed_opacity_or_full());
    }
}

/// Translates the foundation long-press firing into
/// [`CupertinoButtonLongPress`], once per hold phase and only when the
/// button opted in via [`CupertinoButton::on_long_press`].
fn on_button_long_press(
    pressed_event: On<GestureLongPressed>,
    buttons: Query<&CupertinoButton>,
    mut states: Query<&mut CupertinoButtonState>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(pressed_event.entity) else {
        return;
    };
    if button.disabled || !button.on_long_press {
        return;
    }
    let Ok(mut state) = states.get_mut(pressed_event.entity) else {
        return;
    };
    if state.long_press_emitted {
        return;
    }
    state.long_press_emitted = true;
    commands.trigger(CupertinoButtonLongPress {
        entity: pressed_event.entity,
    });
}

/// Ends the press (fade paint only, F-14).
///
/// Activation is *not* emitted here: since WP-26-7 the single
/// emitter is [`on_button_activated`] over the foundation's
/// `GestureActivated`, which already deduplicates pointer click,
/// keyboard, and semantic activation through the gesture arena
/// (tap-cancelled, slop travel, and double-tap suppression included).
///
/// The tap-down/up observers only own the press fade, exactly like
/// Flutter's `_handleTapDown`/`_handleTapUp` opacity animation
/// (`button.dart:392-416`) while `onPressed` rides the tap recognizer.
fn on_button_tap_up(
    up: On<GestureTapUp>,
    buttons: Query<&CupertinoButton>,
    mut states: Query<&mut CupertinoButtonState>,
) {
    let Ok(button) = buttons.get(up.entity) else {
        return;
    };
    if button.disabled {
        return;
    }
    let Ok(mut state) = states.get_mut(up.entity) else {
        return;
    };
    if !state.pressed && !state.held {
        return;
    }
    let _ = state.release();
}

/// Ends a still-held press at drag end and retires the long-press
/// token (F-14).
///
/// Bevy targets `PointerDragEnd` at the press entity wherever the
/// pointer was released, so this covers releases outside the button
/// (where no `GestureTapUp` reaches the root) and guarantees the
/// long-press suppression token cannot outlive the press.
///
/// In backend dispatch order (`PointerClick` -> `PointerRelease` ->
/// `PointerDragEnd`) any follow-up click activation has already been
/// consumed by [`on_button_activated`] by the time this runs, and an
/// outside release has no follow-up at all.
///
/// Either way a later keyboard/semantic activation must not be
/// swallowed.
fn on_button_pointer_drag_end(
    end: On<PointerDragEnd>,
    mut states: Query<&mut CupertinoButtonState>,
) {
    let Ok(mut state) = states.get_mut(end.entity) else {
        return;
    };
    state.long_press_emitted = false;
    if state.pressed || state.held {
        state.cancel();
    }
}

/// Restores opacity when the gesture is cancelled.
///
/// A cancelled tap never delivers its click activation (the
/// foundation suppresses it with the tap), so the long-press token
/// is retired here instead of surviving until drag end.
fn on_button_tap_cancelled(
    cancelled: On<GestureTapCancelled>,
    mut states: Query<&mut CupertinoButtonState>,
) {
    if let Ok(mut state) = states.get_mut(cancelled.entity) {
        state.cancel();
        state.long_press_emitted = false;
    }
}

/// Restores opacity when the pointer leaves the button while held.
///
/// With an opt-in press slop, leaving the exact bounds only un-presses
/// (the hold survives within the inflated rect) instead of cancelling.
fn on_button_pointer_out(
    out: On<PointerOut>,
    buttons: Query<&CupertinoButton>,
    mut states: Query<&mut CupertinoButtonState>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    ui_scale: Option<Res<UiScale>>,
) {
    let Ok(mut state) = states.get_mut(out.entity) else {
        return;
    };
    let slop = buttons
        .get(out.entity)
        .map_or(0.0, |button| button.press_slop);
    if slop > 0.0
        && let Ok((node, transform)) = nodes.get(out.entity)
    {
        let inside = point_inside_inflated(
            node,
            transform,
            out.pointer.position,
            slop,
            ui_scale.as_deref(),
        );
        let opacity = buttons
            .get(out.entity)
            .map_or(1.0, CupertinoButton::pressed_opacity_or_full);
        state.set_inside_with_slop(inside, opacity, slop);
        return;
    }
    state.cancel();
}

/// Cancels/re-presses the press when the held pointer moves outside
/// (or back inside) the button bounds — inflated by the opt-in slop
/// when one is configured.
fn on_button_pointer_move(
    moved: On<PointerMove>,
    buttons: Query<&CupertinoButton>,
    mut states: Query<&mut CupertinoButtonState>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    ui_scale: Option<Res<UiScale>>,
) {
    let Ok(mut state) = states.get_mut(moved.entity) else {
        return;
    };
    if !state.pressed && !state.held {
        return;
    }
    let Ok(button) = buttons.get(moved.entity) else {
        return;
    };
    let Ok((node, transform)) = nodes.get(moved.entity) else {
        return;
    };
    let slop = button.press_slop.max(0.0);
    let inside = point_inside_inflated(
        node,
        transform,
        moved.pointer.position,
        slop,
        ui_scale.as_deref(),
    );
    state.set_inside_with_slop(inside, button.pressed_opacity_or_full(), slop);
}

/// Emits [`CupertinoActivated`] — the single activation path (F-14).
///
/// The foundation surface synthesises exactly one `GestureActivated`
/// per accepted activation (pointer click, focused Enter/Space, or
/// an accessibility `Click` routed through `Activate`) after its
/// gesture arena has swept tap cancellation, slop travel, and
/// double-tap rules.
///
/// Neither the tap-up observer nor a local
/// swallow flag may emit or dedupe anything: press-release, keyboard,
/// and semantic activation each produce exactly one
/// `CupertinoActivated` here, in either backend delivery order
/// (click activation before or after the release's tap-up — the
/// latter now only paints the fade).
///
/// This mirrors the Md3 buttons'
/// `On<Activate>` observers and the context-menu actions'
/// `GestureActivated` observer in this crate.
///
/// Two local gates remain because they are Cupertino-owned state the
/// foundation cannot see:
///
/// * A fired long press wins this hold (Flutter's recognizer rule):
///   the hold's click activation is swallowed and the token
///   consumed, so the next keyboard/semantic activation fires.
///
/// * A click activation arriving while a hold is live but currently
///   un-pressed (a tap-move-slop excursion outside the inflated
///   bounds) belongs to that outside release and emits nothing; the
///   hold stays owned by the pointer until it re-presses or ends.
fn on_button_activated(
    activated: On<GestureActivated>,
    buttons: Query<&CupertinoButton>,
    mut states: Query<&mut CupertinoButtonState>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activated.entity) else {
        return;
    };
    if button.disabled {
        return;
    }
    let Ok(mut state) = states.get_mut(activated.entity) else {
        return;
    };
    if state.long_press_emitted {
        state.long_press_emitted = false;
        return;
    }
    if state.held && !state.pressed {
        return;
    }
    commands.trigger(CupertinoActivated {
        entity: activated.entity,
    });
}
