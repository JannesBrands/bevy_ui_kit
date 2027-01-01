//! Cupertino checkbox built on Bevy's `Checkbox` widget.
//!
//! The spawn root carries [`CupertinoCheckboxState`] (the tri-state truth),
//! Bevy's `Checkbox` component, and its `Checked` marker projected from the
//! tri-state value (`Some(true)` -> `Checked` present, `Some(false)`/`None`
//! -> absent; Bevy 0.20.1 has no `Checked` enum/indeterminate variant, it is
//! a unit marker in `bevy_ui`).
//!
//! Activation ownership is split by source, not gated by component
//! presence (WP-A02, mirroring Flutter's `ToggleableStateMixin`, whose
//! tap and semantics activation share `_handleTap`,
//! `toggleable.dart:395,249-255`):
//!
//! * Pointer click and `Space`/`Enter` (`FocusedInput`) while the
//!   `Checkbox` component is present are owned by Bevy's `CheckboxPlugin`
//!   observers, which report through `ValueChange<bool>`; the Cupertino
//!   observer on this entity advances the tri-state cycle exactly once
//!   per proposal.
//! * Semantic/host `Activate` (the foundation accessibility bridge turns
//!   an AccessKit `Click` action request into `Activate`, and hosts may
//!   trigger it directly) is owned by Cupertino's `Activate` observer,
//!   which toggles unconditionally (except while disabled) — including
//!   on entities that carry `Checkbox`. This is safe only because the
//!   spawn root deliberately does **not** carry Bevy's `Button`
//!   component (exactly like `Md3Checkbox` and `CupertinoRadioButton`):
//!   with no `Button`, `ButtonPlugin` emits no duplicate `Activate` for
//!   the same click/key press, so no presence gate is needed to prevent
//!   a double advance. A hand-built state-only entity without `Checkbox`
//!   takes the same `Activate` path.
//!
//! Keyboard is therefore fully Bevy-owned through `CheckboxPlugin` when
//! present — there is no Cupertino keyboard system for the checkbox (the
//! slider likewise delegates its horizontal keys to Bevy and keeps only a
//! focused-input observer for the vertical/page keys Bevy ignores).
//!
//! Do not add Bevy's `checkbox_self_update` observer for Cupertino
//! checkboxes: it would apply the raw binary proposal to `Checked` and race
//! the Cupertino observer's corrected write-back (the observer here
//! supersedes it, as the slider observer supersedes `slider_self_update`).
//!
//! Indeterminate (`None`) has no Bevy `Checked` representation: Bevy's
//! `bevy_ui` accessibility observers
//! (`on_add_checked`/`on_remove_checked`/`on_add_checkable`) map the absent
//! marker to `accesskit::Toggled::False`, never `Mixed`. The Cupertino
//! sync system therefore rewrites the toggled state on the semantics properties
//! to `Mixed` every frame while the tri-state value is `None` and
//! `Checked` is absent — after those observers have run, so it corrects
//! their `False` — and leaves determinate values on Bevy's own
//! `True`/`False` mapping (only healing a stale `Mixed` it previously
//! wrote when the value has since become determinate without a `Checked`
//! change to retrigger Bevy's observers).

use super::checkbox_paint::{checkbox_paint, checkbox_stroke_placements, paint_checkbox};
use super::shared::{
    CupertinoControlPart, PartVisuals, advance_and_paint, find_control_part, pressed_overlay_color,
    reduced_motion_scoped, selection_semantics_properties, settled_toggleable, step_context,
    sync_accessibility_disabled, sync_disabled_surface, sync_part_halo, sync_tab_stop_and_halo,
};
use crate::foundation::motion::{EasingCurve, TimedCurve};
use crate::foundation::{UiMotionConfig, UiOpacity};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::constants::CUPERTINO_FOCUS_HALO_WIDTH_DP;
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoFocusHalo, CupertinoFocusHaloColor,
    CupertinoFocusHaloGeometry, CupertinoThemeData,
};
use accesskit::Toggled;
use bevy::color::Color;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerCancel, PointerPress, PointerRelease};
use bevy::picking::hover::{HoverMap, PickingInteraction};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{BackgroundColor, BorderColor, EntityEvent};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BorderRadius, Checked, Display, InteractionDisabled, JustifyContent, Node,
    PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::{Activate, Checkbox, ValueChange};
use bevy_ui_foundation::{ControlledOutcome, ControlledSync, SemanticsProperties, reconcile};

/// Edge length of the visible [`CupertinoCheckbox`] indicator in logical
/// pixels (`CupertinoCheckbox.width`).
pub const CHECKBOX_SIZE_DP: f32 = 14.0;

/// Inflation of the focused box rect (`outer.inflate(1)`,
/// `checkbox.dart:656`).
///
/// The 3.5 dp stroke is centred on that inflated rect, so the bevy
/// outline band starts 0.75 dp *inside* the box edge (offset
/// `1.0 − 3.5/2`) at the indicator's shape radius.
pub const CHECKBOX_FOCUS_HALO_INFLATE_DP: f32 = 1.0;

/// Default [`CupertinoCheckbox`] tap-target edge for `platform` in
/// logical pixels.
///
/// Flutter's `effectiveSize` (`checkbox.dart:440-449`) is
/// `kMinInteractiveDimensionCupertino` (44 dp) on mobile platforms
/// (iOS/Android/Fuchsia) and the 14 dp visual width
/// (`CupertinoCheckbox.width`) on desktop. Widgets resolve this from
/// the theme's effective target platform
/// ([`CupertinoThemeData::effective_target_platform`]); the builder's
/// `tap_target_size` override keeps either value available on any
/// platform.
#[must_use]
pub const fn checkbox_tap_target_dp(
    platform: crate::foundations::theme::CupertinoTargetPlatform,
) -> f32 {
    if platform.is_mobile() {
        44.0
    } else {
        CHECKBOX_SIZE_DP
    }
}

/// Compile-target default [`CupertinoCheckbox`] tap-target edge:
/// [`checkbox_tap_target_dp`] for the compile-time platform.
pub const CHECKBOX_TAP_TARGET_DP: f32 =
    checkbox_tap_target_dp(crate::foundations::theme::CupertinoTargetPlatform::current());

/// Corner radius of a [`CupertinoCheckbox`] in logical pixels.
pub const CHECKBOX_RADIUS_DP: f32 = 4.0;

/// Border width of an unchecked [`CupertinoCheckbox`] in logical pixels.
pub const CHECKBOX_BORDER_DP: f32 = 1.0;

/// Font size of the checkbox glyph in logical pixels.
pub const CHECKBOX_GLYPH_DP: f32 = 14.0;

/// Stroke width of the check/dash mark in logical pixels
/// (`_createStrokePaint` 2.0, `checkbox.dart:564`).
pub const CHECKBOX_STROKE_DP: f32 = 2.0;

