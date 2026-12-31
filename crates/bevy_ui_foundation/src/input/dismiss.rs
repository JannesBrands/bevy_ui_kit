//! `Dismissible` swipe-to-dismiss types and widget.

use super::dismiss_runtime::{
    on_dismissible_cancel, on_dismissible_drag, on_dismissible_drag_end, on_dismissible_drag_start,
};
use super::gesture_core::HitTestBehavior;
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use crate::layout::TextDirection;
use crate::numeric::{finite_or, fraction_or, non_negative_or};
use bevy::camera::visibility::Visibility;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::picking::pointer::PointerId;
use bevy::ui::{
    AlignContent, AlignItems, BorderRadius, FlexDirection, FlexWrap, GridPlacement, JustifyContent,
    JustifyItems, JustifySelf, Node, PositionType, UiRect, Val,
};
use std::fmt;
use std::sync::Arc;

/// Flutter's default `Dismissible.dismissThresholds` fraction (`0.4`).
pub const DISMISS_THRESHOLD: f32 = 0.4;

/// Minimum main-axis release velocity that counts as a dismiss fling, in
/// logical pixels per second (`_kMinFlingVelocity`, Flutter
/// `widgets/dismissible.dart:19`).
pub const DISMISS_MIN_FLING_VELOCITY: f32 = 700.0;

/// Minimum main-over-cross release-velocity margin for a dismiss fling.
///
/// In logical pixels per second (`_kMinFlingVelocityDelta`, Flutter
/// `widgets/dismissible.dart:20`).
pub const DISMISS_MIN_FLING_VELOCITY_DELTA: f32 = 400.0;

/// Scale turning a pixel-per-second fling velocity into the move
/// controller's fraction-per-second fling velocity
/// (`_kFlingVelocityScale = 1.0 / 300.0`, Flutter
/// `widgets/dismissible.dart:21`).
pub const DISMISS_FLING_VELOCITY_SCALE: f32 = 1.0 / 300.0;

/// How a drag begins once the recognizer accepts, mirroring Flutter's
/// `DragStartBehavior` (`gestures/recognizer.dart:48`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DragStartBehavior {
    /// The drag begins where it won acceptance; the pre-accept travel is
    /// debited (Flutter's default, `widgets/dismissible.dart:116`).
    #[default]
    Start,
    /// The drag begins at the original down position; the pending travel
    /// is replayed as the first applied offset.
    Down,
}

/// Classification of a release velocity for a [`Dismissible`], mirroring
/// Flutter's `_FlingGestureKind` (`widgets/dismissible.dart:296`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DismissFlingKind {
    /// Not a fling: the threshold alone decides.
    #[default]
    None,
    /// Fast release in the drag's own direction: dismiss (unless the
    /// threshold is `>= 1.0`, which reverses).
    Forward,
    /// Fast release against the drag direction: settle back.
    Reverse,
}

/// Direction in which a [`Dismissible`] can be swiped, mirroring Flutter's
/// `DismissDirection`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DismissDirection {
    /// Either up or down.
    Vertical,
    /// Either left or right (Flutter's default).
    #[default]
    Horizontal,
    /// Towards the start edge (left in LTR, right in RTL).
    StartToEnd,
    /// Towards the end edge (right in LTR, left in RTL).
    EndToStart,
    /// Upwards only.
    Up,
    /// Downwards only.
    Down,
    /// Not dismissible.
    None,
}

impl DismissDirection {
    /// Returns `true` for horizontal directions.
    #[must_use]
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::StartToEnd | Self::EndToStart)
    }

    /// Returns `true` for vertical directions.
    #[must_use]
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Up | Self::Down)
    }

    /// Projects a drag distance onto the axes allowed by this direction.
    ///
    /// Assumes a left-to-right layout; use [`Self::constrain_for`] to honor RTL.
    /// Off-axis and wrong-sign movement is clamped to zero like Flutter's
    /// recognizer.
    #[must_use]
    pub const fn constrain(self, drag: Vec2) -> Vec2 {
        match self {
            Self::None => Vec2::ZERO,
            Self::Horizontal => Vec2::new(drag.x, 0.0),
            Self::Vertical => Vec2::new(0.0, drag.y),
            Self::StartToEnd => Vec2::new(drag.x.max(0.0), 0.0),
            Self::EndToStart => Vec2::new(drag.x.min(0.0), 0.0),
            Self::Up => Vec2::new(0.0, drag.y.min(0.0)),
            Self::Down => Vec2::new(0.0, drag.y.max(0.0)),
        }
    }

    /// Projects a drag distance, swapping start/end for right-to-left layouts.
    #[must_use]
    pub const fn constrain_for(self, drag: Vec2, rtl: bool) -> Vec2 {
        match self {
            Self::StartToEnd if rtl => Vec2::new(drag.x.min(0.0), 0.0),
            Self::EndToStart if rtl => Vec2::new(drag.x.max(0.0), 0.0),
            other => other.constrain(drag),
        }
    }
}

