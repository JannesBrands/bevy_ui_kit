//! Step system for animated UI transforms: scale, rotation and translation.

use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::spring::UiMotionConfig;
use crate::motion::transform::AnimatedTransformState;
use crate::numeric::percent_translation;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Rot2;
use bevy::time::Time;
use bevy::ui::UiTransform;
use std::cmp::Ordering;

/// Advances [`AnimatedTransformState`] and writes scale/rotation/translation
/// back into [`UiTransform`].
///
/// No exclusions: `UiTransform` is disjoint from `Node`/`UiOpacity`, so a
/// transform state may co-locate with e.g. an animated box on one entity.
pub(crate) fn step_transforms_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut transforms: Query<(Entity, &mut AnimatedTransformState, &mut UiTransform)>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut transform) in &mut transforms {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);
        // Guarded writes like the neighbouring loops: only touch the
        // `UiTransform` component when a value really changed, so a
        // settled transform stays change-detection-idle.
        if let Some(scale) = state.scale_value()
            && (transform.scale.x.total_cmp(&scale.x) != Ordering::Equal
                || transform.scale.y.total_cmp(&scale.y) != Ordering::Equal)
        {
            transform.scale = scale;
        }
        if let Some(turns) = state.turns_value() {
            let next = Rot2::radians(turns * std::f32::consts::TAU);
            let (old_sin, old_cos) = transform.rotation.sin_cos();
            let (new_sin, new_cos) = next.sin_cos();
            if old_sin.total_cmp(&new_sin) != Ordering::Equal
                || old_cos.total_cmp(&new_cos) != Ordering::Equal
            {
                transform.rotation = next;
            }
        }
        if let Some(offset) = state.offset_value() {
            let next = percent_translation(offset.x, offset.y).translation;
            if transform.translation.x != next.x || transform.translation.y != next.y {
                transform.translation = next;
            }
        }
        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
