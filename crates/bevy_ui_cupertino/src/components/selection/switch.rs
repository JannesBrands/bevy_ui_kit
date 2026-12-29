//! Cupertino switch on Bevy's native `Checkbox` backend (F-15,
//! WP-26-7), with Cupertino-owned drag/stretch physics.
//!
//! The root carries `Checkbox` (WP-5/A-08 pattern, like `Md3Switch`
//! and `CupertinoCheckbox`): Bevy's `CheckboxPlugin` owns pointer-click
//! and focused `Space`/`Enter` activation and reports them as
//! `ValueChange<bool>` proposals, which [`on_switch_value_changed`]
//! applies exactly once.
//!
//! The foundation accessibility bridge keeps reporting semantic
//! activation as `Activate`, which [`on_switch_activate`] applies the
//! same way. No `Button` rides the root, so `ButtonPlugin` cannot emit
//! a duplicate `Activate` beside the native click proposal.
//!
//! The committed value is mirrored onto Bevy's binary `Checked` marker
//! and the last-agreed `ControlledSync<bool>` consensus at every write.
//! The step system reconciles host-side writes to either side: a direct
//! `Checked` insert/remove leads natively, mirroring the Cupertino
//! checkbox sync.
//!
//! What stays Cupertino-owned is exactly what a binary proposal cannot
//! express: Flutter's switch commits through drag hysteresis
//! ([`SWITCH_DRAG_COMMIT_FRACTION`] / [`SWITCH_DRAG_REVERSE_FRACTION`])
//! over an absolute `0.0..=1.0` position controller
//! (`switch.dart:601-630`).
//!
//! The thumb never tracks the pointer 1:1. Crossing a threshold only
//! starts the 200 ms controller run towards the proposed end stop (with
//! a Light haptic tick at the crossing), and the committed value changes
//! at drag end (`switch_drag::finish_switch_press`).
//!
//! The click that follows a drag that won Flutter's gesture arena
//! (primary travel past the pointer kind's hit slop, CUP-01/WP-23-6)
//! is swallowed via the `dragged` arena token.
//!
//! The token is consumed by the click activation, cleared by an
//! outside-release drag end, and cleared on cancel, while a sub-slop
//! press stays a native tap. The thumb stretch reaction is coupled to
//! the same local drag observers.
//!
//! The accessibility projection is likewise synced: the toggled state
//! is written onto the root's `SemanticsProperties` (role `Switch`,
//! published by the foundation sync as the single `AccessibilityNode`
//! writer, WP-5/A-07) whenever the value flips and every step pass.

use super::checkbox::{CupertinoStateColor, CupertinoStateNumber, CupertinoStateProperty};
use super::shared::{
    CupertinoControlPart, PartVisuals, find_control_part, flutter_ease, lerp_dynamic_color,
    reduced_motion_scoped, step_context, sync_accessibility_disabled, sync_disabled_surface,
    sync_part_halo, sync_tab_stop_and_halo, text_direction_scoped,
};
use super::switch_visuals::CupertinoSwitchThumbIcon;
pub(super) use super::switch_visuals::paint_switch;
use super::switch_visuals::{spawn_switch_labels, spawn_switch_thumb_icon};
use crate::foundation::motion::{
    AnimationControllerState, AnimationStatus, EasingCurve, ReducedMotionStyle, TimedCurve,
};
use crate::foundation::{UiMotionConfig, UiOpacity};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::constants::CUPERTINO_FOCUS_HALO_WIDTH_DP;
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoFocusHalo, CupertinoFocusHaloColor,
    CupertinoFocusHaloExactColor, CupertinoFocusHaloGeometry, CupertinoThemeData,
};
use accesskit::{Role, Toggled};
use bevy::color::Color;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::AutoFocus;
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::cursor::EntityCursor;
use bevy::picking::events::PointerPress;
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{BackgroundColor, BorderColor, EntityEvent};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BorderRadius, BoxShadow, Checked, InteractionDisabled, JustifyContent, Node,
    PositionType, UiRect, Val,
};
use bevy::ui_widgets::{Activate, Checkbox as UiCheckbox, ValueChange};
use bevy_ui_foundation::flutter_box_shadow;
use bevy_ui_foundation::{
    ControlledOutcome, ControlledSync, DragStartBehavior, MouseCursor, SemanticsProperties,
    TickerGate, reconcile,
};

/// Overall width of a [`CupertinoSwitch`] in logical pixels
/// (`_kSwitchSize.width`).
pub const SWITCH_WIDTH_DP: f32 = 59.0;

/// Overall height of a [`CupertinoSwitch`] in logical pixels
/// (`_kSwitchSize.height`).
pub const SWITCH_HEIGHT_DP: f32 = 39.0;

/// Width of the switch track in logical pixels (`_kTrackWidth`).
pub const SWITCH_TRACK_WIDTH_DP: f32 = 51.0;

/// Height of the switch track in logical pixels (`_kTrackHeight`).
pub const SWITCH_TRACK_HEIGHT_DP: f32 = 31.0;

/// Distance between the switch bounds and its track on both axes.
pub const SWITCH_TRACK_OFFSET_DP: f32 = (SWITCH_WIDTH_DP - SWITCH_TRACK_WIDTH_DP) * 0.5;

/// Resting diameter of the switch thumb (`_kThumbRadius * 2`).
///
/// The 1.5 dp inset inside the 31 dp track leaves a 28 dp thumb.
pub const SWITCH_THUMB_DIAMETER_DP: f32 = 28.0;

/// Extra width the thumb gains while pressed or dragged
/// (`_kThumbExtensionFactor`).
pub const SWITCH_THUMB_STRETCH_DP: f32 = 7.0;

/// Diameter of a fully stretched thumb.
pub const SWITCH_THUMB_STRETCHED_DIAMETER_DP: f32 =
    SWITCH_THUMB_DIAMETER_DP + SWITCH_THUMB_STRETCH_DP;

/// Inset between the track edge and the thumb.
pub const SWITCH_THUMB_INSET_DP: f32 = (SWITCH_TRACK_HEIGHT_DP - SWITCH_THUMB_DIAMETER_DP) * 0.5;

/// Inflation of the focused track rect (`trackRRect.inflate(1.75)`,
/// `switch.dart:1292`).
///
/// The 3.5 dp stroke is centred on that inflated rect, so the bevy
/// outline band starts at the track edge (offset `0.0`) at the
/// track's 15.5 dp radius.
pub const SWITCH_FOCUS_HALO_INFLATE_DP: f32 = 1.75;

/// Duration of the switch toggle animation (`200 ms`).
pub const SWITCH_ANIMATION_SECS: f32 = 0.2;

/// Duration of the switch thumb reaction (stretch) animation (`300 ms`).
pub const SWITCH_REACTION_SECS: f32 = 0.3;

/// Fraction of the track a drag must cover to commit a toggle
/// (`_kDragCommitThreshold`).
pub const SWITCH_DRAG_COMMIT_FRACTION: f32 = 0.7;

/// Fraction of the track a drag must cover back to reverse a committed toggle
/// (`_kDragReverseThreshold`).
pub const SWITCH_DRAG_REVERSE_FRACTION: f32 = 0.2;

/// Inactive switch track fill (`secondarySystemFill`).
pub const SWITCH_INACTIVE_TRACK: CupertinoDynamicColor = CupertinoColors::SECONDARY_SYSTEM_FILL;

