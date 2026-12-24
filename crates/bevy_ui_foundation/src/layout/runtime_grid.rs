//! Post-layout grid delegate passes for `Grid` (WP-7: L27; WP-11/C20).
//!
//! Flutter's `SliverGridDelegateWithMaxCrossAxisExtent` derives the
//! cross-axis tile count from the available extent while laying out
//! (`rendering/sliver_grid.dart:504-508` › `getLayout`):
//! `max(1, ceil(crossAxisExtent / (maxCrossAxisExtent + crossAxisSpacing)))`.
//!
//! The ceiling is what keeps every tile at most `maxCrossAxisExtent` wide
//! (the delegate doc at `sliver_grid.dart:425-430`: 500px at a 150px
//! maximum is four 125px columns).
//!
//! Bevy spawns without knowing the parent extent, so
//! [`sync_grid_runtime_system`] recomputes the count in
//! `UiSystems::PostLayout` (WP-13/A-18) from this frame's fresh
//! [`ComputedNode`] content width.
//!
//! Its track writes land in the next layout pass, the same accepted
//! one-pass lag as `OverflowBar` and the WP-5/WP-6 runtime systems, and it
//! rewrites the grid tracks only when the count (or the row tracks derived
//! from it) changes.
//!
//! WP-11/C20 adds the delegate's main-axis tile sizing: the tile height is
//! `mainAxisExtent ?? childCrossAxisExtent / childAspectRatio`
//! (`rendering/sliver_grid.dart:399,514`), with `mainAxisExtent` taking
//! precedence.
//!
//! When a main-axis extent is set it already spawns as pixel row tracks;
//! when an *explicit* child aspect ratio is set the runtime now derives the
//! same pixel row tracks from the measured content width, the column count,
//! and both gaps.
//!
//! It also tightens each relative child's height to the tile height,
//! because Flutter hands every tile tight constraints while Taffy would let
//! an explicit child height beat the track.
//!
//! The Flutter *default* ratio (`1.0`, comfortably the common case) stays
//! a pure spawn-time stamp on the child node (see [`Grid`](super::Grid)):
//! no runtime tracks are written for it, so auto-sized row grids keep
//! Taffy's behaviour.
//!
//! This is deliberately not a sliver protocol: the grid stays an eager CSS
//! grid (no lazy building, scrolling, or cache).
//!
//! Large lazy grids use [`crate::scroll::LazyGrid`] (LAYOUT-02), the
//! `CustomScrollView` + `SliverSection::Grid` adapter that reuses the
//! sliver delegate's uniform-track arithmetic while materializing only the
//! visible rows plus cache (or [`crate::VirtualGridView`] for fixed-extent
//! grids).

use super::runtime_common::{RUNTIME_DELTA, RuntimeAxis, content_extent};
use crate::numeric::positive_or;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Local, ParamSet, Query};
use bevy::ui::{ComputedNode, Node, PositionType, RepeatedGridTrack, Val};

/// Live grid state for a [`Grid`](super::Grid) root.
///
/// Always inserted at spawn (WP-11/C20); consumed by
/// [`sync_grid_runtime_system`].
///
/// [`Self::columns`] is the current column count (the spawn-time fixed
/// count until the runtime system first measures a definite width); the
/// extents mirror the widget's setters and are public so hosts can retune
/// them at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
pub struct GridNode {
    /// Current column count.
    pub columns: u16,
    /// Maximum cross-axis (tile width) extent in logical pixels;
    /// `None` keeps the fixed column count.
    pub max_cross_axis_extent: Option<f32>,
    /// Main-axis (tile height) extent in logical pixels written as
    /// fixed row tracks; `None` leaves rows auto-sized (unless an
    /// explicit [`Self::child_aspect_ratio`] derives them).
    pub main_axis_extent: Option<f32>,
    /// Row-track count the runtime system last wrote (`0` until it
    /// first writes row tracks, e.g. when only the column count is
    /// runtime-owned). The settled-frame gate: rows are rewritten
    /// only when the derived count *or* the written track itself
    /// changes, so no track vector is allocated per frame.
    pub rows: u16,
    /// Explicit child width/height ratio (`childAspectRatio`), if the
    /// host set one. `None` records that the Flutter default ratio
    /// (`1.0`) applies as a spawn-time stamp only — the runtime writes
    /// pixel row tracks solely for an explicit ratio (WP-11/C20).
    ///
    /// Adding this field is a breaking change for external struct
    /// literals; hand-built markers set it from their spawn state.
    pub child_aspect_ratio: Option<f32>,
}

