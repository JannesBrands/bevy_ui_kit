//! Nested-scroll handoff: ancestor walk and the pure leftover
//! distribution shared by wheel and drag input
//! (found-scroll-sliver WP-5: S-07/S-08/F-08 simplified), plus the
//! opt-in [`NestedScrollCoordinator`] distribution of WP-10/SCROLL-07.
//!
//! Without a coordinator, the legacy form below applies: the innermost
//! view applies the delta first (its velocity/hold activity stays
//! leading), and whatever it does not consume is forwarded in the same
//! frame to the next ancestor, outward. Each view's ballistics still
//! run for itself — forwarded ancestors receive the offset through
//! [`super::state::ScrollViewState::apply_user_offset`] (which stops
//! their momentum) but no fling is seeded on them; the innermost drag's
//! release velocity leads.
//!
//! With a [`NestedScrollCoordinator`] on the outer root, wheel and
//! drag input routed through an inner member instead follows Flutter's
//! `NestedScrollView` coordinator table
//! (`widgets/nested_scroll_view.dart:981-1130`, sign-flipped into this
//! crate's offset space): a delta towards the end first clears any
//! inner overscroll, then collapses the outer header (capped at
//! `header_extent_px` when set) before the inners scroll; a delta
//! towards the start scrolls the inners back first and expands the
//! outer header only with what they cannot consume. The pure planner
//! is [`distribute`]; the ballistic half of the coordinator (residual
//! velocity crossing the inner/outer boundary) lives in
//! [`super::nested_ballistic`]. Views without a coordinator keep the
//! legacy leftover behaviour unchanged.

use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::constants::MAX_HIERARCHY_DEPTH;
use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::state::ScrollViewState;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;
use bevy::math::Vec2;

/// Ancestor entities of `entity`, innermost-first (parent, grandparent, …).
///
/// Bounded by [`MAX_HIERARCHY_DEPTH`], like every hierarchy walk in this
/// module, so a corrupted parent chain cannot spin forever.
pub(super) fn ancestor_chain(entity: Entity, parents: &Query<&ChildOf>) -> Vec<Entity> {
    let mut chain = Vec::new();
    let mut current = entity;
    for _ in 0..MAX_HIERARCHY_DEPTH {
        let Ok(child_of) = parents.get(current) else {
            break;
        };
        current = child_of.parent();
        chain.push(current);
    }
    chain
}

/// The part of `requested` a view did **not** consume, per axis.
///
/// `requested` is the offset-space delta handed to the view and
/// `consumed` what it actually applied. For clamping physics the
/// unconsumed remainder (including components on axes the view does not
/// scroll on) is free to move on to the next ancestor. For bouncing
/// physics the scroll-axis remainder is rubber-band compression the
/// view itself absorbed (`applyBoundaryConditions` returns `0` — the
/// edge permits overscroll), so only the non-scroll-axis components
/// forward.
pub(super) fn leftover_after(
    requested: Vec2,
    consumed: Vec2,
    axis: ScrollAxis,
    physics: ScrollPhysics,
) -> Vec2 {
    let raw = requested - consumed;
    match physics {
        ScrollPhysics::Bouncing => Vec2::new(
            if axis.allows_horizontal() { 0.0 } else { raw.x },
            if axis.allows_vertical() { 0.0 } else { raw.y },
        ),
        ScrollPhysics::Clamping | ScrollPhysics::NeverScrollable => raw,
    }
}

/// Pure distribution loop (WP-5 step 2): walks `chain` innermost-first,
/// handing each ancestor the current `leftover`; `apply` returns the
/// consumed part in that same (leftover) space, or `None` when the
/// entity is not a scroll view at all (leftover passes through).
pub(super) fn forward_leftover_with<F>(chain: &[Entity], mut leftover: Vec2, mut apply: F) -> Vec2
where
    F: FnMut(Entity, Vec2) -> Option<Vec2>,
{
    for &ancestor in chain {
        if leftover == Vec2::ZERO {
            break;
        }
        let Some(consumed) = apply(ancestor, leftover) else {
            continue;
        };
        leftover -= consumed;
    }
    leftover
}