/// Thumb outline width in logical pixels: Flutter strokes the thumb
/// bounds inflated by 0.5 (`switch.dart:1388`); Bevy's inside node
/// border approximates the stroke at the same width.
pub const SWITCH_THUMB_BORDER_DP: f32 = 0.5;

/// Thumb outline colour (`0x0A000000`, `switch.dart:1388`).
pub const SWITCH_THUMB_BORDER_COLOR: Color = Color::srgba_u8(0, 0, 0, 10);

/// Horizontal travel of the thumb inside the track.
const SWITCH_THUMB_TRAVEL_DP: f32 = SWITCH_TRACK_WIDTH_DP - SWITCH_TRACK_HEIGHT_DP;

/// Returns the thumb `(left, width)` inside the track.
///
/// `position` is `0.0` for off and `1.0` for on; `stretch` is `0.0` at rest and
/// `1.0` for the fully stretched pressed thumb. The thumb keeps its resting
/// edge anchored and grows towards the target edge, mirroring Flutter's
/// `_computeThumbPaintOffset`:
/// `left = inset + position * (travel - extension)`.
#[must_use]
pub fn switch_thumb_geometry(position: f32, stretch: f32) -> (f32, f32) {
    let position = position.clamp(0.0, 1.0);
    let extension = stretch.clamp(0.0, 1.0) * SWITCH_THUMB_STRETCH_DP;
    let width = SWITCH_THUMB_DIAMETER_DP + extension;
    let left = position.mul_add(SWITCH_THUMB_TRAVEL_DP - extension, SWITCH_THUMB_INSET_DP);
    (left, width)
}

/// Emitted when a [`CupertinoSwitch`] flips.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSwitchChanged {
    /// The switch entity.
    pub entity: Entity,
    /// The new value.
    pub value: bool,
}

// ── CupertinoSwitch ────────────────────────────────────────────────────

/// Runtime state of a [`CupertinoSwitch`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity switch state; flags mirror Flutter's independent switch properties"
)]
pub struct CupertinoSwitchState {
    /// Current on/off value.
    pub value: bool,
    /// Whether the switch ignores input.
    pub disabled: bool,
    /// Whether the pointer is currently held on the switch.
    pub pressed: bool,
    /// Absolute `0.0..=1.0` thumb-position controller (Flutter's
    /// `positionController`, `widgets/toggleable.dart:154-163` +
    /// `switch.dart:502`).
    ///
    /// It is a linear controller over 200 ms whose `forward()`/`reverse()`
    /// runs are proportional to the remaining travel, exactly like
    /// Flutter's `AnimationController`.
    ///
    /// The painted position is the `CurvedAnimation` over it
    /// ([`Self::position_value`]: `Curves.ease` forward,
    /// `Curves.ease.flipped` in reverse, `switch.dart:504-506`), and
    /// the thumb-colour factor is a second curved animation over the
    /// same raw value ([`Self::thumb_color_value`]).
    ///
    /// The controller is embedded (not a separate ECS component) and
    /// stepped by [`Self::advance`] from the switch step system.
    pub position: AnimationControllerState,
    /// Sticky curve direction of the curved position/colour
    /// animations (Flutter's `CurvedAnimation._curveDirection`,
    /// `animation/animations.dart:425-431`): the direction of the
    /// first animating status of the current run, reset at the
    /// endpoints so a mid-run reversal keeps its curve (and never
    /// jumps) while a run started from an end stop selects afresh.
    pub(super) curve_direction: Option<AnimationStatus>,
    /// Thumb reaction (stretch) animation, 300 ms: `Curves.fastOutSlowIn`
    /// in both directions (Flutter's `_reaction` has no reverse curve).
    /// The stored curve is a plain timer; [`Self::reaction_value`]
    /// applies the Flutter shaping to its progress.
    pub reaction: TimedCurve,
    /// Raw controller value captured when the current drag started
    /// (kept for parity diagnostics; the drag hysteresis itself
    /// compares cumulative drag fractions, `switch.dart:601-630`).
    pub drag_start_position: f32,
    /// Value when the current drag started.
    pub drag_start_value: bool,
    /// Value the drag currently proposes.
    pub drag_value: bool,
    /// Cumulative horizontal drag in track-width fractions (positive is on).
    pub drag_fraction: f32,
    /// Whether the current press won the drag arena.
    ///
    /// It holds once the press's horizontal travel passes the pointer
    /// kind's hit slop ([`crate::foundation::compute_slops`]: touch
    /// `kTouchSlop` 18 dp, mouse the precise 1 dp; Flutter's
    /// horizontal-drag acceptance, `switch.dart:757-759`, arena vs the
    /// tap in the same `GestureDetector`; CUP-01).
    ///
    /// While it holds, the native click activation following the release
    /// (`ValueChange` from `CheckboxPlugin`, or a semantic `Activate`)
    /// is swallowed. A sub-slop press never sets it, so the release
    /// stays a native tap.
    ///
    /// It is cleared by the swallowed click activation, by an outside
    /// release commit at drag end (which no click follows), and on
    /// cancel. It is never cleared by a held release alone, so a later
    /// keyboard/semantic activation is not eaten by a stale token after
    /// an outside release (WP-23-6).
    pub dragged: bool,
    /// Track colour when on.
    ///
    /// At spawn this is the Flutter-resolved colour
    /// ([`switch_active_track_color`]: an explicit builder colour
    /// wins, then theme primary when `applyTheme` resolves true,
    /// else `systemGreen`); the step system re-resolves it on theme
    /// changes while `active_track_color_from_theme` holds.
    pub active_track_color: CupertinoDynamicColor,
    /// Whether the active track colour follows the theme primary
    /// colour (Flutter's `applyTheme`, `switch.dart:138,436-444`);
    /// `None` follows `theme.apply_theme_to_all`. Ignored when an
    /// explicit builder colour was given, mirroring Flutter's
    /// precedence (`switch.dart:680-685`).
    pub apply_theme: Option<bool>,
    /// Whether [`Self::active_track_color`] was derived from the
    /// theme at spawn (no explicit builder colour): the step system
    /// then re-derives it on runtime theme changes (primary colour
    /// or `apply_theme_to_all` flips), like the slider's
    /// `active_color_from_theme`. Hand-built states keep `false`.
    pub(super) active_track_color_from_theme: bool,
    /// Whether a muted `TickerMode` gate accrued animation time that has
    /// not been painted yet (WP-29-1/ANIM-15): the resume step repaints
    /// even when only the reaction curve moved while muted.
    pub(super) muted_accrual_pending: bool,
    /// Seconds the current press has been held towards the tap
    /// deadline (`kPressTimeout`): Flutter's tap recognizer delivers
    /// `onTapDown` — and the toggleable forwards the reaction
    /// controller — only once the 100 ms deadline elapses
    /// (`gestures/tap.dart` `didExceedDeadline`), so the thumb stays
    /// at rest through the `press_50ms`/`press_100ms` recordings. A
    /// drag arena win starts the reaction earlier
    /// ([`Self::start_press_reaction`]).
    pub(super) press_secs: f32,
    /// Whether the current press is still waiting for its tap
    /// deadline before the reaction starts.
    pub(super) reaction_delay_pending: bool,
    /// Track colour when off.
    pub inactive_track_color: CupertinoDynamicColor,
    /// Thumb colour when on (Flutter's `thumbColor`, default white).
    ///
    /// The painted thumb colour lerps from [`Self::inactive_thumb_color`]
    /// to this value by the `easeOut`/`easeIn`-shaped animation
    /// progress (Flutter's `_colorAnimation`, `switch.dart:828-832`),
    /// then blends against [`Self::surface_color`] (`switch.dart:1144`).
    pub active_thumb_color: CupertinoDynamicColor,
    /// Thumb colour when off (Flutter's `inactiveThumbColor`).
    ///
    /// Defaults to the active thumb colour (`switch.dart:705-708`),
    /// so an untouched switch paints a constant thumb colour.
    pub inactive_thumb_color: CupertinoDynamicColor,
    /// Explicit focus-ring colour (Flutter's `focusColor`), or `None`
    /// to derive the ring from the active track colour with the
    /// shared HSL transform (`switch.dart:775-782`). Either way the
    /// ring paints on the track part (stroke 3.5 centred on the track
    /// rect inflated by 1.75, `switch.dart:1291-1298`).
    pub focus_color: Option<CupertinoDynamicColor>,
    /// Surface the thumb colour blends against when translucent
    /// (Flutter's `theme.scaffoldBackgroundColor`, `switch.dart:810`).
    /// Captured from the theme at spawn and refreshed by the step
    /// system; opaque thumb colours make the blend a no-op.
    pub surface_color: CupertinoDynamicColor,
    /// Whether the pointer is currently over the switch.
    pub hovered: bool,
    /// Whether the switch currently holds keyboard focus.
    pub focused: bool,
    /// Whether the in-track `|`/`O` labels paint (Flutter
    /// `MediaQuery.onOffSwitchLabelsOf`, `switch.dart:687-692`; the crate
    /// exposes it as an explicit switch option).
    pub on_off_labels: bool,
    /// Explicit on-label colour (`onLabelColor`); defaults to white.
    pub on_label_color: Option<CupertinoDynamicColor>,
    /// Explicit off-label colour (`offLabelColor`); defaults to the
    /// iOS grey (`_kOffLabelColor`, `switch.dart:57-66`).
    pub off_label_color: Option<CupertinoDynamicColor>,
    /// State-resolved track outline colour (`trackOutlineColor`,
    /// `switch.dart:320`); `None` paints no outline.
    pub track_outline_color: Option<CupertinoStateColor>,
    /// State-resolved track outline width (`trackOutlineWidth`,
    /// `switch.dart:353`); defaults to 2 dp when a colour resolves.
    pub track_outline_width: Option<CupertinoStateNumber>,
    /// State-resolved thumb icon (`thumbIcon`, `switch.dart:383`).
    pub thumb_icon: Option<CupertinoStateProperty<CupertinoSwitchThumbIcon>>,
    /// Explicit mouse cursor (`mouseCursor`, `switch.dart:387`);
    /// `None` keeps the platform default.
    pub mouse_cursor: Option<MouseCursor>,
    /// Drag start behavior (`dragStartBehavior`, `switch.dart:155`);
    /// defaults to `DragStartBehavior::Start`.
    pub drag_start_behavior: DragStartBehavior,
}

