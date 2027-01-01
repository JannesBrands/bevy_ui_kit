//! Pending-down / pending-tap arena-lite state machine for gesture surfaces.
//!
//! Flutter's gesture arena (`gestures/arena.dart`) delays a tap's `onTapDown`
//! until the recognizer wins the arena or the 100 ms press deadline
//! (`kPressTimeout`, `gestures/constants.dart:14`) elapses.
//!
//! It holds a first tap for the 300 ms double-tap window (`kDoubleTapTimeout`,
//! `gestures/constants.dart:35`) when an `onDoubleTap` callback is registered.
//!
//! A second tap is rejected when it lands more than 100 dp from the first
//! (`kDoubleTapSlop`, `gestures/constants.dart:49`) or sooner than 40 ms after
//! it (`kDoubleTapMinTime`, `gestures/constants.dart:39`).
//!
//! A full Flutter arena (teams, eager winners, sweep) does not map onto Bevy's
//! observer/picking model, so this module implements the per-surface
//! "arena-lite" subset: one primary pointer, a pending tap-down, a held
//! single tap while a double tap is still possible, and per-button
//! sub-states for the secondary/tertiary buttons.
//!
//! The helpers here mutate [`GestureState`] and emit the public callbacks and
//! entity events declared in [`super::gesture_core`]; the pointer observers in
//! `gesture_core` stay thin dispatchers over them.

use super::gesture_arena::{GestureArenaKind, GestureArenaState};
use super::gesture_core::{GestureCallbacks, GestureState};
use super::gesture_types::{
    GestureActivated, GestureConfig, GestureDoubleTapped, GestureLongPressMove, GestureLongPressUp,
    GestureLongPressed, GestureSecondaryTapCancelled, GestureSecondaryTapDown,
    GestureSecondaryTapUp, GestureTapCancelled, GestureTapDown, GestureTertiaryTapCancelled,
    GestureTertiaryTapDown, GestureTertiaryTapUp, K_DOUBLE_TAP_MIN_TIME_MS, K_DOUBLE_TAP_SLOP,
    K_LONG_PRESS_TIMEOUT_MS, LongPressMoveDetails, LongPressUpDetails, TapHandler,
};
use crate::core::MAX_ANCESTOR_WALK;
use crate::scroll::ScrollViewState;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::SystemParam;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::time::Time;
use std::sync::Arc;

/// Press progress for one non-primary button (secondary / tertiary) on a
/// gesture surface.
///
/// Mirrors the primary tap sub-state of Flutter's `TapGestureRecognizer` for
/// the secondary/tertiary buttons (`gestures/tap.dart`):
///
/// - The down event is pending until the arena-lite win (click/release within
///   slop) or the 100 ms press deadline.
/// - Travel past the touch slop cancels the button.
/// - The cancel notification fires only once a down was actually sent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ButtonPressState {
    /// Pointer that started this button press, if a press is active.
    pub pointer: Option<PointerId>,
    /// Position where this button went down, in screen pixels.
    pub position: Vec2,
    /// Furthest distance travelled since the press started, in screen pixels.
    pub travel: f32,
    /// `true` while the button is held down.
    pub pressed: bool,
    /// `true` once this press travelled past the touch slop; stays set until
    /// the next press of this button so a late click stays suppressed.
    pub cancelled: bool,
    /// `true` once the deferred down callback/event was flushed.
    pub down_sent: bool,
    /// Surface-local time (seconds) at which the pending down flushes, if a
    /// press is pending and a clock was available at press time.
    pub pending_down_deadline_secs: Option<f64>,
}

impl ButtonPressState {
    /// Starts tracking a press of this button.
    pub(crate) const fn begin(
        &mut self,
        pointer: PointerId,
        position: Vec2,
        deadline_secs: Option<f64>,
    ) {
        self.pointer = Some(pointer);
        self.position = position;
        self.travel = 0.0;
        self.pressed = true;
        self.cancelled = false;
        self.down_sent = false;
        self.pending_down_deadline_secs = deadline_secs;
    }