/// Animation phase of a [`Dismissible`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DismissiblePhase {
    /// At rest.
    #[default]
    Idle,
    /// Pressed and travelling, but the kind-aware hit slop has not broken
    /// yet: no offset is applied and a perpendicular-dominant drag can
    /// still be rejected back to [`Self::Idle`] (Flutter's pre-accept
    /// pending-drag state, `gestures/monodrag.dart`).
    PendingDrag,
    /// Following the pointer (slop broken, excess-only offset applied).
    Dragging,
    /// Waiting for an asynchronous `confirmDismiss` decision.
    AwaitingConfirmation,
    /// Animating towards or back from the dismiss threshold.
    Settling,
    /// Collapsing the row height after dismissal.
    Resizing,
    /// Fully dismissed (row hidden).
    Dismissed,
}

/// Swipe-to-dismiss progress and animation state of a [`Dismissible`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "phase-machine flags mirror Flutter's _DismissibleState bools (_dragUnderway/_confirming/_dismissThresholdReached) alongside the pre-existing reached/owns_offsets"
)]
pub struct DismissibleState {
    /// Allowed swipe direction.
    pub direction: DismissDirection,
    /// Fraction of the extent that must be passed to dismiss (`0.0..=1.0`).
    ///
    /// Direction-specific overrides in [`Self::dismiss_thresholds`] take
    /// precedence; this is Flutter's `0.4` fallback.
    pub dismiss_threshold: f32,
    /// Per-direction threshold overrides (Flutter's `dismissThresholds`).
    pub dismiss_thresholds: Vec<(DismissDirection, f32)>,
    /// Extra cross-axis offset applied while leaving (Flutter's
    /// `crossAxisEndOffset`).
    pub cross_axis_end_offset: f32,
    /// Movement animation duration in milliseconds (`Dismissible.movementDuration`).
    pub movement_duration_ms: f32,
    /// Resize animation duration in milliseconds (`Dismissible.resizeDuration`).
    ///
    /// `0.0` hides the row immediately after the movement animation.
    pub resize_duration_ms: f32,
    /// Explicit right-to-left override, swapping start/end directions.
    ///
    /// This is only an override: the runtime also honors the ambient
    /// layout direction (the nearest ancestor-or-self `Node.direction`
    /// set to RTL, Flutter's `Directionality`) — see
    /// [`Self::resolved_rtl`]. Prefer setting the ambient direction over
    /// this per-row flag.
    pub rtl: bool,
    /// Effective right-to-left state last resolved by the runtime from
    /// [`Self::rtl`] and the ambient `Node.direction` chain. Updated by
    /// the drag observers and the stepper; hand-seeded states that only
    /// set [`Self::rtl`] keep working because the explicit flag is always
    /// OR-ed in.
    pub resolved_rtl: bool,
    /// How the drag begins on acceptance (Flutter's `dragStartBehavior`).
    pub drag_start_behavior: DragStartBehavior,
    /// `(time_secs, absolute pointer position)` samples of the current
    /// drag, oldest first, capped at the 20-sample tracker history;
    /// feeds the release-velocity estimate at drag end (the shared
    /// LSQ/weighted estimator behind
    /// [`crate::scroll::estimate_velocity_with_kind`]).
    pub samples: Vec<(f32, Vec2)>,
    /// Pointer velocity estimated at the last drag end, in logical
    /// pixels per second (Flutter's `DragEndDetails.velocity`).
    pub release_velocity: Vec2,
    /// Settle speed in logical pixels per second for the current
    /// [`DismissiblePhase::Settling`] run; `0.0` means the default
    /// `extent / movement_duration` speed.
    ///
    /// A fling release stores the controller-fraction speed here:
    /// `|velocity| / 300` fractions per second times the main-axis
    /// extent (Flutter `widgets/dismissible.dart:521,526`).
    pub settle_velocity_px_per_s: f32,
    /// Whether a deferred/synchronous confirmation already accepted this
    /// dismissal, so the stepper proceeds to the resize instead of
    /// consulting `confirmDismiss` again when the move completes.
    pub confirmed_dismissal: bool,
    /// Root entity of the builder's `background` slot, when spawned
    /// through [`Dismissible::background`].
    pub background: Option<Entity>,
    /// Root entity of the builder's `secondary_background` slot, when
    /// spawned through [`Dismissible::secondary_background`].
    pub secondary_background: Option<Entity>,
    /// Content-wrapper entity slid by the offset when background slots
    /// are present (Flutter's `SlideTransition` child); `None` keeps the
    /// legacy behaviour of offsetting the row root itself.
    pub content: Option<Entity>,
    /// Current visual offset in logical pixels.
    pub offset: Vec2,
    /// Offset the settle animation is heading to.
    pub target_offset: Vec2,
    /// Total drag distance reported by the pointer backend.
    pub drag_distance: Vec2,
    /// Travel debited on acceptance: after acceptance the applied
    /// [`Self::offset`] is the constrained drag distance minus this
    /// vector. Contested `start` drags debit everything pending at
    /// acceptance (#390, Flutter's `DragStartBehavior.start`);
    /// uncontested drags and `DragStartBehavior::Down` debit zero.
    pub drag_accept_offset: Vec2,
    /// Whether this drag was decided uncontested at drag start
    /// (#390): nothing on the hit→row path competes for the pointer,
    /// so the row follows the finger from the first sample.
    pub uncontested: bool,
    /// Main / cross extent of the row, in logical pixels.
    pub extent: Vec2,
    /// Height captured when the resize animation starts.
    pub resize_start_height: f32,
    /// Width captured when the resize animation starts.
    ///
    /// Flutter collapses the axis *perpendicular* to the dismiss
    /// direction (`SizeTransition` axis, `widgets/dismissible.dart:639`):
    /// a horizontal dismiss collapses the height, a vertical one the
    /// width.
    pub resize_start_width: f32,
    /// Resize height factor, `1.0` before collapsing down to `0.0`.
    ///
    /// This is the *eased* factor applied to [`Self::resize_start_height`]:
    /// it stays `1.0` for the first 40 % of the resize animation and then
    /// follows `Interval(0.4, 1.0, Curves.ease)` (see
    /// [`crate::input::dismissible_resize_height_factor`]).
    ///
    /// The linear animation progress is tracked separately in
    /// [`Self::resize_elapsed_secs`].
    pub resize_progress: f32,
    /// Linear elapsed time of the resize animation, in seconds.
    pub resize_elapsed_secs: f32,
    /// Settle-animation seconds accrued while the `TickerMode` gate is
    /// disabled (WP-27-3/C-L16, ANIM-15).
    ///
    /// The stepper adds them to the next enabled settle step so the row
    /// jumps to its wall-clock offset instead of crawling the frozen
    /// remainder (Flutter's muted ticker: time elapses, callbacks and
    /// writes pause).
    ///
    /// Cleared whenever the phase is not `Settling`, and consumed
    /// (zeroed) by the resume step.
    pub muted_elapsed_secs: f32,
    /// Current animation phase.
    pub phase: DismissiblePhase,
    /// Direction the row was dismissed in, if any.
    pub dismissed_direction: Option<DismissDirection>,
    /// Whether the current drag passed its dismiss threshold
    /// (`DismissUpdateDetails.reached`).
    pub reached: bool,
    /// Direction waiting for an asynchronous confirm decision.
    pub pending_direction: Option<DismissDirection>,
    /// Whether this state currently owns `Node.left` / `Node.top`.
    pub owns_offsets: bool,
    /// Pointer driving the current drag, when known.
    ///
    /// Set by the drag-start observer and cleared when the drag ends or is
    /// cancelled, so a second pointer (or a secondary button) can neither
    /// reset nor finalize a drag it did not start. `None` for states seeded
    /// by hand (phase assigned directly): the first drag event then adopts
    /// its pointer.
    pub drag_pointer_id: Option<PointerId>,
}

