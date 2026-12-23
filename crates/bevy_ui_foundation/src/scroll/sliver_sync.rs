//! Sliver viewport sync: state, placement components, and the
//! systems that lay the sequence out and reconcile item windows
//! (the ECS half of [`super::sliver_view`]; see that module's docs
//! for the composition).

use super::config::AxisDirection;
use super::notifications::ScrollDirection;
use super::physics::ScrollAxis;
use super::sliver::Sliver;
use super::sliver::SliverGrid;
use super::sliver::SliverViewportLayout;
use super::sliver::sane_extent;
use super::sliver::sane_offset;
use super::sliver_centered::SliverOffsetMapping;
use super::sliver_centered::centered_totals;
use super::sliver_centered::layout_sequence_for_view;
use super::sliver_centered::resolve_frame_offset;
use super::sliver_centered::sane_sliver_anchor;
use super::sliver_measured::SliverMeasuredList;
use super::sliver_measured::refresh_measure_anchors;
use super::sliver_paint::SliverPaintOrder;
use super::sliver_paint::collect_section_writes;
use super::sliver_paint::header_container_placement;
use super::sliver_paint::mirrored_main_offset;
use super::sliver_paint::nested_header_layout;
use super::sliver_paint::nested_header_should_rebuild;
use super::sliver_persistent_header::FloatingHeaderState;
use super::sliver_persistent_header::PersistentHeaderLayout;
use super::sliver_persistent_header::SliverPersistentHeader;
use super::sliver_persistent_header::resolve_floating_headers;
use super::sliver_persistent_header::resolved_header_tree;
use super::sliver_persistent_header_options::SliverHeaderBuildInputs;
use super::sliver_view::SliverSection;
use super::sliver_view::SliverSections;
use super::state::ScrollViewState;
use super::virtual_common::main_of;
use super::virtual_common::main_vec;
use crate::core::UiStyle;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::math::Vec2;
use bevy::time::Time;
use bevy::ui::ComputedNode;
use bevy::ui::Node;
use bevy::ui::PositionType;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;
use bevy::ui::ZIndex;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
/// Per-section runtime bookkeeping of a [`SliverViewportState`].
#[derive(Debug, Clone, Default)]
pub struct SliverSectionRuntime {
    /// Section container entity inside the spacer.
    pub container: Option<Entity>,
    /// Currently materialized items by index.
    pub materialized: HashMap<usize, Entity>,
    /// Last placement written per materialized index (the
    /// re-insert-on-change skip test, like the virtual states).
    pub last_positions: HashMap<usize, SliverItemPosition>,
    /// Floating-header history for a persistent-header section
    /// (unused by every other section kind).
    pub header_state: FloatingHeaderState,
    /// Harvested main-axis extents per item index for a
    /// measured-list section (WP-25-10): the dead-reckoning prefix
    /// cache. Entries survive despawn of their item, like
    /// Flutter's laid-out child extents, but entries at or beyond
    /// the live item count are pruned each refresh; regrown items
    /// measure anew when materialized.
    pub measured_item_extents_px: HashMap<usize, f32>,
    /// Effective (measured-or-estimated) item extents the current
    /// frame lays the section out with (`None` for every other
    /// section kind, and before the first harvest).
    pub effective_item_extents_px: Option<Arc<Vec<f32>>>,
    /// Cache-window anchor item for the dead-reckoning correction
    /// (the smallest materialized item when the anchor was
    /// baselined; kept while it stays materialized).
    pub measure_anchor_index: Option<usize>,
    /// The anchor's section-local prefix under the extents the
    /// anchor was baselined (or last corrected) with.
    pub measure_anchor_prefix_px: f32,
    /// This section's spacer offset in the most recent layout
    /// (the spacer half of the anchor-stability delta).
    pub last_spacer_offset_px: f32,
    /// Paint-order [`ZIndex`] last stamped on the container
    /// (`None` until the first stamp; restamped when the index,
    /// the section count, or the paint order changes,
    /// WP-26-8/SCROLL-32).
    pub z_index: Option<i32>,
    /// Build inputs the header factory was last invoked with
    /// (SCROLL-02 rebuild lifecycle; `None` until the child exists
    /// or for non-header sections).
    pub header_build_inputs: Option<SliverHeaderBuildInputs>,
}

/// Viewport state of a spawned [`crate::CustomScrollView`], maintained by
/// [`sync_sliver_viewport_system`].
#[derive(Component, Debug, Clone, Default)]
pub struct SliverViewportState {
    /// Direction scroll offsets increase along.
    pub axis_direction: AxisDirection,
    /// Pixel cache extent per side (`None` resolves like the
    /// virtual views: `0.8 × viewport`, `250 px` fallback).
    pub cache_extent_px: Option<f32>,
    /// Index of the center section for centered growth
    /// (`None` = forward-only sequence; WP-25-10/SCROLL-01b).
    pub center_index: Option<usize>,
    /// Anchor fraction for the center section (sanitised
    /// `0.0..=1.0`; ignored without a center).
    pub anchor: f32,
    /// Section paint order (WP-26-8/SCROLL-32; stamped onto the
    /// section containers as local `ZIndex` by the sync pass).
    pub paint_order: SliverPaintOrder,
    /// Whether the viewport shrink-wraps its main-axis extent to
    /// the laid-out content (WP-26-8/SCROLL-31; the root style
    /// carries the `Auto` main size from spawn).
    pub shrink_wrap: bool,
    /// Last resolved viewport extent (pinned or measured).
    pub viewport_extent: Vec2,
    /// Last scroll offset in logical pixels along the main axis.
    pub scroll_offset_px: f32,
    /// Spacer carrying the total scroll extent.
    pub content_entity: Option<Entity>,
    /// Per-section runtimes, parallel to the sections component.
    pub sections: Vec<SliverSectionRuntime>,
    /// Outcome of the most recent sequence layout.
    pub last_layout: SliverViewportLayout,
}