/// Default selected fill (`_kDefaultFillColor`).
///
/// Active blue in light mode, `(50, 100, 215)` in dark mode
/// (`checkbox.dart:31-35`). The dark gradient Flutter paints over
/// this in dark mode is dropped (uniform fills — C20 simplification).
pub const CHECKBOX_DEFAULT_ACTIVE_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0, 122, 255, 255),
    Color::srgba_u8(50, 100, 215, 255),
);

/// Default check colour (`_kDefaultCheckColor`, `checkbox.dart:36-39`):
/// white in light mode, `(222, 232, 248)` in dark mode.
pub const CHECKBOX_DEFAULT_CHECK_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(255, 255, 255, 255),
    Color::srgba_u8(222, 232, 248, 255),
);

/// Default unchecked border (`_kDefaultBorderColor`,
/// `checkbox.dart:27-30`): `(209, 209, 214)` at full alpha in light
/// mode, grey at alpha 50/255 in dark mode.
pub const CHECKBOX_DEFAULT_BORDER_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(209, 209, 214, 255),
    Color::srgba_u8(128, 128, 128, 50),
);

/// Disabled border (`_kDisabledBorderColor`, `checkbox.dart:23-26`):
/// black in both appearances.
///
/// Audit B4 deviation: alpha is 64/255
/// instead of Flutter's 13/255 — at 13/255 the border composited
/// over a white card measures contrast 1.12 (invisible); 64/255
/// reaches ~1.84 while keeping the muted disabled read (matching
/// the radio's disabled border token).
pub const CHECKBOX_DISABLED_BORDER_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(Color::srgba_u8(0, 0, 0, 64), Color::srgba_u8(0, 0, 0, 64));

/// Disabled check colour (`_kDisabledCheckColor`, `checkbox.dart:19-22`):
/// black/white at alpha 64/255 by appearance.
pub const CHECKBOX_DISABLED_CHECK_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0, 0, 0, 64),
    Color::srgba_u8(255, 255, 255, 64),
);

/// Opacity of the pressed overlay (`_kPressedOverlayOpacity`).
pub const CHECKBOX_PRESSED_OVERLAY_OPACITY: f32 = 0.15;

/// Emitted when a [`CupertinoCheckbox`] changes.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoCheckboxChanged {
    /// The checkbox entity.
    pub entity: Entity,
    /// The new tri-state value (`None` is indeterminate).
    pub value: Option<bool>,
}

// ── CupertinoCheckbox ─────────────────────────────────────────────────

/// Projects a tri-state value onto Bevy's binary `Checked` presence:
/// only `Some(true)` is on; `Some(false)` and `None` are both off.
const fn checkbox_projection(value: Option<bool>) -> bool {
    matches!(value, Some(true))
}

/// Projects Bevy's binary `Checked` presence onto the tri-state value
/// space of `ControlledSync<Option<bool>>`.
///
/// A present `Checked` is unambiguously `Some(true)` and an absent one
/// quantizes to `Some(false)` — except when the own value is
/// indeterminate (`None`): absent `Checked` is also the projection of
/// indeterminate, so the ambiguous absent marker resolves to the own
/// `None` instead of falsely reading as a fresh native change to
/// `Some(false)`. (The helper's outer `Option` is the presence gate;
/// the inner `None` here is the indeterminate own value, which is why
/// the projection must be wrapped in `Some(..)` when passed to
/// `reconcile`.)
const fn checkbox_native_value(has_checked: bool, own: Option<bool>) -> Option<bool> {
    if has_checked {
        Some(true)
    } else if own.is_none() {
        None
    } else {
        Some(false)
    }
}

/// Retargets the fill animation when a direct tri-state field write left
/// its target stale (the progress target is derived from the value, so a
/// retarget that already happened this frame must not restart the curve).
fn retarget_checkbox_progress_if_stale(state: &mut CupertinoCheckboxState) {
    let target = if state.value == Some(false) { 0.0 } else { 1.0 };
    if state.progress.to.total_cmp(&target) != std::cmp::Ordering::Equal {
        state.retarget_progress();
    }
}

/// Writes the projected `checked` presence on `entity`.
fn write_checked(commands: &mut Commands, entity: Entity, checked: bool) {
    if checked {
        commands.entity(entity).insert(Checked);
    } else {
        commands.entity(entity).remove::<Checked>();
    }
}

/// Set of `WidgetState` flags resolved by Cupertino state properties
/// (portable counterpart of Flutter's `WidgetState` set, e.g.
/// `CupertinoCheckbox.fillColor` in `checkbox.dart:196-229`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CupertinoWidgetStates(u8);

impl CupertinoWidgetStates {
    /// No state bits set.
    pub const NONE: Self = Self(0);
    /// Checked/indeterminate toggleable state (`WidgetState.selected`).
    pub const SELECTED: Self = Self(1 << 0);
    /// Pointer hovered (`WidgetState.hovered`).
    pub const HOVERED: Self = Self(1 << 1);
    /// Keyboard focused (`WidgetState.focused`).
    pub const FOCUSED: Self = Self(1 << 2);
    /// Input disabled (`WidgetState.disabled`).
    pub const DISABLED: Self = Self(1 << 3);
    /// Pointer pressed (`WidgetState.pressed`).
    pub const PRESSED: Self = Self(1 << 4);

    /// Returns `true` when every bit in `state` is set in `self`.
    #[must_use]
    pub const fn contains(self, state: Self) -> bool {
        self.0 & state.0 == state.0
    }

    /// Returns the union of two state sets.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `self` with every bit in `other` removed.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Returns `true` when no state bit is set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl core::ops::BitOr for CupertinoWidgetStates {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl core::ops::BitOrAssign for CupertinoWidgetStates {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

/// Portable `WidgetStateProperty<T?>` counterpart of Flutter's
/// state-resolved widget properties (`CupertinoCheckbox.fillColor`,
/// `CupertinoSwitch.trackOutlineColor`, `trackOutlineWidth`, `thumbIcon`, ...).
///
/// Resolves in the `selected`, `hovered`, `focused`, `disabled`, and
/// `pressed` states. When a state-specific entry is unset, or a
/// [`Self::resolve_with`] callback returns `None`, resolution returns `None`
/// and the widget applies its defaults.
#[derive(Debug, Clone, Copy)]
pub struct CupertinoStateProperty<T> {
    resolver: Option<fn(CupertinoWidgetStates) -> Option<T>>,
    default: Option<T>,
    selected: Option<T>,
    hovered: Option<T>,
    focused: Option<T>,
    disabled: Option<T>,
    pressed: Option<T>,
}

impl<T: PartialEq> PartialEq for CupertinoStateProperty<T> {
    fn eq(&self, other: &Self) -> bool {
        self.resolver.map(|f| f as usize) == other.resolver.map(|f| f as usize)
            && self.default == other.default
            && self.selected == other.selected
            && self.hovered == other.hovered
            && self.focused == other.focused
            && self.disabled == other.disabled
            && self.pressed == other.pressed
    }
}

impl<T> CupertinoStateProperty<T> {
    /// Creates an empty property that falls back to the widget defaults for
    /// every state (`WidgetStateProperty.resolveWith` form).
    #[must_use]
    pub fn new() -> Self {
        Self {
            resolver: None,
            default: None,
            selected: None,
            hovered: None,
            focused: None,
            disabled: None,
            pressed: None,
        }
    }

