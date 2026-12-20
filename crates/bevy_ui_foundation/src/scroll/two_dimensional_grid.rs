//! Fixed-cell two-dimensional grid delegate and convenience builder
//! (SCROLL-01; Flutter `SliverGridDelegate`-style lattice expressed
//! through [`TwoDimensionalViewportDelegate`]).
//!
//! [`TwoDimensionalGridDelegate`] plans only the cells intersecting
//! the viewport + per-axis cache rectangle, using O(1) range
//! arithmetic per axis (no scanning over `column_count × row_count`):
//! a one-million-cell grid materializes only the few dozen cells in
//! the diagonal cache window. [`TwoDimensionalGridView`] wraps
//! [`TwoDimensionalViewportView`] with that delegate for the common
//! uniform-grid case while retaining the full true-2D viewport engine
//! (independent offsets, diagonal cache, lazy vicinities, true 2D
//! metrics).

use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::drag::index_from_fractional;
use super::physics::ScrollPhysics;
use super::two_dimensional_viewport::TwoDimensionalChildGeometry;
use super::two_dimensional_viewport::TwoDimensionalLayoutQuery;
use super::two_dimensional_viewport::TwoDimensionalMainAxis;
use super::two_dimensional_viewport::TwoDimensionalVicinity;
use super::two_dimensional_viewport::TwoDimensionalViewportDelegate;
use super::two_dimensional_viewport::TwoDimensionalViewportLayout;
use super::two_dimensional_viewport::TwoDimensionalViewportView;
use crate::core::IntoUiElement;
use crate::core::Styled;
use crate::core::UiStyle;
use crate::numeric::usize_to_f32;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use std::ops::Range;

/// Fixed-cell uniform lattice delegate: `columns × rows` cells of
/// `cell_extent_px` with optional spacing between columns/rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoDimensionalGridDelegate {
    /// Number of columns across (`0` plans no children).
    pub columns: usize,
    /// Number of rows (`0` plans no children).
    pub rows: usize,
    /// Cell size in logical pixels (non-finite/non-positive reads as
    /// degenerate and plans no cells).
    pub cell_extent_px: Vec2,
    /// Gap between columns/rows in logical pixels (non-finite or
    /// negative reads as `0`).
    pub spacing_px: Vec2,
}

impl TwoDimensionalGridDelegate {
    /// Creates a grid delegate with no spacing.
    #[must_use]
    pub const fn new(columns: usize, rows: usize, cell_extent_px: Vec2) -> Self {
        Self {
            columns,
            rows,
            cell_extent_px,
            spacing_px: Vec2::ZERO,
        }
    }

    /// Sets the inter-column and inter-row spacing (builder-style).
    #[must_use]
    pub const fn with_spacing(mut self, spacing_px: Vec2) -> Self {
        self.spacing_px = spacing_px;
        self
    }

    /// Full content extent (columns/rows times cells plus gaps).
    #[must_use]
    pub fn content_extent_px(&self) -> Vec2 {
        let cell = sane_cell(self.cell_extent_px);
        if self.columns == 0 || self.rows == 0 || cell.x <= 0.0 || cell.y <= 0.0 {
            return Vec2::ZERO;
        }
        let spacing = sane_spacing(self.spacing_px);
        Vec2::new(
            usize_to_f32(self.columns.saturating_sub(1))
                .mul_add(spacing.x, usize_to_f32(self.columns) * cell.x),
            usize_to_f32(self.rows.saturating_sub(1))
                .mul_add(spacing.y, usize_to_f32(self.rows) * cell.y),
        )
    }

    /// Geometry of cell `vicinity` when in range (zero-size/degenerate
    /// grids return `None`).
    #[must_use]
    pub fn child_geometry(
        &self,
        vicinity: TwoDimensionalVicinity,
    ) -> Option<TwoDimensionalChildGeometry> {
        let cell = sane_cell(self.cell_extent_px);
        if vicinity.x_index >= self.columns
            || vicinity.y_index >= self.rows
            || cell.x <= 0.0
            || cell.y <= 0.0
        {
            return None;
        }
        let spacing = sane_spacing(self.spacing_px);
        let offset = Vec2::new(
            usize_to_f32(vicinity.x_index) * (cell.x + spacing.x),
            usize_to_f32(vicinity.y_index) * (cell.y + spacing.y),
        );
        Some(TwoDimensionalChildGeometry {
            vicinity,
            layout_offset_px: offset,
            size_px: cell,
        })
    }
}

