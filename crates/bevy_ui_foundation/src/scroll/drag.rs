//! Pointer drag/pan tracking and fling velocity estimation.

use super::constants::DRAG_MOTION_STOPPED_SECS;
use super::constants::DRAG_SLOP_PX;
use super::constants::DRAG_START_BIG_BREAK_PX;
use super::constants::DRAG_VELOCITY_HISTORY_SIZE;
use super::constants::DRAG_VELOCITY_HORIZON_SECS;
use super::constants::DRAG_VELOCITY_MIN_SAMPLES;
use super::constants::DRAG_VELOCITY_STOP_GAP_SECS;
use super::constants::MOMENTUM_RETAIN_STATIONARY_SECS;
use super::constants::MOMENTUM_RETAIN_VELOCITY_FACTOR;
use super::multitouch::MultitouchFrameState;
use super::multitouch::PointerTrack;
use super::state::ScrollViewState;
use crate::input::VelocityTrackerKind;
use crate::numeric::usize_to_f32;
use bevy::ecs::component::Component;
use bevy::math::Vec2;
use bevy::picking::pointer::PointerId;
use std::time::Duration;

/// Drag-tracking state for one [`super::view::ScrollView`].
///
/// Covers Flutter's `ScrollDragController` plus its `VelocityTracker`.
///
/// Spawned on every [`super::view::ScrollView`]/[`super::virtual_list::VirtualListView`]
/// root by `register_scroll_drag_observers`.
///
/// Bevy dispatches `PointerDragStart`/`PointerDrag`/`PointerDragEnd` to the
/// entity where the press started and propagates them to ancestors.
///
/// The observers on the scroll root emulate Flutter's gesture arena: a drag
/// only drives this view when the press target reaches the root without
/// passing a widget that owns the drag itself (a dismissible row, a nested
/// scroll view) or the built-in scrollbar thumb/track (whose native drag
/// already owns the position).
///
/// Since WP-25-9/GEST-12 the root also joins the shared gesture arena as a
/// `ScrollDrag` member and accepts at its slop break, so a competing child
/// drag recognizer and the scroll resolve deterministically: the loser
/// neither scrolls nor flings.
///
/// Widgets that stop `PointerDragStart` propagation themselves
/// (`bevy_ui_widgets` sliders and text inputs) never reach this observer at
/// all.
///
/// Tap/press/hover observers on the path (`InkWell` surfaces, buttons,
/// `Activate` handlers) deliberately do **not** block the drag: in Flutter a
/// tap recognizer loses the arena to the scrollable's drag recognizer once the
/// pointer travels past the slop, so dragging on a button or list tile scrolls
/// the enclosing view.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the fields are independent flags mirroring Flutter's public state API; grouping them into enums would break downstream field access"
)]
pub struct ScrollDragTracker {
    /// Whether a drag (`PointerDragStart`) is currently driving this view.
    pub(super) active: bool,
    /// Pointer driving the active drag (the latest accepted pointer for
    /// multi-touch strategies, falling back to the first accepted
    /// remaining pointer when it lifts; Flutter's `_activePointer`).
    pub(super) pointer_id: PointerId,
    /// Pointers accepted into the active gesture in acceptance order
    /// (Flutter `_acceptedActivePointers`, SCROLL-05/WP-29-1). Always
    /// holds the single tracking pointer under
    /// [`super::config::MultitouchDragStrategy::Ignore`].
    pub(super) accepted_pointers: Vec<PointerId>,
    /// Pointers whose primary press reached this root and have not
    /// lifted yet (Flutter's `_trackedPointers`, SCROLL-05/WP-29-1).
    pub(super) tracked_pointers: Vec<PointerId>,
    /// Velocity-tracker samples per accepted pointer (Flutter
    /// `_velocityTrackers`), retained until the drag finalizes.
    pub(super) pointer_tracks: Vec<PointerTrack>,
    /// Per-frame accumulated pointer deltas for
    /// [`super::config::MultitouchDragStrategy::AverageBoundaryPointers`].
    pub(super) multitouch_frame: MultitouchFrameState,
    /// Whether a primary pointer is held down on this view without a drag
    /// having started yet (Flutter's `HoldScrollActivity`): the ballistic
    /// velocity is frozen in [`Self::held_velocity`] and momentum/page
    /// snapping stay suppressed until the press is released or turns into
    /// a drag.
    pub(super) holding: bool,
    /// Pointer that started the current hold, when [`Self::holding`].
    pub(super) hold_pointer_id: Option<PointerId>,
    /// Ballistic velocity captured when the hold started. It seeds the
    /// bouncing carried momentum if the press turns into a drag; a plain
    /// tap (press + release without dragging) discards it so the coasting
    /// view stays stopped.
    pub(super) held_velocity: Vec2,
    /// Whether the sync pass has observed the tracking pointer actually
    /// pressed (mouse button in `ButtonInput<MouseButton>`, or a touch in
    /// `Touches`) during this hold/drag.
    ///
    /// The watchdog only finalizes on a pressed→released transition it
    /// actually witnessed, so synthetic drags driven without input resources
    /// are never truncated early.
    pub(super) saw_pointer_down: bool,
    /// Whether the drag has travelled past the touch slop and started
    /// applying offsets.
    pub(super) scrolling: bool,
    /// Whether this drag was decided uncontested at drag start
    /// (#380): nothing on the hit→root path competes for the pointer,
    /// so the first sample applies its full travel instead of discarding
    /// the slop-sized pending travel the way a contested drag does.
    pub(super) uncontested: bool,
    /// Pointer delta accumulated before the slop break.
    pub(super) pending: Vec2,
    /// Bouncing carried momentum captured at drag start
    /// (`physics.carriedMomentum(heldVelocity)`); zero for other policies.
    pub(super) carried_velocity: Vec2,
    /// Elapsed time of the last non-zero pointer movement (Flutter's
    /// `_lastNonStationaryTimestamp`, `widgets/scroll_activity.dart:292,401`).
    ///
    /// Updated by the drag observer on every non-zero `PointerDrag` delta,
    /// and read by the carried-momentum loss (20 ms) and the drag-start
    /// threshold re-arming (50 ms) rules.
    pub(super) last_non_stationary_secs: f32,
    /// Per-axis accumulated pointer travel since the motion last stopped,
    /// while a drag-start threshold is being enforced
    /// (`_offsetSinceLastStop`, `widgets/scroll_activity.dart:294-296`).
    ///
    /// `Some(accumulated)` per axis while accumulating, `None` per axis when
    /// already in motion (or no threshold is configured). Flutter's
    /// controller is single-axis; the two axes accumulate independently.
    pub(super) offset_since_stop: [Option<f32>; 2],
    /// Drag-start distance-motion threshold captured at drag start
    /// (`motionStartDistanceThreshold`, `widgets/scroll_activity.dart:260-273`).
    ///
    /// This is the policy value the drag began with, mirroring how the fling
    /// gate captures its slop: `Some(3.5)` for bouncing by default.
    pub(super) drag_start_threshold: Option<f32>,
    /// Resolved hit slop (kind-aware) for this drag, captured at drag start
    /// from [`crate::input::GestureConfig`]; the fling gate compares the
    /// velocity estimate's window offset against it (Flutter's
    /// `isFlingGesture` min-distance, `gestures/monodrag.dart:944`).
    pub(super) fling_min_distance: f32,
    /// Velocity-estimation strategy for this drag, captured at drag start
    /// from [`crate::input::GestureConfig`].
    pub(super) velocity_tracker_kind: VelocityTrackerKind,
}