/// Forwards `leftover` (offset space of the innermost view) along
/// `chain` — innermost ancestor first — and returns what nobody
/// consumed.
///
/// `source_direction` is the innermost view's [`AxisDirection`]
/// (SCROLL-04/WP-3): an ancestor whose own direction's reversed-ness
/// differs needs the sign flipped to move the same physical
/// direction, so the flip is applied on the way in and undone on the
/// consumed delta on the way back. Ancestors without a
/// [`ScrollViewState`], or whose state rejects user offsets
/// (`shouldAcceptUserOffset`, including fits-content), consume nothing
/// and the leftover passes through them. Applying each ancestor's delta
/// is `apply_user_offset`, bounce-adjusted through [`leftover_after`].
pub(super) fn forward_leftover_to_ancestors(
    chain: &[Entity],
    leftover: Vec2,
    source_direction: AxisDirection,
    states: &mut Query<&mut ScrollViewState>,
    configs: &Query<&ScrollConfig>,
) -> Vec2 {
    forward_leftover_with(chain, leftover, |ancestor, leftover| {
        let Ok(mut state) = states.get_mut(ancestor) else {
            return None;
        };
        if !state.physics.allows_user_scrolling() || !state.should_accept_user_offset() {
            return Some(Vec2::ZERO);
        }
        let ancestor_reverse = configs.get(ancestor).map_or_else(
            |_| AxisDirection::from_axis_and_reverse(state.axis, false).is_reversed(),
            |config| config.axis_direction_for(state.axis).is_reversed(),
        );
        let requested = if ancestor_reverse == source_direction.is_reversed() {
            leftover
        } else {
            -leftover
        };
        let result = state.apply_user_offset(requested);
        let after = leftover_after(requested, result.consumed, state.axis, state.physics);
        let consumed = requested - after;
        Some(if ancestor_reverse == source_direction.is_reversed() {
            consumed
        } else {
            -consumed
        })
    })
}

/// Opt-in nested-scroll coordinator (WP-10/SCROLL-07).
///
/// The `NestedScrollView` coordinator of
/// `widgets/nested_scroll_view.dart:981-1130`, reduced to one outer
/// [`ScrollViewState`] and a list of inners.
///
/// Insert it on the outer root:
///
/// ```text
/// commands.entity(outer).insert(NestedScrollCoordinator::new(outer, [inner])
///     .with_header_extent_px(120.0));
/// ```
///
/// Wheel and drag deltas whose innermost consumer is one of `inners`
/// then distribute through [`distribute`] (header collapses before the
/// inners scroll towards the end; the inners scroll back towards the
/// start before the header expands) instead of the legacy
/// innermost-first leftover chain. Input whose innermost consumer is
/// the outer root itself, and every view set without a coordinator,
/// keeps the legacy behaviour. Each member keeps its own
/// `bevy_ui::ScrollPosition`; residual ballistic velocity crosses the
/// inner/outer boundary through
/// [`super::nested_ballistic::sync_nested_ballistic_system`].
///
/// Members are expected to share one scroll axis/direction family like
/// Flutter's single-axis coordinator; a member whose
/// [`AxisDirection`] is reversed relative to the delta's source view
/// still receives the correctly flipped share (the same flip the
/// legacy handoff applies), but a cross-axis inner/outer pairing is
/// only meaningful axis-by-axis ([`distribute`] plans each component
/// independently against each member's axis mask).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct NestedScrollCoordinator {
    /// The outer scroll root (the header-carrying view).
    pub outer: Entity,
    /// The inner scroll roots coordinated with `outer`, in
    /// distribution order for the towards-the-end phase.
    pub inners: Vec<Entity>,
    /// Collapsible header extent of the outer view in logical pixels.
    ///
    /// Caps how much of a towards-the-end delta the outer consumes
    /// before the inners scroll (the outer's remaining header room is
    /// `header_extent_px - outer_offset` on the header axis). `0.0`
    /// (the default) means no explicit cap: the outer's full legal
    /// range is its header range.
    pub header_extent_px: f32,
}

impl NestedScrollCoordinator {
    /// Creates a coordinator over `outer` and `inners` with no explicit
    /// header cap (see [`Self::header_extent_px`]).
    #[must_use]
    pub fn new(outer: Entity, inners: impl IntoIterator<Item = Entity>) -> Self {
        Self {
            outer,
            inners: inners.into_iter().collect(),
            header_extent_px: 0.0,
        }
    }

    /// Sets the collapsible header extent in logical pixels
    /// (non-finite or negative values sanitize to `0.0`, no cap).
    #[must_use]
    pub fn with_header_extent_px(mut self, header_extent_px: f32) -> Self {
        self.header_extent_px = if header_extent_px.is_finite() && header_extent_px > 0.0 {
            header_extent_px
        } else {
            0.0
        };
        self
    }