    /// Records travel from the press origin; returns `true` when this sample
    /// crosses the slop and cancels the press (one transition per press).
    pub(crate) fn apply_travel(&mut self, position: Vec2, touch_slop_dp: f32) -> bool {
        if !self.pressed {
            return false;
        }
        self.travel = self.travel.max(position.distance(self.position));
        if self.travel > touch_slop_dp && !self.cancelled {
            self.cancelled = true;
            self.pressed = false;
            self.pending_down_deadline_secs = None;
            return true;
        }
        false
    }

    /// Whether `pointer` is the pointer that started this button press.
    #[must_use]
    pub(crate) fn matches(&self, pointer: PointerId) -> bool {
        self.pointer == Some(pointer)
    }

    /// Clears the active press after release. The `cancelled` flag survives
    /// until the next press so a click delivered after the release of a
    /// cancelled press stays suppressed.
    pub(crate) const fn finish_release(&mut self) {
        self.pointer = None;
        self.pressed = false;
        self.down_sent = false;
        self.pending_down_deadline_secs = None;
    }

    /// Clears the active press after a pointer cancel.
    pub(crate) const fn finish_cancel(&mut self) {
        self.pointer = None;
        self.pressed = false;
        self.down_sent = false;
        self.pending_down_deadline_secs = None;
        self.cancelled = true;
    }
}

/// Records a pointer sample on the primary press and returns the delta
/// and least-squares velocity (`VelocityTrackerKind::LeastSquares`)
/// from the retained 20-sample history (INT-02).
pub(super) fn sample_pointer(
    state: &mut GestureState,
    position: Vec2,
    now_secs: f64,
) -> (Vec2, Vec2) {
    let delta = position - state.last_sample_position;
    state.long_press_samples.push(now_secs, position);
    let velocity = state.long_press_samples.estimate(now_secs);
    state.last_sample_position = position;
    state.last_sample_secs = now_secs;
    state.long_press_velocity = velocity;
    (delta, velocity)
}

/// Whether a fired long press suppresses the tap recognizer.
///
/// The `GestureLongPressed` event fires for ECS observers even without a
/// registered `on_long_press` callback, but tap suppression follows Flutter's
/// recognizer existence rule (`gestures/gesture_detector.dart` only builds a
/// long-press recognizer when a long-press callback is non-null): without the
/// callback the held press still taps on release.
#[must_use]
pub(super) fn long_press_suppresses_tap(
    state: &GestureState,
    callbacks: &GestureCallbacks,
) -> bool {
    state.long_press_fired && callbacks.on_long_press.is_some()
}

/// Flushes the pending primary tap-down (callback + [`GestureTapDown`]).
///
/// Callers invoke this at an arena-lite win: the 100 ms press deadline in
/// `update_gesture_state_system`, a release/click within slop, an activation,
/// or the long-press start. A cancelled press discards the pending down
/// silently — Flutter only reports `onTapCancel` after a sent down
/// (`gestures/tap.dart`, `handleTapCancel` gated on `_sentTapDown`).
pub(super) fn flush_primary_down(
    state: &mut GestureState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&GestureArenaState>,
) -> bool {
    if state.down_sent {
        return false;
    }
    state.pending_down_deadline_secs = None;
    if state.tap_cancelled {
        return false;
    }
    // Arena rejection (a drag/long-press/other surface already won this
    // pointer) discards the pending down silently, exactly like a
    // slop-cancelled press.
    if arena.is_some_and(|arena| arena.is_rejected_for_entity(entity, GestureArenaKind::Tap)) {
        return false;
    }
    state.down_sent = true;
    if let Some(callback) = &callbacks.on_tap_down {
        callback(entity);
    }
    commands.trigger(GestureTapDown {
        entity,
        position: state.press_position,
    });
    true
}

/// Shared pending-down flush for the secondary/tertiary sub-states.
///
/// A sent or cancelled down discards the deadline silently, otherwise the
/// down callback and `make_event` event fire exactly once. An arena-rejected
/// button-keyed member (another member won this pointer) discards the pending
/// down silently too, mirroring [`flush_primary_down`] (WP-27-1/GEST-12).
fn flush_button_down<E>(
    sub_state: &mut ButtonPressState,
    callback: Option<&Arc<TapHandler>>,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&GestureArenaState>,
    kind: GestureArenaKind,
    make_event: impl FnOnce(Entity, Vec2) -> E,
) -> bool
where
    E: EntityEvent,
    for<'a> <E as bevy::ecs::event::Event>::Trigger<'a>: Default,
{
    if sub_state.down_sent || sub_state.cancelled {
        sub_state.pending_down_deadline_secs = None;
        return false;
    }
    sub_state.pending_down_deadline_secs = None;
    if arena.is_some_and(|arena| arena.is_rejected_for_entity(entity, kind)) {
        return false;
    }
    sub_state.down_sent = true;
    if let Some(callback) = callback {
        callback(entity);
    }
    commands.trigger(make_event(entity, sub_state.position));
    true
}