impl TwoDimensionalViewportDelegate for TwoDimensionalGridDelegate {
    fn layout(&self, query: &TwoDimensionalLayoutQuery) -> TwoDimensionalViewportLayout {
        let content_extent_px = self.content_extent_px();
        let cell = sane_cell(self.cell_extent_px);
        if self.columns == 0 || self.rows == 0 || cell.x <= 0.0 || cell.y <= 0.0 {
            return TwoDimensionalViewportLayout {
                content_extent_px,
                children: Vec::new(),
            };
        }
        let spacing = sane_spacing(self.spacing_px);
        let cache = sanitize_cache(query.cache_extent_px);
        let window_x = (
            query.scroll_offset_px.x - cache.x,
            query.scroll_offset_px.x + query.viewport_extent_px.x + cache.x,
        );
        let window_y = (
            query.scroll_offset_px.y - cache.y,
            query.scroll_offset_px.y + query.viewport_extent_px.y + cache.y,
        );
        let columns = axis_range(self.columns, cell.x, spacing.x, window_x.0, window_x.1);
        let rows = axis_range(self.rows, cell.y, spacing.y, window_y.0, window_y.1);
        let mut children = Vec::with_capacity(columns.len().saturating_mul(rows.len()));
        for y_index in rows {
            for x_index in columns.clone() {
                let vicinity = TwoDimensionalVicinity::new(x_index, y_index);
                children.push(TwoDimensionalChildGeometry {
                    vicinity,
                    layout_offset_px: Vec2::new(
                        usize_to_f32(x_index) * (cell.x + spacing.x),
                        usize_to_f32(y_index) * (cell.y + spacing.y),
                    ),
                    size_px: cell,
                });
            }
        }
        TwoDimensionalViewportLayout {
            content_extent_px,
            children,
        }
    }
}

/// Sanitizes a cell extent: finite positive components stand, else 0.
fn sane_cell(value: Vec2) -> Vec2 {
    let axis = |component: f32| {
        if component.is_finite() && component > 0.0 {
            component
        } else {
            0.0
        }
    };
    Vec2::new(axis(value.x), axis(value.y))
}

/// Sanitizes spacing: finite non-negative components, else 0.
fn sane_spacing(value: Vec2) -> Vec2 {
    let axis = |component: f32| {
        if component.is_finite() && component > 0.0 {
            component
        } else {
            0.0
        }
    };
    Vec2::new(axis(value.x), axis(value.y))
}

/// Sanitizes cache extents negative/non-finite to 0.
fn sanitize_cache(value: Vec2) -> Vec2 {
    let axis = |component: f32| {
        if component.is_finite() && component > 0.0 {
            component
        } else {
            0.0
        }
    };
    Vec2::new(axis(value.x), axis(value.y))
}

/// O(1) item range intersecting `[window_start, window_end)` for a
/// one-axis lattice of `count` items with `extent` size and `spacing`
/// gap between items.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "float-to-index conversions are range-checked finite positives clamped to count"
)]
fn axis_range(
    count: usize,
    extent: f32,
    spacing: f32,
    window_start: f32,
    window_end: f32,
) -> Range<usize> {
    if count == 0
        || extent <= 0.0
        || !window_start.is_finite()
        || !window_end.is_finite()
        || window_end <= 0.0
        || window_end <= window_start
    {
        return 0..0;
    }
    let stride = extent + spacing;
    let last_start = usize_to_f32(count - 1) * stride;
    if window_start >= last_start + extent {
        return 0..0;
    }
    let first = if window_start <= 0.0 {
        0
    } else {
        let raw = (window_start / stride).floor();
        let base = if raw.is_finite() && raw > 0.0 {
            index_from_fractional(raw).min(count)
        } else {
            0
        };
        if base >= count {
            return 0..0;
        }
        if usize_to_f32(base).mul_add(stride, extent) <= window_start {
            base + 1
        } else {
            base
        }
    };
    if first >= count {
        return 0..0;
    }
    let end = if window_end >= last_start + extent {
        count
    } else {
        let raw = (window_end / stride).ceil();
        if !raw.is_finite() || raw <= 0.0 {
            first
        } else {
            index_from_fractional(raw).clamp(first, count)
        }
    };
    if end <= first { 0..0 } else { first..end }
}

/// Fluent wrapper for a lazy, scrolling two-dimensional grid
/// (`TwoDimensionalViewportView` + [`TwoDimensionalGridDelegate`]).
///
/// The builder delegates all viewport options to
/// [`TwoDimensionalViewportView`] and implements [`Styled`] /
/// [`IntoUiElement`], so it spawns a true 2D viewport root whose
/// children are fixed-size cells materialized by vicinity.
pub struct TwoDimensionalGridView {
    /// Underlying true-2D viewport builder.
    viewport: TwoDimensionalViewportView,
}

