//! Variable-span / variable-extent layout plan for virtual grids
//! (SCROLL-03; the uniform grid path stays the fast path in
//! `super::virtual_grid`).
//!
//! A [`VirtualGridLayout`] precomputes deterministic row-major
//! placements for items whose cross-axis span and main-axis extent
//! vary per index. Items are packed left-to-right in rows of
//! `column_count` columns: an item occupies `column_span` contiguous
//! columns (clamped to `1..=column_count`) and gets its own main-axis
//! extent (non-finite or non-positive values fall back to the grid's
//! uniform `row_extent_px`). A row's height is the maximum resolved
//! extent of its items; `row_starts` / `row_tops` prefix tables make
//! visible-window range lookups binary-search fast while the uniform
//! `VirtualGridState` path keeps O(1) arithmetic without allocating a
//! plan.

use super::virtual_common::sanitized_item_extent_px;
use crate::numeric::usize_to_f32;
use std::ops::Range;

/// Per-item sizing lookup result for a variable virtual grid
/// (`column_span` columns wide, `main_extent_px` tall).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VirtualGridItemSpec {
    /// Number of columns occupied (`0` reads as `1`; clamped to the
    /// grid's column count when laid out).
    pub column_span: u16,
    /// Main-axis extent in logical pixels (non-finite or
    /// non-positive values fall back to the grid's uniform
    /// `row_extent_px`).
    pub main_extent_px: f32,
}

impl VirtualGridItemSpec {
    /// Creates an item spec with an explicit span and main extent.
    #[must_use]
    pub const fn new(column_span: u16, main_extent_px: f32) -> Self {
        Self {
            column_span,
            main_extent_px,
        }
    }

    /// A one-column item of `main_extent_px` (default span).
    #[must_use]
    pub const fn new_uniform(main_extent_px: f32) -> Self {
        Self::new(1, main_extent_px)
    }

    /// Sets the column span (builder-style).
    #[must_use]
    pub const fn with_column_span(mut self, column_span: u16) -> Self {
        self.column_span = column_span;
        self
    }

    /// Sets the main-axis extent (builder-style).
    #[must_use]
    pub const fn with_main_extent(mut self, main_extent_px: f32) -> Self {
        self.main_extent_px = main_extent_px;
        self
    }

    /// Sanitised span for a grid with `column_count` columns:
    /// `column_span.max(1)` clamped to `column_count`.
    #[must_use]
    pub fn resolved_span(self, column_count: usize) -> usize {
        if column_count == 0 {
            return 0;
        }
        usize::from(self.column_span.max(1)).min(column_count)
    }

    /// Resolved main extent, falling back to `fallback_extent_px` for
    /// non-finite or non-positive values.
    #[must_use]
    pub fn resolved_main_extent(self, fallback_extent_px: f32) -> f32 {
        if self.main_extent_px.is_finite() && self.main_extent_px > 0.0 {
            self.main_extent_px
        } else {
            sanitized_item_extent_px(fallback_extent_px)
        }
    }
}

/// Resolved placement of one item in a [`VirtualGridLayout`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VirtualGridLayoutItem {
    /// Row index containing the item.
    pub row: usize,
    /// First column index occupied by the item.
    pub column: usize,
    /// Cross-axis offset inside the grid spacer in logical pixels.
    pub left_px: f32,
    /// Main-axis offset inside the grid spacer in logical pixels.
    pub top_px: f32,
    /// Item cross-axis extent (`column_span * column_extent_px`).
    pub width_px: f32,
    /// Item main-axis extent (its resolved spec extent).
    pub height_px: f32,
}

/// Precomputed variable-span / variable-extent lattice for a virtual
/// grid (SCROLL-03).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VirtualGridLayout {
    /// Number of logical items laid out.
    pub item_count: usize,
    /// Number of columns.
    pub column_count: usize,
    /// Uniform column extent in logical pixels.
    pub column_extent_px: f32,
    /// Fallback main extent in logical pixels.
    pub row_extent_px: f32,
    /// Per-item placements, in logical index order.
    pub placements: Vec<VirtualGridLayoutItem>,
    /// Per-row cumulative main-axis tops (`len == row_count + 1`,
    /// last entry is the content height).
    pub row_tops_px: Vec<f32>,
    /// Per-row item-index ranges (`len == row_count + 1`, last entry
    /// is `item_count`).
    pub row_item_starts: Vec<usize>,
}

