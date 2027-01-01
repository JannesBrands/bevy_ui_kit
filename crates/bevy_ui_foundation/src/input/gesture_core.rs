//! Gesture events, configuration, state, and pointer observers.

use super::gesture_arena::{
    ArenaMode, GestureArenaKind, GestureArenaState, arena_mode_or_default, join_button_tap_member,
    join_tap_family,
};
use super::gesture_pending::{
    ButtonPressState, UnlimitedTaps, apply_gesture_travel, confirm_button_tap_sweep,
    confirm_double_tap, emit_double_tap, emit_long_press_move, emit_long_press_up,
    emit_secondary_cancel_if_down_sent, emit_tertiary_cancel_if_down_sent, fire_long_press,
    flush_pending_tap, flush_primary_down, flush_secondary_down, flush_tertiary_down,
    gesture_slops, long_press_suppresses_tap, pending_tap_active, pending_tap_expired,
    release_button_substate, sample_pointer, second_tap_qualifies,
};
use super::gesture_velocity::GestureVelocityHistory;
use super::widgets::InkWellInteraction;
use crate::core::{MAX_ANCESTOR_WALK, hierarchy_depth};
use bevy::ecs::component::Component;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::events::{
    PointerCancel, PointerClick, PointerDrag, PointerMove, PointerOut, PointerOver, PointerPress,
    PointerRelease,
};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::time::Time;
use bevy::ui_widgets::Activate;

pub use super::gesture_types::{
    DragDownDetails, DragDownHandler, DragEndDetails, DragEndHandler, DragStartDetails,
    DragStartHandler, DragUpdateDetails, DragUpdateHandler, GestureActivated, GestureCallbacks,
    GestureConfig, GestureDoubleTapped, GestureDragCancelled, GestureDragDown, GestureDragEnded,
    GestureDragStarted, GestureDragUpdated, GestureHorizontalDragCancelled,
    GestureHorizontalDragDown, GestureHorizontalDragEnded, GestureHorizontalDragStarted,
    GestureHorizontalDragUpdated, GestureLongPressMove, GestureLongPressUp, GestureLongPressed,
    GesturePanCancelled, GesturePanDown, GesturePanEnded, GesturePanStarted, GesturePanUpdated,
    GesturePointerKind, GestureScaleEnded, GestureScaleStarted, GestureScaleUpdated,
    GestureSecondaryTapCancelled, GestureSecondaryTapDown, GestureSecondaryTapUp,
    GestureSecondaryTapped, GestureSlops, GestureTapCancelled, GestureTapDown, GestureTapUp,
    GestureTertiaryTapCancelled, GestureTertiaryTapDown, GestureTertiaryTapUp,
    GestureTertiaryTapped, GestureVerticalDragCancelled, GestureVerticalDragDown,
    GestureVerticalDragEnded, GestureVerticalDragStarted, GestureVerticalDragUpdated,
    HitTestBehavior, HoverHandler, K_DOUBLE_TAP_MIN_TIME_MS, K_DOUBLE_TAP_SLOP,
    K_DOUBLE_TAP_TIMEOUT_MS, K_LONG_PRESS_TIMEOUT_MS, K_PAN_SLOP, K_PRECISE_POINTER_HIT_SLOP,
    K_PRECISE_POINTER_PAN_SLOP, K_PRECISE_POINTER_SCALE_SLOP, K_PRESS_TIMEOUT_MS, K_SCALE_SLOP,
    K_TOUCH_SLOP, LongPressMoveDetails, LongPressMoveHandler, LongPressUpDetails,
    LongPressUpHandler, MIN_TOUCH_TARGET_DP, MouseCursor, ScaleEndDetails, ScaleEndHandler,
    ScaleStartDetails, ScaleStartHandler, ScaleUpdateDetails, ScaleUpdateHandler, TapHandler,
    VelocityTrackerKind, compute_slops,
};

/// Marker component attached by [`crate::input::GestureDetector`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GestureDetectorMarker;

/// Marker component attached by [`crate::input::InkWell`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InkWellMarker;

