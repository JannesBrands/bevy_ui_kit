//! Step system for animated size changes driven by measured child extents.

use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::cross_fade_size::AnimatedSizeState;
use crate::motion::fractional::FractionallySizedLayer;
use crate::motion::spring::UiMotionConfig;
use crate::motion::timed::TimedCurve;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::Without;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::time::Time;
use bevy::ui::{ComputedNode, Node, Val};

/// Advances [`AnimatedSizeState`]: measures every child (stack semantics —
/// per-axis maximum extent) and tweens the container size towards it.
///
/// Local exclusion: `Without<FractionallySizedLayer>` — a fractionally-sized
/// layer's `Node` belongs to the fractionally-sized system.
pub(crate) fn step_sizes_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut sizes: Query<(Entity, &mut AnimatedSizeState, &mut Node), Without<FractionallySizedLayer>>,
    hierarchy: Query<&Children>,
    computed_nodes: Query<&ComputedNode>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state, mut node) in &mut sizes {
        // Muted accrual (WP-27-3/ANIM-15): measurement and retargets
        // below are state updates, not writes — they keep running
        // while gated so a leg started under the mute begins at the
        // right wall-clock time; only the `Node` writes and the
        // completion event wait for re-enable.
        let gated = !ticker_gate.allows(entity);
        let Ok(children) = hierarchy.get(entity) else {
            if gated {
                state.width.accrue_muted(dt_secs, reduced_motion, style);
                state.height.accrue_muted(dt_secs, reduced_motion, style);
            }
            continue;
        };
        // Measure every child and take the per-axis maximum extent (stack
        // semantics), instead of only the first child.
        let mut measured = Vec2::ZERO;
        let mut any_measured = false;
        for &child in children {
            if let Ok(computed) = computed_nodes.get(child) {
                let size = computed.size() * computed.inverse_scale_factor;
                // A zero `ComputedNode` size before the first layout pass
                // is not a measurement: accepting it would pin the
                // container to 0x0 on frame one (and report a spurious
                // completion before any real size was seen). Discard
                // both-axes-non-positive sizes until the state first
                // initialized; afterwards a genuine 0x0 child extent
                // remains a valid (settled) measurement.
                let unmeasured_zero = size.x <= 0.0 && size.y <= 0.0;
                if (state.initialized || !unmeasured_zero) && size.is_finite() {
                    measured.x = measured.x.max(size.x);
                    measured.y = measured.y.max(size.y);
                    any_measured = true;
                }
            }
        }
        if !any_measured {
            if gated {
                state.width.accrue_muted(dt_secs, reduced_motion, style);
                state.height.accrue_muted(dt_secs, reduced_motion, style);
            }
            continue;
        }
        let target_changed = !state.initialized || measured != state.measured;
        if target_changed {
            // Reverse duration is chosen per shrinking axis.
            let shrinking_width = measured.x < state.width.value();
            let shrinking_height = measured.y < state.height.value();
            let forward = state.duration_secs;
            let reverse = state.reverse_duration_secs.unwrap_or(forward);
            let duration_width = if shrinking_width { reverse } else { forward };
            let duration_height = if shrinking_height { reverse } else { forward };
            let animate_width = state.animate_width;
            let animate_height = state.animate_height;
            if state.initialized {
                let curve = state.curve;
                // Reborrow the inner state so the two field borrows below are
                // disjoint (borrowing through a `Mut` guard is not).
                let state = &mut *state;
                if animate_width {
                    // `set_target` restarts at `full_duration_secs`.
                    state.width.full_duration_secs = duration_width;
                    state.width.curve = curve;
                    state.width.set_target(measured.x);
                } else {
                    state.width = TimedCurve::settled_at(measured.x);
                }
                if animate_height {
                    state.height.full_duration_secs = duration_height;
                    state.height.curve = curve;
                    state.height.set_target(measured.y);
                } else {
                    state.height = TimedCurve::settled_at(measured.y);
                }
            } else {
                state.width = TimedCurve::settled_at(measured.x);
                state.height = TimedCurve::settled_at(measured.y);
                state.initialized = true;
            }
            state.measured = measured;
        }

        if gated {
            state.width.accrue_muted(dt_secs, reduced_motion, style);
            state.height.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }

        let was_complete = state.width.completed && state.height.completed;
        // Settled skip: with an unchanged measured target and both
        // curves complete, stepping is a value no-op (settled
        // early-out) and the node already holds the settled size —
        // skip both. The measurement above still runs every frame:
        // it is the only reliable signal that a child resized.
        if !target_changed
            && was_complete
            && node.width == Val::Px(state.width.value().max(0.0))
            && node.height == Val::Px(state.height.value().max(0.0))
        {
            continue;
        }
        let _ = state.width.step_styled(dt_secs, reduced_motion, style);
        let _ = state.height.step_styled(dt_secs, reduced_motion, style);
        let width = Val::Px(state.width.value().max(0.0));
        let height = Val::Px(state.height.value().max(0.0));
        if node.width != width {
            node.width = width;
        }
        if node.height != height {
            node.height = height;
        }
        if !was_complete && state.width.completed && state.height.completed {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}
