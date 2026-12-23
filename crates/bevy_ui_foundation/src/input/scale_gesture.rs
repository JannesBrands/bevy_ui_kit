//! Multi-pointer scale (pinch) recognizer for
//! [`GestureDetector`]/[`InkWell`] surfaces (G-03).
//!
//! Like Flutter's `ScaleGestureRecognizer` (`gestures/scale.dart`), the
//! recognizer tracks every pressed pointer on the surface, derives the
//! focal point (average of positions), span (average deviation from the
//! focal point) and rotation (line between the first two pointers).
//!
//! It accepts when the span delta passes the kind-aware scale slop, the
//! focal point travels past the pan slop, or the span ratio leaves the
//! `1.05` band (`scale.dart:740-755`).
//!
//! A single moving pointer therefore also accepts — as a pure pan with
//! scale `1.0`, exactly like Flutter.
//!
//! Configuration changes (a pointer joining or leaving) *rebase* the
//! initial focal/span/line to the current values; if the gesture had
//! started, `onScaleEnd` fires from that reconfigure step and the next
//! move reports a fresh `onScaleStart` (Flutter's `_reconfigure`,
//! `scale.dart:692-735`).
//!
//! A recognizer exists only when at least one scale callback is
//! registered, mirroring Flutter's recognizer construction rule.
//!
//! Position updates arrive through Bevy's `PointerDrag` channel, which
//! the picking backend routes to the press origin even outside the
//! surface bounds (where `PointerMove` would stop reaching it).

use super::gesture_arena::{
    ArenaMode, GestureArenaKind, GestureArenaState, arena_mode_or_default, join_scale_member,
};
use super::gesture_core::GestureCallbacks;
use super::gesture_types::{
    GestureConfig, GesturePointerKind, GestureScaleEnded, GestureScaleStarted, GestureScaleUpdated,
    ScaleEndDetails, ScaleStartDetails, ScaleUpdateDetails, gesture_clock, slops_for,
};
use super::gesture_velocity::GestureVelocityHistory;
use super::pointer_space::SurfaceGeometry;
use crate::core::{MAX_ANCESTOR_WALK, hierarchy_depth};
use crate::numeric::usize_to_f32;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::events::{PointerCancel, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::time::Time;

/// One tracked pointer of a scale gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScalePointer {
    /// Bevy pointer id.
    id: PointerId,
    /// Latest known global/screen position.
    position: Vec2,
    /// Retained 20-sample pointer history for the least-squares
    /// release velocity (Flutter `_velocityTrackers`, INT-02).
    history: GestureVelocityHistory,
    /// Least-squares velocity at the latest sample, logical px/s.
    velocity: Vec2,
}

/// Scale recognizer tracking state for one gesture surface.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ScaleGestureState {
    /// Tracked pointers in press order (the rotation line uses the first
    /// two).
    pointers: Vec<ScalePointer>,
    /// Whether the recognizer accepted (arena win) for the current run.
    pub accepted: bool,
    /// Whether start/update reporting is active for the current run.
    pub started: bool,
    /// Most recently computed span ratio (`1.0` before acceptance).
    pub scale: f32,
    /// Device kind of the first tracked pointer.
    pub first_kind: GesturePointerKind,
    /// Focal point at the last rebase, the acceptance baseline.
    initial_focal: Vec2,
    /// Average span at the last rebase, the scale-ratio denominator.
    initial_span: f32,
    /// Horizontal span at the last rebase.
    initial_horizontal_span: f32,
    /// Vertical span at the last rebase.
    initial_vertical_span: f32,
    /// First-two-pointer line at the last rebase, when two pointers were tracked.
    initial_line: Option<(Vec2, Vec2)>,
    /// Focal point of the previous drag sample, used for the focal delta.
    previous_focal: Vec2,
    /// Retained scale-factor samples `(time, (scale, 0))` for the
    /// Flutter `_scaleVelocityTracker` LSQ estimate (INT-02).
    scale_velocity_samples: GestureVelocityHistory,
    /// Latest least-squares scale velocity, or `-1.0` before any sample.
    last_scale_velocity: f32,
}