impl Default for DismissibleState {
    fn default() -> Self {
        Self {
            direction: DismissDirection::default(),
            dismiss_threshold: DISMISS_THRESHOLD,
            dismiss_thresholds: Vec::new(),
            cross_axis_end_offset: 0.0,
            movement_duration_ms: 200.0,
            resize_duration_ms: 300.0,
            rtl: false,
            resolved_rtl: false,
            drag_start_behavior: DragStartBehavior::Start,
            samples: Vec::new(),
            release_velocity: Vec2::ZERO,
            settle_velocity_px_per_s: 0.0,
            confirmed_dismissal: false,
            background: None,
            secondary_background: None,
            content: None,
            offset: Vec2::ZERO,
            target_offset: Vec2::ZERO,
            drag_distance: Vec2::ZERO,
            drag_accept_offset: Vec2::ZERO,
            extent: Vec2::ZERO,
            resize_start_height: 0.0,
            resize_start_width: 0.0,
            resize_progress: 1.0,
            resize_elapsed_secs: 0.0,
            muted_elapsed_secs: 0.0,
            phase: DismissiblePhase::Idle,
            dismissed_direction: None,
            reached: false,
            pending_direction: None,
            owns_offsets: false,
            drag_pointer_id: None,
            uncontested: false,
        }
    }
}