    /// Creates a property returning `value` in every non-overridden state.
    #[must_use]
    pub fn fixed(value: T) -> Self {
        Self {
            default: Some(value),
            ..Self::new()
        }
    }

    /// Creates a property backed by a resolver callback, matching Flutter's
    /// `WidgetStateProperty.resolveWith<T?>`.
    #[must_use]
    pub fn resolve_with(resolver: fn(CupertinoWidgetStates) -> Option<T>) -> Self {
        Self {
            resolver: Some(resolver),
            ..Self::new()
        }
    }

    /// Sets the fallback value for states without a specific entry.
    #[must_use]
    pub fn with_default(mut self, value: T) -> Self {
        self.default = Some(value);
        self
    }

    /// Sets the selected-state value.
    #[must_use]
    pub fn with_selected(mut self, value: T) -> Self {
        self.selected = Some(value);
        self
    }

    /// Sets the hovered-state value.
    #[must_use]
    pub fn with_hovered(mut self, value: T) -> Self {
        self.hovered = Some(value);
        self
    }

    /// Sets the focused-state value.
    #[must_use]
    pub fn with_focused(mut self, value: T) -> Self {
        self.focused = Some(value);
        self
    }

    /// Sets the disabled-state value.
    #[must_use]
    pub fn with_disabled(mut self, value: T) -> Self {
        self.disabled = Some(value);
        self
    }

    /// Sets the pressed-state value.
    #[must_use]
    pub fn with_pressed(mut self, value: T) -> Self {
        self.pressed = Some(value);
        self
    }
}

impl<T: Copy> CupertinoStateProperty<T> {
    /// Resolves the value for `states`; `None` means the caller applies its
    /// default. State priority is disabled, pressed, hovered, focused,
    /// selected, fallback (after any resolver callback).
    #[must_use]
    pub fn resolve(&self, states: CupertinoWidgetStates) -> Option<T> {
        if let Some(resolver) = self.resolver
            && let Some(value) = resolver(states)
        {
            return Some(value);
        }
        if states.contains(CupertinoWidgetStates::DISABLED)
            && let Some(value) = self.disabled
        {
            return Some(value);
        }
        if states.contains(CupertinoWidgetStates::PRESSED)
            && let Some(value) = self.pressed
        {
            return Some(value);
        }
        if states.contains(CupertinoWidgetStates::HOVERED)
            && let Some(value) = self.hovered
        {
            return Some(value);
        }
        if states.contains(CupertinoWidgetStates::FOCUSED)
            && let Some(value) = self.focused
        {
            return Some(value);
        }
        if states.contains(CupertinoWidgetStates::SELECTED)
            && let Some(value) = self.selected
        {
            return Some(value);
        }
        self.default
    }
}

impl<T> Default for CupertinoStateProperty<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// State-resolved colour property (`WidgetStateProperty<Color?>`).
pub type CupertinoStateColor = CupertinoStateProperty<CupertinoDynamicColor>;

/// State-resolved logical-pixel/progress number property
/// (`WidgetStateProperty<double?>`).
pub type CupertinoStateNumber = CupertinoStateProperty<f32>;

/// State-resolved `fillColor` property for
/// [`CupertinoCheckbox::fill_color_property`] (`checkbox.dart:196-229`).
pub type CupertinoCheckboxFillColor = CupertinoStateColor;

/// Runtime state of a [`CupertinoCheckbox`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity checkbox state; flags mirror independent toggleable/hover/focus facets"
)]
pub struct CupertinoCheckboxState {
    /// Current tri-state value.
    pub value: Option<bool>,
    /// Whether activation cycles through the indeterminate state.
    pub tristate: bool,
    /// Whether the checkbox ignores input.
    pub disabled: bool,
    /// Fill colour of the checked/indeterminate box.
    pub active_color: CupertinoDynamicColor,
    /// Colour of the check/dash glyph.
    pub check_color: CupertinoDynamicColor,
    /// Legacy fill colour of the unchecked box; used when
    /// [`Self::fill_color_property`] is unset.
    pub fill_color: CupertinoDynamicColor,
    /// State-resolved fill colour property (Flutter's `fillColor`,
    /// `checkbox.dart:196-229`).
    ///
    /// When set and resolving to a colour it overrides
    /// `active_color`/`fill_color` for every state.
    pub fill_color_property: Option<CupertinoCheckboxFillColor>,
    /// Whether the pointer is currently over the checkbox (resolved from
    /// `PickingInteraction` by the step system).
    pub hovered: bool,
    /// Whether the checkbox currently holds keyboard focus (resolved from
    /// `InputFocus` by the step system).
    pub focused: bool,
    /// Whether the pointer is currently held on the checkbox (pressed
    /// overlay is painted while held, see
    /// [`Self::pressed_overlay_active`]).
    pub pressed: bool,
    /// Concrete pressed-overlay colour for the current theme
    /// brightness (Flutter picks black only for an explicit light
    /// theme brightness, white otherwise — see the shared
    /// `pressed_overlay_color` helper). Captured from the theme at
    /// spawn and refreshed by the step system, like the switch's
    /// `surface_color`.
    pub pressed_overlay_color: CupertinoDynamicColor,
    /// Scaffold background the box paints over (Flutter's page
    /// surface), captured at spawn and refreshed scoped by the step
    /// system. The check mark is solved opaque against fill-over-
    /// surface so its two stroke legs cannot double-blend at the
    /// joint (see `checkbox_paint`).
    pub surface_color: CupertinoDynamicColor,
    /// Corner radius of the box (Flutter's `shape`, simplified to its
    /// radius; default 4 dp).
    pub shape_radius: f32,
    /// Explicit border side colour (Flutter's `side`), or `None` for
    /// the state colour table.
    ///
    /// An explicit side paints only while unchecked, like Flutter's side
    /// resolution.
    pub side_color: Option<CupertinoDynamicColor>,
    /// Border side width in logical pixels (default 1 dp).
    pub side_width: f32,
    /// Animated fill progress (`0.0` unchecked, `1.0` checked/indeterminate),
    /// 200 ms `easeIn` forward / `easeOut` reverse like `ToggleableStateMixin`.
    ///
    /// Retained for hosts reading the toggleable animation; the paint
    /// itself is binary (Flutter's painter ignores the position).
    pub progress: TimedCurve,
}