/// Absolute placement of one section container inside the spacer.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverSectionPosition {
    /// Main-axis offset inside the spacer (`preceding_scroll_extent`).
    pub main_offset_px: f32,
    /// Cross-axis offset inside the spacer (padding cross-leading).
    pub cross_offset_px: f32,
    /// Main-axis size of the section (`scroll_extent`).
    pub main_extent_px: f32,
    /// Cross-axis size (`0.0` until measured — the position system
    /// then leaves the cross size alone).
    pub cross_extent_px: f32,
    /// Axis the offsets run along.
    pub axis: ScrollAxis,
}

/// Absolute placement of one materialized sliver item.
///
/// The item sits inside its section container; Flutter forces
/// tight child constraints for list/grid items, so the position
/// system writes these sizes unconditionally — factories must not
/// rely on their own main/cross size. Measured-list items are the
/// exception (`measure_main_axis`): they keep their factory size
/// along the main axis so the sync can harvest it (Flutter's
/// `RenderSliverList` children determine their own main extent).
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct SliverItemPosition {
    /// Top-level section index this item belongs to.
    pub section_index: usize,
    /// Item index inside its (possibly padded) section.
    pub item_index: usize,
    /// Main-axis offset inside the section container.
    pub main_offset_px: f32,
    /// Cross-axis offset inside the section container.
    pub cross_offset_px: f32,
    /// Main-axis extent of the item.
    pub main_extent_px: f32,
    /// Cross-axis extent of the item (`0.0` leaves the size alone).
    pub cross_extent_px: f32,
    /// Axis the offsets run along.
    pub axis: ScrollAxis,
    /// Whether the position system must leave the item's
    /// main-axis size to its factory (measured-list items, whose
    /// laid-out size the sync harvests; WP-25-10). Every other
    /// section forces tight sizes like Flutter.
    pub measure_main_axis: bool,
}

/// Cross-axis component of `value` for a single-axis view.
pub(super) const fn cross_of(axis: ScrollAxis, value: Vec2) -> f32 {
    match axis {
        ScrollAxis::Horizontal => value.y,
        _ => value.x,
    }
}

/// `Vec2` from main/cross components for a single-axis view.
pub(super) const fn vec_with_main_cross(axis: ScrollAxis, main: f32, cross: f32) -> Vec2 {
    match axis {
        ScrollAxis::Horizontal => Vec2::new(main, cross),
        _ => Vec2::new(cross, main),
    }
}

/// Item range of a known-extents list intersecting the local
/// window (cumulative scan; no prefix allocation per frame).
fn list_window_range(extents: &[f32], window_start: f32, window_end: f32) -> Range<usize> {
    let start_value = sane_offset(window_start).max(0.0);
    let end_value = sane_offset(window_end).max(0.0);
    if extents.is_empty() || end_value <= start_value {
        return 0..0;
    }
    let mut first: Option<usize> = None;
    let mut last_exclusive = 0_usize;
    let mut cursor = 0.0_f32;
    for (index, extent) in extents.iter().enumerate() {
        let extent = sane_extent(*extent);
        let item_start = cursor;
        let item_end = cursor + extent;
        if extent > 0.0 && item_start < end_value && item_end > start_value {
            if first.is_none() {
                first = Some(index);
            }
            last_exclusive = index + 1;
        }
        cursor = item_end;
        if cursor >= end_value && first.is_some() {
            // Items only grow from here; the window is covered.
            // (Zero-extent items past the window never intersect.)
            if item_start >= end_value {
                break;
            }
        }
    }
    first.map_or(0..0, |start| start..last_exclusive)
}