/// Pointer gesture progress tracked on a [`crate::input::GestureDetector`] / [`crate::input::InkWell`].
///
/// [`update_gesture_state_system`] advances the long-press timer; the pointer
/// observers keep the rest in sync. Design-system layers can read this component
/// to paint pressed / long-press feedback without re-implementing gesture logic.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the fields are independent flags mirroring Flutter's public state API; grouping them into enums would break downstream field access"
)]
pub struct GestureState {
    /// `true` while a pointer hovers the surface.
    pub hovered: bool,
    /// `true` while the primary button is held down on the surface.
    pub pressed: bool,
    /// Pointer position when the press started, in screen pixels.
    pub press_position: Vec2,
    /// Surface-local time (seconds) of the press start.
    pub press_start_secs: f64,
    /// Distance travelled since the press started, in screen pixels.
    pub travel: f32,
    /// `true` while a long press can still fire (not moved, still pressed).
    pub long_press_armed: bool,
    /// `true` once the current press fired a long press.
    pub long_press_fired: bool,
    /// `true` once the current press was cancelled by exceeding the touch
    /// slop (or by a pointer cancel); the tap-cancel event fires exactly
    /// once per press, and a cancelled press emits no tap-up on release.
    pub tap_cancelled: bool,
    /// Number of activations (pointer clicks and keyboard activation).
    pub taps: u32,
    /// Number of double taps.
    pub double_taps: u32,
    /// Number of long presses.
    pub long_presses: u32,
    /// Number of secondary (right) button clicks.
    pub secondary_taps: u32,
    /// Pointer that started the current primary press, if any.
    ///
    /// Flutter's recognizers track exactly one primary pointer
    /// (`gestures/recognizer.dart`); move/drag/release/click samples from any
    /// other pointer are ignored so a second finger cannot reset the press.
    pub primary_pointer: Option<PointerId>,
    /// `true` once the deferred primary tap-down was flushed for this press.
    pub down_sent: bool,
    /// Surface-local time (seconds) at which the pending primary tap-down
    /// flushes (press start + [`K_PRESS_TIMEOUT_MS`]), if pending and a clock
    /// was available at press time.
    pub pending_down_deadline_secs: Option<f64>,
    /// Double-tap window deadline (seconds) while a single tap is held
    /// pending because an `on_double_tap` callback is registered; `None`
    /// when no tap is held.
    pub pending_tap_deadline: Option<f64>,
    /// Press position of the held single tap, in screen pixels.
    pub pending_tap_position: Vec2,
    /// Press-start time (seconds) of the held single tap.
    pub pending_tap_press_start_secs: f64,
    /// `true` while a qualifying second press is in flight for the held tap.
    pub candidate_second_tap: bool,
    /// `true` when the current press was judged against a held tap and did
    /// not qualify as its second tap (too far / too soon), so a stray
    /// multi-click count for this press must not confirm a double tap.
    pub double_tap_disqualified: bool,
    /// `true` when the next [`Activate`] belongs to a confirmed double tap
    /// and must be swallowed (Bevy delivers the click counter before the
    /// button activation for the same tap).
    pub suppress_next_activate: bool,
    /// `true` while a pointer-originated activation is still expected for
    /// the current/last primary press. Keyboard activations arrive with this
    /// flag clear and are never held for the double-tap window.
    pub awaiting_pointer_activate: bool,
    /// Surface-local time (seconds) of the last primary release, if any.
    pub last_pointer_release_secs: Option<f64>,
    /// `true` while an accepted long press is still physically down; unlike
    /// [`Self::long_press_fired`] (kept until the next press so a late
    /// activation stays suppressed), this clears at release/cancel so
    /// long-press move/up tracking ends with the press.
    pub long_press_active: bool,
    /// Position of the most recent primary pointer sample.
    pub last_sample_position: Vec2,
    /// Surface-local time (seconds) of the most recent primary sample.
    pub last_sample_secs: f64,
    /// Least-squares velocity from the retained 20-sample primary
    /// pointer history (`VelocityTracker`, Flutter
    /// `gestures/velocity_tracker.dart`).
    pub long_press_velocity: Vec2,
    /// Retained `(time_secs, position)` samples feeding the
    /// long-press least-squares velocity estimate (INT-02).
    pub(super) long_press_samples: GestureVelocityHistory,
    /// Secondary (right) button press sub-state.
    pub secondary: ButtonPressState,
    /// Tertiary (middle) button press sub-state.
    pub tertiary: ButtonPressState,
    /// Number of tertiary (middle) button clicks.
    pub tertiary_taps: u32,
}

pub(super) use super::gesture_surface::ActivationSurface;

/// Marks a gesture surface as hovered while `PointerOver` bubbles through it.
///
/// One observer set drives both state views: this writes
/// [`GestureState::hovered`] and, on `InkWell` surfaces,
/// [`InkWellInteraction::hovered`] together.
pub(super) fn on_gesture_pointer_over(
    over: On<PointerOver>,
    mut states: Query<&mut GestureState>,
    mut ink_wells: Query<&mut InkWellInteraction>,
) {
    // Flutter hover reacts only to pointers that can hover; a finger
    // entering a surface is a press, never a hover.
    if over.pointer.id.is_touch() {
        return;
    }
    if let Ok(mut state) = states.get_mut(over.entity) {
        state.hovered = true;
    }
    if let Ok(mut interaction) = ink_wells.get_mut(over.entity) {
        interaction.hovered = true;
    }
}

/// Clears hover on a gesture surface when the pointer leaves it.
///
/// Leaving while pressed clears only the hover flag in *both* views:
/// the press itself continues (Bevy still delivers drag/release to
/// the press origin, and Flutter's tap recognizer stays armed within
/// its slop).
///
/// So `pressed` in `GestureState` and `InkWellInteraction` stay set
/// together until release/cancel/slop-excess clears them. The previous
/// split observers cleared `InkWellInteraction.pressed` here but not
/// `GestureState.pressed`, desynchronizing the ink state layer from the
/// long-press/tap state machine.
pub(super) fn on_gesture_pointer_out(
    out: On<PointerOut>,
    mut states: Query<&mut GestureState>,
    mut ink_wells: Query<&mut InkWellInteraction>,
) {
    // A finger leaving never clears hover: touch pointers never set it
    // (see `on_gesture_pointer_over`), and a touch sliding off must not
    // take a simultaneous mouse hover down with it.
    if out.pointer.id.is_touch() {
        return;
    }
    // `PointerOut` bubbles to ancestors (bevy_picking `PointerTraversal`):
    // leaving a nested surface must not clear this surface's hover while the
    // pointer is still inside it. Only an event originally targeting this
    // entity clears its hover (same guard as `MouseRegion` out).
    if out.original_event_target() != out.entity {
        return;
    }
    if let Ok(mut state) = states.get_mut(out.entity) {
        state.hovered = false;
    }
    if let Ok(mut interaction) = ink_wells.get_mut(out.entity) {
        interaction.hovered = false;
    }
}