impl CupertinoCheckboxState {
    /// Creates a checkbox state for `value`.
    #[must_use]
    pub fn new(value: Option<bool>) -> Self {
        Self {
            value,
            tristate: value.is_none(),
            disabled: false,
            active_color: CHECKBOX_DEFAULT_ACTIVE_COLOR,
            check_color: CHECKBOX_DEFAULT_CHECK_COLOR,
            fill_color: CupertinoColors::WHITE,
            fill_color_property: None,
            hovered: false,
            focused: false,
            pressed: false,
            pressed_overlay_color: pressed_overlay_color(None),
            surface_color: CupertinoColors::SYSTEM_BACKGROUND,
            shape_radius: CHECKBOX_RADIUS_DP,
            side_color: None,
            side_width: CHECKBOX_BORDER_DP,
            progress: settled_toggleable(if value == Some(false) { 0.0 } else { 1.0 }),
        }
    }

    /// Whether the pressed overlay paints.
    ///
    /// Flutter's lone tap recognizer wins its arena by default as
    /// soon as the arena closes on pointer down
    /// (`gestures/arena.dart` `_tryToResolveArena` schedules
    /// `_resolveByDefault` for a single-member arena), so
    /// `onTapDown` sets `downPosition` immediately — no
    /// `kPressTimeout` wait (that deadline only gates recognizers
    /// competing with others, like the switch's tap/drag trio).
    #[must_use]
    pub const fn pressed_overlay_active(&self) -> bool {
        self.pressed
    }

    /// Advances the 200 ms fill animation and reports whether it
    /// changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.progress.step(dt_secs, reduced_motion)
    }

    /// Retargets the fill animation at the current value.
    fn retarget_progress(&mut self) {
        let target = if self.value == Some(false) { 0.0 } else { 1.0 };
        self.progress.set_target(target);
        self.progress.curve = if target >= self.progress.from {
            EasingCurve::EaseIn
        } else {
            EasingCurve::EaseOut
        };
    }

    /// Applies one activation and returns the resulting value.
    ///
    /// A tristate checkbox cycles `false -> true -> indeterminate -> false`,
    /// matching Flutter's `ToggleableStateMixin`. A disabled checkbox keeps its
    /// value.
    #[must_use]
    pub fn toggle(&mut self) -> Option<bool> {
        if self.disabled {
            return self.value;
        }
        self.value = match self.value {
            Some(false) => Some(true),
            Some(true) if self.tristate => None,
            Some(true) | None => Some(false),
        };
        self.retarget_progress();
        self.value
    }

    /// Returns the current tri-state value (`None` is indeterminate).
    #[must_use]
    pub const fn checked(&self) -> Option<bool> {
        self.value
    }

    /// Returns the resolved widget-state set used by
    /// [`CupertinoCheckboxFillColor`].
    #[must_use]
    pub fn widget_states(&self) -> CupertinoWidgetStates {
        let mut states = CupertinoWidgetStates::NONE;
        if self.value != Some(false) {
            states = states.union(CupertinoWidgetStates::SELECTED);
        }
        if self.hovered {
            states = states.union(CupertinoWidgetStates::HOVERED);
        }
        if self.focused {
            states = states.union(CupertinoWidgetStates::FOCUSED);
        }
        if self.disabled {
            states = states.union(CupertinoWidgetStates::DISABLED);
        }
        if self.pressed {
            states = states.union(CupertinoWidgetStates::PRESSED);
        }
        states
    }

    /// Returns the effective selected-state fill colour used as the focus
    /// halo basis (`effectiveActiveColor`, `checkbox.dart:422-430`): the
    /// current widget states with `selected` forced on.
    #[must_use]
    pub fn active_state_fill_color(&self) -> CupertinoDynamicColor {
        self.fill_color_for_states(self.widget_states().union(CupertinoWidgetStates::SELECTED))
    }

    /// Returns the state-resolved fill colour before the pressed overlay,
    /// matching Flutter's `fillColor.resolve(states)` with the checkbox
    /// defaults as fallback.
    #[must_use]
    pub fn fill_color_for_states(&self, states: CupertinoWidgetStates) -> CupertinoDynamicColor {
        let selected = states.contains(CupertinoWidgetStates::SELECTED);
        if let Some(property) = self.fill_color_property
            && let Some(color) = property.resolve(states)
        {
            return color;
        }
        if states.contains(CupertinoWidgetStates::DISABLED) {
            return CupertinoColors::WHITE.with_alpha(0.5);
        }
        if selected {
            return self.active_color;
        }
        if self.fill_color_property.is_some() {
            CupertinoColors::WHITE
        } else {
            self.fill_color
        }
    }

    /// Sets the tri-state value directly and returns it.
    ///
    /// This is a programmatic write (like direct field assignment), not an
    /// activation: it retargets the fill animation and the sync system
    /// mirrors the new projection into Bevy's `Checked` on the next frame,
    /// without emitting a [`CupertinoCheckboxChanged`]. It applies even
    /// while disabled (the sync propagation itself stays frozen until
    /// re-enabled, matching the slider's `set_value`).
    pub fn set_checked(&mut self, value: Option<bool>) -> Option<bool> {
        self.value = value;
        self.retarget_progress();
        self.value
    }

    /// Builds the semantic change event.
    #[must_use]
    pub const fn changed_event(&self, entity: Entity) -> CupertinoCheckboxChanged {
        CupertinoCheckboxChanged {
            entity,
            value: self.value,
        }
    }
}

impl Default for CupertinoCheckboxState {
    fn default() -> Self {
        Self::new(Some(false))
    }
}

/// Builder that configures and spawns a Cupertino checkbox widget.
///
/// Carries the tri-state value, colours, shape and optional accessibility
/// label; [`Self::spawn`] turns them into the checkbox subtree.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoCheckbox {
    value: Option<bool>,
    tristate: bool,
    disabled: bool,
    active_color: CupertinoDynamicColor,
    check_color: CupertinoDynamicColor,
    fill_color: CupertinoDynamicColor,
    fill_color_property: Option<CupertinoCheckboxFillColor>,
    shape_radius: f32,
    side_color: Option<CupertinoDynamicColor>,
    side_width: f32,
    tap_target_size: Option<f32>,
    label: Option<String>,
}

impl CupertinoCheckbox {
    /// Creates a checkbox with the given tri-state value.
    #[must_use]
    pub const fn new(value: Option<bool>) -> Self {
        Self {
            value,
            tristate: value.is_none(),
            disabled: false,
            active_color: CHECKBOX_DEFAULT_ACTIVE_COLOR,
            check_color: CHECKBOX_DEFAULT_CHECK_COLOR,
            fill_color: CupertinoColors::WHITE,
            fill_color_property: None,
            shape_radius: CHECKBOX_RADIUS_DP,
            side_color: None,
            side_width: CHECKBOX_BORDER_DP,
            tap_target_size: None,
            label: None,
        }
    }