impl CupertinoSwitchState {
    /// Creates an off or on switch state.
    #[must_use]
    pub fn new(value: bool) -> Self {
        let target = f32::from(u8::from(value));
        Self {
            value,
            disabled: false,
            pressed: false,
            position: AnimationControllerState::new(SWITCH_ANIMATION_SECS).with_value(target),
            curve_direction: None,
            reaction: TimedCurve::new(0.0, 0.0, SWITCH_REACTION_SECS, EasingCurve::Linear),
            drag_start_position: target,
            drag_start_value: value,
            drag_value: value,
            drag_fraction: 0.0,
            dragged: false,
            active_track_color: CupertinoColors::SYSTEM_GREEN,
            apply_theme: None,
            active_track_color_from_theme: false,
            muted_accrual_pending: false,
            press_secs: 0.0,
            reaction_delay_pending: false,
            inactive_track_color: SWITCH_INACTIVE_TRACK,
            active_thumb_color: CupertinoColors::WHITE,
            inactive_thumb_color: CupertinoColors::WHITE,
            focus_color: None,
            surface_color: CupertinoColors::SYSTEM_BACKGROUND,
            hovered: false,
            focused: false,
            on_off_labels: false,
            on_label_color: None,
            off_label_color: None,
            track_outline_color: None,
            track_outline_width: None,
            thumb_icon: None,
            mouse_cursor: None,
            drag_start_behavior: DragStartBehavior::Start,
        }
    }

    /// Returns `(left, width)` of the thumb inside the track for the current
    /// animated position and reaction amount.
    #[must_use]
    pub fn thumb_geometry(&self) -> (f32, f32) {
        self.thumb_geometry_rtl(false)
    }

    /// Curved thumb position for painting: Flutter's `position`
    /// (`CurvedAnimation` over the raw controller, `Curves.ease`
    /// forward and `Curves.ease.flipped` in reverse,
    /// `switch.dart:502-506`; endpoints pass through,
    /// `animation/animations.dart:448-463`). A mid-run reversal keeps
    /// the run's original curve (sticky curve direction,
    /// `animation/animations.dart:425-431`).
    #[must_use]
    pub fn position_value(&self) -> f32 {
        let raw = self.position.value();
        if raw.total_cmp(&0.0) == std::cmp::Ordering::Equal
            || raw.total_cmp(&1.0) == std::cmp::Ordering::Equal
        {
            return raw;
        }
        if self.curve_uses_reverse() {
            EasingCurve::Ease
                .try_flipped()
                .unwrap_or(EasingCurve::Ease)
                .ease(raw)
        } else {
            flutter_ease(raw)
        }
    }

    /// Whether the curved animations currently select their reverse
    /// curve (sticky direction, falling back to the controller
    /// status before the first [`Self::advance`] of a run).
    fn curve_uses_reverse(&self) -> bool {
        self.curve_direction
            .unwrap_or_else(|| self.position.status())
            == AnimationStatus::Reverse
    }

    /// Refreshes the sticky curve direction from the controller
    /// status (Flutter's `CurvedAnimation._updateCurveDirection`):
    /// adopts the first animating status of a run, clears at the
    /// endpoints. Called whenever a run starts or advances.
    fn sync_curve_direction(&mut self) {
        let status = self.position.status();
        if status.is_animating() {
            self.curve_direction.get_or_insert(status);
        } else {
            self.curve_direction = None;
        }
    }

    /// Visual thumb position for painting: mirrored in RTL locales
    /// (`visualPosition = 1 - position`, `switch.dart:1105-1108`), so
    /// an off switch rests at the right in RTL and an on switch at
    /// the left.
    #[must_use]
    pub fn visual_position(&self, rtl: bool) -> f32 {
        let position = self.position_value();
        if rtl { 1.0 - position } else { position }
    }

    /// Returns `(left, width)` of the thumb inside the track for the
    /// current animated position, mirrored when `rtl` is set (the
    /// stretch extension keeps Flutter's `_computeThumbPaintOffset`
    /// form, `switch.dart:1241-1255`, with the visual position
    /// substituted).
    #[must_use]
    pub fn thumb_geometry_rtl(&self, rtl: bool) -> (f32, f32) {
        switch_thumb_geometry(self.visual_position(rtl), self.reaction_value())
    }

    /// Colour-lerp factor of the running position animation:
    /// Flutter's `_colorAnimation` (`CurvedAnimation` over the
    /// position controller, `switch.dart:828-832`) shapes the raw
    /// controller value with `Curves.easeOut` while running forward
    /// and `Curves.easeIn` while running in reverse (sticky curve
    /// direction, as for [`Self::position_value`]).
    #[must_use]
    pub fn thumb_color_value(&self) -> f32 {
        let raw = self.position.value().clamp(0.0, 1.0);
        if self.curve_uses_reverse() {
            EasingCurve::EaseIn.ease(raw)
        } else {
            EasingCurve::EaseOut.ease(raw)
        }
    }

