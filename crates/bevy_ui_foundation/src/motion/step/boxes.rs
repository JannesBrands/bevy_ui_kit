//! Step system for animated box geometry: dimensions, corner radius,
//! padding/margin edges and background colour.

use crate::layout::TickerGate;
use crate::motion::animated_box::{AnimatedBoxState, AnimatedPrimitiveCompleted};
use crate::motion::fractional::FractionallySizedLayer;
use crate::motion::opacity_visibility::AnimatedVisibilityState;
use crate::motion::spring::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Without;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, BorderRadius, Node, Val};

/// Advances [`AnimatedBoxState`] springs and timed curves and writes the
/// results back into [`Node`] and [`BackgroundColor`].
///
/// The query has two local exclusions:
///
/// * `Without<AnimatedVisibilityState>` preserves the documented exclusive
///   pair: an [`AnimatedBoxState`] and an [`AnimatedVisibilityState`] both
///   own the container `Node` and must not both drive it.
/// * `Without<FractionallySizedLayer>` keeps layer entities out, since their
///   `Node` belongs to the fractionally-sized system.
pub(crate) fn step_boxes_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut boxes: Query<
        (
            Entity,
            &mut AnimatedBoxState,
            &mut Node,
            Option<&mut BackgroundColor>,
        ),
        (
            Without<AnimatedVisibilityState>,
            Without<FractionallySizedLayer>,
        ),
    >,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut node, background) in &mut boxes {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);

        if let Some(width) = state.width_value() {
            let next = Val::Px(width.max(0.0));
            if node.width != next {
                node.width = next;
            }
        }
        if let Some(height) = state.height_value() {
            let next = Val::Px(height.max(0.0));
            if node.height != next {
                node.height = next;
            }
        }
        if let Some(radius) = state.border_radius_value() {
            let next = BorderRadius::all(Val::Px(radius.max(0.0)));
            if node.border_radius != next {
                node.border_radius = next;
            }
        }
        // Only seeded (pixel) padding/margin edges are written; `Val::Auto`
        // keeps the authored edge untouched.
        super::write_seeded_edges(
            node.reborrow().map_unchanged(|node| &mut node.padding),
            &state.padding_value(),
        );
        super::write_seeded_edges(
            node.reborrow().map_unchanged(|node| &mut node.margin),
            &state.margin_value(),
        );
        if let Some(next) = state.bg_value() {
            match background {
                Some(mut fill) if fill.0 != next => {
                    fill.0 = next;
                }
                Some(_) => {}
                None => {
                    commands.entity(entity).insert(BackgroundColor(next));
                }
            }
        }

        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