/// Handles [`Activate`] (pointer click from `ButtonPlugin`, Enter / Space, or a
/// programmatic trigger) for one gesture surface.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive activation/arena state machine over the observer inputs"
)]
pub(super) fn on_gesture_activate(
    activate: On<Activate>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    callbacks: Query<&GestureCallbacks>,
    mut states: Query<&mut GestureState>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let has_double_tap = callbacks
        .get(entity)
        .is_ok_and(|callbacks| callbacks.on_double_tap.is_some());
    let has_long_press_callback = callbacks
        .get(entity)
        .is_ok_and(|callbacks| callbacks.on_long_press.is_some());
    let now_secs = time.as_ref().map_or(0.0, |time| time.elapsed_secs_f64());
    let double_tap_timeout_secs = config
        .as_ref()
        .map_or(K_DOUBLE_TAP_TIMEOUT_MS / 1_000.0, |config| {
            config.multi_click_interval().as_secs_f64()
        });
    if let Ok(mut state) = states.get_mut(entity) {
        // A press that travelled past the touch slop lost Flutter's gesture
        // arena to the enclosing scrollable recognizer, and a press whose
        // long press fired *with a registered callback* lost it to the
        // long-press recognizer, so the activation that still arrives on
        // release (Bevy's `Button` click path) must not count as a tap: no
        // `on_tap`, no `GestureActivated`, and no tap count. The flags stay
        // set until the next press resets them, so a click/activate pair for
        // the same cancelled press is suppressed in either delivery order.
        // A held first tap whose candidate second press was cancelled still
        // flushes as a single tap.
        let suppressed = state.tap_cancelled || (state.long_press_fired && has_long_press_callback);
        if suppressed {
            state.awaiting_pointer_activate = false;
            state.suppress_next_activate = false;
            if state.candidate_second_tap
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
            return;
        }
        // The activation of an already-confirmed double tap (the click
        // counter ran first) is swallowed exactly once.
        if state.suppress_next_activate {
            state.suppress_next_activate = false;
            state.awaiting_pointer_activate = false;
            state.double_tap_disqualified = false;
            return;
        }
        let pointer_originated = state.awaiting_pointer_activate;
        state.awaiting_pointer_activate = false;
        if pointer_originated && let Ok(callbacks) = callbacks.get(entity) {
            // Arena-lite win for this press: flush the deferred tap-down
            // before any tap/double-tap emission.
            flush_primary_down(
                &mut state,
                callbacks,
                entity,
                &mut commands,
                arena.as_deref(),
            );
        }
        // Hold pointer taps for the double-tap window when a double-tap
        // callback is registered (Flutter's arena hold in
        // `gestures/multitap.dart`). Keyboard activations were never
        // pointer presses and emit immediately.
        if has_double_tap && time.is_some() {
            if pending_tap_expired(&state, now_secs)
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
            if pending_tap_active(&state) && pointer_originated {
                if let Ok(callbacks) = callbacks.get(entity) {
                    confirm_double_tap(
                        &mut state,
                        callbacks,
                        entity,
                        &mut commands,
                        arena.as_deref_mut(),
                    );
                }
                return;
            }
            if pointer_originated && !pending_tap_active(&state) {
                if arena.as_deref().is_some_and(|arena| {
                    arena.is_rejected_for_entity(entity, GestureArenaKind::Tap)
                }) {
                    return;
                }
                let base_secs = state
                    .last_pointer_release_secs
                    .filter(|release| *release >= state.press_start_secs)
                    .unwrap_or(now_secs);
                state.pending_tap_deadline = Some(base_secs + double_tap_timeout_secs);
                state.pending_tap_position = state.press_position;
                state.pending_tap_press_start_secs = state.press_start_secs;
                state.candidate_second_tap = false;
                state.double_tap_disqualified = false;
                if let Some(arena) = arena.as_deref_mut() {
                    arena.hold_for_entity(entity, GestureArenaKind::DoubleTap);
                }
                return;
            }
        }
        // Pointer-originated activations sweep-resolve the tap (Flutter's
        // tap wins the arena sweep at pointer-up): an arena-rejected tap
        // (nested outer surface, drag/long-press winner) emits nothing.
        // Keyboard activations carry no pointer press and never sweep.
        if pointer_originated
            && arena
                .as_deref_mut()
                .is_some_and(|arena| !arena.sweep_tap_for_entity(entity, GestureArenaKind::Tap))
        {
            return;
        }
        state.taps = state.taps.saturating_add(1);
    }
    // Immediate emission (and the legacy path for entities without gesture
    // state): count already done above when state exists.
    if let Ok(callbacks) = callbacks.get(entity)
        && let Some(callback) = &callbacks.on_tap
    {
        callback(entity);
    }
    commands.trigger(GestureActivated { entity });
}