impl DismissibleState {
    /// Returns the dismiss progress of the current drag in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        let main = if self.direction.is_horizontal() {
            self.offset.x.abs()
        } else {
            self.offset.y.abs()
        };
        let extent = if self.direction.is_horizontal() {
            self.extent.x
        } else {
            self.extent.y
        };
        if extent > 0.0 {
            (main / extent).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Whether the effective layout direction is right-to-left: the
    /// explicit [`Self::rtl`] override or the ambient direction resolved
    /// by the runtime ([`Self::resolved_rtl`]).
    #[must_use]
    pub const fn is_rtl(&self) -> bool {
        self.rtl || self.resolved_rtl
    }

    /// Resolves the concrete direction for the current offset.
    #[must_use]
    pub fn active_direction(&self) -> DismissDirection {
        if self.offset.x.abs() >= self.offset.y.abs() {
            let toward_end = (self.offset.x >= 0.0) != self.is_rtl();
            if toward_end {
                DismissDirection::StartToEnd
            } else {
                DismissDirection::EndToStart
            }
        } else if self.offset.y >= 0.0 {
            DismissDirection::Down
        } else {
            DismissDirection::Up
        }
    }

    /// Returns the offset at which the row counts as fully dismissed.
    ///
    /// Start/end signs follow the effective layout direction (in RTL,
    /// start-to-end travels towards negative x, Flutter's
    /// `_extentToDirection`, `widgets/dismissible.dart:343-355`).
    #[must_use]
    pub fn dismissal_offset(&self, direction: DismissDirection) -> Vec2 {
        let start_sign = if self.is_rtl() { -1.0 } else { 1.0 };
        match direction {
            DismissDirection::StartToEnd => {
                Vec2::new(start_sign * self.extent.x, self.cross_axis_end_offset)
            }
            DismissDirection::EndToStart => {
                Vec2::new(-start_sign * self.extent.x, self.cross_axis_end_offset)
            }
            DismissDirection::Up => Vec2::new(self.cross_axis_end_offset, -self.extent.y),
            DismissDirection::Down => Vec2::new(self.cross_axis_end_offset, self.extent.y),
            DismissDirection::Horizontal => Vec2::new(self.offset.x.signum() * self.extent.x, 0.0),
            DismissDirection::Vertical => Vec2::new(0.0, self.offset.y.signum() * self.extent.y),
            DismissDirection::None => Vec2::ZERO,
        }
    }

    /// Returns the dismiss threshold for `direction`.
    ///
    /// Exact per-direction lookup only — `dismissThresholds[direction] ??
    /// dismiss_threshold` (Flutter `widgets/dismissible.dart:359`): an
    /// axis-wide entry (`horizontal` / `vertical`) does *not* act as a
    /// fallback for its concrete directions, because Flutter's active
    /// direction is always concrete (`startToEnd` / `endToStart` / `up` /
    /// `down`).
    #[must_use]
    pub fn threshold_for(&self, direction: DismissDirection) -> f32 {
        self.dismiss_thresholds
            .iter()
            .find(|(candidate, _)| *candidate == direction)
            .map_or(self.dismiss_threshold, |(_, threshold)| *threshold)
    }

    /// Classifies a release `velocity` (logical px/s) as a dismiss fling,
    /// mirroring Flutter's `_describeFlingGesture`
    /// (`widgets/dismissible.dart:468-498`).
    ///
    /// The main-axis component must reach [`DISMISS_MIN_FLING_VELOCITY`]
    /// and beat the cross-axis component by
    /// [`DISMISS_MIN_FLING_VELOCITY_DELTA`]; a fling at zero main-axis
    /// extent is never a fling.
    ///
    /// The fling direction is compared against the current drag direction
    /// to split forward/reverse.
    #[must_use]
    pub fn describe_fling(&self, velocity: Vec2) -> DismissFlingKind {
        let (extent, main, cross) = if self.direction.is_horizontal() {
            (self.offset.x, velocity.x, velocity.y)
        } else {
            (self.offset.y, velocity.y, velocity.x)
        };
        if extent == 0.0
            || !main.is_finite()
            || !cross.is_finite()
            || main.abs() - cross.abs() < DISMISS_MIN_FLING_VELOCITY_DELTA
            || main.abs() < DISMISS_MIN_FLING_VELOCITY
        {
            return DismissFlingKind::None;
        }
        let direction_for_sign = |sign: f32| {
            if self.direction.is_horizontal() {
                let toward_end = (sign > 0.0) != self.is_rtl();
                if toward_end {
                    DismissDirection::StartToEnd
                } else {
                    DismissDirection::EndToStart
                }
            } else if sign > 0.0 {
                DismissDirection::Down
            } else {
                DismissDirection::Up
            }
        };
        if direction_for_sign(main) == direction_for_sign(extent) {
            DismissFlingKind::Forward
        } else {
            DismissFlingKind::Reverse
        }
    }

    /// Whether the secondary background slot is the one exposed by the
    /// current drag: secondary appears for `endToStart` / `up` travel
    /// when a secondary slot exists (Flutter `widgets/dismissible.dart:614-619`).
    #[must_use]
    pub fn shows_secondary_background(&self) -> bool {
        self.secondary_background.is_some()
            && matches!(
                self.active_direction(),
                DismissDirection::EndToStart | DismissDirection::Up
            )
    }

    /// Sets the threshold for one direction, clamped into `0.0..=1.0`.
    pub fn set_threshold(&mut self, direction: DismissDirection, threshold: f32) {
        let threshold = fraction_or(threshold, DISMISS_THRESHOLD);
        if let Some((_, existing)) = self
            .dismiss_thresholds
            .iter_mut()
            .find(|(candidate, _)| *candidate == direction)
        {
            *existing = threshold;
        } else {
            self.dismiss_thresholds.push((direction, threshold));
        }
    }

    /// Resolves a pending asynchronous `confirmDismiss` decision.
    ///
    /// `accepted` follows Flutter: `true` dismisses, `false` (and a
    /// resolved `null`) settles the row back. Does nothing unless the
    /// state is in [`DismissiblePhase::AwaitingConfirmation`].
    ///
    /// Acceptance re-enters [`DismissiblePhase::Settling`] already at
    /// the dismissal offset with [`Self::confirmed_dismissal`] set, so
    /// the stepper proceeds straight to the resize on the next frame
    /// without consulting `confirmDismiss` again (Flutter
    /// `_startResizeAnimation` after the awaited
    /// `_confirmStartResizeAnimation`, `widgets/dismissible.dart:548-574`).
    pub fn resolve_confirm_dismiss(&mut self, accepted: bool) {
        if self.phase != DismissiblePhase::AwaitingConfirmation {
            return;
        }
        let direction = self
            .pending_direction
            .take()
            .unwrap_or_else(|| self.active_direction());
        if accepted {
            self.dismissed_direction = Some(direction);
            self.target_offset = self.dismissal_offset(direction);
            self.confirmed_dismissal = true;
        } else {
            self.dismissed_direction = None;
            self.target_offset = Vec2::ZERO;
            self.confirmed_dismissal = false;
        }
        self.phase = DismissiblePhase::Settling;
    }
}

