//! Layout-aware text metrics for visual caret navigation and painting.
//!
//! [`TextEditCore`](crate::text_edit::TextEditCore) is layout-free by design: it knows grapheme
//! indices and paragraph boundaries, but not where soft wraps fall.
//!
//! This module is the layout-aware companion. It snapshots the lines Bevy/Parley already shaped
//! into a [`ComputedTextBlock`] (per-line byte ranges, per-cluster advances and visual offsets)
//! and answers Flutter's `TextLayoutMetrics` questions (`services/text_layout_metrics.dart`) in
//! grapheme coordinates:
//!
//! * which visual line a caret grapheme sits on ([`TextLayoutMetrics::line_at_grapheme`]),
//! * the position above/below preserving the x column
//!   ([`TextLayoutMetrics::grapheme_above`] /
//!   [`TextLayoutMetrics::grapheme_below`], Flutter's
//!   `getTextPositionAbove`/`getTextPositionBelow`),
//! * page moves by a caller-computed visible-line count,
//! * visual line start/end with Flutter's `continuesAtWrap` rule
//!   (`widgets/editable_text.dart` › `_UpdateTextSelectionToLineBreakAction`),
//! * glyph-accurate caret and per-line selection rectangles for
//!   painting, and
//! * the longest-word advance (`TextWidthBasis.longestWord`,
//!   `widgets/text.dart:70-71`) measured from the shaped clusters.
//!
//! All positions are grapheme-cluster indices into the shaped text, matching the core.
//!
//! Affinity matters only at soft-wrap boundaries, where one grapheme index is both the end of one
//! line (upstream) and the start of the next (downstream) — Flutter's `TextAffinity`
//! (`services/text_editing.dart:18,30`).
//!
//! The snapshot is a point-in-time copy: callers rebuild it from the current
//! [`ComputedTextBlock`] (one layout pass stale at worst, the same staleness Flutter's own layout
//! pass has).
//!
//! Callers fall back to the core's paragraph moves when
//! [`TextLayoutMetrics::from_computed_text_block`] returns `None` (unshaped or stale blocks).

use super::text_align::left_edge;
use crate::numeric::{f32_to_usize, finite_or, usize_to_f32};
use crate::text::grapheme_count;
use crate::text_edit_selection::TextAffinity;
use bevy::text::{ComputedTextBlock, TextLayoutInfo};
use unicode_segmentation::UnicodeSegmentation;

/// One shaped cluster inside a [`TextLayoutLine`], in visual order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLayoutCluster {
    /// Grapheme index of the cluster's first grapheme.
    pub grapheme_start: usize,
    /// Grapheme index just past the cluster's last grapheme (a
    /// ligature cluster spans several graphemes).
    pub grapheme_end: usize,
    /// Physical x of the cluster's left edge in layout coordinates.
    pub x: f32,
    /// Cluster advance in layout coordinates.
    pub advance: f32,
    /// Whether the owning run is right-to-left: the cluster's leading
    /// (logical-start) edge is its right edge then.
    pub rtl: bool,
    /// Whether the cluster is whitespace (space or no-break space):
    /// word measurement resets at these clusters.
    pub is_space: bool,
}

impl TextLayoutCluster {
    /// Physical x of the leading (logical-start) edge.
    #[must_use]
    pub const fn leading_x(self) -> f32 {
        if self.rtl {
            self.x + self.advance
        } else {
            self.x
        }
    }

    /// Physical x of the trailing (logical-end) edge.
    #[must_use]
    pub const fn trailing_x(self) -> f32 {
        if self.rtl {
            self.x
        } else {
            self.x + self.advance
        }
    }
}

/// One visual line of a [`TextLayoutMetrics`] snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayoutLine {
    /// Grapheme index where the line's content starts.
    pub grapheme_start: usize,
    /// Grapheme index where the line's content ends: the start of the
    /// next line at a soft wrap, or the hard-break terminator's
    /// grapheme at a paragraph break (the terminator itself is not
    /// content, matching Flutter's line-end offset).
    pub grapheme_end: usize,
    /// Top of the line in layout coordinates.
    pub top: f32,
    /// Line height in layout coordinates.
    pub height: f32,
    /// Physical x of the line's visual start (alignment origin).
    pub left: f32,
    /// Whether the line ends at a hard paragraph break (a terminator
    /// grapheme follows its content).
    pub hard_break: bool,
    /// Shaped clusters of the line in visual order (hard terminators
    /// excluded).
    pub clusters: Vec<TextLayoutCluster>,
}

/// Glyph-accurate caret geometry on one visual line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLayoutCaretPosition {
    /// Physical x of the caret boundary.
    pub x: f32,
    /// Top of the caret's line.
    pub y: f32,
    /// Height of the caret's line (Flutter's `preferredLineHeight`
    /// caret height, `rendering/editable.dart:3034-3041`).
    pub height: f32,
}

/// One per-line selection rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLayoutSelectionRect {
    /// Physical x of the rectangle's left edge.
    pub x: f32,
    /// Top of the rectangle's line.
    pub y: f32,
    /// Rectangle width in layout coordinates.
    pub width: f32,
    /// Rectangle height (its line's height).
    pub height: f32,
}

/// Snapshot of one text block's shaped lines; see the module docs.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayoutMetrics {
    lines: Vec<TextLayoutLine>,
    grapheme_len: usize,
    width: f32,
    longest_word_advance: f32,
}

impl TextLayoutMetrics {
    /// Builds a snapshot from explicit visual lines (fixtures and host-built layouts).
    ///
    /// Lines are taken in order; the grapheme length derives from the last line (plus its
    /// terminator when it ends at a hard break), the width from the furthest cluster right edge,
    /// and the longest-word advance from contiguous non-space clusters in logical order.
    #[must_use]
    pub fn new(lines: Vec<TextLayoutLine>) -> Self {
        let grapheme_len = lines
            .last()
            .map_or(0, |last| last.grapheme_end + usize::from(last.hard_break));
        let width = lines
            .iter()
            .map(|line| {
                line.clusters
                    .iter()
                    .map(|cluster| cluster.x + cluster.advance)
                    .fold(line.left, f32::max)
            })
            .fold(0.0_f32, f32::max);
        let longest_word_advance = longest_word_advance_from_lines(&lines);
        Self {
            lines,
            grapheme_len,
            width,
            longest_word_advance,
        }
    }