    /// Creates an unchecked checkbox.
    #[must_use]
    pub const fn unchecked() -> Self {
        Self::new(Some(false))
    }

    /// Creates a checked checkbox.
    #[must_use]
    pub const fn checked() -> Self {
        Self::new(Some(true))
    }

    /// Creates an indeterminate checkbox.
    #[must_use]
    pub const fn indeterminate() -> Self {
        Self::new(None)
    }

    /// Enables or disables the tri-state cycle.
    #[must_use]
    pub const fn tristate(mut self, tristate: bool) -> Self {
        self.tristate = tristate;
        self
    }

    /// Disables the checkbox.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Overrides the active fill colour.
    #[must_use]
    pub const fn active_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.active_color = color;
        self
    }

    /// Overrides the check glyph colour.
    #[must_use]
    pub const fn check_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.check_color = color;
        self
    }

    /// Overrides the unchecked box fill colour (legacy fallback when
    /// [`Self::fill_color_property`] is unset).
    #[must_use]
    pub const fn fill_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.fill_color = color;
        self
    }

    /// Sets the state-resolved fill colour property (Flutter's
    /// `fillColor` `WidgetStateProperty<Color?>`).
    #[must_use]
    pub const fn fill_color_property(mut self, property: CupertinoCheckboxFillColor) -> Self {
        self.fill_color_property = Some(property);
        self
    }

    /// Sets the box corner radius (Flutter's `shape`, simplified to
    /// its radius; default 4 dp).
    #[must_use]
    pub const fn shape_radius(mut self, radius: f32) -> Self {
        self.shape_radius = radius;
        self
    }

    /// Sets the explicit border side colour (Flutter's `side`); it
    /// paints only while unchecked. Without it the state colour
    /// table decides the border.
    #[must_use]
    pub const fn side_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.side_color = Some(color);
        self
    }

    /// Sets the border side width in logical pixels (default 1 dp).
    #[must_use]
    pub const fn side_width(mut self, width: f32) -> Self {
        self.side_width = width;
        self
    }

    /// Sets the tap-target/layout size in logical pixels (Flutter's
    /// `tapTargetSize` simplified to a square), overriding the
    /// platform default ([`checkbox_tap_target_dp`] for the theme's
    /// effective target platform: 44 dp on mobile, 14 dp on desktop).
    #[must_use]
    pub const fn tap_target_size(mut self, size: f32) -> Self {
        self.tap_target_size = Some(size);
        self
    }

    /// Sets the accessibility label announced by assistive technology.
    ///
    /// Written onto the checkbox's `AccessibilityNode` (the one Bevy's
    /// `Checkbox` widget requires, role `CheckBox`) at spawn; without
    /// it the node carries no label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Spawns the checkbox as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        // Flutter asserts `tristate || value != null`
        // (`checkbox.dart:126`); the builder derivation keeps this true
        // unless a host hand-builds the state.
        debug_assert!(
            self.tristate || self.value.is_some(),
            "a non-tristate checkbox value must not be null"
        );
        let state = CupertinoCheckboxState {
            value: self.value,
            tristate: self.tristate,
            disabled: self.disabled,
            active_color: self.active_color,
            check_color: self.check_color,
            fill_color: self.fill_color,
            fill_color_property: self.fill_color_property,
            hovered: false,
            focused: false,
            pressed: false,
            pressed_overlay_color: pressed_overlay_color(theme.brightness),
            surface_color: theme.scaffold_background_color,
            shape_radius: self.shape_radius,
            side_color: self.side_color,
            side_width: self.side_width,
            progress: settled_toggleable(if self.value == Some(false) { 0.0 } else { 1.0 }),
        };
        let spawn_value = state.value;
        let halo_basis = state.active_state_fill_color();
        let (fill, border, border_width, glyph_color) = checkbox_paint(&state);
        let tap_target = self
            .tap_target_size
            .unwrap_or_else(|| checkbox_tap_target_dp(theme.effective_target_platform()))
            .max(CHECKBOX_SIZE_DP);
        let indicator_inset = (tap_target - CHECKBOX_SIZE_DP) * 0.5;

        // Last-agreed marker for the Bevy sync: adopt the spawned
        // tri-state value so the first sync pass sees agreement, not a
        // fresh change on either side.
        let sync = ControlledSync::adopted(state.value);
        let spawn_checked = checkbox_projection(state.value);
        // Explicit node (instead of relying on `Checkbox`'s required
        // default) so the builder label lands on it at spawn; the
        // require only fills the component in when absent, and the
        // synced toggled state is written onto this same node.
        let mut a11y_node = selection_semantics_properties(
            accesskit::Role::CheckBox,
            self.label.as_deref(),
            self.disabled,
        );
        a11y_node.checked = state.value.map(Toggled::from);
        let root = commands
            .spawn((
                state,
                sync,
                bevy_ui_foundation::TapSlopGuard,
                Checkbox,
                a11y_node,
                PickingInteraction::default(),
                Pickable::default(),
                Node {
                    width: Val::Px(tap_target),
                    height: Val::Px(tap_target),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        // Bevy projection of the spawn value: only `Some(true)` carries
        // `Checked`; `None` (indeterminate) projects to absent/off.
        if spawn_checked {
            commands.entity(root).insert(Checked);
        }
        // Tab stop only when enabled (runtime flips are synced by
        // `sync_cupertino_checkbox_bevy_system`). The focus halo
        // lives on the indicator part below (CUP-21): Flutter strokes
        // the box inflated by 1 (`checkbox.dart:656-663`), so the
        // root stays halo-free.
        // Disabled state paints through the colour table (no opacity
        // dim), so only the interaction gate is inserted here.
        if self.disabled {
            commands.entity(root).insert(InteractionDisabled);
        } else {
            commands.entity(root).insert(TabIndex(0));
        }

        let mut indicator_commands = commands.spawn((
            CupertinoControlPart::CheckboxIndicator,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(indicator_inset),
                top: Val::Px(indicator_inset),
                width: Val::Px(CHECKBOX_SIZE_DP),
                height: Val::Px(CHECKBOX_SIZE_DP),
                border: UiRect::all(Val::Px(border_width)),
                border_radius: BorderRadius::all(Val::Px(self.shape_radius.max(0.0))),
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&fill)),
            CupertinoBgColor(fill),
            BorderColor::all(theme.resolved_color(&border)),
            CupertinoBorderColor(border),
            // CUP-21 halo geometry/basis on the visual part: stroke
            // 3.5 centred on the box inflated by 1 (band offset
            // −0.75 at the shape radius); basis is the effective
            // active colour (`checkbox.dart:422-430`), refreshed by
            // the step sync on runtime `active_color` writes.
            CupertinoFocusHaloGeometry::new(
                CUPERTINO_FOCUS_HALO_WIDTH_DP,
                CUPERTINO_FOCUS_HALO_WIDTH_DP.mul_add(-0.5, CHECKBOX_FOCUS_HALO_INFLATE_DP),
            ),
            CupertinoFocusHaloColor(halo_basis),
            Pickable::IGNORE,
            ChildOf(root),
        ));
        if !self.disabled {
            indicator_commands.insert(CupertinoFocusHalo);
        }

        // Flutter paints the check/dash as 2 dp stroke paths
        // (`_drawCheck`/`_drawDash`, `checkbox.dart:606-628`): three
        // rotated capsule rectangles over the indicator, shown by
        // value in `paint_checkbox`.
        let stroke_parts = [
            CupertinoControlPart::CheckboxCheckShort,
            CupertinoControlPart::CheckboxCheckLong,
            CupertinoControlPart::CheckboxDash,
        ];
        for (part, (left, top, width, angle)) in
            stroke_parts.into_iter().zip(checkbox_stroke_placements())
        {
            let visible = if part == CupertinoControlPart::CheckboxDash {
                spawn_value.is_none()
            } else {
                spawn_value == Some(true)
            };
            commands.spawn((
                part,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(indicator_inset + left),
                    top: Val::Px(indicator_inset + top),
                    width: Val::Px(width),
                    height: Val::Px(CHECKBOX_STROKE_DP),
                    border_radius: BorderRadius::all(Val::Px(CHECKBOX_STROKE_DP * 0.5)),
                    display: if visible {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    ..Node::default()
                },
                UiTransform {
                    rotation: Rot2::radians(angle),
                    ..UiTransform::default()
                },
                BackgroundColor(theme.resolved_color(&glyph_color)),
                CupertinoBgColor(glyph_color),
                Pickable::IGNORE,
                ChildOf(root),
            ));
        }

        commands
            .entity(root)
            .observe(on_checkbox_activate)
            .observe(on_cupertino_checkbox_value_change)
            .observe(on_checkbox_pointer_press)
            .observe(on_checkbox_pointer_release)
            .observe(on_checkbox_pointer_cancel);
        root
    }
}