impl Default for ScaleGestureState {
    fn default() -> Self {
        Self {
            pointers: Vec::new(),
            accepted: false,
            started: false,
            scale: 1.0,
            first_kind: GesturePointerKind::Unknown,
            initial_focal: Vec2::ZERO,
            initial_span: 0.0,
            initial_horizontal_span: 0.0,
            initial_vertical_span: 0.0,
            initial_line: None,
            previous_focal: Vec2::ZERO,
            scale_velocity_samples: GestureVelocityHistory::new(),
            last_scale_velocity: -1.0,
        }
    }
}

impl ScaleGestureState {
    /// Number of pointers currently tracked.
    #[must_use]
    pub fn pointer_count(&self) -> u32 {
        u32::try_from(self.pointers.len()).unwrap_or(u32::MAX)
    }

    /// Whether a scale run has started (start/update reporting active).
    #[must_use]
    pub const fn is_started(&self) -> bool {
        self.started
    }

    /// Resets all tracking (last pointer lifted/cancelled).
    fn clear(&mut self) {
        self.pointers.clear();
        self.accepted = false;
        self.started = false;
        self.scale = 1.0;
        self.first_kind = GesturePointerKind::Unknown;
        self.initial_focal = Vec2::ZERO;
        self.initial_span = 0.0;
        self.initial_horizontal_span = 0.0;
        self.initial_vertical_span = 0.0;
        self.initial_line = None;
        self.previous_focal = Vec2::ZERO;
        self.scale_velocity_samples.clear();
        self.last_scale_velocity = -1.0;
    }
}

/// Whether the scale recognizer is active (any scale callback registered).
pub(super) fn scale_family_active(callbacks: Option<&GestureCallbacks>) -> bool {
    callbacks.is_some_and(|callbacks| {
        callbacks.on_scale_start.is_some()
            || callbacks.on_scale_update.is_some()
            || callbacks.on_scale_end.is_some()
    })
}

/// Focal point and spans of `pointers`, computed exactly like Flutter's
/// `_update` (`gestures/scale.dart:600-675`): focal = average position,
/// span = average deviation distance, horizontal/vertical spans =
/// average absolute per-axis deviations.
fn focal_and_spans(pointers: &[ScalePointer]) -> (Vec2, f32, f32, f32) {
    if pointers.is_empty() {
        return (Vec2::ZERO, 0.0, 0.0, 0.0);
    }
    let mut focal = Vec2::ZERO;
    for pointer in pointers {
        focal += pointer.position;
    }
    focal /= usize_to_f32(pointers.len());
    let (mut deviation, mut horizontal, mut vertical) = (0.0_f32, 0.0_f32, 0.0_f32);
    for pointer in pointers {
        deviation += (focal - pointer.position).length();
        horizontal += (focal.x - pointer.position.x).abs();
        vertical += (focal.y - pointer.position.y).abs();
    }
    let count = usize_to_f32(pointers.len());
    (
        focal,
        deviation / count,
        horizontal / count,
        vertical / count,
    )
}

/// Span ratio with Flutter's zero-initial-span guard (`_scaleFactor` is
/// `1.0` while `_initialSpan == 0`).
fn span_ratio(current: f32, initial: f32) -> f32 {
    if initial > 0.0 {
        current / initial
    } else {
        1.0
    }
}

/// Rotation of the first-two-pointer line, Flutter's
/// `_computeRotationFactor` (`gestures/scale.dart:487-510`): the angle of
/// `start − end` now minus the same angle at rebase time.
fn rotation_factor(state: &ScaleGestureState) -> f32 {
    let Some((initial_start, initial_end)) = state.initial_line else {
        return 0.0;
    };
    let [first, second] = state.pointers.as_slice() else {
        return 0.0;
    };
    let initial_angle = (initial_start.y - initial_end.y).atan2(initial_start.x - initial_end.x);
    let current_angle =
        (first.position.y - second.position.y).atan2(first.position.x - second.position.x);
    current_angle - initial_angle
}

