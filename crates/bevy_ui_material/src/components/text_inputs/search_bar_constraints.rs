//! Runtime narrow-parent clamping of Material 3 `SearchBar` width
//! constraints (md-nav WP-30-1), split from `search_bar.rs` for the LOC
//! limit.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;
use bevy::ui::{ComputedNode, Node, Val};

/// Width constraints recorded on a search-bar container so the runtime
/// sync can clamp them to the parent's laid-out width.
///
/// Flutter's `ConstrainedBox` constraints are enforced against the parent's
/// constraints (`minWidth = min(360, parentMax)`), so a 360 dp floor
/// must never force a narrow parent to overflow.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SearchBarWidthConstraints {
    /// Configured minimum width in dp (`SearchBar.constraints.minWidth`).
    pub min_width_dp: f32,
    /// Configured maximum width in dp (`SearchBar.constraints.maxWidth`).
    pub max_width_dp: f32,
}

impl Md3SearchBarWidthConstraints {
    /// Creates constraints from configured minimum and maximum widths in dp.
    #[must_use]
    pub const fn new(min_width_dp: f32, max_width_dp: f32) -> Self {
        Self {
            min_width_dp,
            max_width_dp,
        }
    }
}

/// Clamps every search bar's width constraints to its parent's measured
/// available width (md-nav WP-30-1, `SearchBar` narrow-constraint parity).
///
/// The available width is the parent's content box (border-box size minus
/// border, padding, and scrollbar insets), matching the constraints Flutter
/// hands to `ConstrainedBox`. Without a usable parent measurement (headless
/// tests before layout) the configured values stay intact.
pub fn sync_search_bar_width_constraints_system(
    parents: Query<&ChildOf>,
    parent_nodes: Query<&ComputedNode>,
    mut bars: Query<(Entity, &Md3SearchBarWidthConstraints, &mut Node)>,
) {
    for (entity, constraints, mut node) in &mut bars {
        let Some(parent) = parents.get(entity).ok().map(ChildOf::parent) else {
            continue;
        };
        let Ok(computed) = parent_nodes.get(parent) else {
            continue;
        };
        let inset = computed.content_inset();
        let content_width = (computed.size().x - inset.min_inset.x - inset.max_inset.x).max(0.0);
        let available = (content_width * computed.inverse_scale_factor()).max(0.0);
        if !available.is_finite() || available <= 0.0 {
            continue;
        }
        let min_dp =
            super::search_state::search_view_min_width_dp(constraints.min_width_dp, available);
        let max_dp = super::search_state::search_view_resolved_max_width_dp(
            constraints.max_width_dp,
            available,
        );
        let desired_min = Val::Px(min_dp);
        let desired_max = Val::Px(max_dp.max(min_dp));
        if node.min_width != desired_min {
            node.min_width = desired_min;
        }
        if node.max_width != desired_max {
            node.max_width = desired_max;
        }
    }
}