    /// Snapshots the shaped lines of `block` for `text` (the exact
    /// string the block was shaped from: a root `Text` plus its span
    /// children concatenated in order).
    ///
    /// Returns `None` when the block has no shaped lines for
    /// non-empty text, or when a shaped byte range falls outside
    /// `text` (stale layout for a previous string) — callers fall
    /// back to paragraph moves for that frame.
    #[must_use]
    pub fn from_computed_text_block(block: &ComputedTextBlock, text: &str) -> Option<Self> {
        let boundaries = grapheme_boundaries(text);
        let total_graphemes = grapheme_count(text);
        let grapheme_of = |byte: usize| -> usize {
            boundaries
                .partition_point(|&boundary| boundary <= byte)
                .saturating_sub(1)
                .min(total_graphemes)
        };
        let mut lines: Vec<TextLayoutLine> = Vec::new();
        for line in block.buffer().lines() {
            let range = line.text_range();
            if range.end > text.len() {
                return None;
            }
            let metrics = line.metrics();
            let left = metrics.inline_min_coord + metrics.offset;
            let mut cursor_x = left;
            let mut clusters: Vec<TextLayoutCluster> = Vec::new();
            let mut hard_cluster: Option<(usize, usize)> = None;
            for run in line.runs() {
                let rtl = run.is_rtl();
                for cluster in run.visual_clusters() {
                    let cluster_range = cluster.text_range();
                    if cluster_range.end > text.len() {
                        return None;
                    }
                    let advance = cluster.advance();
                    let entry = TextLayoutCluster {
                        grapheme_start: grapheme_of(cluster_range.start),
                        grapheme_end: grapheme_of(cluster_range.end),
                        x: cursor_x,
                        advance,
                        rtl,
                        is_space: cluster.is_space_or_nbsp(),
                    };
                    cursor_x += advance;
                    if cluster.is_hard_line_break() {
                        hard_cluster = Some((entry.grapheme_start, entry.grapheme_end));
                    } else {
                        clusters.push(entry);
                    }
                }
            }
            let grapheme_start = grapheme_of(range.start);
            let grapheme_end =
                hard_cluster.map_or_else(|| grapheme_of(range.end), |(start, _end)| start);
            lines.push(TextLayoutLine {
                grapheme_start,
                grapheme_end: grapheme_end.max(grapheme_start),
                top: metrics.block_min_coord,
                height: if metrics.line_height > 0.0 {
                    metrics.line_height
                } else {
                    (metrics.block_max_coord - metrics.block_min_coord).max(0.0)
                },
                left,
                hard_break: hard_cluster.is_some(),
                clusters,
            });
        }
        // A line whose content ends before the next line starts ends
        // at a hard break whose terminator cluster sits between them
        // (shaped into neither line's content).
        for index in 0..lines.len().saturating_sub(1) {
            if lines[index + 1].grapheme_start > lines[index].grapheme_end {
                lines[index].hard_break = true;
            }
        }
        if lines.is_empty() {
            if !text.is_empty() {
                return None;
            }
            lines.push(TextLayoutLine {
                grapheme_start: 0,
                grapheme_end: 0,
                top: 0.0,
                height: 0.0,
                left: 0.0,
                hard_break: false,
                clusters: Vec::new(),
            });
        }
        let mut snapshot = Self::new(lines);
        snapshot.grapheme_len = grapheme_count(text);
        Some(snapshot)
    }