/// Item range of `section` intersecting the section-local window
/// `window_start..window_end` at `cross_axis_extent`.
/// `effective_item_extents_px` carries a measured section's
/// measured-or-estimated extents for this frame (`None` falls back
/// to the section's own estimates).
fn section_window_range(
    section: &SliverSection,
    cross_axis_extent: f32,
    window_start: f32,
    window_end: f32,
    effective_item_extents_px: Option<&[f32]>,
) -> Range<usize> {
    match section {
        SliverSection::Box { extent_px, .. } => {
            let extent = sane_extent(*extent_px);
            if extent > 0.0 && window_end > 0.0 && window_start < extent {
                0..1
            } else {
                0..0
            }
        }
        SliverSection::FixedExtentList {
            item_extent_px,
            item_count,
            ..
        } => super::sliver::SliverFixedExtentList::new(*item_extent_px, *item_count)
            .window_range(window_start, window_end),
        SliverSection::List {
            item_extents_px, ..
        } => list_window_range(item_extents_px, window_start, window_end),
        SliverSection::MeasuredList {
            item_count,
            estimated_item_extent_px,
            ..
        } => effective_item_extents_px.map_or_else(
            || {
                SliverMeasuredList::new(*item_count, *estimated_item_extent_px)
                    .window_range(window_start, window_end)
            },
            |extents| list_window_range(extents, window_start, window_end),
        ),
        SliverSection::Grid {
            delegate,
            item_count,
            ..
        } => SliverGrid::new(*delegate, *item_count).window_range(
            cross_axis_extent,
            window_start,
            window_end,
        ),
        SliverSection::Padding {
            leading_px, inner, ..
        } => section_window_range(
            inner,
            (sane_extent(cross_axis_extent) - section.cross_padding_px()).max(0.0),
            window_start - sane_extent(*leading_px),
            window_end - sane_extent(*leading_px),
            effective_item_extents_px,
        ),
        // A header child stays materialized like a box: pinned
        // and floating headers paint at the leading edge long
        // after their scroll-space slot left the cache window.
        SliverSection::PersistentHeader { .. } => 0..1,
    }
}

/// Reconciles every section's materialized window against the
/// layout the sequence pass produced.
#[allow(
    clippy::fn_params_excessive_bools,
    clippy::too_many_arguments,
    reason = "sync pass fields threaded into one reconcile helper"
)]
pub(super) fn reconcile_all_sections(
    commands: &mut Commands,
    sections: &[SliverSection],
    layout: &SliverViewportLayout,
    window_start: f32,
    window_end: f32,
    axis: ScrollAxis,
    reversed: bool,
    runtimes: &mut [SliverSectionRuntime],
) {
    for (index, section) in sections.iter().enumerate() {
        let Some(section_layout) = layout.sections.get(index) else {
            continue;
        };
        let Some(runtime) = runtimes.get_mut(index) else {
            continue;
        };
        // Spacer coordinates (original order), not the pass-local
        // preceding extent — they differ for reverse sections.
        let preceding = section_layout.spacer_offset_px;
        // Persistent headers resolve against their floating
        // history (stateless fallback before the first sync
        // update), including headers wrapped in padding layers
        // (WP-26-8/SCROLL-33).
        let header_layout = nested_header_layout(section, section_layout, &runtime.header_state);
        // Written container extent (the top-level header shrinks
        // its container to the resolved child; every other
        // container keeps the laid-out scroll extent): reversed
        // item placements mirror inside exactly this extent.
        let container_extent_px =
            header_container_placement(section, section_layout, 0.0, Some(&runtime.header_state))
                .map_or(section_layout.geometry.scroll_extent, |(_, extent)| extent);
        let growth_reverse =
            section_layout.constraints.growth_direction == super::sliver::GrowthDirection::Reverse;
        reconcile_section(
            commands,
            section,
            index,
            section_layout.constraints.cross_axis_extent,
            window_start - preceding,
            window_end - preceding,
            0.0,
            0.0,
            axis,
            header_layout,
            container_extent_px,
            reversed,
            growth_reverse,
            runtime,
        );
    }
}