/// Rebases the initial focal/spans/line to the current pointer layout
/// (Flutter's `_reconfigure` bookkeeping, without its end dispatch).
fn rebase(state: &mut ScaleGestureState) {
    let (focal, span, horizontal, vertical) = focal_and_spans(&state.pointers);
    state.initial_focal = focal;
    state.initial_span = span;
    state.initial_horizontal_span = horizontal;
    state.initial_vertical_span = vertical;
    state.initial_line = match state.pointers.as_slice() {
        [first, second, ..] => Some((first.position, second.position)),
        _ => None,
    };
    state.previous_focal = focal;
    state.scale = 1.0;
    state.scale_velocity_samples.clear();
    state.last_scale_velocity = -1.0;
}

/// Fires the scale-end notification for a reconfigure/clear, when a run
/// had started.
fn emit_scale_end(
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    departing_velocity: Vec2,
    scale_velocity: f32,
    pointer_count: u32,
    commands: &mut Commands,
) {
    let details = ScaleEndDetails {
        velocity: departing_velocity,
        scale_velocity,
        pointer_count,
    };
    if let Some(callback) = callbacks.and_then(|callbacks| callbacks.on_scale_end.as_ref()) {
        callback(entity, details);
    }
    commands.trigger(GestureScaleEnded {
        entity,
        velocity: details.velocity,
        scale_velocity: details.scale_velocity,
        pointer_count: details.pointer_count,
    });
}

/// Handles a tracked pointer leaving (release or cancel): rebases the
/// gesture to the remaining pointers, firing `onScaleEnd` first when a
/// run had started (Flutter's `_reconfigure`).
fn remove_pointer(
    state: &mut ScaleGestureState,
    callbacks: Option<&GestureCallbacks>,
    entity: Entity,
    pointer_id: PointerId,
    commands: &mut Commands,
) {
    let Some(index) = state.pointers.iter().position(|p| p.id == pointer_id) else {
        return;
    };
    let departing_velocity = state.pointers[index].velocity;
    let departing_scale_velocity = state.last_scale_velocity;
    let was_started = state.started;
    state.pointers.remove(index);
    if state.pointers.is_empty() {
        if was_started {
            let count = state.pointer_count();
            emit_scale_end(
                callbacks,
                entity,
                departing_velocity,
                departing_scale_velocity,
                count,
                commands,
            );
        }
        state.clear();
        return;
    }
    rebase(state);
    if was_started {
        let count = state.pointer_count();
        emit_scale_end(
            callbacks,
            entity,
            departing_velocity,
            departing_scale_velocity,
            count,
            commands,
        );
        state.started = false;
        state.accepted = true;
    } else {
        state.started = false;
        state.accepted = false;
    }
}

/// Registers a pressed pointer with the scale recognizer.
///
/// Joining while a run is started reconfigures the gesture (end + rebase,
/// like Flutter); joining while merely possible rebases the acceptance
/// baseline to the new layout.
pub(super) fn on_scale_gesture_pointer_press(
    mut press: On<PointerPress>,
    time: Option<Res<Time>>,
    mut states: Query<&mut ScaleGestureState>,
    callbacks: Query<&GestureCallbacks>,
    parents: Query<&ChildOf>,
    modes: Query<&ArenaMode>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let entity = press.entity;
    let callbacks_ref = callbacks.get(entity).ok();
    if !scale_family_active(callbacks_ref) {
        return;
    }
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    let pointer_id = press.pointer.id;
    if state.pointers.iter().any(|p| p.id == pointer_id) {
        return;
    }
    if let Some(arena) = arena.as_deref_mut() {
        let mode = arena_mode_or_default(&modes, entity);
        let eager = join_scale_member(
            arena,
            pointer_id,
            entity,
            hierarchy_depth(&parents, entity, MAX_ANCESTOR_WALK),
            &mode,
            callbacks_ref,
        );
        if eager {
            press.propagate(false);
        }
        if arena.is_rejected(pointer_id, entity, GestureArenaKind::Scale) {
            return;
        }
    }
    let (_, now_secs) = gesture_clock(time.as_deref());
    if state.pointers.is_empty() {
        state.first_kind = GesturePointerKind::from_pointer_id(pointer_id);
    }
    let mut history = GestureVelocityHistory::new();
    history.push(f64::from(now_secs), press.pointer.position);
    state.pointers.push(ScalePointer {
        id: pointer_id,
        position: press.pointer.position,
        history,
        velocity: Vec2::ZERO,
    });
    let was_started = state.started;
    let departing_scale_velocity = state.last_scale_velocity;
    rebase(&mut state);
    if was_started {
        let count = state.pointer_count();
        emit_scale_end(
            callbacks_ref,
            entity,
            Vec2::ZERO,
            departing_scale_velocity,
            count,
            &mut commands,
        );
        state.started = false;
        state.accepted = true;
    } else {
        state.started = false;
        state.accepted = false;
    }
}