    /// Whether `entity` is the outer root or one of the coordinated
    /// inners.
    #[must_use]
    pub fn contains(&self, entity: Entity) -> bool {
        entity == self.outer || self.inners.contains(&entity)
    }

    /// Whether `entity` is one of the coordinated inners (the views
    /// whose input engages the coordinator distribution; input on the
    /// outer root itself stays single-view).
    #[must_use]
    pub fn is_inner(&self, entity: Entity) -> bool {
        self.inners.contains(&entity)
    }
}

/// Planning snapshot of one coordinator member (see [`distribute`]).
///
/// Built from a [`ScrollViewState`] by the wheel/drag callers; the
/// planner itself never touches the ECS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NestedScrollSnapshot {
    /// Current offset in logical pixels (pixels space, `0` at the
    /// start edge; negative values are bouncing overscroll).
    pub offset: Vec2,
    /// Largest legal offset per axis (finite; `+∞` stays unbounded).
    pub max_offset: Vec2,
    /// Axes this member scrolls on.
    pub axis: ScrollAxis,
    /// Whether the member accepts user offsets right now
    /// (`ScrollPhysics.shouldAcceptUserOffset` and
    /// `allowUserScrolling`).
    pub accepts_user_offset: bool,
}

impl NestedScrollSnapshot {
    /// Snapshots `state` for [`distribute`].
    #[must_use]
    pub fn from_state(state: &ScrollViewState) -> Self {
        Self {
            offset: state.offset,
            max_offset: state.finite_max_offset(),
            axis: state.axis,
            accepts_user_offset: state.physics.allows_user_scrolling()
                && state.should_accept_user_offset(),
        }
    }
}

/// Whether the coordinator's header cap applies to one component: the
/// header collapses along the outer view's scroll axis (for a
/// [`ScrollAxis::Both`] outer it caps both components).
pub(super) const fn header_caps_component(axis: ScrollAxis, horizontal: bool) -> bool {
    match axis {
        ScrollAxis::Vertical => !horizontal,
        ScrollAxis::Horizontal => horizontal,
        ScrollAxis::Both => true,
    }
}

/// Pure coordinator distribution (WP-10/SCROLL-07).
///
/// Plans `delta` (pixels space — positive components move towards
/// the end of the content) over the coordinator members named by
/// `snapshots` and returns the merged per-member allocations in
/// application order. Whatever the members cannot consume is simply
/// not allocated (overscroll; the callers' physics report it as
/// before).
///
/// The order follows Flutter's coordinator
/// (`widgets/nested_scroll_view.dart:981-1130`) with its finger-space
/// signs flipped into offset space, per component:
///
/// | delta component | 1st | 2nd | 3rd |
/// |---|---|---|---|
/// | `> 0` (towards end) | each inner's overscroll (`offset < 0`) cleared | outer, capped at the remaining header extent when `header_extent_px > 0` | inners, in listed order |
/// | `< 0` (towards start) | inners, in listed order, down to their start | outer, expanding its header | — (leftover is overscroll) |
///
/// Rooms are the legal-range distances (`max_offset - offset` towards
/// the end, `offset` towards the start), zeroed on axes a member does
/// not scroll on or when the member does not
/// [`accepts_user_offset`](NestedScrollSnapshot::accepts_user_offset).
/// Allocations are in shared pixels space: a caller applying an
/// allocation to a member whose direction is reversed relative to the
/// delta's source view flips the sign first (exactly the legacy
/// handoff's flip). Non-finite deltas plan nothing.
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "exact zero delta components are the planner's no-op sentinel, like the physics predicates"
)]
pub fn distribute(
    delta: Vec2,
    coordinator: &NestedScrollCoordinator,
    snapshots: &[(Entity, NestedScrollSnapshot)],
) -> Vec<(Entity, Vec2)> {
    let mut allocations: Vec<(Entity, Vec2)> = Vec::new();
    if !delta.is_finite() || delta == Vec2::ZERO {
        return allocations;
    }
    let snapshot_of = |entity: Entity| {
        snapshots
            .iter()
            .find_map(|(member, snapshot)| (*member == entity).then_some(*snapshot))
    };
    let Some(outer) = snapshot_of(coordinator.outer) else {
        return allocations;
    };
    for horizontal in [true, false] {
        let value = component(delta, horizontal);
        if value == 0.0 {
            continue;
        }
        let mut remaining = value.abs();
        if value > 0.0 {
            // Phase 1: clear inner overscroll (Flutter hands the delta
            // to overscrolled inners before the outer header moves).
            for &inner in &coordinator.inners {
                if remaining <= 0.0 {
                    break;
                }
                let Some(snapshot) = usable(inner, snapshot_of(inner), coordinator, horizontal)
                else {
                    continue;
                };
                let clear = (-component(snapshot.offset, horizontal)).max(0.0);
                let take = remaining.min(clear);
                if take > 0.0 {
                    add_allocation(&mut allocations, inner, horizontal, take);
                    remaining -= take;
                }
            }
            // Phase 2: the outer header collapses first (`outerDelta`
            // in Flutter), capped at the remaining header extent.
            if remaining > 0.0
                && let Some(room) = outer_room(coordinator, outer, horizontal)
            {
                let take = remaining.min(room);
                if take > 0.0 {
                    add_allocation(&mut allocations, coordinator.outer, horizontal, take);
                    remaining -= take;
                }
            }
            // Phase 3: only then do the inners scroll towards the end.
            for &inner in &coordinator.inners {
                if remaining <= 0.0 {
                    break;
                }
                let Some(snapshot) = usable(inner, snapshot_of(inner), coordinator, horizontal)
                else {
                    continue;
                };
                let room = (component(snapshot.max_offset, horizontal)
                    - component(snapshot.offset, horizontal))
                .max(0.0);
                let take = remaining.min(room);
                if take > 0.0 {
                    add_allocation(&mut allocations, inner, horizontal, take);
                    remaining -= take;
                }
            }
        } else {
            // Towards the start: inners first (down to their start),
            // then the outer header expands with the leftover.
            for &inner in &coordinator.inners {
                if remaining <= 0.0 {
                    break;
                }
                let Some(snapshot) = usable(inner, snapshot_of(inner), coordinator, horizontal)
                else {
                    continue;
                };
                let room = component(snapshot.offset, horizontal).max(0.0);
                let take = remaining.min(room);
                if take > 0.0 {
                    add_allocation(&mut allocations, inner, horizontal, -take);
                    remaining -= take;
                }
            }
            if remaining > 0.0 && outer.accepts_user_offset && axis_allows(outer.axis, horizontal) {
                let room = component(outer.offset, horizontal).max(0.0);
                let take = remaining.min(room);
                if take > 0.0 {
                    add_allocation(&mut allocations, coordinator.outer, horizontal, -take);
                }
            }
        }
    }
    allocations
}

