//! `Dismissible` drag observers and animation system.

use super::dismiss::{
    ConfirmDismissRequested, DISMISS_FLING_VELOCITY_SCALE, DismissDirection, DismissFlingKind,
    DismissRequested, DismissUpdateDetails, DismissibleBackground, DismissibleCallbacks,
    DismissibleContent, DismissibleDismissed, DismissiblePhase, DismissibleSecondaryBackground,
    DismissibleState, DragStartBehavior,
};
use super::gesture_core::{GestureConfig, GesturePointerKind};
use super::gesture_types::{gesture_clock, slops_for};
use super::pointer_space::PointerSpace;
use crate::core::self_and_ancestors;
use crate::input::VelocityTrackerKind;
use crate::layout::TickerGate;
use crate::motion::UiMotionConfig;
use crate::numeric::{move_towards, positive_or};
use crate::scroll::ScrollDragTracker;
use crate::scroll::cubic_bezier_ease;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Or, With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::picking::events::{PointerCancel, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::time::Time;
use bevy::ui::{ComputedNode, InlineDirection, Node, Val};

/// Maximum retained `(time_secs, position)` samples for the release
/// velocity estimate (Flutter's `VelocityTracker._historySize = 20`).
const MAX_DISMISS_SAMPLES: usize = 20;

/// Current surface-local clock reading in seconds (`0.0` headless) —
/// the `f32` half of the shared gesture clock.
fn now_secs(time: Option<&Time>) -> f32 {
    gesture_clock(time).1
}

/// Whether any ancestor-or-self `Node` declares an RTL layout direction
/// (the ambient-direction walk; Bevy nodes default to LTR, so RTL is the
/// sticky inherited signal, mirroring Flutter's `Directionality`).
/// `is_rtl_at` abstracts the node query (the stepper's disjoint-filtered
/// query vs. the observers' plain one).
fn ambient_rtl(
    entity: Entity,
    parents: &Query<&ChildOf>,
    is_rtl_at: impl Fn(Entity) -> bool,
) -> bool {
    self_and_ancestors(entity, parents).any(is_rtl_at)
}

/// Effective RTL for a row: the explicit per-row override or the ambient
/// layout direction at/above `entity`.
fn resolve_rtl(
    explicit: bool,
    entity: Entity,
    parents: &Query<&ChildOf>,
    nodes: &Query<&Node>,
) -> bool {
    explicit
        || ambient_rtl(entity, parents, |candidate| {
            nodes
                .get(candidate)
                .is_ok_and(|node| node.direction == InlineDirection::Rtl)
        })
}

/// Appends a velocity-tracker sample, keeping the newest
/// [`MAX_DISMISS_SAMPLES`].
fn push_sample(state: &mut DismissibleState, now: f32, position: Vec2) {
    state.samples.push((now, position));
    while state.samples.len() > MAX_DISMISS_SAMPLES {
        state.samples.remove(0);
    }
}

/// Starts a dismiss drag.
///
/// Exported so hosts that spawn their surface imperatively (instead of
/// through [`Dismissible`](super::dismiss::Dismissible)) can attach the
/// same runtime the builder installs: insert a [`DismissibleState`], then
/// observe the four `on_dismissible_*` functions on the surface entity.
/// The stepper still advances movement/resize and fires
/// [`DismissibleDismissed`].
pub fn on_dismissible_drag_start(
    start: On<PointerDragStart>,
    time: Option<Res<Time>>,
    parents: Query<&ChildOf>,
    nodes: Query<&Node>,
    mut states: Query<&mut DismissibleState>,
    competition: crate::scroll::DragCompetition<'_, '_>,
    nested_roots: Query<(), With<ScrollDragTracker>>,
    space: PointerSpace,
) {
    if start.button != PointerButton::Primary {
        return;
    }
    let Ok(mut state) = states.get_mut(start.entity) else {
        return;
    };
    if state.direction == DismissDirection::None
        || matches!(
            state.phase,
            DismissiblePhase::AwaitingConfirmation
                | DismissiblePhase::Resizing
                | DismissiblePhase::Dismissed
        )
    {
        return;
    }
    // A second pointer must not reset a drag another pointer is driving.
    // The same pointer restarting is the lost-`PointerDragEnd` case and
    // does reset, mirroring the scroll view's drag-start observer.
    if matches!(
        state.phase,
        DismissiblePhase::PendingDrag | DismissiblePhase::Dragging
    ) && state
        .drag_pointer_id
        .is_some_and(|id| id != start.pointer.id)
    {
        return;
    }
    // Enter the pending sub-state, not `Dragging`: Bevy fires the drag
    // start on the first move, but Flutter's dismiss recognizer only
    // accepts after the hit slop — until then no offset applies and a
    // perpendicular drag can still be rejected (see `on_dismissible_drag`).
    state.phase = DismissiblePhase::PendingDrag;
    state.drag_pointer_id = Some(start.pointer.id);
    state.offset = Vec2::ZERO;
    state.target_offset = Vec2::ZERO;
    state.drag_distance = Vec2::ZERO;
    state.drag_accept_offset = Vec2::ZERO;
    state.dismissed_direction = None;
    state.reached = false;
    state.pending_direction = None;
    state.resolved_rtl = resolve_rtl(state.rtl, start.entity, &parents, &nodes);
    // #390: decide once per drag whether anything on the hit→row
    // path competes (a tappable child, an enclosing scroll view, a
    // nested dismissible's own observers). Uncontested rows follow
    // the finger from the first sample; contested rows drop all
    // pending travel at acceptance, like Flutter's start behaviour.
    state.uncontested = competition.is_uncontested(
        start.original_event_target(),
        start.entity,
        start.pointer.id,
        &parents,
        &nested_roots,
    );
    state.samples.clear();
    push_sample(
        &mut state,
        now_secs(time.as_deref()),
        space.to_dp(start.pointer.position),
    );
    state.release_velocity = Vec2::ZERO;
    state.settle_velocity_px_per_s = 0.0;
    state.confirmed_dismissal = false;
}

/// Tracks the drag offset and reports progress.
///
/// Pending first: while [`DismissiblePhase::PendingDrag`], travel is only
/// accumulated. A perpendicular-dominant drag past the kind-aware hit
/// slop is rejected back to `Idle` *before* entering `Dragging` (the
/// enclosing perpendicular recognizer owns it); travel along the row's
/// own axis then accepts. Contested `start` drags debit all pending
/// travel at acceptance (#390, Flutter's `DragStartBehavior.start`:
/// only post-acceptance increments move the row); uncontested drags
/// accept on the first nonzero axis travel and debit nothing, and
/// `DragStartBehavior::Down` replays the full pending travel. A
/// hand-seeded `Dragging` state (no pending phase, no accept offset)
/// keeps the legacy full-distance behaviour.
pub fn on_dismissible_drag(
    drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    parents: Query<&ChildOf>,
    nodes: Query<&Node>,
    mut states: Query<&mut DismissibleState>,
    callbacks: Query<&DismissibleCallbacks>,
    space: PointerSpace,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    let entity = drag.entity;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    if !matches!(
        state.phase,
        DismissiblePhase::PendingDrag | DismissiblePhase::Dragging
    ) {
        return;
    }
    // Only the pointer that started this drag may drive it; a hand-seeded
    // state (`drag_pointer_id: None`) adopts the first drag's pointer.
    match state.drag_pointer_id {
        Some(id) if id != drag.pointer.id => return,
        None => state.drag_pointer_id = Some(drag.pointer.id),
        _ => {}
    }
    let rtl = resolve_rtl(state.rtl, entity, &parents, &nodes);
    state.resolved_rtl = rtl;
    let distance = space.to_dp(drag.distance);
    push_sample(
        &mut state,
        now_secs(time.as_deref()),
        space.to_dp(drag.pointer.position),
    );
    let kind = GesturePointerKind::from_pointer_id(drag.pointer.id);
    let hit_slop = slops_for(config.as_deref(), kind).hit;
    state.drag_distance = distance;
    if state.phase == DismissiblePhase::PendingDrag {
        let constrained = state.direction.constrain_for(distance, rtl);
        // Axis competition with the enclosing scroll view (Flutter's
        // gesture arena): a drag that travelled past the hit slop on the
        // perpendicular axis — with less progress along this row's axis —
        // belongs to the perpendicular recognizer (e.g. the vertical
        // scroll view around a horizontal row), so reject it before
        // entering `Dragging`.
        if state.direction.is_horizontal() || state.direction.is_vertical() {
            let perpendicular = if state.direction.is_horizontal() {
                distance.y.abs()
            } else {
                distance.x.abs()
            };
            if perpendicular > hit_slop && perpendicular > constrained.length() {
                state.phase = DismissiblePhase::Idle;
                state.drag_pointer_id = None;
                state.drag_distance = Vec2::ZERO;
                state.drag_accept_offset = Vec2::ZERO;
                state.reached = false;
                return;
            }
        }
        let accepts = if state.uncontested {
            constrained.length() > 0.0
        } else {
            constrained.length() > hit_slop
        };
        if !accepts {
            // Still pending: no offset, no update callback yet.
            return;
        }
        // Accept: contested `start` drags debit all pending travel so
        // the first applied offset is zero and only later increments
        // move the row (#390); uncontested drags and
        // `dragStartBehavior: down` replay the full pending travel
        // from the down position (Flutter
        // `gestures/recognizer.dart:48`, `widgets/dismissible.dart:686`).
        state.drag_accept_offset =
            if state.drag_start_behavior == DragStartBehavior::Down || state.uncontested {
                Vec2::ZERO
            } else {
                constrained
            };
        state.phase = DismissiblePhase::Dragging;
    }
    // Once accepted the drag stays locked to its axis (`constrain_for`
    // drops the perpendicular component); the offset is the constrained
    // travel minus the debited slop vector.
    state.offset = state
        .direction
        .constrain_for(distance - state.drag_accept_offset, rtl);
    let progress = state.progress();
    let direction = state.active_direction();
    let previous_reached = state.reached;
    // Strictly greater, like Flutter's `_dismissThresholdReached =
    // _moveController.value > _dismissThreshold`
    // (`widgets/dismissible.dart:445`): exactly at the threshold does
    // not count as reached.
    let reached = progress > state.threshold_for(direction);
    state.reached = reached;
    if let Ok(callbacks) = callbacks.get(entity)
        && let Some(callback) = &callbacks.on_update
    {
        callback(
            entity,
            DismissUpdateDetails {
                direction,
                progress,
                reached,
                previous_reached,
            },
        );
    }
}

/// Decides between dismissing and settling back on release.
///
/// The decision is purely ballistic (fling classification plus the
/// strict `progress > threshold` rule, Flutter
/// `widgets/dismissible.dart:500-537`): `confirmDismiss` is *not*
/// consulted here — Flutter awaits it only once the move animation
/// completes at the dismissal offset, and this runtime's stepper does
/// the same.
pub fn on_dismissible_drag_end(
    end: On<PointerDragEnd>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    parents: Query<&ChildOf>,
    nodes: Query<&Node>,
    mut states: Query<&mut DismissibleState>,
    space: PointerSpace,
) {
    if end.button != PointerButton::Primary {
        return;
    }
    let entity = end.entity;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    if !matches!(
        state.phase,
        DismissiblePhase::PendingDrag | DismissiblePhase::Dragging
    ) {
        return;
    }
    // A drag-end from another pointer must not settle (or dismiss) a drag
    // it did not drive.
    if state.drag_pointer_id.is_some_and(|id| id != end.pointer.id) {
        return;
    }
    if state.phase == DismissiblePhase::PendingDrag {
        // Released before the slop ever broke: no drag to settle, no
        // confirmation to ask for — straight back to idle.
        state.phase = DismissiblePhase::Idle;
        state.drag_pointer_id = None;
        state.drag_distance = Vec2::ZERO;
        state.drag_accept_offset = Vec2::ZERO;
        state.offset = Vec2::ZERO;
        state.reached = false;
        state.samples.clear();
        state.release_velocity = Vec2::ZERO;
        state.settle_velocity_px_per_s = 0.0;
        state.confirmed_dismissal = false;
        return;
    }
    state.drag_pointer_id = None;
    state.drag_accept_offset = Vec2::ZERO;
    state.resolved_rtl = resolve_rtl(state.rtl, entity, &parents, &nodes);
    // Release velocity from the shared tracker over the drag samples
    // (Flutter's `DragEndDetails.velocity`, `widgets/dismissible.dart:509-511`).
    let now = now_secs(time.as_deref());
    let position = space.to_dp(end.pointer.position);
    if state
        .samples
        .last()
        .is_none_or(|&(_, last_position)| last_position != position)
    {
        push_sample(&mut state, now, position);
    }
    let tracker_kind = config
        .as_deref()
        .map_or(VelocityTrackerKind::LeastSquares, |config| {
            config.velocity_tracker_kind
        });
    let release_velocity =
        crate::scroll::estimate_velocity_with_kind(&state.samples, now, tracker_kind).velocity;
    state.release_velocity = release_velocity;
    let direction = state.active_direction();
    let threshold = state.threshold_for(direction);
    let horizontal = state.direction.is_horizontal();
    let (main_velocity, main_extent) = if horizontal {
        (release_velocity.x, state.extent.x)
    } else {
        (release_velocity.y, state.extent.y)
    };
    let fling_speed = main_velocity.abs() * DISMISS_FLING_VELOCITY_SCALE * main_extent;
    // Forward fling dismisses past any threshold below 1.0; at
    // `threshold >= 1.0` even a fling reverses (Flutter
    // `widgets/dismissible.dart:513-526,549-552`). Reverse fling and a
    // sub-threshold release settle back; the plain threshold rule is
    // strict (`value > threshold`, `:530`).
    let fling = state.describe_fling(release_velocity);
    let dismiss = match fling {
        DismissFlingKind::Forward => threshold < 1.0,
        DismissFlingKind::Reverse => false,
        DismissFlingKind::None => state.progress() > threshold,
    };
    state.settle_velocity_px_per_s = match fling {
        DismissFlingKind::Forward if dismiss => fling_speed,
        DismissFlingKind::Reverse => fling_speed,
        _ => 0.0,
    };
    state.target_offset = if dismiss {
        state.dismissed_direction = Some(direction);
        state.dismissal_offset(direction)
    } else {
        state.dismissed_direction = None;
        Vec2::ZERO
    };
    state.phase = DismissiblePhase::Settling;
}

/// Cancels a drag and settles back.
pub fn on_dismissible_cancel(cancel: On<PointerCancel>, mut states: Query<&mut DismissibleState>) {
    let Ok(mut state) = states.get_mut(cancel.entity) else {
        return;
    };
    if !matches!(
        state.phase,
        DismissiblePhase::PendingDrag
            | DismissiblePhase::Dragging
            | DismissiblePhase::AwaitingConfirmation
    ) {
        return;
    }
    // A cancel from another pointer must not abort this pointer's drag.
    // (In `AwaitingConfirmation` the drag already ended and the pointer
    // id was cleared, so every cancel passes here, as before.)
    if matches!(
        state.phase,
        DismissiblePhase::PendingDrag | DismissiblePhase::Dragging
    ) && state
        .drag_pointer_id
        .is_some_and(|id| id != cancel.pointer.id)
    {
        return;
    }
    let was_pending = state.phase == DismissiblePhase::PendingDrag;
    state.drag_pointer_id = None;
    state.pending_direction = None;
    state.drag_accept_offset = Vec2::ZERO;
    state.samples.clear();
    state.release_velocity = Vec2::ZERO;
    state.settle_velocity_px_per_s = 0.0;
    state.confirmed_dismissal = false;
    if was_pending {
        // Never accepted: nothing was applied, nothing to settle.
        state.phase = DismissiblePhase::Idle;
        state.drag_distance = Vec2::ZERO;
        state.offset = Vec2::ZERO;
        state.reached = false;
        return;
    }
    state.target_offset = Vec2::ZERO;
    state.dismissed_direction = None;
    state.phase = DismissiblePhase::Settling;
}

/// Height factor of the dismissible resize animation at linear progress
/// `progress` in `0.0..=1.0` (Flutter `dismissible.dart:18,592-594`).
///
/// Flutter drives a linear `AnimationController` through
/// `Interval(0.4, 1.0, curve: Curves.ease)` and tweens `1.0 -> 0.0`, so the
/// row keeps its full height for the first 40 % of the resize, then
/// collapses along `Curves.ease` = cubic-bezier(`0.25`, `0.1`, `0.25`, `1.0`)
/// over the remaining 60 %. Non-finite progress maps to `0.0` (full height).
#[must_use]
pub fn dismissible_resize_height_factor(progress: f32) -> f32 {
    if !progress.is_finite() || progress <= 0.4 {
        return 1.0;
    }
    if progress >= 1.0 {
        return 0.0;
    }
    let inner = (progress - 0.4) / 0.6;
    1.0 - cubic_bezier_ease(0.25, 0.1, 0.25, 1.0, inner)
}

/// Outcome of consulting `confirmDismiss` once the move animation has
/// completed (Flutter `_confirmStartResizeAnimation`,
/// `widgets/dismissible.dart:563-574`).
enum ConfirmOutcome {
    /// Dismiss: start the resize.
    Accepted,
    /// Veto: settle the row back.
    Vetoed,
    /// Deferred: park in `AwaitingConfirmation` until
    /// [`DismissibleState::resolve_confirm_dismiss`] is called.
    Deferred,
}

/// Consults the deferred callback first, then the synchronous one (the
/// pre-WP-14 precedence), defaulting to acceptance without callbacks.
fn consult_confirm(
    callbacks: Option<&DismissibleCallbacks>,
    entity: Entity,
    direction: DismissDirection,
) -> ConfirmOutcome {
    let Some(callbacks) = callbacks else {
        return ConfirmOutcome::Accepted;
    };
    if let Some(deferred) = &callbacks.confirm_dismiss_deferred {
        return match deferred(entity, direction) {
            Some(true) => ConfirmOutcome::Accepted,
            Some(false) => ConfirmOutcome::Vetoed,
            None => ConfirmOutcome::Deferred,
        };
    }
    if let Some(confirm) = &callbacks.confirm_dismiss {
        return if confirm(entity, direction) {
            ConfirmOutcome::Accepted
        } else {
            ConfirmOutcome::Vetoed
        };
    }
    ConfirmOutcome::Accepted
}

/// Fires the completion signals of a dismissal: the `on_dismissed`
/// callback, [`DismissibleDismissed`], and [`DismissRequested`] (the
/// host-removal obligation). The row itself is never hidden here.
fn complete_dismissal(
    entity: Entity,
    direction: DismissDirection,
    callbacks: Option<&DismissibleCallbacks>,
    commands: &mut Commands,
) {
    if let Some(callbacks) = callbacks
        && let Some(callback) = &callbacks.on_dismissed
    {
        callback(entity, direction);
    }
    commands.trigger(DismissibleDismissed { entity, direction });
    commands.trigger(DismissRequested { entity, direction });
}

/// One `Settling` step of [`step_dismissibles_system`]: moves the
/// offset toward `target_offset` and, on arrival, either returns to
/// idle or consults `confirmDismiss` at the dismissal offset
/// (Flutter `_handleMoveCompleted`, `widgets/dismissible.dart:548-561`).
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive settling step over the row state, node, callbacks, and timing inputs"
)]
fn step_dismissible_settling(
    state: &mut DismissibleState,
    node: &mut Node,
    callbacks: Option<&DismissibleCallbacks>,
    entity: Entity,
    dt: f32,
    reduced_motion: bool,
    offset_root: bool,
    commands: &mut Commands,
) {
    let main_extent = if state.direction.is_horizontal() {
        state.extent.x
    } else {
        state.extent.y
    };
    let duration = state.movement_duration_ms / 1_000.0;
    let fling_speed = state.settle_velocity_px_per_s;
    if reduced_motion || main_extent <= 0.0 || (duration <= 0.0 && fling_speed <= 0.0) {
        state.offset = state.target_offset;
    } else {
        let px_per_sec = if fling_speed > 0.0 {
            fling_speed
        } else {
            main_extent / duration
        };
        let step = px_per_sec * dt;
        state.offset.x = move_towards(state.offset.x, state.target_offset.x, step);
        state.offset.y = move_towards(state.offset.y, state.target_offset.y, step);
    }
    state.owns_offsets = true;
    if offset_root {
        node.left = Val::Px(state.offset.x);
        node.top = Val::Px(state.offset.y);
    }
    let settled = (state.offset - state.target_offset).length() < 0.5;
    if settled {
        state.offset = state.target_offset;
        if state.target_offset == Vec2::ZERO {
            state.phase = DismissiblePhase::Idle;
            state.owns_offsets = false;
            state.reached = false;
            state.settle_velocity_px_per_s = 0.0;
            state.confirmed_dismissal = false;
            if offset_root {
                node.left = Val::Auto;
                node.top = Val::Auto;
            }
        } else {
            let direction = state
                .dismissed_direction
                .unwrap_or_else(|| state.active_direction());
            // The move animation completed towards dismissal:
            // only now is `confirmDismiss` consulted (Flutter
            // `_handleMoveCompleted`, `widgets/dismissible.dart:548-561`).
            let outcome = if state.confirmed_dismissal {
                ConfirmOutcome::Accepted
            } else if state.threshold_for(direction) >= 1.0 {
                // A threshold of 1.0+ can never dismiss, even
                // via fling (`widgets/dismissible.dart:549-552`).
                ConfirmOutcome::Vetoed
            } else {
                consult_confirm(callbacks, entity, direction)
            };
            match outcome {
                ConfirmOutcome::Accepted => {
                    state.settle_velocity_px_per_s = 0.0;
                    state.resize_start_height = state.extent.y;
                    state.resize_start_width = state.extent.x;
                    state.resize_progress = 1.0;
                    state.resize_elapsed_secs = 0.0;
                    let resize_duration = state.resize_duration_ms / 1_000.0;
                    let collapse_extent = if direction.is_vertical() {
                        state.resize_start_width
                    } else {
                        state.resize_start_height
                    };
                    if reduced_motion
                        || !resize_duration.is_finite()
                        || resize_duration <= 0.0
                        || collapse_extent <= 0.0
                    {
                        // Flutter's `resizeDuration: null`:
                        // `onDismissed` fires right after the
                        // movement animation, and the host
                        // removes the row (no self-hiding here).
                        state.resize_progress = 0.0;
                        state.phase = DismissiblePhase::Dismissed;
                        complete_dismissal(entity, direction, callbacks, commands);
                    } else {
                        // The resize runs first; `onResize` fires
                        // while it progresses and `onDismissed`
                        // only once it completes (Flutter
                        // `_handleResizeProgressChanged`).
                        state.phase = DismissiblePhase::Resizing;
                    }
                }
                ConfirmOutcome::Vetoed => {
                    state.dismissed_direction = None;
                    state.target_offset = Vec2::ZERO;
                    state.settle_velocity_px_per_s = 0.0;
                    state.confirmed_dismissal = false;
                }
                ConfirmOutcome::Deferred => {
                    state.pending_direction = Some(direction);
                    state.phase = DismissiblePhase::AwaitingConfirmation;
                    commands.trigger(ConfirmDismissRequested { entity, direction });
                }
            }
        }
    }
}