/// Arms the long-press timer and records the pending tap-down.
///
/// The tap-down is *not* emitted here: like Flutter's tap recognizer it stays
/// pending until the press wins the arena-lite (release/click/activation
/// within slop, or the long-press start) or the 100 ms press deadline
/// elapses in [`update_gesture_state_system`]. Pressed visuals still react
/// immediately.
///
/// A press from a second pointer while a primary press is active is ignored
/// entirely (Flutter tracks one primary pointer). Secondary/tertiary presses
/// additionally join their button-keyed tap arena members (WP-27-1/GEST-12).
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive press/arena state machine over the observer inputs (primary join plus the button-keyed secondary/tertiary joins)"
)]
pub(super) fn on_gesture_pointer_press(
    mut press: On<PointerPress>,
    time: Option<Res<Time>>,
    mut states: Query<&mut GestureState>,
    mut ink_wells: Query<&mut InkWellInteraction>,
    callbacks: Query<&GestureCallbacks>,
    parents: Query<&ChildOf>,
    modes: Query<&ArenaMode>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    let entity = press.entity;
    let pointer_id = press.pointer.id;
    let position = press.pointer.position;
    let now_secs = time.as_ref().map_or(0.0, |time| time.elapsed_secs_f64());
    let down_deadline = time
        .as_ref()
        .map(|_| now_secs + K_PRESS_TIMEOUT_MS / 1_000.0);
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    match press.button {
        PointerButton::Primary => {
            // Second finger while a primary press owns the surface: ignore.
            if state.primary_pointer.is_some_and(|id| id != pointer_id) {
                return;
            }
            if let Ok(mut interaction) = ink_wells.get_mut(entity) {
                interaction.pressed = true;
            }
            state.double_tap_disqualified = false;
            // A held single tap from a previous tap: this press either
            // qualifies as its second tap, flushes it as a single tap, or
            // finds it already expired. The flush happens before this press
            // overwrites the press-tracked fields below.
            if pending_tap_active(&state) {
                if pending_tap_expired(&state, now_secs) {
                    if let Ok(callbacks) = callbacks.get(entity) {
                        flush_pending_tap(
                            &mut state,
                            callbacks,
                            entity,
                            &mut commands,
                            arena.as_deref_mut(),
                        );
                    }
                } else if second_tap_qualifies(&state, position, now_secs) {
                    state.candidate_second_tap = true;
                    state.double_tap_disqualified = false;
                } else {
                    if let Ok(callbacks) = callbacks.get(entity) {
                        flush_pending_tap(
                            &mut state,
                            callbacks,
                            entity,
                            &mut commands,
                            arena.as_deref_mut(),
                        );
                    }
                    state.double_tap_disqualified = true;
                }
            }
            state.primary_pointer = Some(pointer_id);
            state.pressed = true;
            state.press_position = position;
            state.press_start_secs = now_secs;
            state.travel = 0.0;
            state.long_press_fired = false;
            state.long_press_active = false;
            state.tap_cancelled = false;
            state.long_press_armed = time.is_some();
            state.suppress_next_activate = false;
            state.awaiting_pointer_activate = true;
            state.down_sent = false;
            state.pending_down_deadline_secs = down_deadline;
            state.last_sample_position = position;
            state.last_sample_secs = now_secs;
            state.long_press_velocity = Vec2::ZERO;
            state.long_press_samples.clear();
            state.long_press_samples.push(now_secs, position);
            if let Some(arena) = arena.as_deref_mut() {
                let mode = arena_mode_or_default(&modes, entity);
                let eager = join_tap_family(
                    arena,
                    pointer_id,
                    entity,
                    hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK),
                    &mode,
                    callbacks.get(entity).ok(),
                );
                if eager {
                    press.propagate(false);
                }
            }
        }
        PointerButton::Secondary => {
            if state.secondary.pointer.is_some_and(|id| id != pointer_id) {
                return;
            }
            state.secondary.begin(pointer_id, position, down_deadline);
            // Button-keyed arena member (WP-27-1/GEST-12): a
            // non-primary press joins its button's tap variant (when
            // that button has callbacks) and competes in this
            // pointer's arena like the primary tap.
            if let Some(arena) = arena.as_deref_mut() {
                let mode = arena_mode_or_default(&modes, entity);
                let kind = GestureArenaKind::SecondaryTap;
                let eager = join_button_tap_member(
                    arena,
                    pointer_id,
                    entity,
                    hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK),
                    &mode,
                    kind,
                    callbacks.get(entity).ok(),
                );
                if eager {
                    press.propagate(false);
                }
            }
        }
        PointerButton::Middle => {
            if state.tertiary.pointer.is_some_and(|id| id != pointer_id) {
                return;
            }
            state.tertiary.begin(pointer_id, position, down_deadline);
            if let Some(arena) = arena.as_deref_mut() {
                let mode = arena_mode_or_default(&modes, entity);
                let kind = GestureArenaKind::TertiaryTap;
                let eager = join_button_tap_member(
                    arena,
                    pointer_id,
                    entity,
                    hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK),
                    &mode,
                    kind,
                    callbacks.get(entity).ok(),
                );
                if eager {
                    press.propagate(false);
                }
            }
        }
    }
}