    /// Moves the lines to where `layout` paints them.
    ///
    /// The shaped lines of text with `LineBreak::NoWrap` always start at the
    /// left edge, while [`crate::display::align_unwrapped_text_system`] aligns the
    /// painted glyphs within the node. Vertically, the painted run
    /// tops carry the proportional-leading shift of
    /// [`apply_proportional_leading_system`](super::text_leading::apply_proportional_leading_system)
    /// (issue #345) while this snapshot's tops are the shaped block
    /// minima, so each line's top follows its painted run top when
    /// the two differ by more than rounding. `layout` has to belong
    /// to the same text entity as the block of this snapshot.
    #[must_use]
    pub fn aligned_to(mut self, layout: &TextLayoutInfo) -> Self {
        let shaped = self
            .lines
            .iter()
            .filter_map(|line| line.clusters.first().map(|cluster| cluster.x))
            .reduce(f32::min);
        let delta = left_edge(layout)
            .zip(shaped)
            .map_or(0.0, |(painted, shaped)| painted - shaped);
        // Rounding differences are not an alignment.
        if delta.abs() >= 0.01 {
            for line in &mut self.lines {
                line.left += delta;
                for cluster in &mut line.clusters {
                    cluster.x += delta;
                }
            }
        }
        // Painted line tops in order, deduplicated: every run on a
        // line shares that line's `block_min_coord` before the
        // proportional shift, so the distinct tops are per-line.
        let mut painted_tops: Vec<f32> = Vec::new();
        for run in &layout.run_geometry {
            let top = run.bounds.min.y;
            if painted_tops
                .last()
                .is_none_or(|known| (top - known).abs() >= 0.01)
            {
                painted_tops.push(top);
            }
        }
        painted_tops.sort_by(f32::total_cmp);
        // With one painted top per line the pairing is by order;
        // otherwise (empty lines carry no run) take the closest
        // painted top within the line's own height. Rounding
        // differences are not an alignment.
        let aligned = painted_tops.len() == self.lines.len();
        let top_deltas: Vec<f32> = self
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let painted = if aligned {
                    painted_tops.get(index).copied()
                } else {
                    painted_tops
                        .iter()
                        .copied()
                        .filter(|top| (top - line.top).abs() < line.height.max(0.0))
                        .min_by(|a, b| (a - line.top).abs().total_cmp(&(b - line.top).abs()))
                };
                painted.map_or(0.0, |painted| {
                    let dy = painted - line.top;
                    if dy.abs() >= 0.01 { dy } else { 0.0 }
                })
            })
            .collect();
        for (line, dy) in self.lines.iter_mut().zip(top_deltas) {
            line.top += dy;
        }
        self
    }

    /// The snapshot's visual lines in order.
    #[must_use]
    pub fn lines(&self) -> &[TextLayoutLine] {
        &self.lines
    }

    /// Number of visual lines.
    #[must_use]
    pub const fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Whether the snapshot carries no lines at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Total grapheme count of the shaped text.
    #[must_use]
    pub const fn grapheme_len(&self) -> usize {
        self.grapheme_len
    }

    /// Furthest cluster right edge over all lines (the shaped content
    /// width in layout coordinates).
    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    /// Furthest line bottom over all lines (the shaped content height
    /// in layout coordinates), used by the internal multiline
    /// viewport reveal and extents (found-text-input WP-28-1/TXT-04).
    #[must_use]
    pub fn height(&self) -> f32 {
        self.lines
            .iter()
            .map(|line| line.top + line.height)
            .fold(0.0_f32, f32::max)
    }

    /// Advance of the longest word (unbroken non-whitespace run) in
    /// the shaped text — the `textWidthBasis.longestWord` intrinsic
    /// width (Flutter `widgets/text.dart:70-71`), measured from the
    /// real cluster advances rather than estimated.
    #[must_use]
    pub const fn longest_word_advance(&self) -> f32 {
        self.longest_word_advance
    }

    /// Visible line count for a viewport of `viewport_height` layout
    /// units at the snapshot's line height (floored, at least one) —
    /// the distance a page move travels (Flutter's
    /// `ExtendSelectionVerticallyToAdjacentPageIntent` measures the
    /// page in visible lines).
    #[must_use]
    pub fn page_rows(&self, viewport_height: f32) -> usize {
        let line_height = self
            .lines
            .iter()
            .map(|line| line.height)
            .find(|height| *height > 0.0)
            .unwrap_or(0.0);
        let positive = |value: f32| value.partial_cmp(&0.0) == Some(std::cmp::Ordering::Greater);
        if !positive(viewport_height) || !positive(line_height) {
            return 1;
        }
        f32_to_usize((viewport_height / line_height).floor()).max(1)
    }

    /// Index of the visual line containing caret `grapheme_idx`.
    ///
    /// At a soft-wrap boundary the same index is both the previous line's end and the next line's
    /// start: `affinity` picks the side (upstream = previous line, downstream = next, Flutter
    /// `TextAffinity` at `services/text_editing.dart:18,30`).
    ///
    /// Indices in a hard-break terminator gap belong to the preceding line. Indices past the end
    /// clamp to the last line.
    #[must_use]
    pub fn line_at_grapheme(&self, grapheme_idx: usize, affinity: TextAffinity) -> usize {
        let Some(last) = self.lines.len().checked_sub(1) else {
            return 0;
        };
        let idx = grapheme_idx.min(self.grapheme_len);
        for (index, line) in self.lines.iter().enumerate() {
            if idx < line.grapheme_start {
                return index.saturating_sub(1);
            }
            if idx < line.grapheme_end {
                return index;
            }
            if idx == line.grapheme_end && (affinity == TextAffinity::Upstream || index == last) {
                return index;
            }
        }
        last
    }

    /// Grapheme position one visual line above `grapheme_idx`,
    /// preserving the caret's x column (Flutter
    /// `getTextPositionAbove`, `services/text_layout_metrics.dart:84-98`):
    /// the closest caret boundary on the line above to the current
    /// x. On the first line the position is returned unchanged.
    #[must_use]
    pub fn grapheme_above(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) -> (usize, TextAffinity) {
        let line = self.line_at_grapheme(grapheme_idx, affinity);
        self.move_to_line(grapheme_idx, affinity, line.saturating_sub(1))
    }

    /// Grapheme position one visual line below `grapheme_idx`
    /// (Flutter `getTextPositionBelow`); see [`Self::grapheme_above`].
    /// On the last line the position is returned unchanged.
    #[must_use]
    pub fn grapheme_below(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) -> (usize, TextAffinity) {
        let line = self.line_at_grapheme(grapheme_idx, affinity);
        let target = (line + 1).min(self.lines.len().saturating_sub(1));
        self.move_to_line(grapheme_idx, affinity, target)
    }

    /// Grapheme position `page_rows` visual lines above (see
    /// [`Self::page_rows`]); clamps at the first line.
    #[must_use]
    pub fn grapheme_page_above(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
        page_rows: usize,
    ) -> (usize, TextAffinity) {
        let line = self.line_at_grapheme(grapheme_idx, affinity);
        self.move_to_line(
            grapheme_idx,
            affinity,
            line.saturating_sub(page_rows.max(1)),
        )
    }

    /// Grapheme position `page_rows` visual lines below; clamps at
    /// the last line.
    #[must_use]
    pub fn grapheme_page_below(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
        page_rows: usize,
    ) -> (usize, TextAffinity) {
        let line = self.line_at_grapheme(grapheme_idx, affinity);
        let target = (line + page_rows.max(1)).min(self.lines.len().saturating_sub(1));
        self.move_to_line(grapheme_idx, affinity, target)
    }

    /// Visual line start for Home (Flutter's
    /// `ExtendSelectionToLineBreakIntent(forward: false, continuesAtWrap: true)`,
    /// `default_text_editing_shortcuts.dart:348-357`).
    ///
    /// At a downstream soft-wrap boundary, Home continues to the previous line's start
    /// (`editable_text.dart` › `_isAtWordwrapDownstream`); at a hard break it stops at the line
    /// start.
    #[must_use]
    pub fn visual_line_start(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) -> (usize, TextAffinity) {
        let line_idx = self.line_at_grapheme(grapheme_idx, affinity);
        let Some(line) = self.lines.get(line_idx) else {
            return (grapheme_idx.min(self.grapheme_len), affinity);
        };
        if affinity == TextAffinity::Downstream
            && grapheme_idx == line.grapheme_start
            && line_idx > 0
            && let Some(previous) = self.lines.get(line_idx - 1)
            && previous.grapheme_end == grapheme_idx
            && !previous.hard_break
        {
            return (
                previous.grapheme_start,
                self.affinity_for(line_idx - 1, previous.grapheme_start),
            );
        }
        (
            line.grapheme_start,
            self.affinity_for(line_idx, line.grapheme_start),
        )
    }

    /// Visual line end for End; mirror of [`Self::visual_line_start`]
    /// (`continuesAtWrap` at an upstream soft-wrap boundary continues
    /// to the next line's end).
    #[must_use]
    pub fn visual_line_end(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) -> (usize, TextAffinity) {
        let line_idx = self.line_at_grapheme(grapheme_idx, affinity);
        let Some(line) = self.lines.get(line_idx) else {
            return (grapheme_idx.min(self.grapheme_len), affinity);
        };
        if affinity == TextAffinity::Upstream
            && grapheme_idx == line.grapheme_end
            && !line.hard_break
            && let Some(next) = self.lines.get(line_idx + 1)
            && next.grapheme_start == grapheme_idx
        {
            return (
                next.grapheme_end,
                self.affinity_for(line_idx + 1, next.grapheme_end),
            );
        }
        (
            line.grapheme_end,
            self.affinity_for(line_idx, line.grapheme_end),
        )
    }

    /// Leading text boundary of the visual line containing `grapheme_idx`.
    ///
    /// This is Flutter's `LineBoundary` (`services/text_boundary.dart:131-139`) as consumed by
    /// `_moveToTextBoundary` (`widgets/editable_text.dart:5539-5565`).
    ///
    /// It is the closest line start *including* the caret itself, so a downstream caret at a
    /// soft-wrap start stays on that line (unlike Home's `continuesAtWrap` in
    /// [`Self::visual_line_start`]), while an upstream caret there belongs to the previous line.
    ///
    /// The returned affinity is downstream, matching the backward branch of `_moveToTextBoundary`.
    #[must_use]
    pub fn line_break_start(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) -> (usize, TextAffinity) {
        let line_idx = self.line_at_grapheme(grapheme_idx, affinity);
        let Some(line) = self.lines.get(line_idx) else {
            return (
                grapheme_idx.min(self.grapheme_len),
                TextAffinity::Downstream,
            );
        };
        (line.grapheme_start, TextAffinity::Downstream)
    }

    /// Trailing text boundary of the visual line containing
    /// `grapheme_idx`; mirror of [`Self::line_break_start`] for the
    /// forward direction (Flutter returns the boundary with upstream
    /// affinity, `editable_text.dart:5543-5565`). At a hard break
    /// the boundary is the terminator's grapheme index, so the
    /// terminator itself is never part of the range.
    #[must_use]
    pub fn line_break_end(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) -> (usize, TextAffinity) {
        let line_idx = self.line_at_grapheme(grapheme_idx, affinity);
        let Some(line) = self.lines.get(line_idx) else {
            return (grapheme_idx.min(self.grapheme_len), TextAffinity::Upstream);
        };
        (line.grapheme_end, TextAffinity::Upstream)
    }

    /// Glyph-accurate caret position for `grapheme_idx` (physical x
    /// of its boundary on its line, its line's top and height), or
    /// `None` for an empty snapshot.
    #[must_use]
    pub fn caret_position(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
    ) -> Option<TextLayoutCaretPosition> {
        let line_idx = self.line_at_grapheme(grapheme_idx, affinity);
        let line = self.lines.get(line_idx)?;
        Some(TextLayoutCaretPosition {
            x: self.caret_x_on_line(line_idx, grapheme_idx),
            y: line.top,
            height: line.height,
        })
    }

    /// Per-line selection rectangles for grapheme range
    /// `start..end` (Flutter paints the selection as one rect per
    /// line, `rendering/editable.dart:1811-1857`): each covered line
    /// contributes the rect between its segment's caret boundaries.
    /// Zero-width segments (a range ending exactly at a line start)
    /// contribute nothing.
    #[must_use]
    pub fn selection_rects(&self, start: usize, end: usize) -> Vec<TextLayoutSelectionRect> {
        if start >= end {
            return Vec::new();
        }
        let mut rects = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            let segment_start = start.max(line.grapheme_start);
            let segment_end = end.min(line.grapheme_end);
            if segment_start >= segment_end {
                continue;
            }
            let x1 = self.caret_x_on_line(index, segment_start);
            let x2 = self.caret_x_on_line(index, segment_end);
            rects.push(TextLayoutSelectionRect {
                x: x1.min(x2),
                y: line.top,
                width: (x2 - x1).abs(),
                height: line.height,
            });
        }
        rects
    }

    /// Affinity a caret landing on `grapheme` within `line_idx`
    /// carries: upstream at a soft-wrap line end (the boundary also
    /// starts the next line), downstream everywhere else (Flutter's
    /// collapsed-selection default).
    fn affinity_for(&self, line_idx: usize, grapheme: usize) -> TextAffinity {
        let Some(line) = self.lines.get(line_idx) else {
            return TextAffinity::Downstream;
        };
        if grapheme == line.grapheme_end
            && !line.hard_break
            && self
                .lines
                .get(line_idx + 1)
                .is_some_and(|next| next.grapheme_start == grapheme)
        {
            TextAffinity::Upstream
        } else {
            TextAffinity::Downstream
        }
    }

    /// Physical caret x for `grapheme` as positioned on `line_idx`
    /// (ignoring affinity resolution): the leading edge of the
    /// containing cluster, interpolated inside multi-grapheme
    /// clusters, the trailing edge at the line end.
    fn caret_x_on_line(&self, line_idx: usize, grapheme: usize) -> f32 {
        let Some(line) = self.lines.get(line_idx) else {
            return 0.0;
        };
        if line.clusters.is_empty() {
            return line.left;
        }
        if grapheme <= line.grapheme_start
            && let Some(first) = line
                .clusters
                .iter()
                .min_by_key(|cluster| cluster.grapheme_start)
        {
            return first.leading_x();
        }
        if grapheme >= line.grapheme_end
            && let Some(last) = line
                .clusters
                .iter()
                .max_by_key(|cluster| cluster.grapheme_end)
        {
            return last.trailing_x();
        }
        for cluster in &line.clusters {
            if grapheme >= cluster.grapheme_start && grapheme < cluster.grapheme_end {
                let span = (cluster.grapheme_end - cluster.grapheme_start).max(1);
                let fraction = usize_to_f32(grapheme - cluster.grapheme_start) / usize_to_f32(span);
                return if cluster.rtl {
                    fraction.mul_add(-cluster.advance, cluster.leading_x())
                } else {
                    fraction.mul_add(cluster.advance, cluster.x)
                };
            }
            if grapheme == cluster.grapheme_end
                && let Some(next) = line
                    .clusters
                    .iter()
                    .find(|candidate| candidate.grapheme_start == grapheme)
            {
                return next.leading_x();
            }
        }
        line.left
    }

    /// Closest caret boundary on `target_line` to the x of
    /// `grapheme_idx` on its own line; returns the input unchanged
    /// when the target is the current line.
    fn move_to_line(
        &self,
        grapheme_idx: usize,
        affinity: TextAffinity,
        target_line: usize,
    ) -> (usize, TextAffinity) {
        let current_line = self.line_at_grapheme(grapheme_idx, affinity);
        if target_line == current_line || self.lines.get(target_line).is_none() {
            return (grapheme_idx.min(self.grapheme_len), affinity);
        }
        let target_x = self.caret_x_on_line(current_line, grapheme_idx);
        let line = &self.lines[target_line];
        let mut best = line.grapheme_start;
        let mut best_distance = f32::INFINITY;
        for candidate in line.grapheme_start..=line.grapheme_end {
            let distance = (self.caret_x_on_line(target_line, candidate) - target_x).abs();
            if distance < best_distance {
                best_distance = distance;
                best = candidate;
            }
        }
        (best, self.affinity_for(target_line, best))
    }
}