/// Callback invoked when a [`Dismissible`] is dismissed.
pub type DismissHandler = dyn Fn(Entity, DismissDirection) + Send + Sync;

/// Details reported while a [`Dismissible`] is dragged, mirroring Flutter's
/// `DismissUpdateDetails`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DismissUpdateDetails {
    /// Direction the drag currently moves in.
    pub direction: DismissDirection,
    /// Dismiss progress in `0.0..=1.0`.
    pub progress: f32,
    /// Whether the progress passed the threshold for [`Self::direction`].
    pub reached: bool,
    /// Whether the previous update had already passed the threshold.
    pub previous_reached: bool,
}

/// Callback invoked while a [`Dismissible`] is dragged, with the update details.
pub type DismissUpdateFn = dyn Fn(Entity, DismissUpdateDetails) + Send + Sync;

/// Callback deciding whether a [`Dismissible`] may be dismissed.
pub type ConfirmDismissFn = dyn Fn(Entity, DismissDirection) -> bool + Send + Sync;

/// Deferred confirmation callback for a [`Dismissible`].
///
/// `Some(true)` accepts, `Some(false)` (or a later resolved `false`)
/// vetoes, and `None` parks the row in
/// [`DismissiblePhase::AwaitingConfirmation`] until
/// [`DismissibleState::resolve_confirm_dismiss`] is called.
pub type DeferredConfirmDismissFn = dyn Fn(Entity, DismissDirection) -> Option<bool> + Send + Sync;

/// Callbacks attached to a [`Dismissible`].
#[derive(Component, Clone, Default)]
pub struct DismissibleCallbacks {
    /// Invoked while dragging with the current dismiss progress and details.
    pub on_update: Option<Arc<DismissUpdateFn>>,
    /// Invoked once the resize animation completed a dismissal
    /// (Flutter's `onDismissed`).
    pub on_dismissed: Option<Arc<DismissHandler>>,
    /// Invoked while the resize animation progresses after a dismissal
    /// (Flutter's `onResize`).
    pub on_resize: Option<Arc<DismissHandler>>,
    /// Vetoes a dismissal synchronously (Flutter's `confirmDismiss`).
    pub confirm_dismiss: Option<Arc<ConfirmDismissFn>>,
    /// Defers the dismissal decision to an external confirmation.
    pub confirm_dismiss_deferred: Option<Arc<DeferredConfirmDismissFn>>,
}

impl fmt::Debug for DismissibleCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DismissibleCallbacks")
            .field("has_on_update", &self.on_update.is_some())
            .field("has_on_dismissed", &self.on_dismissed.is_some())
            .field("has_on_resize", &self.on_resize.is_some())
            .field("has_confirm_dismiss", &self.confirm_dismiss.is_some())
            .field(
                "has_confirm_dismiss_deferred",
                &self.confirm_dismiss_deferred.is_some(),
            )
            .finish()
    }
}

/// Emitted when a [`Dismissible`] needs an asynchronous confirm decision.
///
/// The row stays in [`DismissiblePhase::AwaitingConfirmation`] and ignores new
/// drags until the host calls
/// [`DismissibleState::resolve_confirm_dismiss`].
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConfirmDismissRequested {
    /// The row awaiting confirmation.
    pub entity: Entity,
    /// Direction the row was dragged in.
    pub direction: DismissDirection,
}

/// Marks the root entity of a [`Dismissible`]'s `background` slot.
///
/// Spawned by [`Dismissible::background`]: an absolutely-positioned fill
/// behind the sliding content, shown while the row is dragged towards
/// the side the background belongs to.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DismissibleBackground;

