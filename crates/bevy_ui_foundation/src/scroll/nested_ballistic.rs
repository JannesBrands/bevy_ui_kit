//! Combined ballistic handoff for [`super::nested::NestedScrollCoordinator`]
//! (found-scroll-sliver WP-10/SCROLL-07).
//!
//! Flutter's coordinator runs one ballistic activity over the combined
//! inner/outer space (`_NestedScrollCoordinator.goBallistic` /
//! `createOuterBallisticScrollActivity`,
//! `widgets/nested_scroll_view.dart:733-785`): a fling seeded on an
//! inner position continues into the outer header once the inner
//! reaches its boundary, and vice versa.
//!
//! This port keeps one
//! [`super::state::ScrollViewState::scroll_velocity`] per view (each
//! member keeps its own `bevy_ui::ScrollPosition` and simulation) and
//! moves the *residual* velocity between members at the boundary.
//!
//! Before the sync pass advances any ballistics, an inner sitting at
//! its end/start limit with velocity pushing past it hands that
//! velocity to the outer (when the outer can still consume it —
//! towards the end only up to a set `header_extent_px`), and its own
//! component is zeroed.
//!
//! The outer then coasts under its own physics in the same frame, so a
//! fling over the boundary lands in the outer with the release velocity
//! intact instead of dying at the inner edge. Views without a
//! coordinator are untouched.

use super::fixed_extent::FixedExtentSnap;
use super::nested::NestedScrollCoordinator;
use super::nested::axis_allows;
use super::nested::component;
use super::nested::header_caps_component;
use super::page_snap::PageSnap;
use super::state::ScrollViewState;
use crate::motion::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::math::Vec2;

/// One planned velocity transfer: zero `inner`'s component, set the
/// outer's component to `velocity` (already in the outer's pixels
/// space, i.e. sign-flipped when the members' directions disagree).
struct Handoff {
    /// Inner view whose velocity component is handed off.
    inner: Entity,
    /// Outer view that receives the velocity.
    outer: Entity,
    /// Whether the transferred component is horizontal.
    horizontal: bool,
    /// Velocity to write on the outer, already in its pixel space.
    velocity: f32,
}

/// Advances the coordinator ballistic handoff (WP-10).
///
/// Transfers residual per-axis velocity from inners at their boundary
/// to the outer member before [`super::sync::sync_scroll_views_system`]
/// steps the per-view simulations.
///
/// Registration order matters: the plugin schedules this system
/// immediately before the scroll sync, so a transferred velocity
/// coasts in the same frame.
///
/// Members carrying a [`PageSnap`] or [`FixedExtentSnap`] snap policy
/// are skipped (their velocity is owned by the snap step in the sync
/// pass, exactly like a paged inner in Flutter never hands its snap
/// velocity to the header), as is everything under reduced motion (no
/// fling is seeded there to hand off).
pub fn sync_nested_ballistic_system(
    motion: Option<Res<UiMotionConfig>>,
    coordinators: Query<&NestedScrollCoordinator>,
    mut views: Query<(
        &mut ScrollViewState,
        Option<&PageSnap>,
        Option<&FixedExtentSnap>,
    )>,
) {
    if motion
        .as_deref()
        .is_some_and(|motion| motion.reduced_motion)
    {
        return;
    }
    // Plan first (immutable reads), then apply: applying while
    // iterating coordinators would borrow the views query twice.
    let mut handoffs: Vec<Handoff> = Vec::new();
    for coordinator in &coordinators {
        let Ok((outer_state, outer_snap, outer_fixed)) = views.get(coordinator.outer) else {
            continue;
        };
        if outer_snap.is_some()
            || outer_fixed.is_some()
            || !outer_state.physics.allows_user_scrolling()
        {
            continue;
        }
        let outer_offset = outer_state.offset;
        let outer_max = outer_state.finite_max_offset();
        let outer_axis = outer_state.axis;
        let outer_reversed = outer_state.axis_direction.is_reversed();
        for &inner in &coordinator.inners {
            if inner == coordinator.outer {
                continue;
            }
            let Ok((inner_state, inner_snap, inner_fixed)) = views.get(inner) else {
                continue;
            };
            if inner_snap.is_some() || inner_fixed.is_some() {
                continue;
            }
            for horizontal in [true, false] {
                if !axis_allows(inner_state.axis, horizontal) {
                    continue;
                }
                let velocity = component(inner_state.scroll_velocity, horizontal);
                let transfer = handoff_velocity(
                    component(inner_state.offset, horizontal),
                    component(inner_state.finite_max_offset(), horizontal),
                    velocity,
                );
                if transfer == 0.0 {
                    continue;
                }
                // The outer must still be able to consume this
                // direction: room towards the end (inside the header
                // cap when one is set), or header left to expand.
                let outer_at = component(outer_offset, horizontal);
                let can_consume = if transfer > 0.0 {
                    let beyond_header = coordinator.header_extent_px > 0.0
                        && header_caps_component(outer_axis, horizontal)
                        && outer_at >= coordinator.header_extent_px;
                    !beyond_header && outer_at < component(outer_max, horizontal)
                } else {
                    outer_at > 0.0
                };
                if !can_consume {
                    continue;
                }
                let flipped = outer_reversed != inner_state.axis_direction.is_reversed();
                handoffs.push(Handoff {
                    inner,
                    outer: coordinator.outer,
                    horizontal,
                    velocity: if flipped { -transfer } else { transfer },
                });
            }
        }
    }
    for handoff in handoffs {
        if let Ok((mut inner_state, _, _)) = views.get_mut(handoff.inner) {
            set_component(&mut inner_state.scroll_velocity, handoff.horizontal, 0.0);
        }
        if let Ok((mut outer_state, _, _)) = views.get_mut(handoff.outer) {
            set_component(
                &mut outer_state.scroll_velocity,
                handoff.horizontal,
                handoff.velocity,
            );
        }
    }
}

/// The residual velocity an inner at its boundary hands to the outer:
/// the full velocity when it pushes past the end
/// (`velocity > 0` at `offset >= max`) or past the start
/// (`velocity < 0` at `offset <= 0`), else `0.0` (the inner's own
/// simulation still owns it). Exact boundary comparisons are the
/// point: the handoff runs before the ballistic step, on the offsets
/// the fling/seeding left behind.
#[must_use]
pub(super) const fn handoff_velocity(offset: f32, max: f32, velocity: f32) -> f32 {
    if (velocity > 0.0 && offset >= max) || (velocity < 0.0 && offset <= 0.0) {
        velocity
    } else {
        0.0
    }
}

/// Writes one component of `value`.
const fn set_component(value: &mut Vec2, horizontal: bool, component_value: f32) {
    if horizontal {
        value.x = component_value;
    } else {
        value.y = component_value;
    }
}

#[cfg(test)]
mod tests {
    use super::handoff_velocity;

    #[test]
    fn handoff_only_at_the_pushed_boundary() {
        // At the end, pushing forward: residual crosses to the outer.
        assert_eq!(handoff_velocity(300.0, 300.0, 800.0), 800.0);
        // At the end, pulling back: the inner simulation owns it.
        assert_eq!(handoff_velocity(300.0, 300.0, -800.0), 0.0);
        // At the start, pulling back: residual crosses to the outer.
        assert_eq!(handoff_velocity(0.0, 300.0, -800.0), -800.0);
        // At the start, pushing forward: the inner owns it.
        assert_eq!(handoff_velocity(0.0, 300.0, 800.0), 0.0);
        // Mid-range: never a handoff.
        assert_eq!(handoff_velocity(150.0, 300.0, 800.0), 0.0);
    }
}