impl ScrollDragTracker {
    /// Returns `true` while a drag *or* a press-hold is driving this view,
    /// i.e. while momentum, overscroll settle, and page snapping must not
    /// fight the pointer (Flutter's drag/hold scroll activities).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active || self.holding
    }

    /// Returns `true` while a press-hold (no drag yet) froze this view.
    #[must_use]
    pub const fn is_holding(&self) -> bool {
        self.holding
    }

    /// Returns `true` once the drag travelled past the slop and started
    /// applying offsets.
    #[must_use]
    pub const fn is_scrolling(&self) -> bool {
        self.active && self.scrolling
    }

    /// Pointer driving the active drag (or the most recent one).
    #[must_use]
    pub const fn pointer_id(&self) -> PointerId {
        self.pointer_id
    }
}

impl Default for ScrollDragTracker {
    fn default() -> Self {
        Self {
            active: false,
            pointer_id: PointerId::Mouse,
            accepted_pointers: Vec::new(),
            tracked_pointers: Vec::new(),
            pointer_tracks: Vec::new(),
            multitouch_frame: MultitouchFrameState::default(),
            holding: false,
            hold_pointer_id: None,
            held_velocity: Vec2::ZERO,
            saw_pointer_down: false,
            scrolling: false,
            uncontested: false,
            pending: Vec2::ZERO,
            carried_velocity: Vec2::ZERO,
            last_non_stationary_secs: f32::NEG_INFINITY,
            offset_since_stop: [None, None],
            drag_start_threshold: None,
            fling_min_distance: DRAG_SLOP_PX,
            velocity_tracker_kind: VelocityTrackerKind::LeastSquares,
        }
    }
}

/// Resets every piece of drag/hold tracking on `tracker` (no fling).
pub(super) fn clear_drag_tracking(tracker: &mut ScrollDragTracker) {
    tracker.active = false;
    tracker.scrolling = false;
    tracker.uncontested = false;
    tracker.pending = Vec2::ZERO;
    tracker.accepted_pointers.clear();
    tracker.tracked_pointers.clear();
    tracker.pointer_tracks.clear();
    tracker.multitouch_frame.clear();
    tracker.carried_velocity = Vec2::ZERO;
    tracker.holding = false;
    tracker.hold_pointer_id = None;
    tracker.held_velocity = Vec2::ZERO;
    tracker.saw_pointer_down = false;
    tracker.last_non_stationary_secs = f32::NEG_INFINITY;
    tracker.offset_since_stop = [None, None];
    tracker.drag_start_threshold = None;
}