impl Default for CupertinoCheckbox {
    fn default() -> Self {
        Self::unchecked()
    }
}

/// Marks a checkbox pressed (the pressed overlay paints while held).
fn on_checkbox_pointer_press(
    press: On<PointerPress>,
    mut checkboxes: Query<(&mut CupertinoCheckboxState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    if let Ok((mut state, children)) = checkboxes.get_mut(press.entity)
        && !state.disabled
    {
        state.pressed = true;
        paint_checkbox(children, &state, &mut parts);
    }
}

/// Clears the pressed overlay on release.
fn on_checkbox_pointer_release(
    release: On<PointerRelease>,
    mut checkboxes: Query<(&mut CupertinoCheckboxState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    if let Ok((mut state, children)) = checkboxes.get_mut(release.entity)
        && state.pressed
    {
        state.pressed = false;
        paint_checkbox(children, &state, &mut parts);
    }
}

/// Clears the pressed overlay on cancel (no commit follows a cancel).
fn on_checkbox_pointer_cancel(
    cancel: On<PointerCancel>,
    mut checkboxes: Query<(&mut CupertinoCheckboxState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    if let Ok((mut state, children)) = checkboxes.get_mut(cancel.entity)
        && state.pressed
    {
        state.pressed = false;
        paint_checkbox(children, &state, &mut parts);
    }
}

/// Toggles a checkbox on semantic/host activation.
///
/// Unlike pointer clicks and focused `Space`/`Enter` — which Bevy's
/// `CheckboxPlugin` owns and reports through `ValueChange` (handled by
/// [`on_cupertino_checkbox_value_change`]) — `Activate` reaches this
/// observer only from the foundation accessibility bridge (AccessKit
/// `Click` action requests become `Activate`) or from a host triggering
/// it directly.
///
/// The spawn root carries no `Button`, so `ButtonPlugin` never emits an
/// automatic `Activate` for a click/key press on this entity. The observer
/// therefore toggles unconditionally (except while disabled, matching
/// Flutter's interactive guard in `_handleTap`, `toggleable.dart:249-251`),
/// including on entities that carry `Checkbox` — the exact pattern
/// `Md3Checkbox` and `CupertinoRadio` already follow. A hand-built
/// state-only entity without `Checkbox` takes the same path.
///
/// The write-back mirrors [`on_cupertino_checkbox_value_change`]: repaint,
/// project the new value onto `Checked`, and adopt it as the
/// `ControlledSync` consensus so the sync system sees agreement and
/// emits nothing extra.
fn on_checkbox_activate(
    activate: On<Activate>,
    mut checkboxes: Query<(
        &mut CupertinoCheckboxState,
        &Children,
        Option<&mut ControlledSync<Option<bool>>>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut state, children, sync)) = checkboxes.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    let _ = state.toggle();
    paint_checkbox(children, &state, &mut parts);
    let checked = checkbox_projection(state.value);
    write_checked(&mut commands, entity, checked);
    if let Some(mut sync) = sync {
        sync.adopt(state.value);
    }
    commands.trigger(state.changed_event(entity));
}

/// Applies Bevy-originated `ValueChange<bool>` proposals to the tri-state
/// state, exactly once per proposal.
///
/// Bevy's checkbox observers never mutate `Checked` themselves; they
/// propose the binary flip `!Checked` on a toggle interaction (pointer
/// click, focused `Space`/`Enter`, `ToggleChecked`; `SetChecked` likewise
/// proposes when the request differs from the current projection). The
/// proposal value is intentionally *not* applied as an absolute set:
/// tri-state advancement is Cupertino's decision, so each proposal
/// advances the existing [`CupertinoCheckboxState::toggle`] cycle by one
/// step and the corrected projection is written back to `Checked`:
///
/// | current | `Checked` | proposal (toggle interaction) | result |
/// |---|---|---|---|
/// | `Some(false)` | absent | `true` | `Some(true)` |
/// | `Some(true)`, tristate | present | `false` | `None` |
/// | `Some(true)`, non-tristate | present | `false` | `Some(false)` |
/// | `None` | absent | `true` | `Some(false)` |
///
/// The last row is the correction: Bevy proposes `true` (its projection
/// flips off->on), but the tri-state cycle sends indeterminate to
/// `Some(false)`, and `Checked` stays absent. A proposal whose value does
/// not match the `!Checked` flip (e.g. a hand-triggered `ValueChange`)
/// likewise advances one step — the observer cannot distinguish proposal
/// origins. Consequently a `SetChecked` request is quantized the same
/// way: requesting `true` on an indeterminate checkbox advances it to
/// `Some(false)`, and requesting `false` on a checked tristate advances
/// it to `None`, rather than landing on the requested bool.
///
/// This observer supersedes Bevy's `checkbox_self_update` helper —
/// registering both would race two `Checked` writes (the raw binary
/// proposal vs. the corrected projection) with observer order deciding
/// the winner, so hosts must not add `checkbox_self_update` for
/// Cupertino checkboxes. The sync marker is advanced with the write-back
/// so the sync system never re-reads its own correction as a Bevy-side
/// edit. Disabled checkboxes ignore proposals, matching the input
/// handlers (Bevy's own observers likewise gate on `InteractionDisabled`).
fn on_cupertino_checkbox_value_change(
    change: On<ValueChange<bool>>,
    mut checkboxes: Query<(
        &mut CupertinoCheckboxState,
        &Children,
        Option<&mut ControlledSync<Option<bool>>>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    let entity = change.source;
    let Ok((mut state, children, sync)) = checkboxes.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    // Exactly one tri-state advance per proposal; `change.value` is the
    // binary flip Bevy computed from the projected `Checked`, which the
    // cycle above re-interprets (see the mapping table).
    let _ = state.toggle();
    paint_checkbox(children, &state, &mut parts);
    let checked = checkbox_projection(state.value);
    write_checked(&mut commands, entity, checked);
    if let Some(mut sync) = sync {
        sync.adopt(state.value);
    }
    commands.trigger(state.changed_event(entity));
}

/// Reconciles [`CupertinoCheckboxState`] with Bevy's `Checked` presence.
///
/// `ControlledSync<Option<bool>>` holds the last agreed tri-state
/// value: whichever side moved away from it is the change source and is
/// copied to the other side, so a change is applied exactly once and
/// never feeds back.
///
/// This covers the paths the observers cannot see: a host writing the
/// Cupertino state (`set_checked`, `toggle`, or a direct `value` field
/// write) flows into `Checked`. A host inserting or removing `Checked`
/// directly flows back into the Cupertino state (quantized to the
/// projection: on -> `Some(true)`, off -> `Some(false)`), repainted and
/// emitted like any other Bevy-originated change.
///
/// If both sides moved in the same frame to disagreeing values, Bevy's
/// `Checked` wins (it is the widget truth when the plugin is active); if
/// they moved to agreeing values, the marker advances with no emission.
///
/// Cupertino-originated changes emit nothing (the programmatic write that
/// caused them already happened outside the event path, matching the
/// slider sync). Disabled checkboxes are frozen in both directions (the
/// marker stays stale, so pending divergence applies once re-enabled,
/// Bevy side first), and entities without `Checkbox` (pure-state usage)
/// are left alone.
///
/// Accessibility: after reconciliation (so Bevy's `Checked`
/// insert/remove observers, which flush with the commands above, have
/// already mapped the binary projection), an indeterminate value with
/// `Checked` absent is rewritten to `Toggled::Mixed` on the
/// `AccessibilityNode` every frame — Bevy alone would report `False`.
///
/// Determinate values keep Bevy's mapping, except that a stale `Mixed`
/// left by this pass is healed back to the `Checked` projection when the
/// value became determinate without a `Checked` change. The rewrite is
/// idempotent and also applies while disabled (the a11y state follows
/// the tri-state truth even though reconciliation is frozen).
pub(super) fn sync_cupertino_checkbox_bevy_system(
    focus: Option<Res<InputFocus>>,
    hover_map: Option<Res<HoverMap>>,
    mut checkboxes: Query<(
        Entity,
        &mut CupertinoCheckboxState,
        &mut ControlledSync<Option<bool>>,
        &Children,
        Has<Checked>,
        Has<Checkbox>,
        Option<&mut SemanticsProperties>,
        Option<&TabIndex>,
        Has<InteractionDisabled>,
        Option<&UiOpacity>,
        Option<&PickingInteraction>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    part_kinds: Query<&CupertinoControlPart>,
    part_halos: Query<(Option<&CupertinoFocusHaloColor>, Has<CupertinoFocusHalo>)>,
    mut commands: Commands,
) {
    for (
        entity,
        mut state,
        mut sync,
        children,
        has_checked,
        has_checkbox,
        mut accessibility,
        tab_index,
        has_interaction_disabled,
        opacity,
        picking,
    ) in &mut checkboxes
    {
        // A touch-only-covered checkbox never hovers (Flutter annotates
        // hover only for hovering pointers); its press still paints.
        let hovered = matches!(
            picking,
            Some(PickingInteraction::Hovered | PickingInteraction::Pressed)
        ) && !hover_map
            .as_deref()
            .is_some_and(|map| bevy_ui_foundation::is_touch_only_hover(map, entity));
        let focused = focus
            .as_deref()
            .and_then(InputFocus::get)
            .is_some_and(|focused| focused == entity);
        let state_style_changed = state.hovered != hovered || state.focused != focused;
        if state_style_changed {
            state.hovered = hovered;
            state.focused = focused;
        }
        // Focus surface follows runtime `disabled` flips even while the
        // value reconciliation below is frozen: tab stop/halo, the
        // `InteractionDisabled` + half-opacity dim, and the accessibility
        // disabled flag all mirror `state.disabled` in both directions.
        // Disabled colours are painted explicitly (`checkbox_paint`),
        // so the surface sync tracks only `InteractionDisabled`.
        let surface_changed = sync_disabled_surface(
            &mut commands,
            entity,
            state.disabled,
            has_interaction_disabled,
            opacity,
            false,
        );
        if surface_changed || state_style_changed {
            paint_checkbox(children, &state, &mut parts);
        }
        // Tab stop via the shared toggleable step context (halo arm
        // disabled: the root never carries the marker); the halo
        // lives on the indicator part (CUP-21) and is mirrored right
        // below, together with its basis refresh. These flips alone
        // do not repaint (only `surface_changed` above does).
        let _ = sync_tab_stop_and_halo(
            &mut commands,
            entity,
            state.disabled,
            tab_index,
            false,
            false,
        );
        if let Some(indicator) = find_control_part(
            children,
            CupertinoControlPart::CheckboxIndicator,
            &part_kinds,
        ) {
            let (basis, has_part_halo) = match part_halos.get(indicator) {
                Ok((basis, has)) => (basis.copied(), has),
                Err(_) => (None, false),
            };
            let resolved_basis = state.active_state_fill_color();
            let _ = sync_part_halo(&mut commands, indicator, !state.disabled, has_part_halo);
            if basis != Some(CupertinoFocusHaloColor(resolved_basis)) {
                commands
                    .entity(indicator)
                    .insert(CupertinoFocusHaloColor(resolved_basis));
            }
        }
        if !has_checkbox || state.disabled {
            sync_checkbox_accessibility(
                state.value,
                has_checked,
                state.disabled,
                accessibility.as_mut(),
            );
            continue;
        }
        // Presence gate above (`Checkbox` absent or disabled) skips the
        // reconcile entirely, leaving the marker stale for a later
        // re-enable/restore; here the native side is always present.
        let previous_own = state.value;
        let native_value = checkbox_native_value(has_checked, previous_own);
        let agrees = checkbox_projection(previous_own) == has_checked;
        match reconcile(Some(&native_value), &previous_own, &mut sync) {
            // Bevy leads and disagrees with the own tri-state: adopt the
            // quantized native value and emit (only on a real change from
            // the previous own value).
            ControlledOutcome::Native(value) if value != previous_own => {
                state.value = value;
                state.retarget_progress();
                paint_checkbox(children, &state, &mut parts);
                commands.trigger(state.changed_event(entity));
            }
            // Own leads, or both sides moved to the same projected value:
            // mirror the projection into `Checked`, retarget only when a
            // direct field write left the animation target stale, repaint,
            // and emit nothing.
            ControlledOutcome::Native(_) | ControlledOutcome::Own(_) => {
                if !agrees {
                    write_checked(&mut commands, entity, checkbox_projection(state.value));
                }
                retarget_checkbox_progress_if_stale(&mut state);
                paint_checkbox(children, &state, &mut parts);
            }
            ControlledOutcome::Unchanged(_) => {}
        }
        sync_checkbox_accessibility(
            state.value,
            has_checked,
            state.disabled,
            accessibility.as_mut(),
        );
    }
}

/// Rewrites the accessibility toggled state for the tri-state value.
///
/// `None` with `Checked` absent becomes `Mixed` (Bevy's observers only
/// ever write `True`/`False`); a determinate value carrying a stale
/// `Mixed` from an earlier indeterminate period is healed back to the
/// `Checked` projection. Every other combination is left exactly as
/// Bevy's observers mapped it.
fn sync_checkbox_accessibility(
    value: Option<bool>,
    has_checked: bool,
    disabled: bool,
    accessibility: Option<&mut Mut<SemanticsProperties>>,
) {
    let Some(accessibility) = accessibility else {
        return;
    };
    sync_accessibility_disabled(accessibility, disabled);
    let expected = match value {
        None if !has_checked => Some(Toggled::Mixed),
        Some(_) if accessibility.checked == Some(Toggled::Mixed) => {
            Some(Toggled::from(has_checked))
        }
        _ => None,
    };
    if let Some(expected) = expected.filter(|expected| accessibility.checked != Some(*expected)) {
        accessibility.checked = Some(expected);
    }
}

/// Advances checkbox fill animations.
pub(super) fn step_cupertino_checkbox_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut checkboxes: Query<(Entity, &mut CupertinoCheckboxState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    let Some((dt, _global_reduced_motion)) =
        step_context(time.as_deref(), theme.as_deref(), motion.as_deref())
    else {
        return;
    };
    let theme_ref = theme.as_deref();
    let motion_ref = motion.as_deref();
    // The pressed overlay keys on the theme's raw brightness field
    // (Flutter), and the mark solve on the scaffold colour; both
    // resolve per entity from the nearest theme scope (else the
    // global theme), so a scoped subtree keeps its own overlay and
    // surface across runtime theme changes.
    for (entity, mut state, children) in &mut checkboxes {
        let fields = super::shared::scoped_theme_fields(entity, theme_ref, &scopes, &parents);
        let expected_overlay = pressed_overlay_color(fields.brightness);
        let overlay_changed = state.pressed_overlay_color != expected_overlay;
        if overlay_changed {
            state.pressed_overlay_color = expected_overlay;
        }
        let surface_changed = state.surface_color != fields.scaffold_background_color;
        if surface_changed {
            state.surface_color = fields.scaffold_background_color;
        }
        if overlay_changed || surface_changed {
            paint_checkbox(children, &state, &mut parts);
        }
    }
    advance_and_paint(
        &mut checkboxes,
        &mut parts,
        dt,
        |entity| reduced_motion_scoped(entity, theme_ref, motion_ref, &scopes, &parents),
        paint_checkbox,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::selection::test_support::test_app;
    use bevy::app::App;
    use bevy_a11y::AccessibilityNode;

    /// Simulates Bevy's accessibility observers for the spawned value:
    /// `True` when `Checked` is present, `False` otherwise.
    fn simulate_bevy_mapping(app: &mut App, entity: Entity, value: Option<bool>) {
        if let Some(mut node) = app.world_mut().get_mut::<AccessibilityNode>(entity) {
            node.set_toggled(Toggled::from(value == Some(true)));
        }
    }

    /// Spawns a checkbox with `value` under a fresh parent.
    fn spawn_checkbox(app: &mut App, value: Option<bool>) -> Entity {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let entity = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoCheckbox::new(value).spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        entity
    }

    /// Accessibility toggled state of `entity`, if reported.
    fn toggled(app: &App, entity: Entity) -> Option<Toggled> {
        app.world()
            .get::<AccessibilityNode>(entity)
            .and_then(|node| node.toggled())
    }

    #[test]
    fn indeterminate_checkbox_reports_mixed_and_determinate_unchanged() {
        let mut app = test_app();
        let indeterminate = spawn_checkbox(&mut app, None);
        let checked = spawn_checkbox(&mut app, Some(true));
        let unchecked = spawn_checkbox(&mut app, Some(false));
        simulate_bevy_mapping(&mut app, indeterminate, None);
        simulate_bevy_mapping(&mut app, checked, Some(true));
        simulate_bevy_mapping(&mut app, unchecked, Some(false));
        app.update();
        app.update();
        assert_eq!(toggled(&app, indeterminate), Some(Toggled::Mixed));
        assert_eq!(toggled(&app, checked), Some(Toggled::True));
        assert_eq!(toggled(&app, unchecked), Some(Toggled::False));

        // Becoming determinate without a `Checked` change (programmatic
        // `set_checked(false)` on an indeterminate box) heals the stale
        // `Mixed` back to Bevy's mapping.
        if let Some(mut state) = app
            .world_mut()
            .get_mut::<CupertinoCheckboxState>(indeterminate)
        {
            state.set_checked(Some(false));
        }
        app.update();
        assert_eq!(toggled(&app, indeterminate), Some(Toggled::False));

        // And back to indeterminate: `Mixed` again after the sync pass.
        if let Some(mut state) = app
            .world_mut()
            .get_mut::<CupertinoCheckboxState>(indeterminate)
        {
            state.set_checked(None);
        }
        app.update();
        app.update();
        assert_eq!(toggled(&app, indeterminate), Some(Toggled::Mixed));
    }
}