/// Flushes the pending secondary tap-down.
pub(super) fn flush_secondary_down(
    sub_state: &mut ButtonPressState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&GestureArenaState>,
) -> bool {
    flush_button_down(
        sub_state,
        callbacks.on_secondary_tap_down.as_ref(),
        entity,
        commands,
        arena,
        GestureArenaKind::SecondaryTap,
        |entity, position| GestureSecondaryTapDown { entity, position },
    )
}

/// Flushes the pending tertiary tap-down.
pub(super) fn flush_tertiary_down(
    sub_state: &mut ButtonPressState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&GestureArenaState>,
) -> bool {
    flush_button_down(
        sub_state,
        callbacks.on_tertiary_tap_down.as_ref(),
        entity,
        commands,
        arena,
        GestureArenaKind::TertiaryTap,
        |entity, position| GestureTertiaryTapDown { entity, position },
    )
}

/// Shared tap-cancel emission for the button sub-states: fires only
/// when the deferred down was actually sent (Flutter reports
/// `onTapCancel` only after a sent down).
fn emit_button_cancel_if_down_sent<E>(
    sub_state: &ButtonPressState,
    callback: Option<&Arc<TapHandler>>,
    entity: Entity,
    commands: &mut Commands,
    make_event: impl FnOnce(Entity) -> E,
) where
    E: EntityEvent,
    for<'a> <E as bevy::ecs::event::Event>::Trigger<'a>: Default,
{
    if !sub_state.down_sent {
        return;
    }
    if let Some(callback) = callback {
        callback(entity);
    }
    commands.trigger(make_event(entity));
}

/// Emits the secondary tap-cancel notification if its down was sent.
pub(super) fn emit_secondary_cancel_if_down_sent(
    sub_state: &ButtonPressState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
) {
    emit_button_cancel_if_down_sent(
        sub_state,
        callbacks.on_secondary_tap_cancel.as_ref(),
        entity,
        commands,
        |entity| GestureSecondaryTapCancelled { entity },
    );
}

/// Emits the tertiary tap-cancel notification if its down was sent.
pub(super) fn emit_tertiary_cancel_if_down_sent(
    sub_state: &ButtonPressState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
) {
    emit_button_cancel_if_down_sent(
        sub_state,
        callbacks.on_tertiary_tap_cancel.as_ref(),
        entity,
        commands,
        |entity| GestureTertiaryTapCancelled { entity },
    );
}

/// Shared tap-up emission for the button sub-states (release within
/// slop): callback first, then the `make_event` event.
fn emit_button_up<E>(
    sub_state: &ButtonPressState,
    callback: Option<&Arc<TapHandler>>,
    entity: Entity,
    commands: &mut Commands,
    make_event: impl FnOnce(Entity, Vec2) -> E,
) where
    E: EntityEvent,
    for<'a> <E as bevy::ecs::event::Event>::Trigger<'a>: Default,
{
    if let Some(callback) = callback {
        callback(entity);
    }
    commands.trigger(make_event(entity, sub_state.position));
}

/// Emits the secondary tap-up notification (release within slop).
pub(super) fn emit_secondary_up(
    sub_state: &ButtonPressState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
) {
    emit_button_up(
        sub_state,
        callbacks.on_secondary_tap_up.as_ref(),
        entity,
        commands,
        |entity, position| GestureSecondaryTapUp { entity, position },
    );
}

/// Emits the tertiary tap-up notification (release within slop).
pub(super) fn emit_tertiary_up(
    sub_state: &ButtonPressState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
) {
    emit_button_up(
        sub_state,
        callbacks.on_tertiary_tap_up.as_ref(),
        entity,
        commands,
        |entity, position| GestureTertiaryTapUp { entity, position },
    );
}

