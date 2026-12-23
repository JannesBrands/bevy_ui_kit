//! Step system for fade-in images: advances the placeholder and target
//! fades, honouring the sequential-mode delay.

use crate::display::UiOpacity;
use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::fade_image::FadeInImageState;
use crate::motion::spring::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use std::cmp::Ordering;

/// Advances [`FadeInImageState`]: placeholder/target fades, honouring the
/// sequential-mode delay.
pub(crate) fn step_fade_images_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut fade_images: Query<(Entity, &mut FadeInImageState)>,
    mut opacities: Query<&mut UiOpacity>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state) in &mut fade_images {
        // Muted accrual (WP-27-3/ANIM-15): the sequential delay
        // still counts down below and both curves accrue, but no
        // opacity is written and no completion fires while gated.
        let gated = !ticker_gate.allows(entity);
        let was_complete = state.fade.completed && state.placeholder_fade.completed;

        // In sequential mode the target fade is held back until the
        // placeholder has finished fading out. The hold counts down in
        // the same scaled time the fades step with (WP-1, ANIM-02):
        // `Scale` drains the delay at dt x20 alongside the curves,
        // while `Snap` drops it instantly (documented: there is no
        // duration to scale in snap mode).
        let mut target_dt = dt_secs;
        if state.delay_secs > 0.0 {
            if style.snaps(reduced_motion) {
                state.delay_secs = 0.0;
            } else {
                let scale = style.dt_scale(reduced_motion);
                let budget = dt_secs * scale;
                if budget < state.delay_secs {
                    state.delay_secs -= budget;
                    target_dt = 0.0;
                } else {
                    target_dt = (budget - state.delay_secs) / scale;
                    state.delay_secs = 0.0;
                }
            }
        }

        if gated {
            state
                .placeholder_fade
                .accrue_muted(dt_secs, reduced_motion, style);
            state.fade.accrue_muted(target_dt, reduced_motion, style);
            continue;
        }

        let _ = state
            .placeholder_fade
            .step_styled(dt_secs, reduced_motion, style);
        if target_dt > 0.0 || reduced_motion {
            let _ = state.fade.step_styled(target_dt, reduced_motion, style);
        }

        // Write through the `&mut UiOpacity` query (no deferred
        // insert round-trip); only a not-yet-stamped target falls
        // back to `Commands::insert`.
        let target_after = state.fade.value();
        if target_after.total_cmp(&state.image_opacity) != Ordering::Equal {
            state.image_opacity = target_after;
            match opacities.get_mut(state.image_entity) {
                Ok(mut opacity) => {
                    if opacity.0.total_cmp(&target_after) != Ordering::Equal {
                        opacity.0 = target_after;
                    }
                }
                Err(_) => {
                    commands
                        .entity(state.image_entity)
                        .insert(UiOpacity(target_after));
                }
            }
        }
        let placeholder_after = state.placeholder_fade.value();
        if placeholder_after.total_cmp(&state.placeholder_opacity) != Ordering::Equal {
            state.placeholder_opacity = placeholder_after;
            match opacities.get_mut(state.placeholder_entity) {
                Ok(mut opacity) => {
                    if opacity.0.total_cmp(&placeholder_after) != Ordering::Equal {
                        opacity.0 = placeholder_after;
                    }
                }
                Err(_) => {
                    commands
                        .entity(state.placeholder_entity)
                        .insert(UiOpacity(placeholder_after));
                }
            }
        }
        if !was_complete && state.fade.completed && state.placeholder_fade.completed {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