    /// Currently painted thumb colour: the inactive→active lerp at
    /// [`Self::thumb_color_value`], alpha-blended over
    /// [`Self::surface_color`] (`switch.dart:1118-1144`).
    ///
    /// Flutter's pressed variants resolve to the same plain colours here
    /// (there is no `WidgetStateColor` in Bevy), so every branch of its
    /// lerp selection collapses to this one lerp.
    #[must_use]
    pub fn current_thumb_color(&self) -> CupertinoDynamicColor {
        switch_thumb_color_at(
            self.thumb_color_value(),
            self.active_thumb_color,
            self.inactive_thumb_color,
            self.surface_color,
        )
    }

    /// Drives the absolute position controller towards `on`.
    ///
    /// `forward()` runs from anywhere below `1.0`, `reverse()` from
    /// anywhere above `0.0` (Flutter's `_handleDragUpdate` crossing
    /// response, `switch.dart:618-628`, and `animateToValue`,
    /// `widgets/toggleable.dart:194-211`). Runs are proportional to the
    /// remaining travel, so a mid-flight retarget keeps the controller
    /// speed and never jumps.
    ///
    /// Also refreshes the sticky curve direction (a reversal mid-run
    /// keeps the outgoing curve).
    pub fn animate_position_to(&mut self, on: bool) {
        if on {
            self.position.forward();
        } else {
            self.position.reverse();
        }
        self.sync_curve_direction();
    }

    /// Retargets the position animation at the current value (used when a
    /// drag ends and the thumb settles on the committed end stop).
    pub fn animate_to_value(&mut self) {
        self.animate_position_to(self.value);
    }

    /// Sets the value, retargeting the animation, and reports whether it
    /// changed.
    ///
    /// The raw controller runs `forward()`/`reverse()` proportionally
    /// and the painted position is its `CurvedAnimation` (`Curves.ease`
    /// forward, `Curves.ease.flipped` in reverse, `switch.dart:504-506`).
    #[must_use]
    pub fn set_value(&mut self, value: bool) -> bool {
        if self.value == value {
            return false;
        }
        self.value = value;
        self.animate_position_to(value);
        true
    }

    /// Flips the value and reports whether it changed.
    ///
    /// A disabled switch keeps its value (like the checkbox toggle);
    /// the observer/pointer paths keep their own disabled gates.
    #[must_use]
    pub fn toggle(&mut self) -> bool {
        if self.disabled {
            return false;
        }
        self.set_value(!self.value)
    }

    /// Advances the 200 ms toggle and 300 ms reaction animations and
    /// reports whether the rendered position changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let position_changed =
            self.position
                .step(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
        // The controller is embedded (not an ECS component), so no
        // `AnimationStatusChanged` events are emitted for it: drain
        // the queued transitions to keep the queue bounded. The
        // switch reports progress through its painted geometry.
        while self.position.take_status_change().is_some() {}
        self.sync_curve_direction();
        let reaction_changed = self.reaction.step(dt_secs, reduced_motion);
        // Tap deadline: the reaction forwards only once the press
        // has been held 100 ms (`kPressTimeout`). Starting it after
        // this frame's reaction step keeps the deadline frame itself
        // unstretched, like Flutter's ticker first tick.
        let deadline_reached = self.accrue_press(dt_secs);
        if deadline_reached {
            self.start_press_reaction();
        }
        let resume_paint = std::mem::take(&mut self.muted_accrual_pending);
        position_changed || reaction_changed || deadline_reached || resume_paint
    }

    /// Accrues muted animation time while the entity sits under a
    /// disabled `TickerMode` gate (WP-27-3/C-L16, ANIM-15): both the
    /// embedded position controller and the reaction curve keep their
    /// wall clock running without writing or painting anything, and the
    /// resume step jumps to the accrued position/reaction in one frame.
    pub fn advance_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        if self.position.status().is_animating()
            || !self.reaction.is_complete()
            || self.reaction_delay_pending
        {
            self.muted_accrual_pending = true;
        }
        // The tap deadline accrues muted too (Flutter's deadline
        // timer is not ticker-gated); a muted crossing starts the
        // reaction before its muted accrual below, so the resume
        // frame paints the accrued stretch.
        if self.accrue_press(dt_secs) {
            self.start_press_reaction();
        }
        let was_muted = self.position.muted;
        self.position.muted = true;
        let _ = self
            .position
            .step(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
        self.position.muted = was_muted;
        // The controller is embedded (not an ECS component), so keep
        // its status queue bounded while muted (no events exist for it).
        while self.position.take_status_change().is_some() {}
        self.reaction
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
    }
}

impl Default for CupertinoSwitchState {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Resolves the active (on) track colour exactly like Flutter
/// (`switch.dart:680-685`).
///
/// `activeTrackColor ?? ((applyTheme ?? theme.applyThemeToAll)
/// ? theme.primaryColor : null) ?? systemGreen`. An explicit
/// `explicit` colour always wins; otherwise `apply_theme`
/// (falling back to `theme.apply_theme_to_all`) selects the theme
/// primary colour over the native `systemGreen`.
#[must_use]
pub fn switch_active_track_color(
    explicit: Option<CupertinoDynamicColor>,
    apply_theme: Option<bool>,
    theme: &CupertinoThemeData,
) -> CupertinoDynamicColor {
    if let Some(color) = explicit {
        return color;
    }
    if apply_theme.unwrap_or(theme.apply_theme_to_all) {
        theme.primary_color
    } else {
        CupertinoColors::SYSTEM_GREEN
    }
}

/// Returns the track colour at animated `position` (`0.0` off, `1.0` on).
///
/// Flutter lerps the track colour by the (curved) position value
/// (`Color.lerp(inactiveTrackColor, activeTrackColor, position.value)`,
/// `switch.dart:1119`).
#[must_use]
pub fn switch_track_color_at(
    position: f32,
    active: CupertinoDynamicColor,
    inactive: CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    lerp_dynamic_color(inactive, active, position)
}

/// Returns the thumb colour at colour-animation factor `color_value`.
///
/// Flutter lerps the thumb colour by the `easeOut`/`easeIn`-shaped
/// `_colorAnimation` value and alpha-blends the result over the
/// surface colour so a translucent thumb never shows the track
/// through it (`switch.dart:1118-1144`).
#[must_use]
pub fn switch_thumb_color_at(
    color_value: f32,
    active: CupertinoDynamicColor,
    inactive: CupertinoDynamicColor,
    surface: CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    let lerped = lerp_dynamic_color(inactive, active, color_value);
    CupertinoDynamicColor {
        color: alpha_blend_color(lerped.color, surface.color),
        dark_color: alpha_blend_color(lerped.dark_color, surface.dark_color),
        high_contrast_color: alpha_blend_color(
            lerped.high_contrast_color,
            surface.high_contrast_color,
        ),
        dark_high_contrast_color: alpha_blend_color(
            lerped.dark_high_contrast_color,
            surface.dark_high_contrast_color,
        ),
        elevated_color: alpha_blend_color(lerped.elevated_color, surface.elevated_color),
        dark_elevated_color: alpha_blend_color(
            lerped.dark_elevated_color,
            surface.dark_elevated_color,
        ),
        high_contrast_elevated_color: alpha_blend_color(
            lerped.high_contrast_elevated_color,
            surface.high_contrast_elevated_color,
        ),
        dark_high_contrast_elevated_color: alpha_blend_color(
            lerped.dark_high_contrast_elevated_color,
            surface.dark_high_contrast_elevated_color,
        ),
    }
}

/// Flutter's `Color.alphaBlend(fg, bg)` in straight-alpha sRGB:
/// an opaque foreground wins outright, a transparent one shows the
/// background, otherwise channels composite over the background.
/// Delegates to the single canonical implementation in
/// `foundations::colors`.
fn alpha_blend_color(foreground: Color, background: Color) -> Color {
    crate::foundations::colors::alpha_blend_color(foreground, background)
}

/// Returns the track colour for `value` and the configured on/off colours.
fn switch_track_color(
    value: bool,
    active: CupertinoDynamicColor,
    inactive: CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    switch_track_color_at(f32::from(u8::from(value)), active, inactive)
}

/// Builder for a [`CupertinoSwitch`].
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity switch builder; flags mirror independent value/disabled/label/autofocus options"
)]
pub struct CupertinoSwitch {
    value: bool,
    disabled: bool,
    active_track_color: Option<CupertinoDynamicColor>,
    apply_theme: Option<bool>,
    inactive_track_color: CupertinoDynamicColor,
    thumb_color: CupertinoDynamicColor,
    inactive_thumb_color: Option<CupertinoDynamicColor>,
    focus_color: Option<CupertinoDynamicColor>,
    pub(super) on_off_labels: bool,
    pub(super) on_label_color: Option<CupertinoDynamicColor>,
    pub(super) off_label_color: Option<CupertinoDynamicColor>,
    pub(super) track_outline_color: Option<CupertinoStateColor>,
    pub(super) track_outline_width: Option<CupertinoStateNumber>,
    pub(super) thumb_icon: Option<CupertinoStateProperty<CupertinoSwitchThumbIcon>>,
    pub(super) mouse_cursor: Option<MouseCursor>,
    pub(super) drag_start_behavior: DragStartBehavior,
    pub(super) autofocus: bool,
}