/// Reconciles one section (recursing through padding): despawns
/// items outside `window_start..window_end` (section-local, already
/// shifted by padding), spawns missing items in-window, and writes
/// placements that changed. Box sections keep their single child
/// once built (Flutter lays the box out every pass; respawning it
/// would lose host state for no viewport gain).
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    clippy::too_many_lines,
    reason = "reconcile recursion carries window, padding offsets and growth direction; header rebuild gating is part of the same window pass"
)]
fn reconcile_section(
    commands: &mut Commands,
    section: &SliverSection,
    section_index: usize,
    cross_axis_extent: f32,
    window_start: f32,
    window_end: f32,
    main_base_px: f32,
    cross_base_px: f32,
    axis: ScrollAxis,
    header_layout: Option<PersistentHeaderLayout>,
    container_extent_px: f32,
    reversed: bool,
    growth_reverse: bool,
    runtime: &mut SliverSectionRuntime,
) {
    let Some(container) = runtime.container else {
        return;
    };
    if let SliverSection::Padding {
        leading_px,
        trailing_px,
        cross_leading_px,
        inner,
        ..
    } = section
    {
        // Reverse-growth padding grows from the flipped end, so the
        // child sits at container-local trailing padding (the
        // visually leading pad; SCROLL-33/WP-28-1).
        let visual_leading_px = if growth_reverse {
            sane_extent(*trailing_px)
        } else {
            sane_extent(*leading_px)
        };
        // The resolved header layout travels through padding
        // layers so a padded header's child tracks its shrink
        // (WP-26-8/SCROLL-33).
        reconcile_section(
            commands,
            inner,
            section_index,
            (sane_extent(cross_axis_extent) - section.cross_padding_px()).max(0.0),
            window_start - visual_leading_px,
            window_end - visual_leading_px,
            main_base_px + visual_leading_px,
            cross_base_px + sane_extent(*cross_leading_px),
            axis,
            header_layout,
            container_extent_px,
            reversed,
            growth_reverse,
            runtime,
        );
        return;
    }

    // Measured sections lay out (and window) against this frame's
    // effective extents, stashed on the runtime by the sync pass.
    let effective = runtime.effective_item_extents_px.clone();
    let effective_slice = effective.as_ref().map(|extents| extents.as_slice());
    let range = section_window_range(
        section,
        cross_axis_extent,
        window_start,
        window_end,
        effective_slice,
    );
    // Boxes and persistent-header children stay materialized once
    // built (a pinned/floating header paints long after its
    // scroll slot left the cache window).
    let is_sticky_singleton = matches!(
        section,
        SliverSection::Box { .. } | SliverSection::PersistentHeader { .. }
    );

    // Despawn out-of-window items (sticky singletons stay).
    if !is_sticky_singleton {
        let stale: Vec<usize> = runtime
            .materialized
            .keys()
            .copied()
            .filter(|index| !range.contains(index))
            .collect();
        for index in stale {
            runtime.last_positions.remove(&index);
            if let Some(entity) = runtime.materialized.remove(&index) {
                commands.entity(entity).despawn();
            }
        }
    }

    for index in range {
        let placement = item_placement(
            section,
            index,
            cross_axis_extent,
            main_base_px,
            cross_base_px,
            section_index,
            axis,
            header_layout.map(|layout| layout.child_extent_px),
            effective_slice,
            container_extent_px,
            reversed,
        );
        let header_inputs = header_layout.map(|layout| SliverHeaderBuildInputs {
            shrink_offset_px: layout.shrink_offset_px,
            overlaps_content: layout.overlaps_content,
        });
        let mut existing = runtime.materialized.get(&index).copied();
        if let (Some(entity), Some(inputs)) = (existing, header_inputs) {
            // SCROLL-02: rebuild the header factory when the build
            // inputs change and the delegate predicate admits it (or
            // always without a predicate). An unchanged pair can still
            // rebuild when a host predicate reports the delegate dirty.
            let changed = runtime.header_build_inputs != Some(inputs);
            let should_rebuild = match (nested_header_should_rebuild(section), changed) {
                (Some(predicate), true) => runtime
                    .header_build_inputs
                    .is_none_or(|previous| predicate(previous, inputs)),
                (Some(predicate), false) => {
                    let previous = runtime.header_build_inputs.unwrap_or(inputs);
                    predicate(previous, inputs)
                }
                (None, true) => true,
                (None, false) => false,
            };
            if should_rebuild {
                commands.entity(entity).despawn();
                runtime.materialized.remove(&index);
                runtime.last_positions.remove(&index);
                existing = None;
            }
        }
        let entity = if let Some(entity) = existing {
            entity
        } else {
            let entity = build_section_item(
                section,
                index,
                commands,
                container,
                header_layout.map_or(0.0, |layout| layout.shrink_offset_px),
                header_layout.is_some_and(|layout| layout.overlaps_content),
            );
            runtime.materialized.insert(index, entity);
            if let Some(inputs) = header_inputs {
                runtime.header_build_inputs = Some(inputs);
            }
            entity
        };
        let previous = runtime.last_positions.insert(index, placement);
        if previous != Some(placement) {
            commands.entity(entity).insert(placement);
        }
    }
}

/// Spawns item `index` of `section` through its factory (padding
/// sections never reach here — reconciliation recursed into the
/// inner section).
#[allow(
    clippy::too_many_arguments,
    reason = "build inputs threaded into one factory dispatch helper"
)]
fn build_section_item(
    section: &SliverSection,
    index: usize,
    commands: &mut Commands,
    container: Entity,
    header_shrink_offset_px: f32,
    header_overlaps_content: bool,
) -> Entity {
    match section {
        SliverSection::Box { build_box, .. } => build_box(commands, container),
        SliverSection::FixedExtentList { build_item, .. }
        | SliverSection::List { build_item, .. }
        | SliverSection::MeasuredList { build_item, .. }
        | SliverSection::Grid { build_item, .. } => build_item(index, commands, container),
        SliverSection::PersistentHeader { build_header, .. } => build_header(
            header_shrink_offset_px,
            header_overlaps_content,
            commands,
            container,
        ),
        SliverSection::Padding { .. } => container,
    }
}