/// Tracks press travel from pointer moves so the tap and long-press
/// recognizers can be cancelled past the slop, like Flutter's recognizer.
///
/// Samples are routed by pointer id: the primary press tracks its own
/// pointer (other pointers are ignored), the secondary/tertiary sub-states
/// track theirs, and an accepted long press keeps emitting move updates
/// (with a simple sampled velocity) even past the slop.
///
/// Hover callbacks are suppressed while any button is held on this surface
/// — Flutter only delivers hover events with no buttons pressed — while the
/// position is still tracked for travel/velocity.
pub(super) fn on_gesture_pointer_move(
    move_event: On<PointerMove>,
    time: Option<Res<Time>>,
    mut states: Query<&mut GestureState>,
    mut ink_wells: Query<&mut InkWellInteraction>,
    callbacks: Query<&GestureCallbacks>,
    config: Option<Res<GestureConfig>>,
    mut arena: Option<ResMut<GestureArenaState>>,
    unlimited: UnlimitedTaps,
    mut commands: Commands,
) {
    let entity = move_event.entity;
    let pointer_id = move_event.pointer.id;
    let position = move_event.pointer.position;
    let now_secs = time.as_ref().map_or(0.0, |time| time.elapsed_secs_f64());
    let on_tap_cancel = callbacks
        .get(entity)
        .ok()
        .and_then(|callbacks| callbacks.on_tap_cancel.clone());
    let has_long_press_callback = callbacks
        .get(entity)
        .is_ok_and(|callbacks| callbacks.on_long_press.is_some());
    let (touch_slop, long_press_slop) = gesture_slops(config.as_deref());
    let tap_slop = unlimited.tap_slop(entity, touch_slop);
    let mut cancelled = false;
    let mut buttons_pressed = false;
    if let Ok(mut state) = states.get_mut(entity) {
        buttons_pressed =
            state.primary_pointer.is_some() || state.secondary.pressed || state.tertiary.pressed;
        if state.secondary.pressed
            && state.secondary.matches(pointer_id)
            && state.primary_pointer != Some(pointer_id)
        {
            if state.secondary.apply_travel(position, touch_slop) {
                if let Some(arena) = arena.as_deref_mut() {
                    arena.reject(pointer_id, entity, GestureArenaKind::SecondaryTap);
                }
                if let Ok(callbacks) = callbacks.get(entity) {
                    emit_secondary_cancel_if_down_sent(
                        &state.secondary,
                        callbacks,
                        entity,
                        &mut commands,
                    );
                }
            }
        } else if state.tertiary.pressed
            && state.tertiary.matches(pointer_id)
            && state.primary_pointer != Some(pointer_id)
        {
            if state.tertiary.apply_travel(position, touch_slop) {
                if let Some(arena) = arena.as_deref_mut() {
                    arena.reject(pointer_id, entity, GestureArenaKind::TertiaryTap);
                }
                if let Ok(callbacks) = callbacks.get(entity) {
                    emit_tertiary_cancel_if_down_sent(
                        &state.tertiary,
                        callbacks,
                        entity,
                        &mut commands,
                    );
                }
            }
        } else if state.primary_pointer == Some(pointer_id) {
            let (delta, velocity) = sample_pointer(&mut state, position, now_secs);
            if state.long_press_active
                && let Ok(callbacks) = callbacks.get(entity)
            {
                emit_long_press_move(
                    callbacks,
                    entity,
                    position,
                    delta,
                    velocity,
                    &mut commands,
                    arena.as_deref(),
                );
            }
            let travel = position.distance(state.press_position);
            cancelled = apply_gesture_travel(
                &mut state,
                on_tap_cancel,
                entity,
                travel,
                tap_slop,
                long_press_slop,
                has_long_press_callback,
                &mut commands,
            );
            if let Some(arena) = arena.as_deref_mut() {
                if cancelled {
                    arena.reject(pointer_id, entity, GestureArenaKind::Tap);
                }
                if state.travel > long_press_slop {
                    arena.reject(pointer_id, entity, GestureArenaKind::LongPress);
                }
            }
        }
    }
    if cancelled && let Ok(mut interaction) = ink_wells.get_mut(entity) {
        // The press lost the arena to a scroll drag: the ink highlight must
        // not stay lit while the enclosing view scrolls.
        interaction.pressed = false;
    }
    if !buttons_pressed
        && let Ok(callbacks) = callbacks.get(entity)
        && let Some(callback) = &callbacks.on_hover
    {
        callback(entity, position);
    }
}