/// Whether a held single tap is waiting out its double-tap window.
#[must_use]
pub(super) const fn pending_tap_active(state: &GestureState) -> bool {
    state.pending_tap_deadline.is_some()
}

/// Whether the held single tap's double-tap window has elapsed.
#[must_use]
pub(super) fn pending_tap_expired(state: &GestureState, now_secs: f64) -> bool {
    state
        .pending_tap_deadline
        .is_some_and(|deadline| now_secs >= deadline)
}

/// Whether a second press at `position`/`now_secs` can still confirm the held
/// single tap as a double tap: inside the 100 dp double-tap slop of the first
/// press, at least 40 ms after it, and inside the 300 ms window (Flutter
/// `gestures/constants.dart:35,39,49`, `gestures/multitap.dart`).
#[must_use]
pub(super) fn second_tap_qualifies(state: &GestureState, position: Vec2, now_secs: f64) -> bool {
    let Some(deadline) = state.pending_tap_deadline else {
        return false;
    };
    now_secs <= deadline
        && position.distance(state.pending_tap_position) <= K_DOUBLE_TAP_SLOP
        && now_secs - state.pending_tap_press_start_secs >= K_DOUBLE_TAP_MIN_TIME_MS / 1_000.0
}

/// Flushes a held single tap: emits the deferred `on_tap` activation exactly
/// once (timeout, or a second press that cannot confirm a double tap).
///
/// An arena-rejected tap (a drag or another surface won during the
/// double-tap hold) discards the held tap instead of flushing it: the
/// multitap recognizer's reset rejects the first tap when the arena is
/// lost (`gestures/multitap.dart:309-325`).
pub(super) fn flush_pending_tap(
    state: &mut GestureState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&mut GestureArenaState>,
) -> bool {
    if arena
        .as_deref()
        .is_some_and(|arena| arena.is_rejected_for_entity(entity, GestureArenaKind::Tap))
    {
        state.pending_tap_deadline = None;
        state.candidate_second_tap = false;
        state.double_tap_disqualified = false;
        return false;
    }
    if state.pending_tap_deadline.take().is_none() {
        return false;
    }
    state.candidate_second_tap = false;
    state.double_tap_disqualified = false;
    state.taps = state.taps.saturating_add(1);
    if let Some(callback) = &callbacks.on_tap {
        callback(entity);
    }
    commands.trigger(GestureActivated { entity });
    if let Some(arena) = arena {
        arena.settle_tap_flush_for_entity(entity);
    }
    true
}

/// Confirms a double tap for a held single tap: clears the pending tap (both
/// single activations stay suppressed) and emits the double-tap callback and
/// [`GestureDoubleTapped`] exactly once.
pub(super) fn confirm_double_tap(
    state: &mut GestureState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&mut GestureArenaState>,
) {
    state.pending_tap_deadline = None;
    state.candidate_second_tap = false;
    state.double_tap_disqualified = false;
    emit_double_tap(state, callbacks, entity, commands, arena);
}

/// Emits the double-tap callback/event and counts it, resolving the
/// double-tap member accepted in the arena (an arena-rejected
/// double-tap member emits nothing).
pub(super) fn emit_double_tap(
    state: &mut GestureState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&mut GestureArenaState>,
) {
    if let Some(arena) = arena {
        // A double tap supersedes this surface's own single-tap sweep
        // win (the click-count path may confirm it after the release
        // sweep already resolved the tap); any other winner vetoes.
        if !arena.resolve_double_tap_for_entity(entity) {
            return;
        }
        arena.release_hold_for_entity(entity, GestureArenaKind::DoubleTap);
    }
    state.double_taps = state.double_taps.saturating_add(1);
    if let Some(callback) = &callbacks.on_double_tap {
        callback(entity);
    }
    commands.trigger(GestureDoubleTapped { entity });
}