/// Placement of item `index` inside its section container,
/// including accumulated padding offsets.
#[allow(
    clippy::too_many_arguments,
    reason = "placement inputs threaded into one constructor helper"
)]
fn item_placement(
    section: &SliverSection,
    index: usize,
    cross_axis_extent: f32,
    main_base_px: f32,
    cross_base_px: f32,
    section_index: usize,
    axis: ScrollAxis,
    header_child_extent_px: Option<f32>,
    effective_item_extents_px: Option<&[f32]>,
    container_extent_px: f32,
    reversed: bool,
) -> SliverItemPosition {
    let (main_offset, main_extent, cross_offset, cross_extent) = match section {
        SliverSection::Box { extent_px, .. } => (
            0.0,
            sane_extent(*extent_px),
            0.0,
            sane_extent(cross_axis_extent),
        ),
        SliverSection::FixedExtentList { item_extent_px, .. } => {
            let extent = sane_extent(*item_extent_px);
            (
                crate::numeric::usize_to_f32(index) * extent,
                extent,
                0.0,
                sane_extent(cross_axis_extent),
            )
        }
        SliverSection::List {
            item_extents_px, ..
        } => {
            let start: f32 = item_extents_px[..index.min(item_extents_px.len())]
                .iter()
                .map(|extent| sane_extent(*extent))
                .sum();
            let extent = item_extents_px
                .get(index)
                .map_or(0.0, |extent| sane_extent(*extent));
            (start, extent, 0.0, sane_extent(cross_axis_extent))
        }
        SliverSection::MeasuredList {
            estimated_item_extent_px,
            ..
        } => {
            // Effective prefix (measured where known, estimated
            // elsewhere); without a harvest yet this frame the
            // estimate is uniform.
            let estimate = sane_extent(*estimated_item_extent_px);
            let (start, extent) = effective_item_extents_px.map_or_else(
                || (crate::numeric::usize_to_f32(index) * estimate, estimate),
                |extents| {
                    let start: f32 = extents[..index.min(extents.len())]
                        .iter()
                        .map(|extent| sane_extent(*extent))
                        .sum();
                    let extent = extents.get(index).map_or(estimate, |e| sane_extent(*e));
                    (start, extent)
                },
            );
            (start, extent, 0.0, sane_extent(cross_axis_extent))
        }
        SliverSection::Grid {
            delegate,
            item_count,
            ..
        } => {
            let grid = SliverGrid::new(*delegate, *item_count);
            let geometry = grid.child_geometry(index, grid.grid_layout(cross_axis_extent));
            (
                geometry.scroll_offset_px,
                geometry.main_axis_extent_px,
                geometry.cross_axis_offset_px,
                geometry.cross_axis_extent_px,
            )
        }
        SliverSection::PersistentHeader { .. } => {
            // The child fills its container at the resolved
            // (shrunk) extent; a padded header has no resolved
            // layout here and falls back to the maximum extent.
            let extent = header_child_extent_px.unwrap_or_else(|| {
                section
                    .persistent_header_params()
                    .map_or(0.0, SliverPersistentHeader::max_extent)
            });
            (0.0, extent, 0.0, sane_extent(cross_axis_extent))
        }
        // Padding recurses before placement; unreachable in practice.
        SliverSection::Padding { .. } => (0.0, 0.0, 0.0, sane_extent(cross_axis_extent)),
    };
    // Reversed-axis paint (WP-26-8/SCROLL-31): mirror the item
    // inside its (already mirrored) container, so earlier items
    // sit toward the end edge and later items grow back. Padding
    // accumulated in `main_base_px` mirrors with the item.
    let main_offset_px = if reversed {
        mirrored_main_offset(main_base_px + main_offset, main_extent, container_extent_px)
    } else {
        main_base_px + main_offset
    };
    SliverItemPosition {
        section_index,
        item_index: index,
        main_offset_px,
        cross_offset_px: cross_base_px + cross_offset,
        main_extent_px: main_extent,
        cross_extent_px: cross_extent,
        axis,
        // Measured items keep the size their factory laid out
        // with; the sync harvests it next frame (see the variant
        // docs in `super::sliver_view`).
        measure_main_axis: matches!(section, SliverSection::MeasuredList { .. }),
    }
}

/// Keeps the runtime list parallel to a (possibly host-mutated)
/// sections component: spawns containers for appended sections and
/// despawns containers of removed ones.
fn reconcile_runtime_len(
    commands: &mut Commands,
    sections: &[SliverSection],
    spacer: Entity,
    axis: ScrollAxis,
    pinned_cross: f32,
    paint_order: SliverPaintOrder,
    runtimes: &mut Vec<SliverSectionRuntime>,
) {
    while runtimes.len() < sections.len() {
        let index = runtimes.len();
        let Some(section) = sections.get(index) else {
            break;
        };
        let style = UiStyle {
            position_type: PositionType::Absolute,
            flex_shrink: 0.0,
            ..UiStyle::default()
        };
        let container = style.spawn_node_entity(commands, Some(spacer));
        let z_index = paint_order.z_index_for(index, sections.len());
        commands.entity(container).insert((
            SliverSectionPosition {
                main_offset_px: 0.0,
                cross_offset_px: section.cross_leading_px(),
                main_extent_px: section.scroll_extent(pinned_cross),
                cross_extent_px: pinned_cross,
                axis,
            },
            ZIndex(z_index),
        ));
        runtimes.push(SliverSectionRuntime {
            container: Some(container),
            z_index: Some(z_index),
            ..SliverSectionRuntime::default()
        });
    }
    while runtimes.len() > sections.len() {
        let Some(runtime) = runtimes.pop() else {
            break;
        };
        for entity in runtime.materialized.values() {
            commands.entity(*entity).despawn();
        }
        if let Some(container) = runtime.container {
            commands.entity(container).despawn();
        }
    }
    // Restamp paint-order indices whose rank moved (section
    // count changed under a live mutation, or the paint order
    // itself changed): the spawn stamp covers the common path,
    // this keeps appended/removed sections exact.
    for (index, runtime) in runtimes.iter_mut().enumerate() {
        let desired = paint_order.z_index_for(index, sections.len());
        if runtime.z_index != Some(desired)
            && let Some(container) = runtime.container
        {
            commands.entity(container).insert(ZIndex(desired));
            runtime.z_index = Some(desired);
        }
    }
}