/// Marks the root entity of a [`Dismissible`]'s `secondary_background` slot.
///
/// Spawned by [`Dismissible::secondary_background`], shown while the row
/// is dragged `endToStart` / `up` (Flutter
/// `widgets/dismissible.dart:614-619`).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DismissibleSecondaryBackground;

/// Marks the content-wrapper entity of a slot-bearing [`Dismissible`]:
/// the [`Node`] the slide offset is applied to (Flutter's
/// `SlideTransition` child), keeping the background slots stationary
/// behind it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DismissibleContent;

/// Emitted when a [`Dismissible`] has fully completed its dismissal —
/// after the resize animation, or immediately after the move animation
/// when there is no resize.
///
/// This is the host-removal signal: Flutter requires the `onDismissed`
/// handler to remove the `Dismissible` from the tree
/// (`widgets/dismissible.dart:88-92,626-632`), and this runtime no
/// longer hides the row itself (no `Display::None` self-hiding).
/// Observe this event (or [`DismissibleDismissed`]) and despawn/remove
/// the row entity.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DismissRequested {
    /// The dismissed row the host must remove.
    pub entity: Entity,
    /// Direction the row was dismissed in.
    pub direction: DismissDirection,
}

/// Emitted on a [`Dismissible`] when its resize animation has completed.
///
/// Flutter's `onDismissed`, which fires after the row has collapsed to
/// zero height — immediately when there is no resize animation. Like
/// Flutter, the host must remove the row here; see [`DismissRequested`].
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DismissibleDismissed {
    /// The dismissed row.
    pub entity: Entity,
    /// Direction the row was swiped in.
    pub direction: DismissDirection,
}

/// Swipe-to-dismiss container, modeled on Flutter's `Dismissible`.
///
/// Drag tracking lives in [`DismissibleState`]; movement, threshold checks,
/// `confirm_dismiss`, resize animation, and the [`DismissibleDismissed`] event
/// are advanced by [`crate::input::step_dismissibles_system`] (registered by
/// [`crate::input::AppInteractionUiExt::register_interaction_primitives`]).
///
/// Leave-behind backgrounds are spawned as absolute-fill slots behind a
/// sliding content wrapper ([`Dismissible::background`] /
/// [`Dismissible::secondary_background`]); the runtime shows the slot
/// matching the drag direction while the row moves (Flutter
/// `widgets/dismissible.dart:653-669`).
///
/// The row is *not* hidden by the runtime once dismissed: like Flutter,
/// the host must remove the row when [`DismissibleDismissed`] /
/// [`DismissRequested`] fires (`onDismissed` contract,
/// `widgets/dismissible.dart:88-92`).
pub struct Dismissible {
    /// Layout and visual style of the row.
    style: UiStyle,
    /// Children rendered inside the row.
    children: Vec<AnyUiElement>,
    /// Leave-behind background slot (Flutter's `background`).
    background: Option<AnyUiElement>,
    /// Leave-behind secondary background slot (Flutter's
    /// `secondaryBackground`).
    secondary_background: Option<AnyUiElement>,
    /// Drag / animation state.
    state: DismissibleState,
    /// Callbacks attached to the spawned row.
    callbacks: DismissibleCallbacks,
    /// Hit-test policy of the row (Flutter's `Dismissible.behavior`).
    hit_test_behavior: HitTestBehavior,
}