/// Trackpad-pan tracking state for one [`super::view::ScrollView`].
///
/// Mirrors Flutter's pan gesture recognizer feeding `ScrollDragController`.
///
/// Spawned alongside [`ScrollDragTracker`] on every scroll root.
///
/// [`super::wheel::handle_mouse_wheel_scroll_system`] records
/// `(time_secs, cumulative requested scroll delta)` samples while a
/// pixel-wheel pan gesture (`TouchPhase::Started` → `Moved` → `Ended`, the
/// sequence winit produces for Wayland/libinput smooth axis scroll) is in
/// flight.
///
/// On `Ended` the tracked velocity seeds [`ScrollViewState::scroll_velocity`]
/// through the same fling gates as a drag release, so the view coasts
/// ballistically after the fingers lift.
///
/// Phase-less pixel wheel input never activates this tracker and stays
/// instant (`pointerScroll`).
#[derive(Component, Debug, Clone, PartialEq, Default)]
pub struct ScrollPanTracker {
    /// Whether a pan gesture is currently driving this view.
    pub(super) active: bool,
    /// `(time_secs, cumulative requested scroll delta)` samples, oldest
    /// first, capped at [`DRAG_VELOCITY_HISTORY_SIZE`].
    pub(super) samples: Vec<(f32, Vec2)>,
}

impl ScrollPanTracker {
    /// Returns `true` while a trackpad pan is driving this view (momentum
    /// and page snapping stay suppressed until the pan ends, like a drag).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }
}

/// One axis of the Flutter drag-recognizer fling gate.
///
/// Mirrors `VerticalDragGestureRecognizer.isFlingGesture` plus the bouncing
/// carried-momentum rule of `ScrollDragController.end`.
///
/// Returns `0.0` unless the velocity exceeds the physics' minimum fling
/// velocity and the travelled distance exceeds `min_distance`. Otherwise it
/// returns the velocity clamped to the physics' maximum fling velocity, plus
/// the carried momentum when it still applies (same direction, not
/// substantially slower, pointer did not sit stationary).
///
/// `min_distance` is the resolved kind-aware hit slop (Flutter's
/// `minFlingDistance ?? computeHitSlop(kind, gestureSettings)`,
/// `gestures/monodrag.dart:944`) and `travelled` is the velocity window's
/// [`VelocityEstimate::offset`] component. Flutter gates on the tracker
/// window offset, not on the drag's total distance.
pub(super) fn fling_axis_velocity(
    velocity: f32,
    carried_axis: f32,
    travelled: f32,
    min_distance: f32,
    min_fling: f32,
    max_fling: f32,
    now_secs: f32,
    last_non_stationary_secs: f32,
) -> f32 {
    let min_distance = if min_distance.is_finite() && min_distance >= 0.0 {
        min_distance
    } else {
        DRAG_SLOP_PX
    };
    if velocity.abs() <= min_fling || travelled.abs() <= min_distance {
        return 0.0;
    }
    let mut velocity = velocity.clamp(-max_fling, max_fling);
    if carried_axis != 0.0
        && velocity.signum() == carried_axis.signum()
        && velocity.abs() > carried_axis.abs() * MOMENTUM_RETAIN_VELOCITY_FACTOR
        && now_secs - last_non_stationary_secs <= MOMENTUM_RETAIN_STATIONARY_SECS
    {
        velocity += carried_axis;
        velocity = velocity.clamp(-max_fling, max_fling);
    }
    velocity
}

/// Irreversibly drops the bouncing carried momentum after a stationary gap.
///
/// Triggers once the pointer has been stationary for over
/// [`MOMENTUM_RETAIN_STATIONARY_SECS`] (`20 ms`,
/// `ScrollDragController.momentumRetainStationaryDurationThreshold`,
/// `widgets/scroll_activity.dart:333-341`; S-13).
///
/// Called on every drag event *before* the event's own movement updates
/// [`ScrollDragTracker::last_non_stationary_secs`]. The first event arriving
/// after a longer stillness loses the carried momentum even if the pointer
/// moves fast again right before release (Flutter's `_maybeLoseMomentum`
/// during the drag, not only the release-time check in
/// [`fling_axis_velocity`]).
///
/// Returns `true` when momentum was dropped by this call.
pub(super) fn lose_carried_momentum_if_stationary(
    tracker: &mut ScrollDragTracker,
    now_secs: f32,
) -> bool {
    if tracker.carried_velocity != Vec2::ZERO
        && now_secs.is_finite()
        && tracker.last_non_stationary_secs.is_finite()
        && now_secs - tracker.last_non_stationary_secs > MOMENTUM_RETAIN_STATIONARY_SECS
    {
        tracker.carried_velocity = Vec2::ZERO;
        true
    } else {
        false
    }
}