/// Measured-or-pinned viewport `(main, cross)` extents.
fn resolve_viewport_extent(
    axis: ScrollAxis,
    pinned: Vec2,
    computed: Option<&ComputedNode>,
) -> (f32, f32) {
    let measured = computed.map_or(Vec2::ZERO, |node| {
        let inverse = node.inverse_scale_factor;
        if inverse.is_finite() && inverse > 0.0 {
            node.size() * inverse
        } else {
            Vec2::ZERO
        }
    });
    let main_measured = sane_extent(main_of(axis, measured));
    let cross_measured = sane_extent(cross_of(axis, measured));
    let main = if main_measured > 0.0 {
        main_measured
    } else {
        sane_extent(main_of(axis, pinned))
    };
    let cross = if cross_measured > 0.0 {
        cross_measured
    } else {
        sane_extent(cross_of(axis, pinned))
    };
    (main, cross)
}

/// Resizes the spacer along the main axis to the laid-out total.
fn sync_spacer_extent(
    nodes: &mut Query<&mut Node>,
    spacer: Option<Entity>,
    axis: ScrollAxis,
    total_extent: f32,
) {
    if let Some(spacer) = spacer
        && let Ok(mut node) = nodes.get_mut(spacer)
    {
        let extent = Val::Px(sane_extent(total_extent));
        if axis == ScrollAxis::Horizontal {
            if node.width != extent {
                node.width = extent;
            }
        } else if node.height != extent {
            node.height = extent;
        }
    }
}

/// Writes the laid-out extents/offset back into the shared scroll
/// state and the paint-clamped `ScrollPosition` (SCROLL-31/WP-28-1).
///
/// The shared state keeps Flutter pixels: `min_extent`/`content_extent`
/// come from the layout's `min_scroll_extent_px`/`max_scroll_extent_px`
/// through the `applyContentDimensions` bounds (so metrics,
/// notifications, and restoration are in pixels terms), while the
/// centered window shift and paint maximum feed the shared state's
/// painted-window mapping. `ScrollPosition` carries the paint-clamped
/// spacer window start, mirrored on a reversed axis.
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "sync pass fields threaded into one write-back helper"
)]
fn sync_scroll_extents_and_position(
    scroll_state: Option<&mut Mut<ScrollViewState>>,
    scroll_position: Option<&mut Mut<ScrollPosition>>,
    axis: ScrollAxis,
    viewport_main: f32,
    viewport_cross: f32,
    pixels_offset_px: f32,
    mapping: SliverOffsetMapping,
) {
    let next_offset = main_vec(axis, pixels_offset_px);
    let paint_clamped = mapping.paint_clamped_window(pixels_offset_px);
    let paint_value = if scroll_state
        .as_ref()
        .is_some_and(|scroll| scroll.paint_mirrored())
    {
        mapping.paint_max - paint_clamped
    } else {
        paint_clamped
    };
    let next_position = main_vec(axis, paint_value);
    // Write through bypass change detection (WP-26-8/SCROLL-31):
    // these are this pass's own write-backs, so the main sync
    // must not read them as external writes next frame (that
    // blocked its `ScrollPosition` adoption and let it overwrite
    // host writes before this pass could read them). Deliberately
    // no `set_changed()` either (ARCH-FND-01): the main sync is a
    // *different* system that runs earlier in the schedule — unlike
    // same-system writes, a flag here would still be visible to it
    // next frame as a fresh external change and reintroduce exactly
    // that overwrite race. The values are consumed by value reads
    // (`state_diverged`, `paint_mirrored`) in both systems; the
    // load-bearing change signals for sliver views stay the host/
    // input writes to `ScrollPosition`/`ScrollViewState` themselves.
    if let Some(scroll) = scroll_state.map(DetectChangesMut::bypass_change_detection) {
        // Legal Flutter pixels minimum (`min(0, min_scroll_extent +
        // anchor * viewport)`), published before the extents write
        // so the measured/legal range reads consistently.
        let mut min_extent = scroll.min_extent;
        if axis == ScrollAxis::Horizontal {
            min_extent.x = mapping.pixels_min;
        } else {
            min_extent.y = mapping.pixels_min;
        }
        if scroll.min_extent != min_extent {
            scroll.min_extent = min_extent;
        }
        // Centered sliver offset mapping (SCROLL-31/WP-28-1): the state
        // offset is pixels; the painted spacer window start is
        // `offset + shift`, clamped into `0..=paint_max`.
        scroll.paint_window_shift = main_vec(axis, mapping.shift);
        scroll.paint_window_max = Some(main_vec(axis, mapping.paint_max));
        let next_viewport = vec_with_main_cross(axis, viewport_main, viewport_cross);
        let next_content =
            vec_with_main_cross(axis, mapping.pixels_max + viewport_main, viewport_cross);
        if scroll.viewport_extent != next_viewport || scroll.content_extent != next_content {
            scroll.set_extents(next_viewport, next_content);
        }
        if scroll.offset != next_offset {
            scroll.offset = next_offset;
        }
        if scroll.paint_mirrored() && scroll.last_written_scroll_position != next_position {
            scroll.last_written_scroll_position = next_position;
        }
    }
    // The position write-back bypasses change detection for the
    // same reason as the state write above: otherwise the main
    // sync re-adopts this pass's own painted value as native
    // input next frame (stalling animations toward the target).
    if let Some(position) = scroll_position.map(DetectChangesMut::bypass_change_detection)
        && position.0 != next_position
    {
        position.0 = next_position;
    }
}