impl CupertinoSwitch {
    /// Creates a switch in the given position.
    #[must_use]
    pub const fn new(value: bool) -> Self {
        Self {
            value,
            disabled: false,
            active_track_color: None,
            apply_theme: None,
            inactive_track_color: SWITCH_INACTIVE_TRACK,
            thumb_color: CupertinoColors::WHITE,
            inactive_thumb_color: None,
            focus_color: None,
            on_off_labels: false,
            on_label_color: None,
            off_label_color: None,
            track_outline_color: None,
            track_outline_width: None,
            thumb_icon: None,
            mouse_cursor: None,
            drag_start_behavior: DragStartBehavior::Start,
            autofocus: false,
        }
    }

    /// Creates an on switch.
    #[must_use]
    pub const fn checked() -> Self {
        Self::new(true)
    }

    /// Sets the initial value.
    #[must_use]
    pub const fn value(mut self, value: bool) -> Self {
        self.value = value;
        self
    }

    /// Disables the switch.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Overrides the track colour when on (Flutter's
    /// `activeTrackColor`).
    ///
    /// An explicit colour wins over [`Self::apply_theme`] and the
    /// theme (`switch.dart:680-685`); without it the on-track colour
    /// resolves to the theme primary colour when `applyTheme`
    /// applies, else `systemGreen` (see
    /// [`switch_active_track_color`]).
    #[must_use]
    pub const fn active_track_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.active_track_color = Some(color);
        self
    }

    /// Sets whether the ambient theme applies to the on-track colour
    /// (Flutter's `applyTheme`, `switch.dart:138,436-444`).
    ///
    /// `Some(true)` paints the theme primary colour when on,
    /// `Some(false)` keeps the native `systemGreen`, and `None`
    /// (the default) follows `theme.apply_theme_to_all`. An explicit
    /// [`Self::active_track_color`] wins over this setting. The
    /// resolved colour follows runtime theme changes while no
    /// explicit colour is set.
    #[must_use]
    pub const fn apply_theme(mut self, apply: Option<bool>) -> Self {
        self.apply_theme = apply;
        self
    }

    /// Overrides the track colour when off.
    #[must_use]
    pub const fn inactive_track_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.inactive_track_color = color;
        self
    }

    /// Overrides the thumb colour when on (Flutter's `thumbColor`,
    /// default white). The off thumb colour defaults to this value
    /// (Flutter's `inactiveThumbColor` fallback, `switch.dart:705-708`).
    #[must_use]
    pub const fn thumb_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.thumb_color = color;
        self
    }

    /// Overrides the thumb colour when off (Flutter's
    /// `inactiveThumbColor`). Without it the off thumb uses
    /// [`Self::thumb_color`].
    #[must_use]
    pub const fn inactive_thumb_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.inactive_thumb_color = Some(color);
        self
    }

    /// Overrides the focus-ring colour (Flutter's `focusColor`).
    /// Without it the standard theme focus halo paints.
    #[must_use]
    pub const fn focus_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.focus_color = Some(color);
        self
    }

    /// Spawns the switch as a child of `parent` and returns its root entity.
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
        let mut state = CupertinoSwitchState::new(self.value);
        state.disabled = self.disabled;
        // Flutter resolution (`switch.dart:680-685`): explicit colour
        // wins, then theme primary when `applyTheme` resolves true,
        // else `systemGreen`. While the colour comes from the theme
        // the step system re-resolves it on runtime theme changes.
        state.active_track_color =
            switch_active_track_color(self.active_track_color, self.apply_theme, theme);
        let halo_basis = state.active_track_color;
        state.apply_theme = self.apply_theme;
        state.active_track_color_from_theme = self.active_track_color.is_none();
        state.inactive_track_color = self.inactive_track_color;
        state.active_thumb_color = self.thumb_color;
        state.inactive_thumb_color = self.inactive_thumb_color.unwrap_or(self.thumb_color);
        state.focus_color = self.focus_color;
        state.surface_color = theme.scaffold_background_color;
        state.on_off_labels = self.on_off_labels;
        state.on_label_color = self.on_label_color;
        state.off_label_color = self.off_label_color;
        state.track_outline_color = self.track_outline_color;
        state.track_outline_width = self.track_outline_width;
        state.thumb_icon = self.thumb_icon;
        state.mouse_cursor = self.mouse_cursor;
        state.drag_start_behavior = self.drag_start_behavior;
        let track_color = switch_track_color(
            self.value,
            state.active_track_color,
            self.inactive_track_color,
        );
        let rtl = theme.direction.is_rtl();
        let (thumb_left, thumb_width) = state.thumb_geometry_rtl(rtl);
        let thumb_color = state.current_thumb_color();
        let (outline_color, outline_width) = state.resolved_track_outline(state.widget_states());
        let outline_binding =
            outline_color.unwrap_or_else(|| CupertinoDynamicColor::new(Color::NONE));

        // Accessibility projection: role `Switch` with the initial toggled
        // state (kept in sync by `sync_switch_accessibility` on every value
        // flip). The foundation sync publishes the node from these
        // properties after PostLayout, so the custom role wins over
        // `Checkbox`'s required `Role::CheckBox` node and any
        // `button_changed` rewrite in the same frame (WP-5/A-08).
        let properties = SemanticsProperties::new(Role::Switch)
            .checked(Toggled::from(self.value))
            .disabled(self.disabled);
        let root = commands
            .spawn((
                state.clone(),
                // Native backend (F-15): `CheckboxPlugin` owns click
                // and focused Space/Enter (`ValueChange` proposals);
                // the consensus marker starts adopted at the spawn
                // value so the first sync pass sees agreement.
                UiCheckbox,
                ControlledSync::adopted(self.value),
                PickingInteraction::default(),
                Pickable::default(),
                properties,
                Node {
                    width: Val::Px(SWITCH_WIDTH_DP),
                    height: Val::Px(SWITCH_HEIGHT_DP),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        // Bevy projection of the spawn value: an on switch carries
        // `Checked`, an off switch does not (the CupertinoCheckbox
        // spawn convention).
        if self.value {
            commands.entity(root).insert(Checked);
        }

        // Tab stop only when enabled (runtime flips are synced by the
        // step system). The focus halo lives on the track part below
        // (CUP-21): Flutter strokes the track rect inflated by 1.75
        // (`switch.dart:1291-1298`), so the root stays halo-free.
        if self.disabled {
            commands
                .entity(root)
                .insert((InteractionDisabled, UiOpacity(0.5)));
        } else {
            commands.entity(root).insert(TabIndex(0));
        }
        if let Some(cursor) = self.mouse_cursor
            && let Some(system) = cursor.system()
        {
            commands.entity(root).insert(EntityCursor::System(system));
        }
        if self.autofocus && !self.disabled {
            commands.entity(root).insert(AutoFocus);
        }

        let mut track_commands = commands.spawn((
            CupertinoControlPart::SwitchTrack,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(SWITCH_TRACK_OFFSET_DP),
                top: Val::Px(SWITCH_TRACK_OFFSET_DP),
                width: Val::Px(SWITCH_TRACK_WIDTH_DP),
                height: Val::Px(SWITCH_TRACK_HEIGHT_DP),
                border: UiRect::all(Val::Px(outline_width)),
                border_radius: BorderRadius::all(Val::Px(SWITCH_TRACK_HEIGHT_DP * 0.5)),
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&track_color)),
            CupertinoBgColor(track_color),
            BorderColor::all(theme.resolved_color(&outline_binding)),
            CupertinoBorderColor(outline_binding),
            // CUP-21 halo geometry/basis on the visual part: stroke
            // 3.5 centred on the track inflated by 1.75 (band offset
            // 0.0 at the track radius); basis is the active track
            // colour (Flutter derives from `activeColor`,
            // `switch.dart:775-782`), or the explicit `focusColor`
            // verbatim. The step system refreshes both on runtime
            // theme/`focus_color` changes.
            CupertinoFocusHaloGeometry::new(
                CUPERTINO_FOCUS_HALO_WIDTH_DP,
                CUPERTINO_FOCUS_HALO_WIDTH_DP.mul_add(-0.5, SWITCH_FOCUS_HALO_INFLATE_DP),
            ),
            Pickable::IGNORE,
            ChildOf(root),
        ));
        match self.focus_color {
            Some(color) => {
                track_commands.insert(CupertinoFocusHaloExactColor(color));
            }
            None => {
                track_commands.insert(CupertinoFocusHaloColor(halo_basis));
            }
        }
        if !self.disabled {
            track_commands.insert(CupertinoFocusHalo);
        }

        spawn_switch_labels(commands, root, &state, theme);

        // Flutter clips the canvas to the track rect before painting
        // the thumb (and its shadow): the thumb subtree therefore
        // lives under a track-sized clip node so the shadow never
        // falls outside the track (`_paintTrackWith` ends in
        // `canvas.clipRRect(trackRRect)`, `switch.dart:1348`).
        let clip = commands
            .spawn((
                CupertinoControlPart::SwitchTrackClip,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(SWITCH_TRACK_OFFSET_DP),
                    top: Val::Px(SWITCH_TRACK_OFFSET_DP),
                    width: Val::Px(SWITCH_TRACK_WIDTH_DP),
                    height: Val::Px(SWITCH_TRACK_HEIGHT_DP),
                    border_radius: BorderRadius::all(Val::Px(SWITCH_TRACK_HEIGHT_DP * 0.5)),
                    overflow: bevy::ui::Overflow::clip(),
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(root),
            ))
            .id();

        commands.spawn((
            CupertinoControlPart::SwitchThumb,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(thumb_left),
                top: Val::Px(SWITCH_THUMB_INSET_DP),
                width: Val::Px(thumb_width),
                height: Val::Px(SWITCH_THUMB_DIAMETER_DP),
                border: UiRect::all(Val::Px(SWITCH_THUMB_BORDER_DP)),
                border_radius: BorderRadius::all(Val::Px(SWITCH_THUMB_DIAMETER_DP * 0.5)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&thumb_color)),
            CupertinoBgColor(thumb_color),
            BorderColor::all(SWITCH_THUMB_BORDER_COLOR),
            BoxShadow(vec![
                flutter_box_shadow(Color::srgba_u8(0, 0, 0, 38), Vec2::new(0.0, 3.0), 8.0, 0.0),
                flutter_box_shadow(Color::srgba_u8(0, 0, 0, 15), Vec2::new(0.0, 3.0), 1.0, 0.0),
            ]),
            Pickable::IGNORE,
            ChildOf(clip),
        ));
        spawn_switch_thumb_icon(commands, clip, &state, theme);

        commands
            .entity(root)
            .observe(on_switch_activate)
            .observe(on_switch_value_changed)
            .observe(on_switch_pointer_press)
            .observe(super::switch_drag::on_switch_pointer_drag)
            .observe(super::switch_drag::on_switch_pointer_release)
            .observe(super::switch_drag::on_switch_pointer_drag_end)
            .observe(super::switch_drag::on_switch_pointer_cancel);
        root
    }
}