/// Cross-axis tile count for `width` under `max_extent`.
///
/// Mirrors Flutter's `SliverGridDelegateWithMaxCrossAxisExtent` formula
/// (`max(1, ceil(width / (extent + spacing)))`,
/// `rendering/sliver_grid.dart:504-508`): rounding *up* is what keeps every
/// tile at most `extent` wide once the `count - 1` gaps are taken out.
///
/// For example, 500px at a 150px maximum is four 125px columns
/// (`sliver_grid.dart:428-430`); 200px at 150px is two 100px columns,
/// where a floor would leave one 200px tile violating the maximum.
///
/// Non-positive or non-finite extent, or non-finite width, yields `1`.
/// Non-positive or non-finite spacing is treated as `0`.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "count is range-checked to [1, u16::MAX] immediately before the cast, so the truncation/sign loss the lints warn about cannot occur"
)]
pub fn grid_columns_for_extent(width: f32, spacing: f32, max_extent: f32) -> u16 {
    if !width.is_finite() || !max_extent.is_finite() || max_extent <= 0.0 {
        return 1;
    }
    let spacing = positive_or(spacing, 0.0);
    let width = width.max(0.0);
    let count = (width / (max_extent + spacing)).ceil();
    if count < 1.0 {
        1
    } else if count > f32::from(u16::MAX) {
        u16::MAX
    } else {
        count as u16
    }
}

/// Resolves a gap to logical pixels against `percent_base` (percent
/// gaps resolve against the container's content size on that axis,
/// like Bevy); degenerate gaps contribute `0`.
fn gap_px(gap: Val, percent_base: f32) -> f32 {
    match gap {
        Val::Px(px) if px.is_finite() && px > 0.0 => px,
        Val::Percent(percent) if percent.is_finite() && percent > 0.0 => {
            percent / 100.0 * percent_base.max(0.0)
        }
        _ => 0.0,
    }
}

/// Main-axis tile extent for a grid of the given measured width.
///
/// Follows Flutter's `childMainAxisExtent = mainAxisExtent ??
/// childCrossAxisExtent / childAspectRatio`
/// (`rendering/sliver_grid.dart:399`): [`GridNode::main_axis_extent`]
/// wins over the ratio.
///
/// The cross extent is the usable width after the `columns - 1` column
/// gaps divided by the column count (`sliver_grid.dart:396-398`).
///
/// Returns `None` when neither extent is set (rows stay auto-sized) or the
/// inputs are degenerate (no measured width yet, invalid ratio).
#[must_use]
pub fn grid_tile_height(
    content_width: f32,
    columns: u16,
    column_gap: Val,
    child_aspect_ratio: Option<f32>,
    main_axis_extent: Option<f32>,
) -> Option<f32> {
    if !content_width.is_finite() || content_width <= 0.0 {
        return None;
    }
    if let Some(extent) = main_axis_extent {
        return extent.is_finite().then_some(extent.max(0.0));
    }
    let ratio = child_aspect_ratio?;
    if !ratio.is_finite() || ratio <= 0.0 {
        return None;
    }
    let columns = f32::from(columns.max(1));
    let gap = gap_px(column_gap, content_width);
    let usable = gap.mul_add(-(columns - 1.0), content_width).max(0.0);
    Some(usable / columns / ratio)
}