/// One `Resizing` step of [`step_dismissibles_system`]: collapses the
/// axis perpendicular to the dismiss direction (`SizeTransition`
/// axis, `widgets/dismissible.dart:639`), firing `onResize` while it
/// progresses and the completion signals at the end.
fn step_dismissible_resizing(
    state: &mut DismissibleState,
    node: &mut Node,
    callbacks: Option<&DismissibleCallbacks>,
    entity: Entity,
    dt: f32,
    reduced_motion: bool,
    commands: &mut Commands,
) {
    let direction = state
        .dismissed_direction
        .unwrap_or_else(|| state.active_direction());
    let vertical = direction.is_vertical();
    let start_extent = if vertical {
        state.resize_start_width
    } else {
        state.resize_start_height
    };
    let duration = state.resize_duration_ms / 1_000.0;
    let instant = reduced_motion || !duration.is_finite() || duration <= 0.0 || start_extent <= 0.0;
    if instant {
        state.resize_progress = 0.0;
    } else {
        if dt.is_finite() && dt > 0.0 {
            state.resize_elapsed_secs += dt;
        }
        let linear = (state.resize_elapsed_secs / duration).clamp(0.0, 1.0);
        state.resize_progress = dismissible_resize_height_factor(linear);
    }
    let complete = instant || state.resize_elapsed_secs >= duration;
    let collapsed = if complete {
        0.0
    } else {
        start_extent * state.resize_progress
    };
    if vertical {
        node.width = Val::Px(collapsed);
    } else {
        node.height = Val::Px(collapsed);
    }
    if complete {
        state.phase = DismissiblePhase::Dismissed;
        state.resize_progress = 0.0;
        complete_dismissal(entity, direction, callbacks, commands);
    } else if dt.is_finite() && dt > 0.0 {
        // Flutter calls `onResize` on every resize progress
        // change that has not completed yet.
        if let Some(callbacks) = callbacks
            && let Some(callback) = &callbacks.on_resize
        {
            callback(entity, direction);
        }
    }
}