/// Advances the floating histories once at the clamped offset
/// and lays the sequence out for real (the resolved header
/// slivers paint the reveal geometry, and measured sections lay
/// out against their harvested effective extents).
#[allow(
    clippy::too_many_arguments,
    reason = "sequence layout parameters threaded into one helper"
)]
fn layout_resolved_sequence(
    sections: &[SliverSection],
    mut measured_trees: Vec<Option<Box<dyn Sliver>>>,
    runtimes: &mut [SliverSectionRuntime],
    center_index: Option<usize>,
    anchor: f32,
    axis_direction: AxisDirection,
    user_direction: ScrollDirection,
    pixels_offset_px: f32,
    viewport_main: f32,
    viewport_cross: f32,
    cache: f32,
    scroll_active: bool,
    dt_secs: f32,
) -> SliverViewportLayout {
    let base_drefs: Vec<&dyn Sliver> = sections
        .iter()
        .zip(measured_trees.iter())
        .map(|(section, measured)| -> &dyn Sliver {
            match measured {
                Some(pure) => pure.as_ref(),
                None => section,
            }
        })
        .collect();
    let window_offset_px = center_index.map_or(pixels_offset_px, |center| {
        let (_, reverse_total) = centered_totals(&base_drefs, center, viewport_cross);
        pixels_offset_px + sane_sliver_anchor(anchor).mul_add(-viewport_main, reverse_total)
    });
    // Leading bouncing overscroll (negative forward-only pixels)
    // becomes the negative overlap persistent-header stretch consumes.
    let leading_overscroll_px = if center_index.is_none() {
        (-pixels_offset_px).max(0.0)
    } else {
        0.0
    };
    let resolved_headers = resolve_floating_headers(
        sections,
        &base_drefs,
        runtimes,
        window_offset_px,
        viewport_main,
        viewport_cross,
        center_index,
        user_direction,
        scroll_active,
        dt_secs,
        leading_overscroll_px,
    );
    // Effective owned trees win over borrowed sections: a
    // resolved floating header (through padding layers,
    // WP-26-8/SCROLL-33) first, then a measured tree (through
    // padding, likewise).
    let owned: Vec<Option<Box<dyn Sliver>>> = sections
        .iter()
        .zip(measured_trees.iter_mut())
        .zip(resolved_headers.iter())
        .map(|((section, measured), resolved)| {
            resolved_header_tree(section, *resolved).or_else(|| measured.take())
        })
        .collect();
    let drefs: Vec<&dyn Sliver> = sections
        .iter()
        .zip(owned.iter())
        .map(|(section, tree)| -> &dyn Sliver {
            match tree {
                Some(pure) => pure.as_ref(),
                None => section,
            }
        })
        .collect();
    layout_sequence_for_view(
        &drefs,
        center_index,
        anchor,
        axis_direction,
        user_direction,
        pixels_offset_px,
        viewport_main,
        viewport_cross,
        cache,
    )
}

/// Runs the sliver protocol for every [`crate::CustomScrollView`] root.
///
/// Adopts the measured viewport, resolves the offset from the
/// shared scroll state, lays the sequence out, keeps the spacer
/// and section containers placed, and reconciles materialized
/// item windows (bounded by viewport + cache extent).
///
/// Registered by `UiFoundationPlugin` after
/// [`super::sync::sync_scroll_views_system`] (the shared state —
/// physics, flings, notifications — advances there first).
pub fn sync_sliver_viewport_system(
    mut commands: Commands,
    mut roots: Query<(
        Entity,
        &mut SliverViewportState,
        &SliverSections,
        Option<&mut ScrollViewState>,
        Option<&mut ScrollPosition>,
        Option<&ComputedNode>,
    )>,
    mut nodes: Query<&mut Node>,
    item_nodes: Query<&ComputedNode>,
    time: Option<Res<Time>>,
) {
    let dt_secs = time.map_or(0.0, |time| time.delta_secs());
    for (entity, mut state, sections_component, mut scroll_state, mut scroll_position, computed) in
        &mut roots
    {
        let sections = &sections_component.sections;
        let axis = state.axis_direction.axis();
        let (viewport_main, viewport_cross) =
            resolve_viewport_extent(axis, state.viewport_extent, computed);

        if let Some(spacer) = state.content_entity {
            reconcile_runtime_len(
                &mut commands,
                sections,
                spacer,
                axis,
                viewport_cross,
                state.paint_order,
                &mut state.sections,
            );
        }

        let resolved = resolve_frame_offset(
            &mut state,
            scroll_state.as_ref(),
            scroll_position.as_ref(),
            sections,
            axis,
            viewport_main,
            viewport_cross,
            &item_nodes,
        );

        let axis_direction = state.axis_direction;
        let center_index = state.center_index;
        let anchor = state.anchor;
        let layout = layout_resolved_sequence(
            sections,
            resolved.measured_trees,
            &mut state.sections,
            center_index,
            anchor,
            axis_direction,
            resolved.user_direction,
            resolved.pixels_offset_px,
            viewport_main,
            viewport_cross,
            resolved.cache_extent_px,
            resolved.scroll_active,
            dt_secs,
        );

        write_back_layout(
            &mut commands,
            &mut nodes,
            entity,
            &mut state,
            scroll_state.as_mut(),
            scroll_position.as_mut(),
            sections,
            &layout,
            axis,
            viewport_main,
            viewport_cross,
            resolved.pixels_offset_px,
            resolved.cache_extent_px,
        );
    }
}