/// Byte offsets of every grapheme boundary in `text`, including both
/// ends (the start offset of each grapheme plus a final `text.len()`).
fn grapheme_boundaries(text: &str) -> Vec<usize> {
    let mut boundaries: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(index, _cluster)| index)
        .collect();
    boundaries.push(text.len());
    boundaries
}

/// Longest run of contiguous non-space clusters in logical order,
/// summed by advance (the `longestWord` intrinsic).
fn longest_word_advance_from_lines(lines: &[TextLayoutLine]) -> f32 {
    let mut clusters: Vec<&TextLayoutCluster> =
        lines.iter().flat_map(|line| line.clusters.iter()).collect();
    clusters.sort_by_key(|cluster| cluster.grapheme_start);
    let mut longest = 0.0_f32;
    let mut current = 0.0_f32;
    let mut previous_end: Option<usize> = None;
    for cluster in clusters {
        let contiguous = previous_end.is_some_and(|end| end == cluster.grapheme_start);
        if cluster.is_space || !contiguous {
            current = 0.0;
        }
        if !cluster.is_space {
            current += cluster.advance;
            longest = longest.max(current);
        }
        previous_end = Some(cluster.grapheme_end);
    }
    longest
}

/// Minimal horizontal scroll offset revealing the caret rect
/// `[caret_start, caret_start + caret_width]` inflated on both sides
/// by `padding`, clamped into `0..=max(0, content - viewport)`.
///
/// Flutter's `EditableText.showCaretOnScreen` inflates the caret
/// rect by `scrollPadding` (default 20 px,
/// `widgets/editable_text.dart:4644-4690`, `editable_text.dart:1751-1763`)
/// so the caret never rests directly at a viewport edge after
/// scrolling. All inputs are layout coordinates in scroll-content
/// space; non-finite geometry reads as `0`.
#[must_use]
pub fn minimal_caret_scroll_offset_x(
    current: f32,
    caret_start: f32,
    caret_width: f32,
    viewport: f32,
    content: f32,
    padding: f32,
) -> f32 {
    minimal_caret_scroll_offset(
        current,
        caret_start,
        caret_width,
        viewport,
        content,
        padding,
    )
}