impl Dismissible {
    /// Creates a horizontally dismissible row with Flutter's defaults.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            background: None,
            secondary_background: None,
            state: DismissibleState::default(),
            callbacks: DismissibleCallbacks::default(),
            hit_test_behavior: HitTestBehavior::Opaque,
        }
    }

    /// Sets the leave-behind background slot shown behind the sliding
    /// content (Flutter's `background`, `widgets/dismissible.dart:125-128`).
    ///
    /// The slot root is absolutely positioned to fill the row; spawned
    /// before the content so the content paints above it.
    #[must_use]
    pub fn background(mut self, element: impl IntoUiElement) -> Self {
        self.background = Some(element.into_any());
        self
    }

    /// Sets the leave-behind secondary background slot (Flutter's
    /// `secondaryBackground`): exposed instead of the background while
    /// the row is dragged `endToStart` / `up`
    /// (`widgets/dismissible.dart:130-133,614-619`). Flutter asserts that
    /// a secondary background requires a background
    /// (`widgets/dismissible.dart:118`).
    #[must_use]
    pub fn secondary_background(mut self, element: impl IntoUiElement) -> Self {
        self.secondary_background = Some(element.into_any());
        self
    }

    /// Sets how the drag begins on acceptance (Flutter's
    /// `dragStartBehavior`, `widgets/dismissible.dart:191-207`).
    #[must_use]
    pub const fn drag_start_behavior(mut self, behavior: DragStartBehavior) -> Self {
        self.state.drag_start_behavior = behavior;
        self
    }

    /// Sets the allowed swipe direction.
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "pre-existing inherent swipe-direction setter; it shadows the Styled inline-direction setter by design"
    )]
    pub const fn direction(mut self, direction: DismissDirection) -> Self {
        self.state.direction = direction;
        self
    }

    /// Sets the fractional threshold that must be passed to dismiss.
    ///
    /// Values are clamped into `0.0..=1.0`; non-finite values fall back to
    /// [`DISMISS_THRESHOLD`].
    #[must_use]
    pub const fn dismiss_threshold(mut self, threshold: f32) -> Self {
        self.state.dismiss_threshold = fraction_or(threshold, DISMISS_THRESHOLD);
        self
    }

    /// Sets the cross-axis offset applied while leaving
    /// (Flutter's `crossAxisEndOffset`).
    #[must_use]
    pub const fn cross_axis_end_offset(mut self, offset: f32) -> Self {
        self.state.cross_axis_end_offset = finite_or(offset, 0.0);
        self
    }

    /// Sets the dismiss threshold for one direction (Flutter's
    /// `dismissThresholds`).
    #[must_use]
    pub fn dismiss_threshold_for(mut self, direction: DismissDirection, threshold: f32) -> Self {
        self.state.set_threshold(direction, threshold);
        self
    }

    /// Sets the hit-test policy (Flutter's `Dismissible.behavior`).
    #[must_use]
    pub const fn behavior(mut self, behavior: HitTestBehavior) -> Self {
        self.hit_test_behavior = behavior;
        self
    }

    /// Sets the movement animation duration in milliseconds.
    #[must_use]
    pub const fn movement_duration_ms(mut self, millis: f32) -> Self {
        self.state.movement_duration_ms = non_negative_or(millis, 0.0);
        self
    }

    /// Sets the resize animation duration in milliseconds.
    ///
    /// Use `0.0` for Flutter's `resizeDuration: null` (hide immediately).
    #[must_use]
    pub const fn resize_duration_ms(mut self, millis: f32) -> Self {
        self.state.resize_duration_ms = non_negative_or(millis, 0.0);
        self
    }

    /// Marks the row as laid out right-to-left, swapping start/end directions.
    ///
    /// Explicit per-row override only: the runtime also honors the
    /// ambient layout direction (an RTL `Node.direction` at or above the
    /// row, Flutter's `Directionality`), so rows inside an RTL subtree
    /// need no per-row flag. Prefer the ambient direction (or
    /// [`Self::text_direction`]) over this setter.
    #[must_use]
    pub const fn rtl(mut self, rtl: bool) -> Self {
        self.state.rtl = rtl;
        self
    }

    /// Sets the explicit layout text direction, swapping start/end
    /// directions in RTL (Flutter's ambient `Directionality` made
    /// per-row; see [`Self::rtl`] for the ambient path).
    #[must_use]
    pub const fn text_direction(mut self, direction: TextDirection) -> Self {
        self.state.rtl = direction.is_rtl();
        self
    }

    /// Invoked while dragging with the current dismiss progress and details.
    #[must_use]
    pub fn on_update(
        mut self,
        callback: impl Fn(Entity, DismissUpdateDetails) + Send + Sync + 'static,
    ) -> Self {
        self.callbacks.on_update = Some(Arc::new(callback));
        self
    }

    /// Vetoes dismissals when the callback returns `false`.
    ///
    /// Consulted only once the move animation has completed at the
    /// dismissal offset — never at drag end (Flutter
    /// `_handleMoveCompleted`, `widgets/dismissible.dart:548-553`); a
    /// veto settles the row back from there.
    #[must_use]
    pub fn confirm_dismiss(
        mut self,
        callback: impl Fn(Entity, DismissDirection) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.callbacks.confirm_dismiss = Some(Arc::new(callback));
        self
    }

    /// Defers the dismissal decision: `Some(true)` accepts, `Some(false)`
    /// vetoes, and `None` parks the row until
    /// [`DismissibleState::resolve_confirm_dismiss`] is called
    /// (Flutter's `confirmDismiss` returning a pending `Future`).
    #[must_use]
    pub fn confirm_dismiss_deferred(
        mut self,
        callback: impl Fn(Entity, DismissDirection) -> Option<bool> + Send + Sync + 'static,
    ) -> Self {
        self.callbacks.confirm_dismiss_deferred = Some(Arc::new(callback));
        self
    }

    /// Invoked when the row is dismissed, after the resize animation
    /// completes (Flutter's `onDismissed`).
    #[must_use]
    pub fn on_dismissed(
        mut self,
        callback: impl Fn(Entity, DismissDirection) + Send + Sync + 'static,
    ) -> Self {
        self.callbacks.on_dismissed = Some(Arc::new(callback));
        self
    }

    /// Invoked while the resize animation progresses, before it completes
    /// (Flutter's `onResize`).
    #[must_use]
    pub fn on_resize(
        mut self,
        callback: impl Fn(Entity, DismissDirection) + Send + Sync + 'static,
    ) -> Self {
        self.callbacks.on_resize = Some(Arc::new(callback));
        self
    }
}