/// One axis of the bouncing drag-start motion threshold.
///
/// Mirrors `ScrollDragController._adjustForScrollStartThreshold`
/// (`widgets/scroll_activity.dart:343-391`; SCROLL-03).
///
/// `offset_since_stop` is the axis' accumulation state
/// (`_offsetSinceLastStop`): `None` means already in motion (or no threshold
/// configured) and the offset passes through transparently.
///
/// While accumulating, deltas sum into the state and apply nothing until the
/// accumulated travel breaks `threshold`. The breaking delta then eases in at
/// `threshold / 3` (capped at the delta itself), unless the delta itself is a
/// deliberate break (`> 24 px`, `_bigThresholdBreakDistance`), which passes
/// unaffected.
///
/// A zero delta after more than [`DRAG_MOTION_STOPPED_SECS`] of stillness
/// re-arms the accumulation (`None` → `Some(0.0)`) and applies nothing,
/// exactly like Flutter's stationary update.
///
/// Invalid thresholds (non-finite, non-positive) disable the gate for the
/// axis.
#[allow(
    clippy::float_cmp,
    reason = "exact zero is Flutter's stationary-delta sentinel in _adjustForScrollStartThreshold"
)]
pub(super) fn adjust_axis_for_drag_start_threshold(
    offset_since_stop: &mut Option<f32>,
    offset: f32,
    threshold: Option<f32>,
    now_secs: f32,
    last_non_stationary_secs: f32,
) -> f32 {
    let Some(threshold) = threshold.filter(|threshold| threshold.is_finite() && *threshold > 0.0)
    else {
        *offset_since_stop = None;
        return offset;
    };
    if offset == 0.0 {
        if offset_since_stop.is_none()
            && now_secs.is_finite()
            && last_non_stationary_secs.is_finite()
            && now_secs - last_non_stationary_secs > DRAG_MOTION_STOPPED_SECS
        {
            *offset_since_stop = Some(0.0);
        }
        return 0.0;
    }
    let Some(accumulated) = *offset_since_stop else {
        return offset;
    };
    let accumulated = accumulated + offset;
    if accumulated.abs() > threshold {
        *offset_since_stop = None;
        if offset.abs() > DRAG_START_BIG_BREAK_PX {
            offset
        } else {
            (threshold / 3.0).min(offset.abs()) * offset.signum()
        }
    } else {
        *offset_since_stop = Some(accumulated);
        0.0
    }
}

/// Applies [`adjust_axis_for_drag_start_threshold`] per axis to a post-slop
/// pointer delta.
///
/// The delta is the value the drag observer is about to feed to
/// `apply_user_offset` (sign-flipped there). The tracker's captured threshold
/// and per-axis accumulation state drive both axes, using the tracker's
/// last-non-stationary time for the re-arming gap check.
pub(super) fn adjust_for_drag_start_threshold(
    tracker: &mut ScrollDragTracker,
    applied_pointer: Vec2,
    now_secs: f32,
) -> Vec2 {
    let last_non_stationary = tracker.last_non_stationary_secs;
    let threshold = tracker.drag_start_threshold;
    Vec2::new(
        adjust_axis_for_drag_start_threshold(
            &mut tracker.offset_since_stop[0],
            applied_pointer.x,
            threshold,
            now_secs,
            last_non_stationary,
        ),
        adjust_axis_for_drag_start_threshold(
            &mut tracker.offset_since_stop[1],
            applied_pointer.y,
            threshold,
            now_secs,
            last_non_stationary,
        ),
    )
}

/// Ends the active drag on `tracker` and seeds `state.scroll_velocity` from
/// the tracked pointer velocity through the fling gates.
///
/// Shared by the `PointerDragEnd` observer and the drag-start observer: a new
/// drag finalizes a previous drag whose end event never arrived.
///
/// The `sync_scroll_views_system` watchdog also uses it to finalize a mouse
/// drag whose `PointerDragEnd` was swallowed by an intermediate widget that
/// stops propagation, e.g. a `bevy_ui_widgets` `Button`.
///
/// The fling distance gate compares the velocity estimate's window offset
/// (newest − oldest sample inside the tracker horizon) against the drag's
/// resolved hit slop. This is Flutter's `isFlingGesture(estimate, kind)` rule
/// (`gestures/monodrag.dart:942-955`), where a short fast flick whose window
/// offset stays within the slop is deliberately *not* a fling.
///
/// With `reduced_motion` no fling velocity is seeded.
///
/// No-op (apart from clearing any hold) when no drag is active.
pub(super) fn finalize_scroll_drag(
    state: &mut ScrollViewState,
    tracker: &mut ScrollDragTracker,
    final_pointer: PointerId,
    now_secs: f32,
    reduced_motion: bool,
) {
    if !tracker.active {
        clear_drag_tracking(tracker);
        return;
    }
    let samples = tracker.take_pointer_samples(final_pointer);
    let carried = tracker.carried_velocity;
    let last_non_stationary = tracker.last_non_stationary_secs;
    // A policy `minFlingDistance` override outranks the drag-start
    // captured hit slop (SCROLL-01); without one the gate is unchanged.
    let min_distance = state.effective_min_fling_distance(tracker.fling_min_distance);
    let tracker_kind = tracker.velocity_tracker_kind;
    clear_drag_tracking(tracker);
    if reduced_motion {
        // Reduced motion never seeds a fling: the view stops with the
        // pointer (a bouncing overscroll then snaps back in the sync pass).
        state.scroll_velocity = Vec2::ZERO;
        state.reset_rubber_band_decision();
        return;
    }
    let estimate = estimate_velocity_with_kind(&samples, now_secs, tracker_kind);
    // The scroll velocity is the pointer velocity translated through
    // the axis direction (a finger moving down flings the content up
    // on a normal direction — the negated pointer velocity — and
    // seeds directly on a reversed one, matching the drag observer's
    // offset signs; SCROLL-04/WP-3). The gate offset negates along
    // with it, which the per-axis absolute-value gate is insensitive to.
    // Per-axis aware (issue #46): a two-dimensional root signs each
    // component by its own axis; other views keep the single
    // `axis_direction` translation.
    let candidate = state
        .axis
        .mask(state.pointer_offset_delta(state.axis_direction, estimate.velocity));
    let min_fling = state.physics.min_fling_velocity();
    let max_fling = state.physics.max_fling_velocity(state.deceleration_rate);
    state.scroll_velocity = Vec2::new(
        fling_axis_velocity(
            candidate.x,
            carried.x,
            estimate.offset.x,
            min_distance,
            min_fling,
            max_fling,
            now_secs,
            last_non_stationary,
        ),
        fling_axis_velocity(
            candidate.y,
            carried.y,
            estimate.offset.y,
            min_distance,
            min_fling,
            max_fling,
            now_secs,
            last_non_stationary,
        ),
    );
    // A fresh fling seed starts a new ballistic activity (S-15).
    state.reset_rubber_band_decision();
}