/// Advances dismissible movement and resize animations.
///
/// Register through [`crate::input::AppInteractionUiExt::register_interaction_primitives`]
/// (which also registers [`sync_dismissible_slots_system`] after this
/// system). Respects [`UiMotionConfig::reduced_motion`](crate::motion::UiMotionConfig) by
/// snapping to the final state instead of animating. Movement advances
/// as a controller fraction: the default speed is `extent / duration`
/// (a linear fraction over `movementDuration`, Flutter
/// `_moveController`, `widgets/dismissible.dart:309-313`), and a fling
/// release overrides it with the fraction-per-second speed
/// (`|velocity| / 300` fractions/sec, `:521,526`).
///
/// `TickerMode` gate (WP-27-3/C-L16, ANIM-15): settling/resizing
/// rows under a disabled gate accrue their clocks without node
/// writes or callbacks and jump on re-enable; dragging (pointer-
/// driven) is unaffected. See the inline note in the loop.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive per-phase dismiss animation state machine over a single query"
)]
pub fn step_dismissibles_system(
    time: Option<Res<Time>>,
    motion: Option<Res<UiMotionConfig>>,
    parents: Query<&ChildOf>,
    // Disjoint from the dismissibles query (`&mut Node` there): ancestors
    // do not carry `DismissibleState`; the row's own direction is read
    // from the tuple's `Node` instead.
    layout_nodes: Query<&Node, Without<DismissibleState>>,
    mut dismissibles: Query<(
        Entity,
        &mut DismissibleState,
        Option<&DismissibleCallbacks>,
        &mut Node,
        Option<&ComputedNode>,
    )>,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let dt = time.as_ref().map_or_default(|time| time.delta_secs());
    let reduced_motion = motion.as_ref().is_some_and(|motion| motion.reduced_motion);
    for (entity, mut state, callbacks, mut node, computed) in &mut dismissibles {
        if let Some(computed) = computed {
            let inverse = computed.inverse_scale_factor;
            let inverse = positive_or(inverse, 1.0);
            state.extent = computed.size() * inverse;
        }
        // RTL resolution only in active phases: the ancestor walk is
        // wasted on idle/awaiting/dismissed rows every frame. A
        // hand-seeded state carrying a non-zero offset outside those
        // phases still resolves (its `is_rtl()` getter reads
        // `resolved_rtl`, so skipping it would freeze a stale `false`).
        let rtl_active = matches!(
            state.phase,
            DismissiblePhase::PendingDrag
                | DismissiblePhase::Dragging
                | DismissiblePhase::Settling
                | DismissiblePhase::Resizing
        ) || state.offset != Vec2::ZERO;
        if rtl_active {
            state.resolved_rtl = state.rtl
                || node.direction == InlineDirection::Rtl
                || ambient_rtl(entity, &parents, |candidate| {
                    layout_nodes
                        .get(candidate)
                        .is_ok_and(|node| node.direction == InlineDirection::Rtl)
                });
        }
        // Slot-bearing rows slide their content wrapper instead of the
        // root (Flutter's `SlideTransition` child); the slot sync system
        // mirrors the offset onto the wrapper.
        let offset_root = state.content.is_none();

        // `TickerMode` gate (WP-27-3/C-L16, ANIM-15): settling and
        // resizing are ticker-driven, so under a disabled gate
        // their clocks keep accruing (settle seconds bundle into
        // `muted_elapsed_secs`; resize seconds advance
        // `resize_elapsed_secs` directly) while node writes,
        // callbacks, and completion events stay suppressed — the
        // resume step jumps to the wall-clock offset/collapse.
        // Dragging is pointer-driven, not ticker-driven, so it
        // keeps writing the drag offset while gated, like
        // Flutter.
        let gated = !ticker_gate.allows(entity);
        if state.phase != DismissiblePhase::Settling {
            state.muted_elapsed_secs = 0.0;
        }
        match state.phase {
            DismissiblePhase::Dragging => {
                state.owns_offsets = true;
                if offset_root {
                    node.left = Val::Px(state.offset.x);
                    node.top = Val::Px(state.offset.y);
                }
            }
            DismissiblePhase::Settling => {
                if gated {
                    if dt.is_finite() && dt > 0.0 {
                        state.muted_elapsed_secs += dt;
                    }
                } else {
                    let accrued = std::mem::take(&mut state.muted_elapsed_secs);
                    let effective_dt = if dt.is_finite() && dt > 0.0 {
                        dt + accrued
                    } else {
                        accrued
                    };
                    step_dismissible_settling(
                        &mut state,
                        &mut node,
                        callbacks,
                        entity,
                        effective_dt,
                        reduced_motion,
                        offset_root,
                        &mut commands,
                    );
                }
            }
            DismissiblePhase::Resizing => {
                if gated {
                    if dt.is_finite() && dt > 0.0 {
                        state.resize_elapsed_secs += dt;
                    }
                } else {
                    step_dismissible_resizing(
                        &mut state,
                        &mut node,
                        callbacks,
                        entity,
                        dt,
                        reduced_motion,
                        &mut commands,
                    );
                }
            }
            DismissiblePhase::Idle
            | DismissiblePhase::PendingDrag
            | DismissiblePhase::AwaitingConfirmation
            | DismissiblePhase::Dismissed => {}
        }
    }
}