/// Fires the long press for the current primary press.
///
/// Flushes the pending tap-down first (in Flutter the tap down was already
/// sent at the 100 ms press deadline long before the 500 ms long-press
/// deadline), then marks the press long-pressed/active and emits the
/// `on_long_press` callback and [`GestureLongPressed`].
///
/// The event fires even without a registered callback (ECS observers are the
/// audience); tap suppression is a separate gate, see
/// [`long_press_suppresses_tap`].
pub(super) fn fire_long_press(
    state: &mut GestureState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&mut GestureArenaState>,
) {
    // An arena-rejected long-press member (another member won this
    // pointer) never fires; the event-only path without a long-press
    // member is ungated and keeps its historical behavior.
    if arena
        .as_deref()
        .is_some_and(|arena| arena.is_rejected_for_entity(entity, GestureArenaKind::LongPress))
    {
        state.long_press_armed = false;
        return;
    }
    flush_primary_down(state, callbacks, entity, commands, arena.as_deref());
    if let Some(arena) = arena {
        arena.resolve_accepted_for_entity(entity, GestureArenaKind::LongPress);
    }
    state.long_press_fired = true;
    state.long_press_active = true;
    state.long_press_armed = false;
    state.long_presses = state.long_presses.saturating_add(1);
    if let Some(callback) = &callbacks.on_long_press {
        callback(entity);
    }
    commands.trigger(GestureLongPressed { entity });
}

/// Emits a long-press move update (`on_long_press_move` + event) with the
/// displacement and simple velocity since the previous pointer sample.
pub(super) fn emit_long_press_move(
    callbacks: &GestureCallbacks,
    entity: Entity,
    position: Vec2,
    delta: Vec2,
    velocity: Vec2,
    commands: &mut Commands,
    arena: Option<&GestureArenaState>,
) {
    if arena.is_some_and(|arena| arena.is_rejected_for_entity(entity, GestureArenaKind::LongPress))
    {
        return;
    }
    if let Some(callback) = &callbacks.on_long_press_move {
        callback(
            entity,
            LongPressMoveDetails {
                position,
                delta,
                velocity,
            },
        );
    }
    commands.trigger(GestureLongPressMove {
        entity,
        position,
        delta,
        velocity,
    });
}

/// Emits the long-press up notification (`on_long_press_up` + event).
pub(super) fn emit_long_press_up(
    callbacks: &GestureCallbacks,
    entity: Entity,
    position: Vec2,
    velocity: Vec2,
    commands: &mut Commands,
    arena: Option<&GestureArenaState>,
) {
    if arena.is_some_and(|arena| arena.is_rejected_for_entity(entity, GestureArenaKind::LongPress))
    {
        return;
    }
    if let Some(callback) = &callbacks.on_long_press_up {
        callback(entity, LongPressUpDetails { position, velocity });
    }
    commands.trigger(GestureLongPressUp {
        entity,
        position,
        velocity,
    });
}

/// Emits the tap-cancel notification when an arena win by a drag-family
/// recognizer rejects this surface's tap after its down was sent
/// (Flutter's `rejectGesture` → `handleTapCancel`, `gestures/tap.dart`).
///
/// A fired long press with a registered callback already delivered the
/// press's terminal feedback and stays silent, mirroring
/// [`apply_gesture_travel`]. Marks the press cancelled either way when a
/// down was sent.
pub(super) fn emit_tap_cancel_on_reject(
    state: &mut GestureState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
) {
    if !state.down_sent || state.tap_cancelled {
        return;
    }
    state.tap_cancelled = true;
    state.pressed = false;
    state.long_press_armed = false;
    state.pending_down_deadline_secs = None;
    if state.long_press_fired && callbacks.on_long_press.is_some() {
        return;
    }
    if let Some(callback) = &callbacks.on_tap_cancel {
        callback(entity);
    }
    commands.trigger(GestureTapCancelled { entity });
}

/// Applies an arena rejection of this surface's tap member: discards a
/// held single tap and a pending down, and reports the tap-cancel when
/// a drag/pan/scale recognizer won the pointer (see
/// [`emit_tap_cancel_on_reject`]).
///
/// Runs from `update_gesture_state_system` so ancestors whose events were
/// starved by the winner's `propagate(false)` are settled too.
pub(super) fn apply_arena_tap_rejection(
    state: &mut GestureState,
    callbacks: &GestureCallbacks,
    entity: Entity,
    commands: &mut Commands,
    arena: &GestureArenaState,
) {
    if !arena.is_rejected_for_entity(entity, GestureArenaKind::Tap) {
        return;
    }
    state.pending_tap_deadline = None;
    state.candidate_second_tap = false;
    state.double_tap_disqualified = false;
    state.pending_down_deadline_secs = None;
    let accepted_kind = arena
        .accepted_by_for_entity(entity, GestureArenaKind::Tap)
        .map(|member| member.kind());
    if matches!(
        accepted_kind,
        Some(GestureArenaKind::Drag | GestureArenaKind::Pan | GestureArenaKind::Scale)
    ) {
        emit_tap_cancel_on_reject(state, callbacks, entity, commands);
        state.tap_cancelled = true;
    }
}