impl Default for CupertinoSwitch {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Projects the committed value onto Bevy's binary `Checked`
/// marker (present = on), the native mirror every local write
/// maintains so `CheckboxPlugin`'s next `ValueChange` proposal is
/// computed from the committed value, never from a stale paint.
pub(super) fn write_checked(commands: &mut Commands, entity: Entity, checked: bool) {
    if checked {
        commands.entity(entity).insert(Checked);
    } else {
        commands.entity(entity).remove::<Checked>();
    }
}

/// Syncs the accessibility toggled state (and `Switch` role) of a
/// switch's semantics properties to `value`, writing only on
/// divergence (the checkbox sync pattern, WP-5/A-07).
///
/// The role is kept on the properties so the foundation sync (last
/// writer after `PostLayout`) re-asserts `Switch` against Bevy's
/// `button_changed` projection in the same frame (WP-5/A-08);
/// toggled/role writes are idempotent, so calling this every step
/// pass is safe.
pub(super) fn sync_switch_accessibility(
    accessibility: Option<&mut Mut<SemanticsProperties>>,
    value: bool,
    disabled: bool,
) {
    let Some(accessibility) = accessibility else {
        return;
    };
    if accessibility.role != Role::Switch {
        accessibility.role = Role::Switch;
    }
    let expected = Toggled::from(value);
    if accessibility.checked != Some(expected) {
        accessibility.checked = Some(expected);
    }
    sync_accessibility_disabled(accessibility, disabled);
}

/// Toggles a switch on semantic/host activation.
///
/// Unlike pointer clicks and focused `Space`/`Enter` -- which Bevy's
/// `CheckboxPlugin` owns and reports through `ValueChange<bool>`
/// (handled by [`on_switch_value_changed`]) -- `Activate` reaches this
/// observer only from the foundation accessibility bridge (AccessKit
/// `Click` action requests become `Activate`) or from a host triggering
/// it directly.
///
/// The spawn root carries no `Button`, so `ButtonPlugin` never emits an
/// automatic `Activate` for a click/key press on this entity (the
/// `Md3Switch`/`CupertinoCheckbox` pattern).
///
/// The write-back mirrors the native path: repaint, project onto
/// `Checked`, and adopt the `ControlledSync` consensus so the step sync
/// sees agreement.
fn on_switch_activate(
    activate: On<Activate>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut switches: Query<(
        &mut CupertinoSwitchState,
        &Children,
        Option<&mut SemanticsProperties>,
        Option<&mut ControlledSync<bool>>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut state, children, mut accessibility, sync)) = switches.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    // A drag already won the arena (and committed or settled at
    // release); swallow the click that follows that release. The
    // token is cleared here, in the outside-release finish, and
    // on cancel, so a later keyboard/semantics activation is
    // never swallowed by a stale drag (CUP-01).
    if state.dragged {
        state.dragged = false;
        return;
    }
    let _ = state.toggle();
    paint_switch(
        children,
        &part_children,
        &state,
        text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
        &mut parts,
    );
    write_checked(&mut commands, entity, state.value);
    if let Some(mut sync) = sync {
        sync.adopt(state.value);
    }
    sync_switch_accessibility(accessibility.as_mut(), state.value, state.disabled);
    commands.trigger(CupertinoSwitchChanged {
        entity,
        value: state.value,
    });
    // Flutter `switch.dart:661`: every committed toggle ticks Light.
    commands.trigger(CupertinoHapticRequested::new(
        entity,
        CupertinoHapticKind::Light,
    ));
}