/// Full velocity estimate for one pointer track.
///
/// Mirrors Flutter's `VelocityEstimate`
/// (`gestures/velocity_tracker.dart:87-111`).
///
/// `offset` is the displacement between the newest and oldest sample that fed
/// the estimate (the window, not the whole drag) and `duration` the elapsed
/// time between them; drag fling gates read `offset`, exactly like Flutter's
/// `isFlingGesture`.
///
/// `confidence` is the least-squares fit's coefficient of determination
/// (product of the per-axis values), or `1.0` for the weighted trackers and
/// for Flutter's zero-velocity fallthroughs (too few samples, singular fit,
/// pointer stopped) — see [`estimate_velocity_with_kind`].
///
/// An estimate from *no* samples at all has confidence `0.0`, since Flutter
/// returns `null` there and no fit was even attempted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityEstimate {
    /// Estimated velocity in logical pixels per second at the newest
    /// sample.
    pub velocity: Vec2,
    /// Newest − oldest sample position inside the estimate window.
    pub offset: Vec2,
    /// Elapsed time between the oldest and newest sample in the window.
    pub duration: Duration,
    /// Fit quality in `0.0..=1.0` (`1.0` = perfect fit / fallthrough).
    pub confidence: f32,
}

impl VelocityEstimate {
    /// Flutter's all-zero estimate (no samples / pointer stopped).
    pub const ZERO: Self = Self {
        velocity: Vec2::ZERO,
        offset: Vec2::ZERO,
        duration: Duration::ZERO,
        confidence: 0.0,
    };

    /// The estimated velocity (Flutter's `pixelsPerSecond`).
    #[must_use]
    pub const fn pixels_per_second(self) -> Vec2 {
        self.velocity
    }
}

/// Estimates the pointer velocity at the newest sample from drag samples
/// (`VelocityTracker.getVelocityEstimate`, `gestures/velocity_tracker.dart`).
///
/// Samples `(time_secs, cumulative_distance)` are walked newest-first over a
/// `DRAG_VELOCITY_HORIZON_SECS` horizon, breaking on a gap over
/// `DRAG_VELOCITY_STOP_GAP_SECS`.
///
/// Fewer than `DRAG_VELOCITY_MIN_SAMPLES` samples, or a newest sample older
/// than the stop gap, estimate zero.
///
/// The velocity is the derivative at the newest sample of the least-squares
/// quadratic fit over the window (Flutter solves the same degree-2 fit and
/// reads coefficient `[1]` in newest-relative time).
#[must_use]
pub fn estimate_pointer_velocity(samples: &[(f32, Vec2)], now_secs: f32) -> Vec2 {
    estimate_velocity_with_kind(samples, now_secs, VelocityTrackerKind::LeastSquares).velocity
}

/// Estimates the full [`VelocityEstimate`] with Flutter's default
/// least-squares tracker; see [`estimate_velocity_with_kind`].
#[must_use]
pub fn estimate_velocity(samples: &[(f32, Vec2)], now_secs: f32) -> VelocityEstimate {
    estimate_velocity_with_kind(samples, now_secs, VelocityTrackerKind::LeastSquares)
}