/// Applies one pointer-position sample to a held press.
///
/// Flutter's `PrimaryPointerGestureRecognizer` rejects both the tap and the
/// long-press recognizers once the contact drifts past the touch slop
/// (`preAcceptSlopTolerance`, defaulting to `kTouchSlop` = 18 dp;
/// `gestures/recognizer.dart:644-652,724-727`, `gestures/constants.dart:65`),
/// and the long-press deadline timer is stopped on rejection
/// (`recognizer.dart:774-779`).
///
/// So excess travel before the 500 ms deadline (`kLongPressTimeout`,
/// `gestures/constants.dart:29`) cancels the tap exactly once and disarms the
/// long press. Travel within the slop leaves both recognizers armed, matching
/// Flutter.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive travel sample over the observer inputs"
)]
pub(super) fn apply_gesture_travel(
    state: &mut GestureState,
    on_tap_cancel: Option<Arc<TapHandler>>,
    entity: Entity,
    travel: f32,
    touch_slop_dp: f32,
    long_press_slop_dp: f32,
    has_long_press_callback: bool,
    commands: &mut Commands,
) -> bool {
    if !state.pressed {
        return state.tap_cancelled;
    }
    state.travel = state.travel.max(travel);
    if state.travel > long_press_slop_dp {
        state.long_press_armed = false;
    }
    // Excess travel rejects the tap even when a long press already fired
    // for this press: `tap_cancelled` is what suppresses the tap-up (and
    // any later activation) on release after a long-press-then-drag. The
    // `GestureTapCancelled` notification itself is only emitted when the
    // deferred tap-down was already sent and the long press has not taken
    // over the press (a fired long press with a callback already delivered
    // this press's terminal feedback; an event-only long press has not).
    // Cancelling also clears `pressed` so pressed visuals do not stay lit
    // through the enclosing scroll drag (callers clear
    // `InkWellInteraction` too), and ends any double-tap candidacy of this
    // press — a held first tap then flushes as a single tap on timeout.
    if state.travel > touch_slop_dp && !state.tap_cancelled {
        state.tap_cancelled = true;
        state.pressed = false;
        state.long_press_armed = false;
        state.candidate_second_tap = false;
        state.pending_down_deadline_secs = None;
        if state.down_sent && !(state.long_press_fired && has_long_press_callback) {
            if let Some(callback) = &on_tap_cancel {
                callback(entity);
            }
            commands.trigger(GestureTapCancelled { entity });
        }
    }
    state.tap_cancelled
}

/// Opt-in marker: the surface's tap has no travel limit of its own.
///
/// Flutter's `postAcceptSlopTolerance: null` (`cupertino/button.dart:565`):
/// a tap recognizer that is alone in the arena is accepted at pointer-down
/// and then follows the finger anywhere. Inside a scroll view the scroll
/// drag competes, so the touch slop still applies there. Insert it only on
/// surfaces without a long-press handler, which would compete too.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TapKeepsPastSlop;