/// Writes one frame's layout back: spacer size, shrink-wrap root
/// size, shared scroll extents/position, section-container
/// placements, then the stored layout + item reconcile.
#[allow(
    clippy::too_many_arguments,
    reason = "sync pass fields threaded into one write-back helper"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive write-back pass over spacer, root, state, containers and items"
)]
fn write_back_layout(
    commands: &mut Commands,
    nodes: &mut Query<&mut Node>,
    root: Entity,
    state: &mut Mut<SliverViewportState>,
    scroll_state: Option<&mut Mut<ScrollViewState>>,
    scroll_position: Option<&mut Mut<ScrollPosition>>,
    sections: &[SliverSection],
    layout: &SliverViewportLayout,
    axis: ScrollAxis,
    viewport_main: f32,
    viewport_cross: f32,
    pixels_offset_px: f32,
    cache: f32,
) {
    let mapping =
        SliverOffsetMapping::from_layout(layout, state.center_index, state.anchor, viewport_main);
    let window_offset_px = mapping.window_for_pixels(pixels_offset_px);
    sync_spacer_extent(
        nodes,
        state.content_entity,
        axis,
        layout.total_scroll_extent,
    );
    if state.shrink_wrap {
        // ShrinkWrappingViewport feeds its main-axis size from the
        // laid-out `shrinkWrapExtent` (sum of `maxPaintExtent`,
        // `rendering/viewport.dart:2142-2154`; SCROLL-31/WP-28-1).
        sync_node_main_extent(nodes, root, axis, layout.shrink_wrap_extent);
    }
    sync_scroll_extents_and_position(
        scroll_state,
        scroll_position,
        axis,
        viewport_main,
        viewport_cross,
        pixels_offset_px,
        mapping,
    );

    // Section containers follow the laid-out sequence (spacer
    // coordinates; persistent headers paint from their layout
    // position).
    for (container, placement) in
        collect_section_writes(state, sections, layout, axis, window_offset_px)
    {
        commands.entity(container).insert(placement);
    }

    store_layout_and_reconcile(
        commands,
        state,
        sections,
        layout,
        axis,
        viewport_main,
        viewport_cross,
        pixels_offset_px,
        window_offset_px,
        cache,
    );
}

/// Writes the laid-out main-axis extent onto a node (the
/// shrink-wrapping viewport root).
fn sync_node_main_extent(
    nodes: &mut Query<&mut Node>,
    entity: Entity,
    axis: ScrollAxis,
    extent_px: f32,
) {
    if let Ok(mut node) = nodes.get_mut(entity) {
        let extent = Val::Px(sane_extent(extent_px));
        if axis == ScrollAxis::Horizontal {
            if node.width != extent {
                node.width = extent;
            }
        } else if node.height != extent {
            node.height = extent;
        }
    }
}

/// Stores the final layout on the viewport state (bypassing its
/// change detection, like the write-back above: `last_layout` and
/// the section runtime caches are this sync pass's own snapshots,
/// rewritten every frame, with no `Changed<SliverViewportState>`
/// consumer — ARCH-FND-01) and reconciles every section's
/// materialized window against it.
#[allow(
    clippy::too_many_arguments,
    reason = "sync pass fields threaded into one write-back helper"
)]
fn store_layout_and_reconcile(
    commands: &mut Commands,
    state: &mut Mut<SliverViewportState>,
    sections: &[SliverSection],
    layout: &SliverViewportLayout,
    axis: ScrollAxis,
    viewport_main: f32,
    viewport_cross: f32,
    pixels_offset_px: f32,
    window_offset_px: f32,
    cache: f32,
) {
    let raw = state.bypass_change_detection();
    raw.viewport_extent = vec_with_main_cross(axis, viewport_main, viewport_cross);
    raw.scroll_offset_px = pixels_offset_px;
    raw.last_layout = layout.clone();
    reconcile_all_sections(
        commands,
        sections,
        layout,
        window_offset_px - cache,
        window_offset_px + viewport_main + cache,
        axis,
        raw.axis_direction.is_reversed(),
        &mut raw.sections,
    );
    // Dead-reckoning anchors re-baseline against the window this
    // frame actually materialized (WP-25-10).
    refresh_measure_anchors(sections, layout, &mut raw.sections);
}