/// Estimates the full [`VelocityEstimate`] for `kind` from `(time_secs,
/// position)` samples, oldest first.
///
/// Faithful to each Flutter tracker (`gestures/velocity_tracker.dart`):
///
/// * No samples at all → [`VelocityEstimate::ZERO`] (Flutter: `null`).
/// * Newest sample older than the 40 ms stop gap (or a non-finite clock) →
///   zero velocity/offset/duration with confidence `1.0` (Flutter's
///   `_assumePointerMoveStoppedMilliseconds` rule).
/// * [`VelocityTrackerKind::LeastSquares`] walks the samples newest-first
///   over the 100 ms horizon with the 40 ms gap break.
/// * For least squares, fewer than the minimum sample size, or a singular
///   quadratic fit on either axis, falls through to **zero velocity with the
///   window offset preserved** and confidence `1.0` (Flutter discards the fit
///   entirely when either axis fails — there is no linear fallback).
/// * A successful least-squares fit returns the derivative at the newest
///   sample and the per-axis R² confidence product (`LeastSquaresSolver`,
///   `gestures/lsq_solver.dart:144-202`).
/// * The weighted iOS/macOS trackers average the three newest segment
///   velocities with [`VelocityTrackerKind::segment_weights`] (missing
///   segments contribute zero, weights are *not* renormalised), with
///   offset/duration spanning their whole sample ring (capped at the
///   20-sample history size) and confidence `1.0`.
#[must_use]
pub fn estimate_velocity_with_kind(
    samples: &[(f32, Vec2)],
    now_secs: f32,
    kind: VelocityTrackerKind,
) -> VelocityEstimate {
    let Some(&(newest_t, newest_pos)) = samples.last() else {
        return VelocityEstimate::ZERO;
    };
    if !now_secs.is_finite() || now_secs - newest_t > DRAG_VELOCITY_STOP_GAP_SECS {
        return VelocityEstimate {
            velocity: Vec2::ZERO,
            offset: Vec2::ZERO,
            duration: Duration::ZERO,
            confidence: 1.0,
        };
    }
    match kind {
        VelocityTrackerKind::LeastSquares => estimate_least_squares(samples, newest_t, newest_pos),
        VelocityTrackerKind::IosScrollView | VelocityTrackerKind::MacOsScrollView => {
            estimate_weighted(samples, kind)
        }
    }
}

/// Duration between two sample times, clamped at zero for hand-fed
/// non-monotonic streams.
fn sample_duration(newest_t: f32, oldest_t: f32) -> Duration {
    let secs = newest_t - oldest_t;
    if secs.is_finite() && secs > 0.0 {
        Duration::from_secs_f32(secs)
    } else {
        Duration::ZERO
    }
}

/// Flutter's least-squares `VelocityTracker.getVelocityEstimate` over the
/// horizon window (see [`estimate_velocity_with_kind`]).
fn estimate_least_squares(
    samples: &[(f32, Vec2)],
    newest_t: f32,
    newest_pos: Vec2,
) -> VelocityEstimate {
    // Newest-relative (t <= 0, distance) points, newest first.
    let mut points: Vec<(f32, Vec2)> = Vec::new();
    let mut previous_t = newest_t;
    for &(t, distance) in samples.iter().rev() {
        if newest_t - t > DRAG_VELOCITY_HORIZON_SECS {
            break;
        }
        if !points.is_empty() && previous_t - t > DRAG_VELOCITY_STOP_GAP_SECS {
            break;
        }
        points.push((t - newest_t, distance));
        previous_t = t;
        if points.len() >= DRAG_VELOCITY_HISTORY_SIZE {
            break;
        }
    }
    let oldest = points.last().copied();
    let Some((oldest_rel_t, oldest_pos)) = oldest else {
        return VelocityEstimate::ZERO;
    };
    let window = VelocityEstimate {
        velocity: Vec2::ZERO,
        offset: newest_pos - oldest_pos,
        duration: sample_duration(0.0, oldest_rel_t),
        confidence: 1.0,
    };
    if points.len() < DRAG_VELOCITY_MIN_SAMPLES {
        return window;
    }
    let fit_axis = |axis: fn(Vec2) -> f32| {
        let projected: Vec<(f32, f32)> = points.iter().map(|&(t, p)| (t, axis(p))).collect();
        quadratic_fit(&projected).map(|coeffs| (coeffs, fit_confidence(&projected, coeffs)))
    };
    let Some(((coeffs_x, confidence_x), (coeffs_y, confidence_y))) =
        fit_axis(|p: Vec2| p.x).zip(fit_axis(|p: Vec2| p.y))
    else {
        // Singular on an axis: Flutter discards both fits and returns the
        // zero-velocity estimate with the window offset preserved.
        return window;
    };
    let confidence = (confidence_x * confidence_y).clamp(0.0, 1.0);
    VelocityEstimate {
        velocity: Vec2::new(coeffs_x[1], coeffs_y[1]),
        offset: window.offset,
        duration: window.duration,
        confidence,
    }
}

/// Flutter's weighted iOS/macOS fling trackers over the sample ring (see
/// [`estimate_velocity_with_kind`]).
fn estimate_weighted(samples: &[(f32, Vec2)], kind: VelocityTrackerKind) -> VelocityEstimate {
    let ring_start = samples.len().saturating_sub(DRAG_VELOCITY_HISTORY_SIZE);
    let ring = &samples[ring_start..];
    let Some(&(newest_t, newest_pos)) = ring.last() else {
        return VelocityEstimate::ZERO;
    };
    let &(oldest_t, oldest_pos) = &ring[0];
    // Segment velocities ending at the newest sample, oldest of the three
    // first: segment k is samples[len-1-k] − samples[len-2-k]. Missing
    // segments (or a non-positive dt) contribute zero, as in Flutter's
    // `_previousVelocityAt` returning `Offset.zero`.
    let segment_velocity = |segment: usize| -> Vec2 {
        let end_index = ring.len().saturating_sub(1 + segment);
        if end_index == 0 || end_index >= ring.len() {
            return Vec2::ZERO;
        }
        let (end_t, end_pos) = ring[end_index];
        let (start_t, start_pos) = ring[end_index - 1];
        let dt = end_t - start_t;
        if dt.is_finite() && dt > 0.0 {
            (end_pos - start_pos) / dt
        } else {
            Vec2::ZERO
        }
    };
    let [w_oldest, w_middle, w_newest] = kind.segment_weights();
    let velocity = segment_velocity(2) * w_oldest
        + segment_velocity(1) * w_middle
        + segment_velocity(0) * w_newest;
    VelocityEstimate {
        velocity,
        offset: newest_pos - oldest_pos,
        duration: sample_duration(newest_t, oldest_t),
        confidence: 1.0,
    }
}