/// Finds the surfaces whose tap ignores the touch slop.
#[derive(SystemParam)]
pub(super) struct UnlimitedTaps<'w, 's> {
    markers: Query<'w, 's, (), With<TapKeepsPastSlop>>,
    scrolls: Query<'w, 's, (), With<ScrollViewState>>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl UnlimitedTaps<'_, '_> {
    /// The tap slop of `entity`: `configured`, or infinite for a marked
    /// surface with nothing competing above it.
    pub(super) fn tap_slop(&self, entity: Entity, configured: f32) -> f32 {
        if !self.markers.contains(entity) {
            return configured;
        }
        let mut current = entity;
        for _ in 0..MAX_ANCESTOR_WALK {
            let Ok(parent) = self.parents.get(current) else {
                return f32::INFINITY;
            };
            current = parent.parent();
            if self.scrolls.contains(current) {
                break;
            }
        }
        configured
    }
}

/// Resolves the touch and long-press slop thresholds for one surface.
pub(super) fn gesture_slops(config: Option<&GestureConfig>) -> (f32, f32) {
    config.map_or(
        (
            super::gesture_types::K_TOUCH_SLOP,
            super::gesture_types::K_TOUCH_SLOP,
        ),
        |config| (config.touch_slop_dp, config.long_press_slop_dp),
    )
}

/// Sweep-confirms a button-keyed tap at click
/// (WP-27-1/GEST-12): a member that already won the release sweep
/// keeps its win via the accepter check, a non-member is ungated,
/// and a lost sweep marks the sub-state cancelled so the following
/// release stays suppressed. Returns whether the tap may proceed.
pub(super) fn confirm_button_tap_sweep(
    arena: Option<&mut GestureArenaState>,
    pointer_id: PointerId,
    entity: Entity,
    kind: GestureArenaKind,
    sub_state: &mut ButtonPressState,
) -> bool {
    let allowed = arena.is_none_or(|arena| arena.sweep_tap(pointer_id, entity, kind));
    if !allowed {
        sub_state.cancelled = true;
    }
    allowed
}

/// Releases a secondary/tertiary button press.
///
/// When the press stayed within slop it sweep-resolves its button-keyed
/// arena member (WP-27-1/GEST-12; non-members are ungated), flushes its
/// deferred down, and emits the tap-up.
///
/// The member then finishes won (closing the arena) or rejected, and any
/// non-won release marks the sub-state cancelled so a late click stays
/// suppressed. The sub-state clears afterwards, keeping the cancelled flag
/// until the next press.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive sub-state release over the observer inputs"
)]
pub(super) fn release_button_substate(
    state: &mut GestureState,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    button: PointerButton,
    pointer_id: PointerId,
    touch_slop: f32,
    mut arena: Option<&mut GestureArenaState>,
    commands: &mut Commands,
) {
    match button {
        PointerButton::Secondary => {
            if !state.secondary.matches(pointer_id) {
                return;
            }
            let kind = GestureArenaKind::SecondaryTap;
            let mut won = false;
            if !state.secondary.cancelled
                && state.secondary.travel <= touch_slop
                && let Some(callbacks) = callbacks
            {
                won = arena
                    .as_deref_mut()
                    .is_none_or(|arena| arena.sweep_tap(pointer_id, entity, kind));
                if won {
                    flush_secondary_down(
                        &mut state.secondary,
                        callbacks,
                        entity,
                        commands,
                        arena.as_deref(),
                    );
                    emit_secondary_up(&state.secondary, callbacks, entity, commands);
                }
            }
            if !won {
                state.secondary.cancelled = true;
            }
            if let Some(arena) = arena
                && arena.is_member(pointer_id, entity, kind)
            {
                arena.finish_pointer(pointer_id, entity, kind, won);
            }
            state.secondary.finish_release();
        }
        PointerButton::Middle => {
            if !state.tertiary.matches(pointer_id) {
                return;
            }
            let kind = GestureArenaKind::TertiaryTap;
            let mut won = false;
            if !state.tertiary.cancelled
                && state.tertiary.travel <= touch_slop
                && let Some(callbacks) = callbacks
            {
                won = arena
                    .as_deref_mut()
                    .is_none_or(|arena| arena.sweep_tap(pointer_id, entity, kind));
                if won {
                    flush_tertiary_down(
                        &mut state.tertiary,
                        callbacks,
                        entity,
                        commands,
                        arena.as_deref(),
                    );
                    emit_tertiary_up(&state.tertiary, callbacks, entity, commands);
                }
            }
            if !won {
                state.tertiary.cancelled = true;
            }
            if let Some(arena) = arena
                && arena.is_member(pointer_id, entity, kind)
            {
                arena.finish_pointer(pointer_id, entity, kind, won);
            }
            state.tertiary.finish_release();
        }
        PointerButton::Primary => {}
    }
}

