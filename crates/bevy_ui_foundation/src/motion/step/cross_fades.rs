//! Step system for animated cross-fades: advances the fade, writes layer
//! opacities, and optionally tweens the container size.

use crate::display::UiOpacity;
use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::cross_fade_size::{AnimatedCrossFadeState, CrossFadeLayer};
use crate::motion::fractional::FractionallySizedLayer;
use crate::motion::spring::UiMotionConfig;
use crate::motion::timed::TimedCurve;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::{ComputedNode, Node, Val};
use std::cmp::Ordering;

/// Advances [`AnimatedCrossFadeState`], writes layer opacities, and tweens
/// the container size when a `sizeCurve` is installed.
///
/// Local exclusion: `Without<FractionallySizedLayer>` — a fractionally-sized
/// layer's `Node` belongs to the fractionally-sized system, so a state
/// co-located on a layer must not be stepped as a cross-fade here.
pub(crate) fn step_cross_fades_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut cross_fades: Query<
        (Entity, &mut AnimatedCrossFadeState, &mut Node),
        Without<FractionallySizedLayer>,
    >,
    mut cross_fade_layers: Query<&mut UiOpacity, With<CrossFadeLayer>>,
    computed_nodes: Query<&ComputedNode>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut node) in &mut cross_fades {
        // Muted accrual (WP-27-3/ANIM-15): progress and the size
        // curves accrue below (measurement/retargets are state, not
        // writes), but layer opacities, the container size, and the
        // completion event stay suppressed until re-enabled.
        let gated = !ticker_gate.allows(entity);
        let completed = if gated {
            state.accrue_muted(dt_secs, reduced_motion, style);
            false
        } else {
            state.step(dt_secs, reduced_motion, style)
        };
        if !gated {
            let first = state.first_value();
            let second = state.second_value();
            if let Ok(mut opacity) = cross_fade_layers.get_mut(state.first_entity)
                && opacity.0.total_cmp(&first) != Ordering::Equal
            {
                opacity.0 = first;
            }
            if let Ok(mut opacity) = cross_fade_layers.get_mut(state.second_entity)
                && opacity.0.total_cmp(&second) != Ordering::Equal
            {
                opacity.0 = second;
            }
        }

        // Optional container-size interpolation (`sizeCurve`): measure both
        // layers and tween the container size towards the shown child's.
        if let Some(size_curve) = state.size_curve {
            if let Ok(computed) = computed_nodes.get(state.first_entity) {
                let size = computed.size() * computed.inverse_scale_factor;
                if size.is_finite() {
                    state.measured_first = size;
                }
            }
            if let Ok(computed) = computed_nodes.get(state.second_entity) {
                let size = computed.size() * computed.inverse_scale_factor;
                if size.is_finite() {
                    state.measured_second = size;
                }
            }
            let target = if state.show_first {
                state.measured_first
            } else {
                state.measured_second
            };
            if !state.size_initialized {
                if target.x > 0.0 || target.y > 0.0 {
                    state.size_width = TimedCurve::settled_at(target.x);
                    state.size_height = TimedCurve::settled_at(target.y);
                    state.size_initialized = true;
                }
            } else if (target.x - state.size_width.to).abs() > f32::EPSILON
                || (target.y - state.size_height.to).abs() > f32::EPSILON
            {
                let duration_secs = if state.show_first {
                    state.reverse_duration_secs.unwrap_or(state.duration_secs)
                } else {
                    state.duration_secs
                };
                let current_width = state.size_width.value();
                state.size_width =
                    TimedCurve::new(current_width, target.x, duration_secs, size_curve);
                let current_height = state.size_height.value();
                state.size_height =
                    TimedCurve::new(current_height, target.y, duration_secs, size_curve);
            }
            // Settled skip: both size curves complete, the measured
            // target still equals the curves' targets, and the node
            // already holds the settled size — stepping/writing
            // would be value no-ops. The measurement above still
            // runs every frame (it detects the next child resize).
            let size_settled_unchanged = state.size_initialized
                && state.size_width.completed
                && state.size_height.completed
                && (target.x - state.size_width.to).abs() <= f32::EPSILON
                && (target.y - state.size_height.to).abs() <= f32::EPSILON
                && node.width == Val::Px(state.size_width.value().max(0.0))
                && node.height == Val::Px(state.size_height.value().max(0.0));
            if state.size_initialized && !size_settled_unchanged {
                if gated {
                    state
                        .size_width
                        .accrue_muted(dt_secs, reduced_motion, style);
                    state
                        .size_height
                        .accrue_muted(dt_secs, reduced_motion, style);
                } else {
                    let _ = state.size_width.step_styled(dt_secs, reduced_motion, style);
                    let _ = state
                        .size_height
                        .step_styled(dt_secs, reduced_motion, style);
                    let width = Val::Px(state.size_width.value().max(0.0));
                    let height = Val::Px(state.size_height.value().max(0.0));
                    if node.width != width {
                        node.width = width;
                    }
                    if node.height != height {
                        node.height = height;
                    }
                }
            }
        }

        if completed {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