/// One component of `value` (`x` when `horizontal`, else `y`).
pub(super) const fn component(value: Vec2, horizontal: bool) -> f32 {
    if horizontal { value.x } else { value.y }
}

/// The snapshot usable for one component: present, accepting, and
/// scrolling on that component's axis. `None` also when the "inner"
/// is the outer itself (deduplicated membership).
fn usable(
    entity: Entity,
    snapshot: Option<NestedScrollSnapshot>,
    coordinator: &NestedScrollCoordinator,
    horizontal: bool,
) -> Option<NestedScrollSnapshot> {
    if entity == coordinator.outer {
        return None;
    }
    snapshot
        .filter(|snapshot| snapshot.accepts_user_offset && axis_allows(snapshot.axis, horizontal))
}

/// Whether `axis` allows movement on one component.
pub(super) const fn axis_allows(axis: ScrollAxis, horizontal: bool) -> bool {
    if horizontal {
        axis.allows_horizontal()
    } else {
        axis.allows_vertical()
    }
}

/// Remaining towards-the-end room of the outer, header-capped when a
/// header extent is set and applies to this component.
fn outer_room(
    coordinator: &NestedScrollCoordinator,
    outer: NestedScrollSnapshot,
    horizontal: bool,
) -> Option<f32> {
    if !outer.accepts_user_offset || !axis_allows(outer.axis, horizontal) {
        return None;
    }
    let offset = component(outer.offset, horizontal);
    let mut room = (component(outer.max_offset, horizontal) - offset).max(0.0);
    if coordinator.header_extent_px > 0.0 && header_caps_component(outer.axis, horizontal) {
        room = room.min((coordinator.header_extent_px - offset).max(0.0));
    }
    Some(room)
}

/// Merges one signed component allocation into `allocations`,
/// preserving first-allocation order per entity.
fn add_allocation(
    allocations: &mut Vec<(Entity, Vec2)>,
    entity: Entity,
    horizontal: bool,
    signed: f32,
) {
    let delta = if horizontal {
        Vec2::new(signed, 0.0)
    } else {
        Vec2::new(0.0, signed)
    };
    if let Some((_, existing)) = allocations.iter_mut().find(|(member, _)| *member == entity) {
        *existing += delta;
    } else {
        allocations.push((entity, delta));
    }
}