/// Expires one button sub-state's pending-down deadline: a held,
/// uncancelled press flushes through `flush` (when callbacks are
/// registered), any other expired press discards its deadline
/// silently — the shared secondary/tertiary shape. The primary block
/// stays inline because its flush carries the arena gate.
fn expire_button_press_deadline(
    sub_state: &mut ButtonPressState,
    now: f64,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    commands: &mut Commands,
    arena: Option<&GestureArenaState>,
    flush: fn(
        &mut ButtonPressState,
        &GestureCallbacks,
        Entity,
        &mut Commands,
        Option<&GestureArenaState>,
    ) -> bool,
) {
    if let Some(deadline) = sub_state.pending_down_deadline_secs
        && now >= deadline
    {
        if sub_state.pressed && !sub_state.cancelled {
            if let Some(callbacks) = callbacks {
                let _ = flush(sub_state, callbacks, entity, commands, arena);
            }
        } else {
            sub_state.pending_down_deadline_secs = None;
        }
    }
}

/// Advances the arena-lite timers for every gesture surface.
///
/// Per frame this flushes expired pending downs (100 ms press deadline),
/// fires [`GestureLongPressed`] once a stationary press passes the long-press
/// timeout, flushes held single taps whose double-tap window elapsed, and
/// flushes expired secondary/tertiary pending downs.
///
/// Register through [`crate::input::AppInteractionUiExt::register_interaction_primitives`].
/// The system is optional-input safe: without a [`Time`] resource it does
/// nothing.
pub fn update_gesture_state_system(
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    mut states: Query<(Entity, &mut GestureState)>,
    callbacks: Query<&GestureCallbacks>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    let Some(time) = time else {
        return;
    };
    let timeout = config.as_ref().map_or(K_LONG_PRESS_TIMEOUT_MS, |config| {
        config.long_press_timeout_ms
    }) / 1_000.0;
    let (_, long_press_slop) = gesture_slops(config.as_deref());
    let now = time.elapsed_secs_f64();
    for (entity, mut state) in &mut states {
        if let (Some(arena_ref), Ok(callbacks)) = (arena.as_deref(), callbacks.get(entity)) {
            apply_arena_tap_rejection(&mut state, callbacks, entity, &mut commands, arena_ref);
        }
        // Pending tap-down deadline (`kPressTimeout`, 100 ms): flush while
        // the press is still held and not cancelled; a cancelled press
        // discards its pending down silently.
        if let Some(deadline) = state.pending_down_deadline_secs
            && now >= deadline
        {
            if state.pressed && !state.tap_cancelled {
                if let Ok(callbacks) = callbacks.get(entity) {
                    flush_primary_down(
                        &mut state,
                        callbacks,
                        entity,
                        &mut commands,
                        arena.as_deref(),
                    );
                }
            } else {
                state.pending_down_deadline_secs = None;
            }
        }
        expire_button_press_deadline(
            &mut state.secondary,
            now,
            callbacks.get(entity).ok(),
            entity,
            &mut commands,
            arena.as_deref(),
            flush_secondary_down,
        );
        expire_button_press_deadline(
            &mut state.tertiary,
            now,
            callbacks.get(entity).ok(),
            entity,
            &mut commands,
            arena.as_deref(),
            flush_tertiary_down,
        );
        // Defensive re-check: Flutter stops the long-press deadline timer
        // when the recognizer is rejected past the slop
        // (`gestures/recognizer.dart:774-779`), so recorded travel beyond
        // the long-press slop must never let the timer fire for this press.
        if state.travel > long_press_slop {
            state.long_press_armed = false;
        }
        if state.pressed
            && state.long_press_armed
            && !state.long_press_fired
            && !state.tap_cancelled
            && now - state.press_start_secs >= timeout
            && let Ok(callbacks) = callbacks.get(entity)
        {
            fire_long_press(
                &mut state,
                callbacks,
                entity,
                &mut commands,
                arena.as_deref_mut(),
            );
        }
        // Held single tap: flush as a single activation once the double-tap
        // window elapses. A qualifying second press suspends the window
        // (Flutter stops the double-tap timer when the second tap starts
        // tracking); cancelling that press resumes it via the deadline.
        if pending_tap_expired(&state, now)
            && !(state.candidate_second_tap && state.primary_pointer.is_some())
            && let Ok(callbacks) = callbacks.get(entity)
        {
            flush_pending_tap(
                &mut state,
                callbacks,
                entity,
                &mut commands,
                arena.as_deref_mut(),
            );
        }
    }
}