/// Advances the scale recognizer from a `PointerDrag` sample of a tracked
/// pointer: acceptance check, then start (on the accepting move) and
/// update (from the accepting move on, like Flutter).
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive scale-sample state machine over the observer inputs"
)]
pub(super) fn on_scale_gesture_drag(
    mut drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    config: Option<Res<GestureConfig>>,
    mut states: Query<&mut ScaleGestureState>,
    callbacks: Query<&GestureCallbacks>,
    surfaces: SurfaceGeometry,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    let entity = drag.entity;
    let callbacks_ref = callbacks.get(entity).ok();
    if !scale_family_active(callbacks_ref) {
        return;
    }
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    let pointer_id = drag.pointer.id;
    let position = drag.pointer.position;
    let (now_f64, now_secs) = gesture_clock(time.as_deref());
    let Some(index) = state.pointers.iter().position(|p| p.id == pointer_id) else {
        // Adoption path for synthetic streams whose first sample is a
        // drag event (no preceding press reached this surface).
        if state.pointers.is_empty() {
            state.first_kind = GesturePointerKind::from_pointer_id(pointer_id);
        }
        let mut history = GestureVelocityHistory::new();
        history.push(f64::from(now_secs), position);
        state.pointers.push(ScalePointer {
            id: pointer_id,
            position,
            history,
            velocity: Vec2::ZERO,
        });
        rebase(&mut state);
        return;
    };
    {
        let tracked = &mut state.pointers[index];
        let now_secs_f64 = f64::from(now_secs);
        tracked.history.push(now_secs_f64, position);
        tracked.velocity = tracked.history.estimate(now_secs_f64);
        tracked.position = position;
    }
    let (focal, span, horizontal_span, vertical_span) = focal_and_spans(&state.pointers);
    let focal_point_delta = focal - state.previous_focal;
    state.previous_focal = focal;
    let scale = span_ratio(span, state.initial_span);
    let horizontal_scale = span_ratio(horizontal_span, state.initial_horizontal_span);
    let vertical_scale = span_ratio(vertical_span, state.initial_vertical_span);
    state.scale = scale;

    if !state.accepted {
        let kind = GesturePointerKind::from_pointer_id(pointer_id);
        let slops = slops_for(config.as_deref(), kind);
        let span_delta = (span - state.initial_span).abs();
        let focal_travel = (focal - state.initial_focal).length();
        let ratio = if scale > 0.0 {
            scale.max(1.0 / scale)
        } else {
            f32::INFINITY
        };
        if span_delta > slops.scale || focal_travel > slops.pan || ratio > 1.05 {
            // The scale recognizer is a member of every tracked
            // pointer's arena (Flutter adds it per pointer); accepting
            // in one arena decides against the tap/drag members there.
            // The accept is all-or-nothing: every tracked pointer's
            // arena must be able to accept first (checked without
            // marking), so a rejection by any one arena — the first
            // tracked pointer's included — leaves all arenas unmarked
            // instead of recording the scale win in the rest.
            let allowed = arena.as_deref_mut().is_none_or(|arena| {
                if !state.pointers.iter().all(|tracked| {
                    arena.would_resolve_accepted(tracked.id, entity, GestureArenaKind::Scale)
                }) {
                    return false;
                }
                for tracked in &state.pointers {
                    let _ = arena.resolve_accepted(tracked.id, entity, GestureArenaKind::Scale);
                }
                true
            });
            if allowed {
                state.accepted = true;
            }
        }
    }
    if !state.accepted {
        return;
    }
    drag.propagate(false);
    let local = surfaces.local_position(entity, focal);
    if !state.started {
        state.started = true;
        let details = ScaleStartDetails {
            focal_point: focal,
            local_focal_point: local,
            pointer_count: state.pointer_count(),
            kind: state.first_kind,
            source_timestamp_secs: now_f64,
        };
        if let Some(callback) =
            callbacks_ref.and_then(|callbacks| callbacks.on_scale_start.as_ref())
        {
            callback(entity, details);
        }
        commands.trigger(GestureScaleStarted {
            entity,
            focal_point: details.focal_point,
            local_focal_point: details.local_focal_point,
            pointer_count: details.pointer_count,
            kind: details.kind,
            source_timestamp_secs: details.source_timestamp_secs,
        });
    }
    // Scale-velocity sample (Flutter's `_scaleVelocityTracker` adds
    // `Offset(_scaleFactor, 0)` per update and reads the LSQ x
    // derivative at end, `gestures/scale.dart:696-709,762`; INT-02).
    let now_secs_f64 = f64::from(now_secs);
    state
        .scale_velocity_samples
        .push(now_secs_f64, Vec2::new(scale, 0.0));
    state.last_scale_velocity = state.scale_velocity_samples.estimate(now_secs_f64).x;
    let details = ScaleUpdateDetails {
        focal_point: focal,
        local_focal_point: local,
        scale,
        horizontal_scale,
        vertical_scale,
        rotation: rotation_factor(&state),
        pointer_count: state.pointer_count(),
        focal_point_delta,
        source_timestamp_secs: now_f64,
    };
    if let Some(callback) = callbacks_ref.and_then(|callbacks| callbacks.on_scale_update.as_ref()) {
        callback(entity, details);
    }
    commands.trigger(GestureScaleUpdated {
        entity,
        focal_point: details.focal_point,
        local_focal_point: details.local_focal_point,
        scale: details.scale,
        horizontal_scale: details.horizontal_scale,
        vertical_scale: details.vertical_scale,
        rotation: details.rotation,
        pointer_count: details.pointer_count,
        focal_point_delta: details.focal_point_delta,
        source_timestamp_secs: details.source_timestamp_secs,
    });
}