impl Default for Dismissible {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Dismissible {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dismissible")
            .field("style", &self.style)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Styled for Dismissible {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Dismissible {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

/// Root style used when background slots are present: the row root keeps
/// its outer sizing/positioning, while the container properties that
/// govern the *content* children move to the content wrapper (the
/// Flutter `Stack` of background + sliding content,
/// `widgets/dismissible.dart:653-669`).
fn slot_root_style(style: &UiStyle) -> UiStyle {
    let mut root = style.clone();
    root.padding = UiRect::ZERO;
    root.row_gap = Val::Px(0.0);
    root.column_gap = Val::Px(0.0);
    root.align_items = AlignItems::Default;
    root.justify_items = JustifyItems::DEFAULT;
    root.justify_content = JustifyContent::Default;
    root.align_content = AlignContent::DEFAULT;
    root.flex_direction = FlexDirection::Row;
    root.flex_wrap = FlexWrap::NoWrap;
    root.grid_template_rows.clear();
    root.grid_template_columns.clear();
    root.grid_auto_rows.clear();
    root.grid_auto_columns.clear();
    root
}

/// Content-wrapper node for slot-bearing rows: inherits the builder
/// style's container properties (padding, alignment, grid/flex layout of
/// the content children) but fills the row and carries no outer
/// sizing/positioning of its own — the slide offset is written to its
/// `left`/`top` by the slot sync system.
fn content_wrapper_node(style: &UiStyle) -> Node {
    let mut node = style.to_node();
    node.position_type = PositionType::Relative;
    node.left = Val::Auto;
    node.right = Val::Auto;
    node.top = Val::Auto;
    node.bottom = Val::Auto;
    node.width = Val::Percent(100.0);
    node.height = Val::Percent(100.0);
    node.min_width = Val::Auto;
    node.min_height = Val::Auto;
    node.max_width = Val::Auto;
    node.max_height = Val::Auto;
    node.aspect_ratio = None;
    node.margin = UiRect::ZERO;
    node.border = UiRect::ZERO;
    node.border_radius = BorderRadius::ZERO;
    node.flex_grow = 0.0;
    node.flex_shrink = 1.0;
    node.flex_basis = Val::Auto;
    node.align_self = bevy::ui::AlignSelf::Auto;
    node.justify_self = JustifySelf::DEFAULT;
    node.grid_row = GridPlacement::DEFAULT;
    node.grid_column = GridPlacement::DEFAULT;
    node
}

/// Absolutely positions a background slot root to fill the row
/// (`Positioned.fill`, `widgets/dismissible.dart:656-665`), preserving
/// the slot's own container properties.
fn fill_background_slot(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.position_type = PositionType::Absolute;
            node.left = Val::Px(0.0);
            node.top = Val::Px(0.0);
            node.right = Val::Auto;
            node.bottom = Val::Auto;
            node.width = Val::Percent(100.0);
            node.height = Val::Percent(100.0);
            node.margin = UiRect::ZERO;
        });
}

impl IntoUiElement for Dismissible {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            children,
            background,
            secondary_background,
            mut state,
            callbacks,
            hit_test_behavior,
        } = self;
        debug_assert!(
            background.is_some() || secondary_background.is_none(),
            "Dismissible.secondary_background requires a background \
             (Flutter widgets/dismissible.dart:118)"
        );
        let has_slots = background.is_some() || secondary_background.is_some();
        let root_style = if has_slots {
            slot_root_style(&style)
        } else {
            style.clone()
        };
        let root = root_style.spawn_node_entity(commands, parent);
        if let Some(background) = background {
            let slot = background.spawn_into(commands, Some(root));
            fill_background_slot(commands, slot);
            commands
                .entity(slot)
                .insert((DismissibleBackground, Visibility::Hidden));
            state.background = Some(slot);
        }
        if let Some(secondary_background) = secondary_background {
            let slot = secondary_background.spawn_into(commands, Some(root));
            fill_background_slot(commands, slot);
            commands
                .entity(slot)
                .insert((DismissibleSecondaryBackground, Visibility::Hidden));
            state.secondary_background = Some(slot);
        }
        let content_parent = if has_slots {
            let wrapper = commands
                .spawn((
                    content_wrapper_node(&style),
                    ChildOf(root),
                    DismissibleContent,
                ))
                .id();
            state.content = Some(wrapper);
            wrapper
        } else {
            root
        };
        commands.entity(root).insert((
            state,
            callbacks,
            hit_test_behavior,
            hit_test_behavior.pickable(),
        ));
        commands.entity(root).observe(on_dismissible_drag_start);
        commands.entity(root).observe(on_dismissible_drag);
        commands.entity(root).observe(on_dismissible_drag_end);
        commands.entity(root).observe(on_dismissible_cancel);
        for child in children {
            child.spawn_into(commands, Some(content_parent));
        }
        root
    }
}
