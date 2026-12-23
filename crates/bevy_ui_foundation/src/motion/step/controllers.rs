//! Step system for animation controllers: advances runs and drains their
//! status and completion queues.

use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::controller::{AnimationControllerState, AnimationStatusChanged};
use crate::motion::spring::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;

/// Advances [`AnimationControllerState`] values and emits one
/// [`AnimationStatusChanged`] per queued status transition, in
/// order (WP-2, ANIM-07), followed by
/// [`AnimatedPrimitiveCompleted`] when a spring run settled during
/// the step.
///
/// `TickerMode` gate (WP-26-4/C-L16, muted accrual WP-27-3/ANIM-15):
/// a disabled gate drives the controller through its own muted path.
/// The flag is raised for the step so elapsed time accrues into
/// `muted_elapsed_secs` (the same buffer a
/// [`AnimationControllerState::muted`] controller uses), then restored,
/// and the status/completion queues are not drained.
///
/// The visible value therefore stays frozen while gated and jumps to the
/// wall-clock position (or completion, with its queued status transitions
/// flushing in order) on the first enabled step, exactly like every other
/// muted facade domain.
pub(crate) fn step_controllers_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut controllers: Query<(Entity, &mut AnimationControllerState)>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state) in &mut controllers {
        if !ticker_gate.allows(entity) {
            let was_muted = state.muted;
            state.muted = true;
            let _ = state.step(dt_secs, reduced_motion, style);
            state.muted = was_muted;
            continue;
        }
        let _ = state.step(dt_secs, reduced_motion, style);
        while let Some((previous_status, status)) = state.take_status_change() {
            commands.trigger(AnimationStatusChanged {
                entity,
                previous_status,
                status,
            });
        }
        if state.take_primitive_completed() {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