/// Coefficient of determination (R²) of the quadratic `coeffs` over
/// `points`, as in Flutter's `LeastSquaresSolver`
/// (`gestures/lsq_solver.dart:185-202`): `1 − SSE/SST`, and `1.0` when the
/// data has no variance to explain.
fn fit_confidence(points: &[(f32, f32)], coeffs: [f32; 3]) -> f32 {
    let mean = points.iter().map(|&(_, y)| y).sum::<f32>() / usize_to_f32(points.len());
    let (mut sse, mut sst) = (0.0_f32, 0.0_f32);
    for &(t, y) in points {
        let predicted = f32::mul_add(t, f32::mul_add(t, coeffs[2], coeffs[1]), coeffs[0]);
        let err = y - predicted;
        sse = err.mul_add(err, sse);
        let centred = y - mean;
        sst = centred.mul_add(centred, sst);
    }
    if sst <= 1e-12 {
        1.0
    } else {
        (1.0 - sse / sst).clamp(0.0, 1.0)
    }
}

/// Converts a non-negative, finite fractional index into an item index.
///
/// Rust's float-to-int `as` cast saturates, and callers clamp the result to
/// the item count, so truncation and sign loss cannot occur here.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers guard finite positive values and clamp to the item count; float-to-int casts saturate"
)]
pub(super) const fn index_from_fractional(value: f32) -> usize {
    value as usize
}

/// Determinant of a row-major 3×3 matrix.
fn det3(m: [[f32; 3]; 3]) -> f32 {
    let [[m00, m01, m02], [m10, m11, m12], [m20, m21, m22]] = m;
    let first = m00.mul_add(
        m11.mul_add(m22, -(m12 * m21)),
        -(m01 * m10.mul_add(m22, -(m12 * m20))),
    );
    f32::mul_add(m02, m10.mul_add(m21, -(m11 * m20)), first)
}