/// Minimal vertical scroll offset revealing the caret line rect.
///
/// Reveals `[caret_top, caret_top + caret_height]` inflated on both
/// sides by `padding`, clamped into `0..=max(0, content - viewport)`
/// — the vertical counterpart of [`minimal_caret_scroll_offset_x`]
/// used by the internal multiline field viewport (Flutter's
/// `EditableText.showCaretOnScreen`, `editable_text.dart:4644-4690`,
/// found-text-input WP-28-1/TXT-04).
#[must_use]
pub fn minimal_caret_scroll_offset_y(
    current: f32,
    caret_start: f32,
    caret_height: f32,
    viewport: f32,
    content: f32,
    padding: f32,
) -> f32 {
    minimal_caret_scroll_offset(
        current,
        caret_start,
        caret_height,
        viewport,
        content,
        padding,
    )
}

/// Shared one-axis minimal-reveal math for the horizontal and vertical
/// caret scroll offsets.
fn minimal_caret_scroll_offset(
    current: f32,
    caret_start: f32,
    caret_extent: f32,
    viewport: f32,
    content: f32,
    padding: f32,
) -> f32 {
    let finite_or_zero = |value: f32| finite_or(value, 0.0);
    let viewport = finite_or_zero(viewport).max(0.0);
    let content = finite_or_zero(content).max(0.0);
    let caret_extent = finite_or_zero(caret_extent).max(0.0);
    let padding = finite_or_zero(padding).max(0.0);
    let max_offset = (content - viewport).max(0.0);
    let mut desired = finite_or_zero(current).clamp(0.0, max_offset);
    if viewport > 0.0 && content > 0.0 {
        let reveal_start = caret_start - padding;
        let reveal_end = caret_start + caret_extent + padding;
        if reveal_start < desired {
            desired = reveal_start;
        } else if reveal_end > desired + viewport {
            desired = reveal_end - viewport;
        }
    }
    desired.clamp(0.0, max_offset)
}

#[cfg(test)]
mod tests {
    use super::{
        TextLayoutCluster, TextLayoutInfo, TextLayoutLine, TextLayoutMetrics,
        minimal_caret_scroll_offset_x,
    };
    use crate::text_edit_selection::TextAffinity;
    use bevy::math::Rect;
    use bevy::text::RunGeometry;

    /// One cluster per grapheme, `advance` wide, starting at `x`.
    fn cluster(grapheme: usize, x: f32, advance: f32, is_space: bool) -> TextLayoutCluster {
        TextLayoutCluster {
            grapheme_start: grapheme,
            grapheme_end: grapheme + 1,
            x,
            advance,
            rtl: false,
            is_space,
        }
    }