/// Applies a native `ValueChange<bool>` proposal to the switch,
/// exactly once per proposal (F-15).
///
/// `CheckboxPlugin` proposes the binary flip of the `Checked` mirror
/// on pointer click, focused `Space`/`Enter`, and `SetChecked`/
/// `ToggleChecked` host events. It never mutates `Checked` itself (no
/// `checkbox_self_update` is registered), so this observer is the only
/// writer, mirroring the corrected projection back onto `Checked`.
///
/// The proposal is applied as an absolute set (the Md3 switch pattern):
/// a payload that already equals the committed value is a stale echo
/// (e.g. the drag finish committed the same value first) and collapses
/// without an event.
///
/// While the `dragged` arena token holds, the proposal is the click
/// following an arena-winning drag and is swallowed (token consumed,
/// committed value repainted). The release/drag-end finish owns the
/// single commit, in either backend delivery order.
fn on_switch_value_changed(
    change: On<ValueChange<bool>>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut switches: Query<(
        &mut CupertinoSwitchState,
        &Children,
        Option<&mut SemanticsProperties>,
        Option<&mut ControlledSync<bool>>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
    mut commands: Commands,
) {
    let entity = change.source;
    let Ok((mut state, children, mut accessibility, sync)) = switches.get_mut(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    if state.dragged {
        state.dragged = false;
        paint_switch(
            children,
            &part_children,
            &state,
            text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
            &mut parts,
        );
        sync_switch_accessibility(accessibility.as_mut(), state.value, state.disabled);
        return;
    }
    if !state.set_value(change.value) {
        return;
    }
    paint_switch(
        children,
        &part_children,
        &state,
        text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
        &mut parts,
    );
    write_checked(&mut commands, entity, state.value);
    if let Some(mut sync) = sync {
        sync.adopt(state.value);
    }
    sync_switch_accessibility(accessibility.as_mut(), state.value, state.disabled);
    commands.trigger(CupertinoSwitchChanged {
        entity,
        value: state.value,
    });
    // Flutter `switch.dart:661`: every committed toggle ticks Light
    // (the tap/keyboard path; a drag commit ticks at its crossing).
    commands.trigger(CupertinoHapticRequested::new(
        entity,
        CupertinoHapticKind::Light,
    ));
}

/// Starts a switch press and thumb stretch.
fn on_switch_pointer_press(
    press: On<PointerPress>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut switches: Query<(&mut CupertinoSwitchState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let Ok((mut state, children)) = switches.get_mut(press.entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    state.pressed = true;
    state.dragged = false;
    state.drag_start_value = state.value;
    state.drag_start_position = state.position.value();
    state.drag_value = state.value;
    state.drag_fraction = 0.0;
    // Flutter forwards the reaction only at the tap deadline
    // (`kPressTimeout`) or on a drag arena win — not at press.
    state.arm_press_reaction();
    paint_switch(
        children,
        &part_children,
        &state,
        text_direction_scoped(press.entity, theme.as_deref(), &scopes, &parents).is_rtl(),
        &mut parts,
    );
}

/// Copies whichever side moved since the last `ControlledSync`
/// agreement to the other side, exactly once (F-15).
///
/// Native-led writes adopt into the Cupertino state; own-led writes
/// mirror into `Checked`. Observer writes already adopt the consensus,
/// so this only fires on direct host writes (`state.value = ..`,
/// `state.set_value(..)` without the observer write-back, or a direct
/// `Checked` insert/remove).
///
/// Returns whether either side changed (the caller then repaints).
/// Freeze rules (no `Checkbox`, disabled, no marker) return `false`
/// with the marker untouched.
#[allow(
    clippy::too_many_arguments,
    reason = "step-system facet wiring; each parameter mirrors one switch facet"
)]
fn reconcile_switch_checked(
    entity: Entity,
    state: &mut CupertinoSwitchState,
    sync: Option<&mut ControlledSync<bool>>,
    accessibility: Option<&mut Mut<SemanticsProperties>>,
    has_checked: bool,
    has_checkbox: bool,
    commands: &mut Commands,
) -> bool {
    if !has_checkbox || state.disabled {
        return false;
    }
    let Some(sync) = sync else {
        return false;
    };
    let previous_own = state.value;
    let mut changed = false;
    match reconcile(Some(&has_checked), &previous_own, sync) {
        ControlledOutcome::Native(native_value) if native_value != previous_own => {
            let _ = state.set_value(native_value);
            changed = true;
        }
        ControlledOutcome::Own(own_value) => {
            state.animate_position_to(own_value);
            write_checked(commands, entity, own_value);
            changed = true;
        }
        ControlledOutcome::Native(_) | ControlledOutcome::Unchanged(_) => {}
    }
    if state.value != previous_own {
        sync_switch_accessibility(accessibility, state.value, state.disabled);
        commands.trigger(CupertinoSwitchChanged {
            entity,
            value: state.value,
        });
    }
    changed
}

/// Advances switch animations and keeps the switch's mirror state in
/// sync.
///
/// It advances the thumb position/reaction animations and syncs the
/// runtime tab stop/halo with `disabled` flips. It also keeps the
/// accessibility toggled state with the value, including programmatic
/// `set_value` writes that no observer sees.
///
/// It reconciles the committed value with Bevy's `Checked` mirror
/// through the `ControlledSync` consensus (F-15): a host write to
/// either side is copied to the other exactly once. Native-led writes
/// adopt into the Cupertino state (retargeting the position controller,
/// repainting, and emitting [`CupertinoSwitchChanged`]); own-led writes
/// mirror into `Checked`.
///
/// Disabled switches freeze the reconciliation (the marker stays stale,
/// so pending divergence applies once re-enabled), and entities without
/// `Checkbox` (pure-state usage) are left alone.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive step: surface/halo sync, checked reconcile (F-15) and scoped advance (CUP-F02) share one per-entity pass"
)]
pub(super) fn step_cupertino_switch_system(
    focus: Option<Res<InputFocus>>,
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut switches: Query<(
        Entity,
        &mut CupertinoSwitchState,
        &Children,
        Option<&TabIndex>,
        Option<&mut SemanticsProperties>,
        Has<InteractionDisabled>,
        Option<&UiOpacity>,
        Option<&mut ControlledSync<bool>>,
        Has<Checked>,
        Has<UiCheckbox>,
        Option<&PickingInteraction>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    part_children: Query<&Children>,
    part_kinds: Query<&CupertinoControlPart>,
    part_halos: Query<(
        Option<&CupertinoFocusHaloColor>,
        Option<&CupertinoFocusHaloExactColor>,
        Has<CupertinoFocusHalo>,
    )>,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let step = step_context(time.as_deref(), theme.as_deref(), motion.as_deref());
    for (
        entity,
        mut state,
        children,
        tab_index,
        mut accessibility,
        has_interaction_disabled,
        opacity,
        mut sync,
        has_checked,
        has_checkbox,
        picking,
    ) in &mut switches
    {
        // `TickerMode` gate (WP-27-3/C-L16, WP-29-1/ANIM-15): a muted
        // switch accrues its clock without any surface, accessibility,
        // halo, or paint writes; re-enabling jumps to the wall-clock
        // position/reaction in one frame.
        if !ticker_gate.allows(entity) {
            if let Some((dt, _global_reduced_motion)) = step {
                let reduced_motion = reduced_motion_scoped(
                    entity,
                    theme.as_deref(),
                    motion.as_deref(),
                    &scopes,
                    &parents,
                );
                state.advance_muted(dt, reduced_motion);
            }
            continue;
        }
        let hovered = matches!(
            picking,
            Some(PickingInteraction::Hovered | PickingInteraction::Pressed)
        );
        let focused = focus
            .as_deref()
            .and_then(InputFocus::get)
            .is_some_and(|focused| focused == entity);
        let state_style_changed = state.hovered != hovered || state.focused != focused;
        if state_style_changed {
            state.hovered = hovered;
            state.focused = focused;
        }
        // Accessibility + focus surface sync run even without a clock so a
        // runtime disable/enable takes effect immediately: the disabled
        // dim (`UiOpacity(0.5)`, Flutter's `_kDisabledOpacity`) and
        // `InteractionDisabled` follow `state.disabled` in both directions.
        let surface_changed = sync_disabled_surface(
            &mut commands,
            entity,
            state.disabled,
            has_interaction_disabled,
            opacity,
            true,
        );
        // Tab stop on the root via the shared toggleable step context
        // (halo arm disabled: the root never carries the marker,
        // `has_halo` is therefore always `false` here). The halo
        // itself lives on the track part (CUP-21) and is mirrored
        // right below, together with its basis refresh.
        let _ = sync_tab_stop_and_halo(
            &mut commands,
            entity,
            state.disabled,
            tab_index,
            false,
            false,
        );
        sync_switch_accessibility(accessibility.as_mut(), state.value, state.disabled);
        let reconciled_changed = reconcile_switch_checked(
            entity,
            &mut state,
            sync.as_deref_mut(),
            accessibility.as_mut(),
            has_checked,
            has_checkbox,
            &mut commands,
        );
        let mut theme_color_changed = false;
        if let Some(theme) = theme.as_deref() {
            if state.surface_color != theme.scaffold_background_color {
                state.surface_color = theme.scaffold_background_color;
            }
            // `applyTheme` runtime refresh (CUP-06): while the active
            // track colour is theme-derived (no explicit builder
            // colour), re-resolve it from the current theme — primary
            // colour changes and `apply_theme_to_all` flips both
            // repaint through `theme_color_changed` below. Mirrors
            // the slider's `active_color_from_theme` refresh.
            if state.active_track_color_from_theme {
                let expected = switch_active_track_color(None, state.apply_theme, theme);
                if state.active_track_color != expected {
                    state.active_track_color = expected;
                    theme_color_changed = true;
                }
            }
        }
        // Track-part halo (CUP-21): mirror `disabled` onto the marker
        // and refresh the basis after the theme re-resolve above, so
        // the derived ring follows the active track colour; a runtime
        // `focus_color` write switches basis ↔ exact here.
        if let Some(track) =
            find_control_part(children, CupertinoControlPart::SwitchTrack, &part_kinds)
        {
            let (basis, exact, has_part_halo) = match part_halos.get(track) {
                Ok((basis, exact, has)) => (basis.copied(), exact.copied(), has),
                Err(_) => (None, None, false),
            };
            let _ = sync_part_halo(&mut commands, track, !state.disabled, has_part_halo);
            if let Some(color) = state.focus_color {
                if exact != Some(CupertinoFocusHaloExactColor(color)) {
                    commands
                        .entity(track)
                        .insert(CupertinoFocusHaloExactColor(color));
                }
                if basis.is_some() {
                    commands.entity(track).remove::<CupertinoFocusHaloColor>();
                }
            } else {
                if exact.is_some() {
                    commands
                        .entity(track)
                        .remove::<CupertinoFocusHaloExactColor>();
                }
                if basis != Some(CupertinoFocusHaloColor(state.active_track_color)) {
                    commands
                        .entity(track)
                        .insert(CupertinoFocusHaloColor(state.active_track_color));
                }
            }
        }
        // WP-26-5/CUP-F02: the step honours the scoped snapshot's
        // reduced-motion flag and direction for this switch.
        let advanced = step.is_some_and(|(dt, _global_reduced_motion)| {
            let reduced_motion = reduced_motion_scoped(
                entity,
                theme.as_deref(),
                motion.as_deref(),
                &scopes,
                &parents,
            );
            state.advance(dt, reduced_motion)
        });
        if surface_changed
            || state_style_changed
            || theme_color_changed
            || reconciled_changed
            || advanced
        {
            paint_switch(
                children,
                &part_children,
                &state,
                text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
                &mut parts,
            );
        }
    }
}

// The explicit `focus_color` ring previously painted here as a
// root border (wrong geometry); it now paints through the shared
// halo system on the track part as `CupertinoFocusHaloExactColor`
// (CUP-21), refreshed in the step system above.

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "inline tests assert on entities/components that must exist after spawn"
    )]
    use super::*;
    use crate::components::selection::test_support::test_app;
    use bevy::app::App;
    use bevy_a11y::AccessibilityNode;

    #[test]
    fn toggle_syncs_accessibility_toggled_state() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let switch = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoSwitch::new(false).spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        // WP-5/A-07: the node is published by the foundation sync
        // (PostUpdate) from the spawned `SemanticsProperties`, so it
        // lands after the first frame rather than at spawn flush.
        app.update();
        let toggled = |app: &App| {
            app.world()
                .get::<AccessibilityNode>(switch)
                .and_then(|node| node.toggled())
        };
        assert_eq!(toggled(&app), Some(Toggled::False));
        assert_eq!(
            app.world()
                .entity(switch)
                .get::<AccessibilityNode>()
                .expect("a11y node")
                .role(),
            Role::Switch
        );

        app.world_mut().trigger(Activate { entity: switch });
        app.update();
        assert_eq!(toggled(&app), Some(Toggled::True));

        // Runtime disable drops the tab stop and halo.
        if let Some(mut state) = app.world_mut().get_mut::<CupertinoSwitchState>(switch) {
            state.disabled = true;
        }
        app.update();
        assert!(app.world().entity(switch).get::<TabIndex>().is_none());
        assert!(
            app.world()
                .entity(switch)
                .get::<CupertinoFocusHalo>()
                .is_none()
        );
    }
}