/// Tracks press travel from drag events.
///
/// Bevy dispatches [`PointerDrag`] to the entity where the press started,
/// so this channel still reaches the surface after the pointer moves
/// outside its bounds — exactly where `PointerMove` stops targeting it and
/// where a press crossing the slop (for example 24 dp down from the centre
/// of a 36 dp tall surface) must cancel the tap and disarm the long press
/// instead of letting the 500 ms timer fire regardless of travel.
pub(super) fn on_gesture_pointer_drag(
    mut drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    mut states: Query<&mut GestureState>,
    mut ink_wells: Query<&mut InkWellInteraction>,
    callbacks: Query<&GestureCallbacks>,
    config: Option<Res<GestureConfig>>,
    mut arena: Option<ResMut<GestureArenaState>>,
    unlimited: UnlimitedTaps,
    mut commands: Commands,
) {
    let entity = drag.entity;
    let pointer_id = drag.pointer.id;
    let position = drag.pointer.position;
    let now_secs = time.as_ref().map_or(0.0, |time| time.elapsed_secs_f64());
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    let (touch_slop, long_press_slop) = gesture_slops(config.as_deref());
    let tap_slop = unlimited.tap_slop(entity, touch_slop);
    let mut cancelled = false;
    match drag.button {
        PointerButton::Primary => {
            if state.primary_pointer != Some(pointer_id) {
                return;
            }
            let on_tap_cancel = callbacks
                .get(entity)
                .ok()
                .and_then(|callbacks| callbacks.on_tap_cancel.clone());
            let has_long_press_callback = callbacks
                .get(entity)
                .is_ok_and(|callbacks| callbacks.on_long_press.is_some());
            // A pending double-tap hold starves ancestor recognizers
            // (including enclosing scroll views) of this drag sample
            // until the hold flushes or a member accepts explicitly.
            if state.pending_tap_deadline.is_some() {
                drag.propagate(false);
            }
            let (delta, velocity) = sample_pointer(&mut state, position, now_secs);
            if state.long_press_active
                && let Ok(callbacks) = callbacks.get(entity)
            {
                emit_long_press_move(
                    callbacks,
                    entity,
                    position,
                    delta,
                    velocity,
                    &mut commands,
                    arena.as_deref(),
                );
            }
            // `PointerDrag::distance` accumulates from the drag start; the
            // pointer position is absolute. Take the larger reading so
            // travel is tracked whichever channel a backend fills in.
            let travel = position
                .distance(state.press_position)
                .max(drag.distance.length());
            cancelled = apply_gesture_travel(
                &mut state,
                on_tap_cancel,
                entity,
                travel,
                tap_slop,
                long_press_slop,
                has_long_press_callback,
                &mut commands,
            );
            if let Some(arena) = arena.as_deref_mut() {
                if cancelled {
                    arena.reject(pointer_id, entity, GestureArenaKind::Tap);
                }
                if state.travel > long_press_slop {
                    arena.reject(pointer_id, entity, GestureArenaKind::LongPress);
                }
            }
        }
        PointerButton::Secondary => {
            if state.secondary.matches(pointer_id)
                && state.secondary.apply_travel(position, touch_slop)
            {
                if let Some(arena) = arena.as_deref_mut() {
                    arena.reject(pointer_id, entity, GestureArenaKind::SecondaryTap);
                }
                if let Ok(callbacks) = callbacks.get(entity) {
                    emit_secondary_cancel_if_down_sent(
                        &state.secondary,
                        callbacks,
                        entity,
                        &mut commands,
                    );
                }
            }
        }
        PointerButton::Middle => {
            if state.tertiary.matches(pointer_id)
                && state.tertiary.apply_travel(position, touch_slop)
            {
                if let Some(arena) = arena.as_deref_mut() {
                    arena.reject(pointer_id, entity, GestureArenaKind::TertiaryTap);
                }
                if let Ok(callbacks) = callbacks.get(entity) {
                    emit_tertiary_cancel_if_down_sent(
                        &state.tertiary,
                        callbacks,
                        entity,
                        &mut commands,
                    );
                }
            }
        }
    }
    if cancelled && let Ok(mut interaction) = ink_wells.get_mut(entity) {
        // The press lost the arena to a scroll drag: the ink highlight must
        // not stay lit while the enclosing view scrolls.
        interaction.pressed = false;
    }
}