/// Removes the scale pointer on release (when no pointers remain and a
/// run had started, this fires the final `onScaleEnd`).
pub(super) fn on_scale_gesture_pointer_release(
    release: On<PointerRelease>,
    mut states: Query<&mut ScaleGestureState>,
    callbacks: Query<&GestureCallbacks>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    let entity = release.entity;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    let was_started = state.started;
    remove_pointer(
        &mut state,
        callbacks.get(entity).ok(),
        entity,
        release.pointer.id,
        &mut commands,
    );
    if state.pointer_count() == 0
        && let Some(arena) = arena.as_deref_mut()
    {
        arena.finish_for_entity(entity, GestureArenaKind::Scale, was_started);
    }
}

/// Removes the scale pointer on cancel (Flutter treats cancel like up for
/// the scale recognizer's reconfigure).
pub(super) fn on_scale_gesture_pointer_cancel(
    cancel: On<PointerCancel>,
    mut states: Query<&mut ScaleGestureState>,
    callbacks: Query<&GestureCallbacks>,
    mut arena: Option<ResMut<GestureArenaState>>,
    mut commands: Commands,
) {
    let entity = cancel.entity;
    let Ok(mut state) = states.get_mut(entity) else {
        return;
    };
    let was_started = state.started;
    remove_pointer(
        &mut state,
        callbacks.get(entity).ok(),
        entity,
        cancel.pointer.id,
        &mut commands,
    );
    if state.pointer_count() == 0
        && let Some(arena) = arena.as_deref_mut()
    {
        arena.finish_for_entity(entity, GestureArenaKind::Scale, was_started);
    }
}