    /// `word` on one LTR line from grapheme `start` at x `left`,
    /// clusters `advance` wide; spaces flagged.
    fn ltr_line(
        start: usize,
        word: &str,
        left: f32,
        top: f32,
        advance: f32,
        hard_break: bool,
    ) -> TextLayoutLine {
        let clusters: Vec<TextLayoutCluster> = word
            .chars()
            .enumerate()
            .map(|(offset, ch)| {
                cluster(
                    start + offset,
                    usize_to_f32(offset).mul_add(advance, left),
                    advance,
                    ch == ' ',
                )
            })
            .collect();
        TextLayoutLine {
            grapheme_start: start,
            grapheme_end: start + word.chars().count(),
            top,
            height: 20.0,
            left,
            hard_break,
            clusters,
        }
    }

    fn usize_to_f32(value: usize) -> f32 {
        crate::numeric::usize_to_f32(value)
    }

    /// Three soft-wrapped lines of "aaa bbb ccc" shaped 10px per
    /// grapheme: line0 "aaa " (0..4), line1 "bbb " (4..8), line2
    /// "ccc" (8..11).
    fn three_wrapped_lines() -> TextLayoutMetrics {
        TextLayoutMetrics::new(vec![
            ltr_line(0, "aaa ", 0.0, 0.0, 10.0, false),
            ltr_line(4, "bbb ", 0.0, 20.0, 10.0, false),
            ltr_line(8, "ccc", 0.0, 40.0, 10.0, false),
        ])
    }

    #[test]
    fn aligned_metrics_follow_the_painted_runs() {
        let painted_at = |x: f32| TextLayoutInfo {
            run_geometry: vec![RunGeometry {
                section_index: 0,
                bounds: Rect::new(x, 0.0, x + 30.0, 20.0),
                strikethrough_y: 0.0,
                strikethrough_thickness: 0.0,
                underline_y: 0.0,
                underline_thickness: 0.0,
            }],
            ..TextLayoutInfo::default()
        };
        let line = || TextLayoutMetrics::new(vec![ltr_line(0, "aaa", 0.0, 0.0, 10.0, false)]);
        let caret = |metrics: &TextLayoutMetrics| {
            metrics
                .caret_position(3, TextAffinity::Downstream)
                .map(|position| position.x)
        };

        let moved = line().aligned_to(&painted_at(135.0));
        assert_eq!(caret(&moved), Some(165.0));
        assert_eq!(moved.selection_rects(0, 3)[0].x, 135.0);
        assert_eq!(moved.width(), 30.0, "the text is as wide as before");
        assert_eq!(line().aligned_to(&painted_at(0.0)), line());
        assert_eq!(line().aligned_to(&TextLayoutInfo::default()), line());
    }

    #[test]
    fn aligned_metrics_follow_the_painted_line_tops() {
        // A proportional-leading shift (issue #345) moves the
        // painted run bounds down while the shaped snapshot tops
        // stay at the block minima: the caret/selection tops must
        // follow the painted tops, per line.
        let painted = |tops: &[f32]| TextLayoutInfo {
            run_geometry: tops
                .iter()
                .map(|&top| RunGeometry {
                    section_index: 0,
                    bounds: Rect::new(0.0, top, 30.0, top + 20.0),
                    strikethrough_y: 0.0,
                    strikethrough_thickness: 0.0,
                    underline_y: 0.0,
                    underline_thickness: 0.0,
                })
                .collect(),
            ..TextLayoutInfo::default()
        };
        let two_lines = || {
            TextLayoutMetrics::new(vec![
                ltr_line(0, "aaa", 0.0, 0.0, 10.0, false),
                ltr_line(3, "bbb", 0.0, 20.0, 10.0, false),
            ])
        };
        let moved = two_lines().aligned_to(&painted(&[0.5, 20.25]));
        let tops: Vec<f32> = moved.lines().iter().map(|line| line.top).collect();
        assert_eq!(tops, vec![0.5, 20.25]);
        // Unshifted painted tops (even leading) change nothing.
        assert_eq!(two_lines().aligned_to(&painted(&[0.0, 20.0])), two_lines());
        // A single line follows its only painted top.
        let one = TextLayoutMetrics::new(vec![ltr_line(0, "aaa", 0.0, 0.0, 10.0, false)]);
        assert_eq!(one.aligned_to(&painted(&[0.75])).lines()[0].top, 0.75);
    }