/// Recomputes `Grid` column counts and tile row tracks from measured
/// widths (see the module docs); registered by `UiFoundationPlugin`
/// in `UiSystems::PostLayout`.
pub fn sync_grid_runtime_system(
    mut grids: ParamSet<(
        Query<(Entity, &mut GridNode, &mut Node, &ComputedNode)>,
        Query<&mut Node>,
    )>,
    children: Query<&Children>,
    // Reused `Local` buffer of `(child, tile height)` tighten jobs
    // collected during the container pass and applied through the
    // child-node query afterwards (the two queries cannot be
    // borrowed together), so steady-state frames allocate nothing.
    mut tighten_jobs: Local<Vec<(Entity, f32)>>,
) {
    tighten_jobs.clear();
    for (entity, mut marker, mut node, computed) in grids.p0().iter_mut() {
        let width = content_extent(computed, RuntimeAxis::Width);
        if let Some(extent) = marker.max_cross_axis_extent {
            // A zero/unmeasured width would collapse the grid to one
            // column for a frame; wait for a real measurement instead.
            if width > 0.0 {
                let columns =
                    grid_columns_for_extent(width, gap_px(node.column_gap, width), extent);
                if columns != marker.columns {
                    marker.columns = columns;
                    node.grid_template_columns = vec![RepeatedGridTrack::flex(columns, 1.0)];
                }
            }
        }
        let tile_height = grid_tile_height(
            width,
            marker.columns,
            node.column_gap,
            marker.child_aspect_ratio,
            marker.main_axis_extent,
        );
        if let Some(tile_height) = tile_height {
            let child_count = children.get(entity).map_or(0, |kids| kids.len());
            let columns = usize::from(marker.columns.max(1));
            let rows = child_count.div_ceil(columns).max(1);
            let rows = u16::try_from(rows).unwrap_or(u16::MAX);
            // Allocation-free settled gate (like the column path
            // above): the desired single track is compared in place;
            // a fresh vector is built only on an actual change.
            let desired = RepeatedGridTrack::px(rows, tile_height);
            if marker.rows != rows
                || node.grid_template_rows != [RepeatedGridTrack::px(rows, tile_height)]
            {
                marker.rows = rows;
                node.grid_template_rows = vec![desired];
            }
            // Tighten every direct child's height to the tile height
            // (Flutter hands tiles tight constraints): an explicit
            // child height must not beat the delegate's tile height.
            if tile_height > 0.0
                && let Ok(kids) = children.get(entity)
            {
                tighten_jobs.extend(kids.iter().map(|child| (*child, tile_height)));
            }
        }
    }
    for (child, tile_height) in &*tighten_jobs {
        if let Ok(mut child_node) = grids.p1().get_mut(*child)
            && child_node.position_type == PositionType::Relative
            && !matches!(child_node.height, Val::Px(px) if (px - tile_height).abs() <= RUNTIME_DELTA)
        {
            child_node.height = Val::Px(*tile_height);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{grid_columns_for_extent, grid_tile_height};
    use bevy::ui::Val;

    #[test]
    fn max_extent_formula_matches_flutter_tile_math() {
        // `ceil(width / (extent + spacing))`, at least 1
        // (`rendering/sliver_grid.dart:504-508`): rounding up keeps
        // every tile ≤ extent (500px/150px → four 125px tiles,
        // `sliver_grid.dart:428-430`; 200px/150px → two 100px tiles,
        // where floor would leave one 200px tile over the maximum).
        assert_eq!(grid_columns_for_extent(500.0, 0.0, 150.0), 4);
        assert_eq!(grid_columns_for_extent(200.0, 0.0, 150.0), 2);
        assert_eq!(grid_columns_for_extent(300.0, 0.0, 100.0), 3);
        assert_eq!(grid_columns_for_extent(299.0, 0.0, 100.0), 3);
        assert_eq!(grid_columns_for_extent(50.0, 0.0, 100.0), 1);
        assert_eq!(grid_columns_for_extent(0.0, 0.0, 100.0), 1);
        // Spacing participates in the divisor only: each additional
        // tile costs one gap, so 320px at 10px spacing/100px extent is
        // ceil(320/110) = 3 and 209px is ceil(209/110) = 2.
        assert_eq!(grid_columns_for_extent(320.0, 10.0, 100.0), 3);
        assert_eq!(grid_columns_for_extent(319.0, 10.0, 100.0), 3);
        assert_eq!(grid_columns_for_extent(330.0, 10.0, 100.0), 3);
        assert_eq!(grid_columns_for_extent(210.0, 10.0, 100.0), 2);
        assert_eq!(grid_columns_for_extent(209.0, 10.0, 100.0), 2);
        // Degenerate inputs stay at one column.
        assert_eq!(grid_columns_for_extent(300.0, 0.0, 0.0), 1);
        assert_eq!(grid_columns_for_extent(300.0, 0.0, f32::NAN), 1);
        assert_eq!(grid_columns_for_extent(f32::INFINITY, 0.0, 100.0), 1);
        assert_eq!(grid_columns_for_extent(300.0, f32::NAN, 100.0), 3);
    }

    #[test]
    fn tile_height_matches_flutter_delegate_math() {
        // Flutter `sliver_grid.dart:396-403`: usable width after the
        // column gaps, split by the count, then divided by the ratio.
        // 400px, 2 columns, no gap, ratio 2.0 -> (400/2)/2 = 100.
        assert_eq!(
            grid_tile_height(400.0, 2, Val::Px(0.0), Some(2.0), None),
            Some(100.0)
        );
        // A 20px cross-axis gap shrinks each tile: (400-20)/2/2 = 95.
        assert_eq!(
            grid_tile_height(400.0, 2, Val::Px(20.0), Some(2.0), None),
            Some(95.0)
        );
        // Percent gaps resolve against the content width (Bevy):
        // 10% of 400 = 40 -> (400-40)/2/1 = 180.
        assert_eq!(
            grid_tile_height(400.0, 2, Val::Percent(10.0), Some(1.0), None),
            Some(180.0)
        );
        // `mainAxisExtent` takes precedence over the ratio
        // (`mainAxisExtent ?? cross / ratio`, `sliver_grid.dart:399`).
        assert_eq!(
            grid_tile_height(400.0, 2, Val::Px(0.0), Some(2.0), Some(40.0)),
            Some(40.0)
        );
        // No explicit ratio and no extent: rows stay auto-sized.
        assert_eq!(grid_tile_height(400.0, 2, Val::Px(0.0), None, None), None);
        // Degenerate inputs never produce a tile height.
        assert_eq!(
            grid_tile_height(0.0, 2, Val::Px(0.0), Some(2.0), None),
            None
        );
        assert_eq!(
            grid_tile_height(400.0, 2, Val::Px(0.0), Some(0.0), None),
            None
        );
        assert_eq!(
            grid_tile_height(f32::NAN, 2, Val::Px(0.0), Some(2.0), None),
            None
        );
    }
}