impl VirtualGridLayout {
    /// Computes the layout plan for `item_count` items in
    /// `column_count` columns, querying `spec` once per item.
    #[must_use]
    pub fn compute(
        item_count: usize,
        column_count: usize,
        row_extent_px: f32,
        column_extent_px: f32,
        spec: &dyn Fn(usize) -> VirtualGridItemSpec,
    ) -> Self {
        let row_extent_px = sanitized_item_extent_px(row_extent_px);
        let column_extent_px = sanitized_item_extent_px(column_extent_px);
        let mut layout = Self {
            item_count,
            column_count,
            column_extent_px,
            row_extent_px,
            placements: Vec::new(),
            row_tops_px: vec![0.0],
            row_item_starts: vec![0],
        };
        if item_count == 0 || column_count == 0 {
            layout.placements = Vec::new();
            if item_count > 0 {
                // No columns: nothing can be placed; keep one empty
                // row bookkeeping table so height stays zero.
                layout.row_tops_px = vec![0.0];
                layout.row_item_starts = vec![item_count];
            }
            return layout;
        }
        layout.placements.reserve(item_count);
        let mut row_items: Vec<VirtualGridLayoutItem> = Vec::new();
        let mut column_cursor = 0_usize;
        let mut top = 0.0_f32;
        for index in 0..item_count {
            let item_spec = spec(index);
            let span = item_spec.resolved_span(column_count);
            if column_cursor > 0 && column_cursor + span > column_count {
                finish_row(&mut layout, &mut row_items, &mut top, index);
                column_cursor = 0;
            }
            let height = item_spec.resolved_main_extent(row_extent_px);
            row_items.push(VirtualGridLayoutItem {
                row: layout.row_tops_px.len() - 1,
                column: column_cursor,
                left_px: usize_to_f32(column_cursor) * column_extent_px,
                top_px: top,
                width_px: usize_to_f32(span) * column_extent_px,
                height_px: height,
            });
            column_cursor += span;
            if column_cursor >= column_count {
                finish_row(&mut layout, &mut row_items, &mut top, index + 1);
                column_cursor = 0;
            }
        }
        if !row_items.is_empty() {
            finish_row(&mut layout, &mut row_items, &mut top, item_count);
        }
        // Every placement's row `top_px` was provisional (the row top
        // is known before its height, so it is already correct).
        layout
    }

    /// Number of rows (`row_tops_px.len() - 1`).
    #[must_use]
    pub const fn row_count(&self) -> usize {
        self.row_tops_px.len().saturating_sub(1)
    }

    /// Full content width (`column_count * column_extent_px`).
    #[must_use]
    pub fn content_width_px(&self) -> f32 {
        usize_to_f32(self.column_count) * self.column_extent_px
    }

    /// Full content height (last cumulative row top).
    #[must_use]
    pub fn content_height_px(&self) -> f32 {
        self.row_tops_px.last().copied().unwrap_or(0.0)
    }

    /// Placement of item `index`, if it was laid out.
    #[must_use]
    pub fn placement(&self, index: usize) -> Option<VirtualGridLayoutItem> {
        self.placements.get(index).copied()
    }

    /// Logical item range intersecting the pixel window
    /// `scroll_offset_px .. scroll_offset_px + viewport_extent_px`
    /// expanded by `overscan_px` on both sides.
    ///
    /// Row tops are monotonic, so both row bounds are binary searches;
    /// item indices are contiguous per row (row-major packing).
    #[must_use]
    pub fn visible_item_range(
        &self,
        viewport_extent_px: f32,
        scroll_offset_px: f32,
        overscan_px: f32,
    ) -> Range<usize> {
        let row_count = self.row_count();
        if row_count == 0 || self.item_count == 0 {
            return 0..0;
        }
        let viewport = if viewport_extent_px.is_finite() {
            viewport_extent_px.max(0.0)
        } else {
            0.0
        };
        if viewport <= 0.0 {
            return 0..0;
        }
        let offset = if scroll_offset_px.is_finite() {
            scroll_offset_px
        } else {
            0.0
        };
        let overscan = if overscan_px.is_finite() {
            overscan_px.max(0.0)
        } else {
            0.0
        };
        let window_start = (offset - overscan).max(0.0);
        let window_end = offset + viewport + overscan;
        let start_edge = self
            .row_tops_px
            .partition_point(|&edge| edge <= window_start);
        let start_row = start_edge.saturating_sub(1).min(row_count);
        let end_edge = self.row_tops_px.partition_point(|&edge| edge < window_end);
        let end_row = end_edge.min(row_count);
        if start_row >= end_row {
            return 0..0;
        }
        let start = self
            .row_item_starts
            .get(start_row)
            .copied()
            .unwrap_or(self.item_count)
            .min(self.item_count);
        let end = self
            .row_item_starts
            .get(end_row)
            .copied()
            .unwrap_or(self.item_count)
            .min(self.item_count)
            .max(start);
        start..end
    }
}

/// Flushes `row_items` into `layout`, advancing `top_px` by the
/// tallest item in the row and recording the global item prefix.
fn finish_row(
    layout: &mut VirtualGridLayout,
    row_items: &mut Vec<VirtualGridLayoutItem>,
    top: &mut f32,
    next_item_index: usize,
) {
    if row_items.is_empty() {
        return;
    }
    let row_height = row_items
        .iter()
        .map(|item| item.height_px)
        .fold(0.0_f32, f32::max);
    layout.placements.append(row_items);
    *top += row_height;
    layout.row_tops_px.push(*top);
    layout.row_item_starts.push(next_item_index);
}