#[cfg(test)]
mod tests {
    use super::NestedScrollCoordinator;
    use super::NestedScrollSnapshot;
    use super::distribute;
    use crate::scroll::ScrollAxis;
    use bevy::ecs::entity::Entity;
    use bevy::math::Vec2;

    fn entity(index: u32) -> Entity {
        Entity::from_raw_u32(index).unwrap_or(Entity::PLACEHOLDER)
    }

    fn snapshot(offset: f32, max: f32) -> NestedScrollSnapshot {
        NestedScrollSnapshot {
            offset: Vec2::new(0.0, offset),
            max_offset: Vec2::new(0.0, max),
            axis: ScrollAxis::Vertical,
            accepts_user_offset: true,
        }
    }

    /// Vertical coordinator: header 150px, outer range 0..=1000, one
    /// inner with range 0..=300 (the WP-10 acceptance geometry).
    fn fixture(
        outer_offset: f32,
        inner_offset: f32,
    ) -> (
        NestedScrollCoordinator,
        Vec<(Entity, NestedScrollSnapshot)>,
        Entity,
        Entity,
    ) {
        let outer = entity(1);
        let inner = entity(2);
        let coordinator = NestedScrollCoordinator::new(outer, [inner]).with_header_extent_px(150.0);
        let snapshots = vec![
            (outer, snapshot(outer_offset, 1_000.0)),
            (inner, snapshot(inner_offset, 300.0)),
        ];
        (coordinator, snapshots, outer, inner)
    }

    #[test]
    fn forward_delta_collapses_header_before_inner() {
        // Flutter table, delta > 0 (offset space): outer first.
        let (coordinator, snapshots, outer, inner) = fixture(0.0, 0.0);
        let plan = distribute(Vec2::new(0.0, 100.0), &coordinator, &snapshots);
        assert_eq!(plan, vec![(outer, Vec2::new(0.0, 100.0))]);
        assert!(!plan.iter().any(|(member, _)| *member == inner));
    }

    #[test]
    fn forward_delta_past_header_reaches_inner_after_cap() {
        let (coordinator, snapshots, outer, inner) = fixture(100.0, 0.0);
        // Header room is 150 - 100 = 50; the remaining 70 reaches inner.
        let plan = distribute(Vec2::new(0.0, 120.0), &coordinator, &snapshots);
        assert_eq!(
            plan,
            vec![(outer, Vec2::new(0.0, 50.0)), (inner, Vec2::new(0.0, 70.0)),]
        );
    }

    #[test]
    fn forward_delta_clears_inner_overscroll_before_outer() {
        let (coordinator, snapshots, outer, inner) = fixture(0.0, -20.0);
        // 20px clears the inner overscroll, then 30px collapses header.
        let plan = distribute(Vec2::new(0.0, 50.0), &coordinator, &snapshots);
        assert_eq!(
            plan,
            vec![(inner, Vec2::new(0.0, 20.0)), (outer, Vec2::new(0.0, 30.0)),]
        );
    }

    #[test]
    fn backward_delta_scrolls_inner_before_expanding_header() {
        let (coordinator, snapshots, outer, inner) = fixture(100.0, 40.0);
        // Inner gives back 40px first; only the rest expands the header.
        let plan = distribute(Vec2::new(0.0, -90.0), &coordinator, &snapshots);
        assert_eq!(
            plan,
            vec![
                (inner, Vec2::new(0.0, -40.0)),
                (outer, Vec2::new(0.0, -50.0)),
            ]
        );
    }

    #[test]
    fn backward_delta_with_inner_at_start_goes_straight_to_outer() {
        let (coordinator, snapshots, outer, inner) = fixture(80.0, 0.0);
        let plan = distribute(Vec2::new(0.0, -30.0), &coordinator, &snapshots);
        assert_eq!(plan, vec![(outer, Vec2::new(0.0, -30.0))]);
        assert!(!plan.iter().any(|(member, _)| *member == inner));
    }

    #[test]
    fn rejecting_member_consumes_nothing() {
        let (coordinator, mut snapshots, outer, inner) = fixture(0.0, 0.0);
        snapshots[1].1.accepts_user_offset = false;
        let plan = distribute(Vec2::new(0.0, 500.0), &coordinator, &snapshots);
        // Header caps the outer at 150; the rejecting inner takes none.
        assert_eq!(plan, vec![(outer, Vec2::new(0.0, 150.0))]);
        assert!(!plan.iter().any(|(member, _)| *member == inner));
    }
}
