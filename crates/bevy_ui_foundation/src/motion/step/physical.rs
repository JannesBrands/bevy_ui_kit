//! Step system for the animated physical model: colour, shadow and border radius.

use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::fractional::FractionallySizedLayer;
use crate::motion::physical::AnimatedPhysicalModelState;
use crate::motion::spring::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Without;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, BorderRadius, BoxShadow, Node, Val};

/// Advances [`AnimatedPhysicalModelState`] and writes colour, shadow, and
/// border radius back into [`BackgroundColor`] / [`BoxShadow`] / [`Node`].
///
/// Local exclusion: `Without<FractionallySizedLayer>` — a layer's `Node`
/// belongs to the fractionally-sized system.
pub(crate) fn step_physical_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut physical_models: Query<
        (
            Entity,
            &mut AnimatedPhysicalModelState,
            &mut Node,
            Option<&mut BackgroundColor>,
            Option<&mut BoxShadow>,
        ),
        Without<FractionallySizedLayer>,
    >,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut node, background, shadow) in &mut physical_models {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);
        let color = state.color_value();
        match background {
            Some(mut fill) if fill.0 != color => {
                fill.0 = color;
            }
            Some(_) => {}
            None => {
                commands.entity(entity).insert(BackgroundColor(color));
            }
        }
        let next_shadow = state.shadow_value();
        match shadow {
            Some(mut current) if *current != next_shadow => {
                *current = next_shadow;
            }
            None if !next_shadow.0.is_empty() => {
                commands.entity(entity).insert(next_shadow);
            }
            _ => {}
        }
        if !state.is_circle {
            let radius = BorderRadius::all(Val::Px(state.border_radius_value()));
            if node.border_radius != radius {
                node.border_radius = radius;
            }
        }
        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