/// Coefficients `[a, b, c]` of the least-squares quadratic `a + b*t + c*t²`
/// fit over `(t, y)` points.
///
/// Uses the normal equations and a Cramer solve; returns `None` when the
/// quadratic system is singular.
///
/// Unlike the previous helper there is deliberately no linear fallback:
/// Flutter's `LeastSquaresSolver.solve(2)` returns `null` for a singular
/// system and the tracker then reports zero velocity (see
/// [`estimate_velocity_with_kind`]).
fn quadratic_fit(points: &[(f32, f32)]) -> Option<[f32; 3]> {
    let (mut s1, mut s2, mut s3, mut s4) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    let (mut y_total, mut time_weighted_y, mut time_squared_weighted_y) =
        (0.0_f32, 0.0_f32, 0.0_f32);
    for &(t, y) in points {
        let t2 = t * t;
        s1 += t;
        s2 += t2;
        s3 = f32::mul_add(t2, t, s3);
        s4 = f32::mul_add(t2, t2, s4);
        y_total += y;
        time_weighted_y = f32::mul_add(t, y, time_weighted_y);
        time_squared_weighted_y = f32::mul_add(t2, y, time_squared_weighted_y);
    }
    let n = usize_to_f32(points.len());
    // Normal matrix [[n, s1, s2], [s1, s2, s3], [s2, s3, s4]] with right-hand
    // side [y0, y1, y2]; Cramer's rule replaces one column at a time.
    let det = det3([[n, s1, s2], [s1, s2, s3], [s2, s3, s4]]);
    if det.abs() <= 1e-12 {
        return None;
    }
    let det_a = det3([
        [y_total, s1, s2],
        [time_weighted_y, s2, s3],
        [time_squared_weighted_y, s3, s4],
    ]);
    let det_b = det3([
        [n, y_total, s2],
        [s1, time_weighted_y, s3],
        [s2, time_squared_weighted_y, s4],
    ]);
    let det_c = det3([
        [n, s1, y_total],
        [s1, s2, time_weighted_y],
        [s2, s3, time_squared_weighted_y],
    ]);
    let coeffs = [det_a / det, det_b / det, det_c / det];
    if coeffs.iter().all(|c| c.is_finite()) {
        Some(coeffs)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::ScrollDragTracker;
    use super::adjust_axis_for_drag_start_threshold;
    use super::adjust_for_drag_start_threshold;
    use super::fling_axis_velocity;
    use super::lose_carried_momentum_if_stationary;
    use bevy::math::Vec2;

    /// Flutter's `isFlingGesture` distance gate
    /// (`gestures/monodrag.dart:942-955`): a short, fast flick whose window
    /// offset stays within the resolved hit slop is not a fling, however
    /// fast it was.
    #[test]
    fn fling_gate_requires_window_offset_past_resolved_slop() {
        // Offset within the 18 px touch slop: no fling despite speed.
        assert_eq!(
            fling_axis_velocity(2_000.0, 0.0, 10.0, 18.0, 50.0, 8_000.0, 0.0, 0.0),
            0.0
        );
        // Offset past the slop: fling at the (clamped) velocity.
        assert_eq!(
            fling_axis_velocity(2_000.0, 0.0, 40.0, 18.0, 50.0, 8_000.0, 0.0, 0.0),
            2_000.0
        );
        // Mouse-precise slop (1 px): the same 10 px offset flings.
        assert_eq!(
            fling_axis_velocity(2_000.0, 0.0, 10.0, 1.0, 50.0, 8_000.0, 0.0, 0.0),
            2_000.0
        );
        // Velocity below the minimum fling velocity never flings.
        assert_eq!(
            fling_axis_velocity(10.0, 0.0, 400.0, 18.0, 50.0, 8_000.0, 0.0, 0.0),
            0.0
        );
    }

    /// S-13: carried momentum is lost irreversibly at the first drag
    /// event after more than 20 ms of stillness, even if the pointer
    /// moves again afterwards (Flutter `_maybeLoseMomentum`,
    /// `widgets/scroll_activity.dart:333-341`).
    #[test]
    fn carried_momentum_lost_after_stationary_gap_during_drag() {
        let mut tracker = ScrollDragTracker {
            carried_velocity: Vec2::new(0.0, 400.0),
            last_non_stationary_secs: 1.0,
            ..ScrollDragTracker::default()
        };

        // A still-active drag at +10 ms keeps it.
        assert!(!lose_carried_momentum_if_stationary(&mut tracker, 1.010));
        assert_eq!(tracker.carried_velocity, Vec2::new(0.0, 400.0));

        // The first event after a >20 ms stillness drops it for good.
        assert!(lose_carried_momentum_if_stationary(&mut tracker, 1.030));
        assert_eq!(tracker.carried_velocity, Vec2::ZERO);
        assert!(!lose_carried_momentum_if_stationary(&mut tracker, 1.040));
    }

    /// SCROLL-03: the bouncing drag-start threshold
    /// (`_adjustForScrollStartThreshold`, `widgets/scroll_activity.dart:343-391`):
    /// accumulation applies nothing until 3.5 px is broken, the breaking
    /// delta eases in at `threshold / 3`, a `> 24 px` delta passes whole,
    /// and a zero delta after a >50 ms stillness re-arms the accumulation.
    #[test]
    fn drag_start_threshold_eases_break_and_rearms_after_stillness() {
        let mut since_stop = Some(0.0);
        let threshold = Some(3.5);
        // Below the break: nothing applies, travel accumulates.
        assert_eq!(
            adjust_axis_for_drag_start_threshold(&mut since_stop, 2.0, threshold, 0.0, 0.0),
            0.0
        );
        assert_eq!(since_stop, Some(2.0));
        // Breaking delta eases in at threshold / 3 and clears the state.
        assert!(
            (adjust_axis_for_drag_start_threshold(&mut since_stop, 2.0, threshold, 0.01, 0.01)
                - 3.5 / 3.0)
                .abs()
                < 1e-6
        );
        assert_eq!(since_stop, None);
        // In motion: transparent pass-through.
        assert_eq!(
            adjust_axis_for_drag_start_threshold(&mut since_stop, -10.0, threshold, 0.02, 0.02),
            -10.0
        );
        // A zero delta 60 ms after the last movement re-arms it...
        assert_eq!(
            adjust_axis_for_drag_start_threshold(&mut since_stop, 0.0, threshold, 0.08, 0.02),
            0.0
        );
        assert_eq!(since_stop, Some(0.0));
        // ...and the next delta eases in again.
        assert!(
            (adjust_axis_for_drag_start_threshold(&mut since_stop, -5.0, threshold, 0.09, 0.09)
                + 3.5 / 3.0)
                .abs()
                < 1e-6
        );
        // Deliberate big break (> 24 px) passes untouched.
        let mut armed = Some(0.0);
        assert_eq!(
            adjust_axis_for_drag_start_threshold(&mut armed, 30.0, threshold, 0.0, 0.0),
            30.0
        );
        assert_eq!(armed, None);
        // No threshold configured: always transparent.
        let mut armed = Some(0.0);
        assert_eq!(
            adjust_axis_for_drag_start_threshold(&mut armed, 1.0, None, 0.0, 0.0),
            1.0
        );
        assert_eq!(armed, None);
    }

    /// SCROLL-03 at the tracker level: both axes ease independently off
    /// the captured threshold.
    #[test]
    fn adjust_for_drag_start_threshold_uses_tracker_state_per_axis() {
        let mut tracker = ScrollDragTracker {
            drag_start_threshold: Some(3.5),
            offset_since_stop: [Some(0.0), Some(0.0)],
            ..ScrollDragTracker::default()
        };
        let adjusted = adjust_for_drag_start_threshold(&mut tracker, Vec2::new(30.0, -5.0), 0.0);
        assert_eq!(adjusted.x, 30.0, "big break on x passes");
        assert!((adjusted.y + 3.5 / 3.0).abs() < 1e-6, "y eases in");
        assert_eq!(tracker.offset_since_stop, [None, None]);
    }
}