    #[test]
    fn above_below_preserve_column_and_clamp_at_edges() {
        // Above/below keep the x column (Flutter
        // `getTextPositionAbove/Below`,
        // `text_layout_metrics.dart:84-98`): grapheme 2 (x=20) on
        // line 0 lands on grapheme 6 (x=20) on line 1.
        let metrics = three_wrapped_lines();
        assert_eq!(
            metrics.grapheme_below(2, TextAffinity::Downstream),
            (6, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics.grapheme_above(6, TextAffinity::Downstream),
            (2, TextAffinity::Downstream)
        );
        // First/last line: unchanged (Flutter returns the offset).
        assert_eq!(
            metrics.grapheme_above(2, TextAffinity::Downstream),
            (2, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics.grapheme_below(10, TextAffinity::Downstream),
            (10, TextAffinity::Downstream)
        );
        // x beyond a shorter target line lands at its end with
        // upstream affinity (the preceding-line side of the wrap).
        let short = TextLayoutMetrics::new(vec![
            ltr_line(0, "aaaaa ", 0.0, 0.0, 10.0, false),
            ltr_line(6, "bb", 0.0, 20.0, 10.0, false),
        ]);
        // The target is the document end (no following line), so the
        // landing affinity is downstream — upstream only applies
        // where a following line starts at the same grapheme.
        assert_eq!(
            short.grapheme_below(5, TextAffinity::Downstream),
            (8, TextAffinity::Downstream)
        );
    }

    #[test]
    fn wrap_boundary_affinity_selects_the_line() {
        // Grapheme 4 is both line 0's end (upstream) and line 1's
        // start (downstream) — Flutter `TextAffinity`
        // (`text_editing.dart:18,30`).
        let metrics = three_wrapped_lines();
        assert_eq!(metrics.line_at_grapheme(4, TextAffinity::Upstream), 0);
        assert_eq!(metrics.line_at_grapheme(4, TextAffinity::Downstream), 1);
        // Down from the upstream position keeps the end-of-line x
        // (40): it lands at grapheme 8, which is both line 1's end
        // and line 2's start — upstream on line 1.
        assert_eq!(
            metrics.grapheme_below(4, TextAffinity::Upstream),
            (8, TextAffinity::Upstream)
        );
        // Up from the downstream position (line 1 start, x=0)
        // preserves the left-edge column: line 0's start.
        assert_eq!(
            metrics.grapheme_above(4, TextAffinity::Downstream),
            (0, TextAffinity::Downstream)
        );
    }

    #[test]
    fn page_moves_by_visible_rows_and_clamps() {
        // Heights are 20px lines: a 60px viewport shows 3 rows.
        let mut lines = Vec::new();
        for index in 0..6 {
            lines.push(ltr_line(
                index * 4,
                "aaa ",
                0.0,
                usize_to_f32(index) * 20.0,
                10.0,
                false,
            ));
        }
        lines[5] = ltr_line(20, "aaa", 0.0, 100.0, 10.0, false);
        let metrics = TextLayoutMetrics::new(lines);
        assert_eq!(metrics.page_rows(60.0), 3);
        assert_eq!(metrics.page_rows(59.0), 2);
        assert_eq!(metrics.page_rows(0.0), 1);
        assert_eq!(
            metrics.grapheme_page_below(1, TextAffinity::Downstream, 3),
            (13, TextAffinity::Downstream)
        );
        // From line 3 a page lands on the last line at the same x;
        // from the last line itself a page stays put (no wrap).
        assert_eq!(
            metrics.grapheme_page_below(13, TextAffinity::Downstream, 3),
            (21, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics.grapheme_page_below(21, TextAffinity::Downstream, 3),
            (21, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics.grapheme_page_above(13, TextAffinity::Downstream, 3),
            (1, TextAffinity::Downstream)
        );
    }

    #[test]
    fn home_end_follow_continues_at_wrap() {
        // Flutter `continuesAtWrap: true` Home/End
        // (`default_text_editing_shortcuts.dart:348-357` +
        // `editable_text.dart` wordwrap helpers): Home at a
        // downstream wrap start continues to the previous line's
        // start; End at an upstream wrap end continues to the next
        // line's end. A second press from mid-line stops at the
        // visual line boundary.
        let metrics = three_wrapped_lines();
        assert_eq!(
            metrics.visual_line_start(9, TextAffinity::Downstream),
            (8, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics.visual_line_start(8, TextAffinity::Downstream),
            (4, TextAffinity::Downstream),
            "Home at the start of line 2 continues to line 1's start"
        );
        assert_eq!(
            metrics.visual_line_start(4, TextAffinity::Downstream),
            (0, TextAffinity::Downstream),
            "Home at the start of line 1 continues to line 0's start"
        );
        assert_eq!(
            metrics.visual_line_end(2, TextAffinity::Downstream),
            (4, TextAffinity::Upstream)
        );
        assert_eq!(
            metrics.visual_line_end(4, TextAffinity::Upstream),
            (8, TextAffinity::Upstream),
            "End at line 0's upstream end continues to line 1's end"
        );
    }

    #[test]
    fn line_break_boundaries_are_fixed_points_at_wraps_and_hard_breaks() {
        // WP-24-1/TXT-03+05: Flutter's `LineBoundary`
        // (`text_boundary.dart:131-139`) via `_moveToTextBoundary`
        // (`editable_text.dart:5539-5565`) includes the caret
        // itself — unlike Home/End `continuesAtWrap`, a downstream
        // caret at a soft-wrap start does not continue to the
        // previous line, and the forward boundary carries upstream
        // affinity.
        let metrics = three_wrapped_lines();
        assert_eq!(
            metrics.line_break_start(6, TextAffinity::Downstream),
            (4, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics.line_break_start(4, TextAffinity::Downstream),
            (4, TextAffinity::Downstream),
            "downstream wrap start is its own leading boundary"
        );
        assert_eq!(
            metrics.line_break_start(4, TextAffinity::Upstream),
            (0, TextAffinity::Downstream),
            "upstream wrap start belongs to the previous line"
        );
        assert_eq!(
            metrics.line_break_end(6, TextAffinity::Downstream),
            (8, TextAffinity::Upstream)
        );
        assert_eq!(
            metrics.line_break_end(4, TextAffinity::Upstream),
            (4, TextAffinity::Upstream),
            "upstream wrap end is its own trailing boundary"
        );
        assert_eq!(
            metrics.line_break_end(8, TextAffinity::Downstream),
            (11, TextAffinity::Upstream),
            "downstream wrap start trails to its own line's end"
        );

        // "ab\ncde\n": line 0 content [0,2] hard, line 1 [3,6] hard.
        // A caret on the terminator (grapheme 2 resp. 6) belongs to
        // the preceding line and stays outside its content range.
        let hard = TextLayoutMetrics::new(vec![
            ltr_line(0, "ab", 0.0, 0.0, 10.0, true),
            ltr_line(3, "cde", 0.0, 20.0, 10.0, true),
        ]);
        assert_eq!(
            hard.line_break_start(5, TextAffinity::Downstream),
            (3, TextAffinity::Downstream)
        );
        assert_eq!(
            hard.line_break_start(2, TextAffinity::Downstream),
            (0, TextAffinity::Downstream),
            "the terminator position trails its own line"
        );
        assert_eq!(
            hard.line_break_end(4, TextAffinity::Downstream),
            (6, TextAffinity::Upstream)
        );
        assert_eq!(
            hard.line_break_end(6, TextAffinity::Downstream),
            (6, TextAffinity::Upstream),
            "trailing boundary at a hard break excludes the terminator"
        );
    }

    #[test]
    fn home_end_stop_at_hard_breaks() {
        // "ab\ncde\n": line 0 content [0,2] hard, line 1 [3,6] hard.
        let metrics = TextLayoutMetrics::new(vec![
            ltr_line(0, "ab", 0.0, 0.0, 10.0, true),
            ltr_line(3, "cde", 0.0, 20.0, 10.0, true),
        ]);
        assert_eq!(
            metrics.visual_line_start(5, TextAffinity::Downstream),
            (3, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics.visual_line_start(3, TextAffinity::Downstream),
            (3, TextAffinity::Downstream),
            "Home at a hard-break line start stays (no wrap continuation)"
        );
        assert_eq!(
            metrics.visual_line_end(4, TextAffinity::Downstream),
            (6, TextAffinity::Downstream)
        );
        assert_eq!(metrics.line_at_grapheme(2, TextAffinity::Downstream), 0);
        assert_eq!(metrics.line_at_grapheme(3, TextAffinity::Downstream), 1);
    }

    #[test]
    fn rtl_line_columns_measure_from_leading_edges() {
        // RTL line: logical graphemes run right-to-left; the leading
        // edge of grapheme 0 is the line's right edge (x=40 for
        // widths 10 at x=30..0 visual order).
        let rtl_cluster = |grapheme: usize, x: f32| TextLayoutCluster {
            grapheme_start: grapheme,
            grapheme_end: grapheme + 1,
            x,
            advance: 10.0,
            rtl: true,
            is_space: false,
        };
        // Visual order: grapheme 4 at x=0 ... grapheme 0 at x=40 is
        // wrong direction; build two lines of 4 graphemes where
        // grapheme g sits at x = 30 - 10*(g mod 4) on its line.
        let line = |start: usize, top: f32| TextLayoutLine {
            grapheme_start: start,
            grapheme_end: start + 4,
            top,
            height: 20.0,
            left: 0.0,
            hard_break: false,
            clusters: (0..4)
                .map(|offset| {
                    rtl_cluster(
                        start + offset,
                        10.0_f32.mul_add(-usize_to_f32(offset), 30.0),
                    )
                })
                .collect(),
        };
        let metrics = TextLayoutMetrics::new(vec![line(0, 0.0), line(4, 20.0)]);
        // Caret after grapheme 1 (x=20 leading edge 30) below lands
        // after grapheme 5 (same leading x on the next line).
        assert_eq!(
            metrics.grapheme_below(2, TextAffinity::Downstream),
            (6, TextAffinity::Downstream)
        );
        assert_eq!(
            metrics
                .caret_position(0, TextAffinity::Downstream)
                .map(|caret| (caret.x, caret.y)),
            Some((40.0, 0.0)),
            "logical start of an RTL line is its right edge"
        );
    }

    #[test]
    fn caret_and_selection_rects_are_glyph_accurate_per_line() {
        let metrics = three_wrapped_lines();
        // Grapheme 6 = 3rd grapheme of line 1 (x=20), top 20.
        assert_eq!(
            metrics
                .caret_position(6, TextAffinity::Downstream)
                .map(|caret| (caret.x, caret.y, caret.height)),
            Some((20.0, 20.0, 20.0))
        );
        // Selection 2..9 spans three lines: line0 20..40, line1
        // 0..40, line2 0..10.
        let rects = metrics.selection_rects(2, 9);
        assert_eq!(rects.len(), 3);
        assert_eq!((rects[0].x, rects[0].width, rects[0].y), (20.0, 20.0, 0.0));
        assert_eq!((rects[1].x, rects[1].width, rects[1].y), (0.0, 40.0, 20.0));
        assert_eq!((rects[2].x, rects[2].width, rects[2].y), (0.0, 10.0, 40.0));
        // Collapsed / empty ranges paint nothing.
        assert_eq!(metrics.selection_rects(4, 4), Vec::new());
        assert_eq!(metrics.selection_rects(9, 2), Vec::new());
    }

    #[test]
    fn longest_word_advance_measures_unbroken_runs() {
        // `wonderful` (9 graphemes at 10px) beats `hi` (2) and `a`
        // (1); spaces reset the run (T09 longestWord measurement).
        let metrics = TextLayoutMetrics::new(vec![
            ltr_line(0, "hi wonderful a", 0.0, 0.0, 10.0, false),
            ltr_line(14, "longerword", 0.0, 20.0, 5.0, false),
        ]);
        // Second line: 10 graphemes at 5px = 50 < 90.
        assert_eq!(metrics.longest_word_advance(), 90.0);
        assert_eq!(metrics.width(), 140.0);
        assert_eq!(metrics.grapheme_len(), 24);
    }

    #[test]
    fn caret_reveal_offset_inflates_by_twenty_px_padding() {
        // Flutter `scrollPadding` default 20
        // (`editable_text.dart:1751-1763`): caret at 250 in a 200px
        // viewport over 400px content reveals to 250+2+20-200 = 72.
        assert_eq!(
            minimal_caret_scroll_offset_x(0.0, 250.0, 2.0, 200.0, 400.0, 20.0),
            72.0
        );
        assert_eq!(
            minimal_caret_scroll_offset_x(150.0, 100.0, 2.0, 200.0, 400.0, 20.0),
            80.0
        );
        assert_eq!(
            minimal_caret_scroll_offset_x(0.0, 50.0, 2.0, 200.0, 400.0, 20.0),
            0.0
        );
        // Clamped to the legal scroll range; content fitting the
        // viewport never scrolls.
        assert_eq!(
            minimal_caret_scroll_offset_x(0.0, 390.0, 2.0, 200.0, 400.0, 20.0),
            200.0
        );
        assert_eq!(
            minimal_caret_scroll_offset_x(50.0, 90.0, 2.0, 200.0, 150.0, 20.0),
            0.0
        );
    }

    #[test]
    fn empty_snapshot_answers_safely() {
        let metrics = TextLayoutMetrics::new(Vec::new());
        assert_eq!(metrics.line_count(), 0);
        assert_eq!(metrics.line_at_grapheme(0, TextAffinity::Downstream), 0);
        assert_eq!(
            metrics.grapheme_below(0, TextAffinity::Downstream),
            (0, TextAffinity::Downstream)
        );
        assert!(
            metrics
                .caret_position(0, TextAffinity::Downstream)
                .is_none()
        );
        assert_eq!(metrics.selection_rects(0, 1), Vec::new());
        assert_eq!(metrics.page_rows(100.0), 1);
    }
}