/// Syncs the leave-behind presentation of slot-bearing
/// [`Dismissible`](super::dismiss::Dismissible) rows.
///
/// Background-slot visibility per drag direction, the content wrapper's
/// slide offset, and hiding the content while the resize runs (Flutter
/// shows only the background during the resize,
/// `widgets/dismissible.dart:621-645`). Register after
/// [`step_dismissibles_system`] (the interaction primitives registration
/// chains the two).
pub fn sync_dismissible_slots_system(
    mut slots: Query<
        (
            Entity,
            &ChildOf,
            Option<&DismissibleBackground>,
            Option<&DismissibleSecondaryBackground>,
            Option<&DismissibleContent>,
            &mut Node,
            Option<&mut Visibility>,
        ),
        Or<(
            With<DismissibleBackground>,
            With<DismissibleSecondaryBackground>,
            With<DismissibleContent>,
        )>,
    >,
    states: Query<&DismissibleState>,
    mut commands: Commands,
) {
    for (entity, child_of, _background, secondary, content, mut node, visibility) in &mut slots {
        let Ok(state) = states.get(child_of.parent()) else {
            continue;
        };
        let visible = if content.is_some() {
            let left = if state.owns_offsets {
                Val::Px(state.offset.x)
            } else {
                Val::Auto
            };
            let top = if state.owns_offsets {
                Val::Px(state.offset.y)
            } else {
                Val::Auto
            };
            if node.left != left {
                node.left = left;
            }
            if node.top != top {
                node.top = top;
            }
            !matches!(
                state.phase,
                DismissiblePhase::Resizing | DismissiblePhase::Dismissed
            )
        } else {
            // Absolute-fill fixup (idempotent; normally applied at spawn):
            // the slot fills the row behind the sliding content.
            if node.position_type != bevy::ui::PositionType::Absolute
                || node.width != Val::Percent(100.0)
                || node.height != Val::Percent(100.0)
            {
                node.position_type = bevy::ui::PositionType::Absolute;
                node.left = Val::Px(0.0);
                node.top = Val::Px(0.0);
                node.right = Val::Auto;
                node.bottom = Val::Auto;
                node.width = Val::Percent(100.0);
                node.height = Val::Percent(100.0);
                node.margin = bevy::ui::UiRect::ZERO;
            }
            // The chosen slot is exposed only while the row is displaced
            // (Flutter `if (!_moveAnimation.isDismissed)`,
            // `widgets/dismissible.dart:656`); the secondary slot wins
            // for `endToStart`/`up` travel (`:614-619`).
            let moving = state.offset != Vec2::ZERO;
            moving && (secondary.is_some() == state.shows_secondary_background())
        };
        let desired = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        match visibility {
            Some(mut visibility) => {
                if *visibility != desired {
                    *visibility = desired;
                }
            }
            None => {
                commands.entity(entity).insert(desired);
            }
        }
    }
}