/// Clears pressed state and emits [`GestureTapUp`] / long-press-up.
///
/// The long-press deadline is evaluated one last time before the press state
/// clears, so a release landing after the deadline (with no intervening
/// update-system poll) still fires the long press instead of losing it.
///
/// A press cancelled by the touch slop, or taken over by a fired long press
/// with a registered callback, emits no tap-up; the latter emits the
/// long-press-up instead. Releases from a non-primary pointer are ignored.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive release/arena state machine over the observer inputs"
)]
pub(super) fn on_gesture_pointer_release(
    release: On<PointerRelease>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    mut states: Query<&mut GestureState>,
    mut ink_wells: Query<&mut InkWellInteraction>,
    callbacks: Query<&GestureCallbacks>,
    mut arena: Option<ResMut<GestureArenaState>>,
    unlimited: UnlimitedTaps,
    mut commands: Commands,
) {
    let entity = release.entity;
    let pointer_id = release.pointer.id;
    let position = release.pointer.position;
    let now_secs = time.as_ref().map_or(0.0, |time| time.elapsed_secs_f64());
    let (touch_slop, long_press_slop) = gesture_slops(config.as_deref());
    let tap_slop = unlimited.tap_slop(entity, touch_slop);
    let long_press_timeout_secs = config.as_ref().map_or(K_LONG_PRESS_TIMEOUT_MS, |config| {
        config.long_press_timeout_ms
    }) / 1_000.0;
    let double_tap_timeout_secs = config
        .as_ref()
        .map_or(K_DOUBLE_TAP_TIMEOUT_MS / 1_000.0, |config| {
            config.multi_click_interval().as_secs_f64()
        });
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    match release.button {
        PointerButton::Secondary | PointerButton::Middle => {
            release_button_substate(
                &mut state,
                callbacks.get(entity).ok(),
                entity,
                release.button,
                pointer_id,
                touch_slop,
                arena.as_deref_mut(),
                &mut commands,
            );
        }
        PointerButton::Primary => {
            if state.primary_pointer.is_some_and(|id| id != pointer_id) {
                return;
            }
            // Clear the ink pressed view on every primary release, even when
            // the gesture recognizer never armed a press (matching the old
            // ink observer), so the two views cannot stay split.
            if let Ok(mut interaction) = ink_wells.get_mut(entity) {
                interaction.pressed = false;
            }
            if state.primary_pointer.is_none() && !state.pressed && !state.long_press_active {
                return;
            }
            // Deadline re-check before clearing (a release can land after
            // the 500 ms deadline with no update-system poll in between).
            if time.is_some()
                && state.long_press_armed
                && !state.long_press_fired
                && !state.tap_cancelled
                && state.travel.max(position.distance(state.press_position)) <= long_press_slop
                && now_secs - state.press_start_secs >= long_press_timeout_secs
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
            if let Some(arena) = arena.as_deref_mut() {
                arena.reject(pointer_id, entity, GestureArenaKind::LongPress);
            }
            let travel_at_release = position.distance(state.press_position).max(state.travel);
            let suppress_tap = state.tap_cancelled
                || travel_at_release > tap_slop
                || callbacks
                    .get(entity)
                    .is_ok_and(|callbacks| long_press_suppresses_tap(&state, callbacks));
            // Arena-lite win: flush the deferred tap-down before tap-up,
            // unless the long press took the press over.
            if !suppress_tap
                && travel_at_release <= tap_slop
                && let Ok(callbacks) = callbacks.get(entity)
            {
                flush_primary_down(
                    &mut state,
                    callbacks,
                    entity,
                    &mut commands,
                    arena.as_deref(),
                );
            }
            if state.long_press_active {
                let (_, velocity) = sample_pointer(&mut state, position, now_secs);
                if let Ok(callbacks) = callbacks.get(entity) {
                    emit_long_press_up(
                        callbacks,
                        entity,
                        position,
                        velocity,
                        &mut commands,
                        arena.as_deref(),
                    );
                }
                state.long_press_active = false;
            }
            state.pressed = false;
            state.long_press_armed = false;
            state.primary_pointer = None;
            if time.is_some() {
                state.last_pointer_release_secs = Some(now_secs);
            }
            // A single tap held from an activation delivered before this
            // release gets its double-tap window measured from the release.
            if pending_tap_active(&state) && !state.candidate_second_tap {
                state.pending_tap_deadline = Some(now_secs + double_tap_timeout_secs);
            }
            if suppress_tap {
                if (state.tap_cancelled || travel_at_release > tap_slop)
                    && let Some(arena) = arena.as_deref_mut()
                {
                    arena.reject(pointer_id, entity, GestureArenaKind::Tap);
                }
                return;
            }
            // The tap sweep: the first tap-family member still in the
            // arena wins at pointer-up (a double-tap hold by this surface
            // defers only the activation, not the tap-up).
            if arena
                .as_deref_mut()
                .is_some_and(|arena| !arena.sweep_tap(pointer_id, entity, GestureArenaKind::Tap))
            {
                return;
            }
            if let Ok(callbacks) = callbacks.get(entity)
                && let Some(callback) = &callbacks.on_tap_up
            {
                callback(entity);
            }
            commands.trigger(GestureTapUp { entity, position });
        }
    }
}

/// Emits double-tap and secondary/tertiary-tap callbacks/events.
///
/// Bevy's multi-click counter (`PointerClick::count`) confirms a double tap
/// for the held single tap; the activation that follows for the same tap is
/// swallowed via `suppress_next_activate`. A press judged at press time as
/// not qualifying as the held tap's second tap (`double_tap_disqualified`)
/// never confirms here.
///
/// Secondary/tertiary clicks flush their deferred down first and stay
/// suppressed when their button travelled past the slop; they sweep-confirm
/// their button-keyed arena members first (WP-27-1/GEST-12).
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive click/arena state machine over the observer inputs (double-tap plus the button-keyed secondary/tertiary sweeps)"
)]
pub(super) fn on_gesture_pointer_click(
    click: On<PointerClick>,
    mut states: Query<&mut GestureState>,
    callbacks: Query<&GestureCallbacks>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    let entity = click.entity;
    let pointer_id = click.pointer.id;
    // A press cancelled by exceeding the touch slop lost the arena for this
    // whole gesture: its release click must not advance double-tap or
    // secondary-tap counters (and the following activation is suppressed
    // by `on_gesture_activate`).
    if states
        .get_mut(entity)
        .is_ok_and(|state| state.tap_cancelled)
    {
        return;
    }
    let Ok(callbacks) = callbacks.get(entity) else {
        return;
    };
    match click.button {
        PointerButton::Primary if click.count >= 2 => {
            let Ok(mut state) = states.get_mut(entity) else {
                if let Some(callback) = &callbacks.on_double_tap {
                    callback(entity);
                }
                commands.trigger(GestureDoubleTapped { entity });
                return;
            };
            if state.primary_pointer.is_some_and(|id| id != pointer_id)
                || state.double_tap_disqualified
            {
                return;
            }
            // Flush the second press's deferred down before the double tap.
            flush_primary_down(
                &mut state,
                callbacks,
                entity,
                &mut commands,
                arena.as_deref(),
            );
            let has_double_tap = callbacks.on_double_tap.is_some();
            if pending_tap_active(&state) {
                // Confirm the held tap: both single activations suppressed.
                state.suppress_next_activate = true;
                confirm_double_tap(
                    &mut state,
                    callbacks,
                    entity,
                    &mut commands,
                    arena.as_deref_mut(),
                );
            } else {
                // No held tap (synthetic click or no double-tap callback
                // hold): the click counter alone drives the double tap. The
                // following activation is swallowed exactly once, but only
                // when a double-tap callback actually held the first tap —
                // without one, each click still activates as a single tap.
                if has_double_tap {
                    state.suppress_next_activate = true;
                }
                emit_double_tap(
                    &mut state,
                    callbacks,
                    entity,
                    &mut commands,
                    arena.as_deref_mut(),
                );
            }
        }
        PointerButton::Secondary => {
            let Ok(mut state) = states.get_mut(entity) else {
                if let Some(callback) = &callbacks.on_secondary_tap {
                    callback(entity);
                }
                commands.trigger(GestureSecondaryTapped { entity });
                return;
            };
            if state.secondary.cancelled
                || state.secondary.pointer.is_some_and(|id| id != pointer_id)
            {
                return;
            }
            // Button-keyed sweep (WP-27-1/GEST-12): the click confirms
            // this surface's secondary member (a release that already
            // swept keeps its win via the accepter check; a lost sweep
            // suppresses the tap and marks the press cancelled).
            let kind = GestureArenaKind::SecondaryTap;
            let allowed = confirm_button_tap_sweep(
                arena.as_deref_mut(),
                pointer_id,
                entity,
                kind,
                &mut state.secondary,
            );
            if !allowed {
                return;
            }
            flush_secondary_down(
                &mut state.secondary,
                callbacks,
                entity,
                &mut commands,
                arena.as_deref(),
            );
            state.secondary_taps = state.secondary_taps.saturating_add(1);
            if let Some(callback) = &callbacks.on_secondary_tap {
                callback(entity);
            }
            commands.trigger(GestureSecondaryTapped { entity });
        }
        PointerButton::Middle => {
            let Ok(mut state) = states.get_mut(entity) else {
                if let Some(callback) = &callbacks.on_tertiary_tap {
                    callback(entity);
                }
                commands.trigger(GestureTertiaryTapped { entity });
                return;
            };
            if state.tertiary.cancelled || state.tertiary.pointer.is_some_and(|id| id != pointer_id)
            {
                return;
            }
            let kind = GestureArenaKind::TertiaryTap;
            let allowed = confirm_button_tap_sweep(
                arena.as_deref_mut(),
                pointer_id,
                entity,
                kind,
                &mut state.tertiary,
            );
            if !allowed {
                return;
            }
            flush_tertiary_down(
                &mut state.tertiary,
                callbacks,
                entity,
                &mut commands,
                arena.as_deref(),
            );
            state.tertiary_taps = state.tertiary_taps.saturating_add(1);
            if let Some(callback) = &callbacks.on_tertiary_tap {
                callback(entity);
            }
            commands.trigger(GestureTertiaryTapped { entity });
        }
        PointerButton::Primary => {}
    }
}

