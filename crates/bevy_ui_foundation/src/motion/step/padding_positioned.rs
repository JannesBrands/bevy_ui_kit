//! Step systems for animated padding, positioned insets and fractional sizing.

use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::fractional::{AnimatedFractionallySizedBoxState, FractionallySizedLayer};
use crate::motion::padding_positioned::{AnimatedPaddingState, AnimatedPositionedState};
use crate::motion::spring::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::{Node, Val};

/// Advances [`AnimatedPaddingState`] and writes its seeded edges into
/// [`Node::padding`](Node).
///
/// Local exclusion: `Without<FractionallySizedLayer>` — a layer's `Node`
/// belongs to the fractionally-sized system.
pub(crate) fn step_paddings_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut paddings: Query<
        (Entity, &mut AnimatedPaddingState, &mut Node),
        Without<FractionallySizedLayer>,
    >,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut node) in &mut paddings {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);
        // Only seeded (pixel) edges are written; `Val::Auto` keeps the
        // authored edge untouched.
        super::write_seeded_edges(
            node.reborrow().map_unchanged(|node| &mut node.padding),
            &state.padding_value(),
        );
        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

/// Advances [`AnimatedPositionedState`] and writes its insets into [`Node`].
///
/// Local exclusion: `Without<FractionallySizedLayer>` — a layer's `Node`
/// belongs to the fractionally-sized system.
pub(crate) fn step_positioneds_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut positioneds: Query<
        (Entity, &mut AnimatedPositionedState, &mut Node),
        Without<FractionallySizedLayer>,
    >,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut node) in &mut positioneds {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);
        // Seeded edges write their pixel value; explicitly cleared edges
        // write `Val::Auto`; never-seeded edges keep the authored value.
        if let Some(left) = state.left_value() {
            if node.left != Val::Px(left) {
                node.left = Val::Px(left);
            }
        } else if state.left_cleared && node.left != Val::Auto {
            node.left = Val::Auto;
        }
        if let Some(top) = state.top_value() {
            if node.top != Val::Px(top) {
                node.top = Val::Px(top);
            }
        } else if state.top_cleared && node.top != Val::Auto {
            node.top = Val::Auto;
        }
        if let Some(right) = state.right_value() {
            if node.right != Val::Px(right) {
                node.right = Val::Px(right);
            }
        } else if state.right_cleared && node.right != Val::Auto {
            node.right = Val::Auto;
        }
        if let Some(bottom) = state.bottom_value() {
            if node.bottom != Val::Px(bottom) {
                node.bottom = Val::Px(bottom);
            }
        } else if state.bottom_cleared && node.bottom != Val::Auto {
            node.bottom = Val::Auto;
        }
        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

/// Advances [`AnimatedFractionallySizedBoxState`] and writes the resulting
/// percentage size onto the size of its inner ([`FractionallySizedLayer`])
/// node.
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout`
/// immediately before `sync_sizing_boxes_system` (WP-13/A-18): the
/// sizing pass supersedes the percentage with a pixel extent on
/// definite axes, so running this step in `Update` would rewrite the
/// percentage over the sizing pass's pixel value before every layout.
pub(crate) fn step_fractionally_sized_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut fractionally_states: Query<(Entity, &mut AnimatedFractionallySizedBoxState)>,
    mut fractionally_nodes: Query<&mut Node, With<FractionallySizedLayer>>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state) in &mut fractionally_states {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);
        let width = state
            .width_factor_value()
            .map_or(Val::Percent(100.0), |factor| {
                Val::Percent(factor.max(0.0) * 100.0)
            });
        let height = state
            .height_factor_value()
            .map_or(Val::Percent(100.0), |factor| {
                Val::Percent(factor.max(0.0) * 100.0)
            });
        if let Ok(mut node) = fractionally_nodes.get_mut(state.inner) {
            if node.width != width {
                node.width = width;
            }
            if node.height != height {
                node.height = height;
            }
        }
        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