impl TwoDimensionalGridView {
    /// Creates a lazy 2D grid from an explicit
    /// [`TwoDimensionalGridDelegate`] and vicinity factory.
    #[must_use]
    pub fn new(
        delegate: TwoDimensionalGridDelegate,
        build_child: impl Fn(TwoDimensionalVicinity, &mut Commands, Entity) -> Entity
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            viewport: TwoDimensionalViewportView::new(delegate, build_child),
        }
    }

    /// Creates a lazy 2D grid of `columns × rows` cells of uniform
    /// `cell_extent_px` with zero spacing.
    #[must_use]
    pub fn uniform(
        columns: usize,
        rows: usize,
        cell_extent_px: Vec2,
        build_child: impl Fn(TwoDimensionalVicinity, &mut Commands, Entity) -> Entity
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self::new(
            TwoDimensionalGridDelegate::new(columns, rows, cell_extent_px),
            build_child,
        )
    }

    /// Pins the viewport extent in logical pixels.
    #[must_use]
    pub fn viewport_extent(mut self, extent: Vec2) -> Self {
        self.viewport = self.viewport.viewport_extent(extent);
        self
    }

    /// Sets independent horizontal/vertical cache extents.
    #[must_use]
    pub fn cache_extent_px(mut self, extent: Vec2) -> Self {
        self.viewport = self.viewport.cache_extent_px(extent);
        self
    }

    /// Sets the initial scroll offset.
    #[must_use]
    pub fn offset(mut self, offset: Vec2) -> Self {
        self.viewport = self.viewport.offset(offset);
        self
    }

    /// Sets both axes' leading directions.
    #[must_use]
    pub fn axis_directions(mut self, horizontal: AxisDirection, vertical: AxisDirection) -> Self {
        self.viewport = self.viewport.axis_directions(horizontal, vertical);
        self
    }

    /// Sets the child traversal/paint order.
    #[must_use]
    pub fn main_axis(mut self, main_axis: TwoDimensionalMainAxis) -> Self {
        self.viewport = self.viewport.main_axis(main_axis);
        self
    }

    /// Sets the physics base.
    #[must_use]
    pub fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.viewport = self.viewport.physics(physics);
        self
    }

    /// Sets the per-view [`ScrollConfig`].
    #[must_use]
    pub fn scroll_config(mut self, config: ScrollConfig) -> Self {
        self.viewport = self.viewport.scroll_config(config);
        self
    }
}

impl Styled for TwoDimensionalGridView {
    fn style_mut(&mut self) -> &mut UiStyle {
        self.viewport.style_mut()
    }
}

impl IntoUiElement for TwoDimensionalGridView {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        self.viewport.spawn_into(commands, parent)
    }
}

#[cfg(test)]
mod tests {
    use super::TwoDimensionalGridDelegate;
    use crate::scroll::{TwoDimensionalLayoutQuery, TwoDimensionalViewportDelegate};
    use bevy::math::Vec2;

    #[test]
    fn two_dimensional_grid_layout_returns_empty_on_nan_scroll_offset() {
        let delegate = TwoDimensionalGridDelegate::new(10, 10, Vec2::new(50.0, 50.0));
        let layout = delegate.layout(&TwoDimensionalLayoutQuery {
            viewport_extent_px: Vec2::new(200.0, 200.0),
            scroll_offset_px: Vec2::new(f32::NAN, 0.0),
            cache_extent_px: Vec2::ZERO,
        });
        assert_eq!(layout.children, Vec::new());
    }

    #[test]
    fn two_dimensional_grid_layout_returns_empty_on_nan_viewport_extent() {
        let delegate = TwoDimensionalGridDelegate::new(10, 10, Vec2::new(50.0, 50.0));
        let layout = delegate.layout(&TwoDimensionalLayoutQuery {
            viewport_extent_px: Vec2::new(200.0, f32::NAN),
            scroll_offset_px: Vec2::ZERO,
            cache_extent_px: Vec2::ZERO,
        });
        assert_eq!(layout.children, Vec::new());
    }
}

#[cfg(test)]
mod property_tests {
    use super::axis_range;
    use proptest::prelude::*;

    fn any_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::MIN),
            Just(f32::MAX),
            -1.0e12_f32..1.0e12_f32,
            -1.0_f32..1.0_f32,
        ]
    }

    proptest! {
        #[test]
        fn axis_range_is_ordered_and_bounded(
            count in any::<usize>(),
            extent in any_f32(),
            spacing in any_f32(),
            window_start in any_f32(),
            window_end in any_f32(),
        ) {
            let range = axis_range(count, extent, spacing, window_start, window_end);
            prop_assert!(
                range.start <= range.end,
                "range={range:?} count={count} extent={extent} spacing={spacing} \
                 window=({window_start}, {window_end})"
            );
            prop_assert!(range.end <= count);
        }

        #[test]
        fn axis_range_is_empty_for_degenerate_windows(
            count in any::<usize>(),
            extent in any_f32(),
            spacing in any_f32(),
            window_start in any_f32(),
            window_end in any_f32(),
        ) {
            prop_assume!(
                count == 0
                    || !window_start.is_finite()
                    || !window_end.is_finite()
                    || window_end <= 0.0
                    || window_end <= window_start
            );
            prop_assert_eq!(
                axis_range(count, extent, spacing, window_start, window_end),
                0..0
            );
        }
    }
}
