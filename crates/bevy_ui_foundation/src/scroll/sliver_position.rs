//! Sliver position systems: apply the placements the viewport sync
//! computed to `Node`s.
//!
//! This is the ECS write half of [`super::sliver_view`], split out
//! of `sliver_sync` for the code-size limit (WP-25-10). The
//! placements are [`super::sliver_sync::SliverSectionPosition`] and
//! [`super::sliver_sync::SliverItemPosition`].

use super::physics::ScrollAxis;
use super::sliver::sane_extent;
use super::sliver::sane_offset;
use super::sliver_sync::SliverItemPosition;
use super::sliver_sync::SliverSectionPosition;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::system::Query;
use bevy::ui::Node;
use bevy::ui::PositionType;
use bevy::ui::Val;

/// Applies [`SliverSectionPosition`]s to section container nodes
/// (absolute, at the section's preceding scroll extent).
///
/// Registered after
/// [`sync_sliver_viewport_system`](super::sliver_sync::sync_sliver_viewport_system).
pub fn position_sliver_sections_system(mut sections: Query<(&SliverSectionPosition, &mut Node)>) {
    for (placement, mut node) in &mut sections {
        apply_placement(
            &mut node,
            placement.axis,
            placement.main_offset_px,
            placement.cross_offset_px,
            placement.main_extent_px,
            placement.cross_extent_px,
            false,
        );
    }
}

/// Applies [`SliverItemPosition`]s to materialized item nodes
/// (absolute, tight sizes — Flutter's forced child constraints).
///
/// Registered after
/// [`sync_sliver_viewport_system`](super::sliver_sync::sync_sliver_viewport_system).
pub fn position_sliver_items_system(mut items: Query<(&SliverItemPosition, &mut Node)>) {
    for (placement, mut node) in &mut items {
        apply_placement(
            &mut node,
            placement.axis,
            placement.main_offset_px,
            placement.cross_offset_px,
            placement.main_extent_px,
            placement.cross_extent_px,
            placement.measure_main_axis,
        );
    }
}

/// Writes one absolute placement into a node (equality-gated per
/// field; an unmeasured `0.0` cross extent leaves the cross size
/// untouched so pre-layout frames do not collapse items).
///
/// `measure_main_axis` leaves the main size to the factory item
/// (measured lists; the sync harvests the laid-out size).
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "placement inputs threaded into one write helper"
)]
fn apply_placement(
    node: &mut Mut<'_, Node>,
    axis: ScrollAxis,
    main_offset: f32,
    cross_offset: f32,
    main_extent: f32,
    cross_extent: f32,
    measure_main_axis: bool,
) {
    if node.position_type != PositionType::Absolute {
        node.position_type = PositionType::Absolute;
    }
    let main_inset = Val::Px(sane_offset(main_offset).max(0.0));
    let cross_inset = Val::Px(sane_offset(cross_offset).max(0.0));
    let main_size = Val::Px(sane_extent(main_extent));
    let cross_size = Val::Px(sane_extent(cross_extent));
    if axis == ScrollAxis::Horizontal {
        if node.left != main_inset {
            node.left = main_inset;
        }
        if node.top != cross_inset {
            node.top = cross_inset;
        }
        if !measure_main_axis && node.width != main_size {
            node.width = main_size;
        }
        if sane_extent(cross_extent) > 0.0 && node.height != cross_size {
            node.height = cross_size;
        }
    } else {
        if node.top != main_inset {
            node.top = main_inset;
        }
        if node.left != cross_inset {
            node.left = cross_inset;
        }
        if !measure_main_axis && node.height != main_size {
            node.height = main_size;
        }
        if sane_extent(cross_extent) > 0.0 && node.width != cross_size {
            node.width = cross_size;
        }
    }
}