/// Resets gesture state and emits [`GestureTapCancelled`].
///
/// The cancel is routed by pointer id (a cancel for the secondary pointer
/// never touches the primary press) and the notification only fires when
/// the deferred tap-down was already sent — cancelling a still-pending
/// down is silent, like Flutter's `handleTapCancel`.
pub(super) fn on_gesture_pointer_cancel(
    cancel: On<PointerCancel>,
    mut states: Query<&mut GestureState>,
    mut ink_wells: Query<&mut InkWellInteraction>,
    callbacks: Query<&GestureCallbacks>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    let entity = cancel.entity;
    let pointer_id = cancel.pointer.id;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    if state.secondary.matches(pointer_id) && state.primary_pointer != Some(pointer_id) {
        if let Ok(callbacks) = callbacks.get(entity) {
            emit_secondary_cancel_if_down_sent(&state.secondary, callbacks, entity, &mut commands);
        }
        if let Some(arena) = arena.as_deref_mut() {
            arena.reject(pointer_id, entity, GestureArenaKind::SecondaryTap);
        }
        state.secondary.finish_cancel();
        return;
    }
    if state.tertiary.matches(pointer_id) && state.primary_pointer != Some(pointer_id) {
        if let Ok(callbacks) = callbacks.get(entity) {
            emit_tertiary_cancel_if_down_sent(&state.tertiary, callbacks, entity, &mut commands);
        }
        if let Some(arena) = arena.as_deref_mut() {
            arena.reject(pointer_id, entity, GestureArenaKind::TertiaryTap);
        }
        state.tertiary.finish_cancel();
        return;
    }
    if state.primary_pointer.is_some_and(|id| id != pointer_id) {
        return;
    }
    if let Ok(mut interaction) = ink_wells.get_mut(entity) {
        interaction.hovered = false;
        interaction.pressed = false;
    }
    // A press already cancelled by exceeding the touch slop emitted its
    // tap-cancel at that moment; a later `PointerCancel` for the same press
    // must not emit a second one.
    let already_cancelled = state.tap_cancelled;
    let down_sent = state.down_sent;
    state.tap_cancelled = true;
    state.hovered = false;
    state.pressed = false;
    state.long_press_armed = false;
    state.long_press_active = false;
    state.primary_pointer = None;
    state.pending_down_deadline_secs = None;
    state.candidate_second_tap = false;
    state.travel = 0.0;
    if let Some(arena) = arena.as_deref_mut() {
        arena.reject(pointer_id, entity, GestureArenaKind::Tap);
        arena.reject(pointer_id, entity, GestureArenaKind::LongPress);
    }
    if already_cancelled || !down_sent {
        return;
    }
    if let Ok(callbacks) = callbacks.get(entity)
        && let Some(callback) = &callbacks.on_tap_cancel
    {
        callback(entity);
    }
    commands.trigger(GestureTapCancelled { entity });
}

pub use super::gesture_pending::update_gesture_state_system;
