//! Helper geometry and scroll-wrapper shape derivations for the Md3
//! caret paint pass (split out of `caret_paint.rs` for the 1,000-line
//! limit; found-text-input WP-29-1/TXT-09/TXT-29).

use super::super::markers::{MD3_TEXT_SELECTION_POOL_SIZE, Md3TextFieldSelectionBlock};
use super::super::motion::body_large_letter_spacing;
use super::CaretSnapshot;
use super::measure_grapheme_x;
use crate::usize_to_f32;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, FlexDirection, Node, UiGlobalTransform, Val};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{ScrollAxis, TextLayoutMetrics, TextLayoutSelectionRect};

/// Counts graphemes in the prefix of `text` up to byte `byte`, floored
/// to a char boundary so direct field writes cannot panic the caret.
pub(super) fn grapheme_prefix_count(text: &str, byte: usize) -> usize {
    bevy_ui_foundation::text::grapheme_count(
        &text[..text.floor_char_boundary(byte.min(text.len()))],
    )
}

/// Prefix offset in logical pixels: a measured prefix entity slot width
/// wins over the string-affix grapheme estimate (md-inputs WP-30-1/MAT-24).
/// `scale` is `1.0` for the metrics path and `0.5` for the legacy
/// average-advance fallback/RTL convention.
pub(super) fn prefix_offset_px(snapshot: &CaretSnapshot, font_size: f32, scale: f32) -> f32 {
    snapshot
        .prefix_slot_width_dp
        .unwrap_or_else(|| usize_to_f32(snapshot.prefix_graphemes) * font_size * scale)
}

/// Caret/selection/total grapheme indices in *display-text*
/// coordinates (md-inputs WP-7): `(cursor, total, selection)`.
///
/// The indices address the text
/// [`Md3TextFieldState::display_text`] splices together —
/// the value with any IME preedit inserted at the selection span
/// (mirroring that splice exactly, including its append-at-end
/// fallback for a start past the end or off a char boundary).
///
/// Masking preserves grapheme counts one-for-one, so obscured
/// fields address the masked display text with the same indices.
/// While composing, the caret rests after the preedit segment and
/// the selection range is the composing segment itself.
///
/// `preedit_at_selection` mirrors the two `display_text` splices:
/// text fields insert at the selection span, search queries append
/// at the end (`search_state.rs` `display_text`).
pub(super) fn display_geometry(
    value: &str,
    cursor_byte: usize,
    selection: Option<(usize, usize)>,
    preedit: Option<&str>,
    preedit_at_selection: bool,
) -> (usize, usize, Option<(usize, usize)>) {
    let total = bevy_ui_foundation::text::grapheme_count(value);
    let Some(preedit) = preedit else {
        return (
            grapheme_prefix_count(value, cursor_byte),
            total,
            selection.map(|(start, end)| {
                (
                    grapheme_prefix_count(value, start),
                    grapheme_prefix_count(value, end),
                )
            }),
        );
    };
    let preedit_graphemes = bevy_ui_foundation::text::grapheme_count(preedit);
    if !preedit_at_selection {
        return (
            total + preedit_graphemes,
            total + preedit_graphemes,
            Some((total, total + preedit_graphemes)),
        );
    }
    let clamped = cursor_byte.min(value.len());
    let (start, end) = selection.unwrap_or((clamped, clamped));
    let start = start.min(value.len());
    let end = end.min(value.len());
    if start > end || !value.is_char_boundary(start) || !value.is_char_boundary(end) {
        return (
            total + preedit_graphemes,
            total + preedit_graphemes,
            Some((total, total + preedit_graphemes)),
        );
    }
    let start_grapheme = grapheme_prefix_count(value, start);
    let replaced_graphemes = grapheme_prefix_count(value, end) - start_grapheme;
    (
        start_grapheme + preedit_graphemes,
        total - replaced_graphemes + preedit_graphemes,
        Some((start_grapheme, start_grapheme + preedit_graphemes)),
    )
}

/// Sanitizes an inverse scale factor (non-finite/non-positive → `1.0`).
pub(super) const fn sanitized_inverse(inverse_scale_factor: f32) -> f32 {
    positive_or(inverse_scale_factor, 1.0)
}

/// Applies the live single/multiline layout shape to an internal value
/// scroll wrapper (found-text-input WP-29-1/TXT-29): the wrapper is
/// spawn-shaped, so a runtime `max_lines` flip must also swap its flex
/// direction, overflow axis and `max_lines` height cap, not only the
/// value's line-break policy.
pub(super) fn configure_value_scroll_node(
    node: &mut Node,
    single_line: bool,
    max_height_dp: Option<f32>,
) {
    node.flex_basis = Val::Px(0.0);
    node.flex_grow = 1.0;
    node.flex_shrink = 1.0;
    node.min_width = Val::Px(0.0);
    node.min_height = Val::Px(0.0);
    if single_line {
        node.flex_direction = FlexDirection::Row;
        node.overflow = ScrollAxis::Horizontal.overflow();
        node.max_height = max_height_dp
            .filter(|height| height.is_finite() && *height > 0.0)
            .map_or(Val::Auto, Val::Px);
    } else {
        node.flex_direction = FlexDirection::Column;
        node.overflow = ScrollAxis::Vertical.overflow();
        node.max_height = max_height_dp
            .filter(|height| height.is_finite() && *height > 0.0)
            .map_or(Val::Auto, Val::Px);
    }
}

/// Whether `node` already carries the shape
/// [`configure_value_scroll_node`] would apply, so unchanged nodes stay
/// clean for change detection.
pub(super) fn value_scroll_node_matches(
    node: &Node,
    single_line: bool,
    max_height_dp: Option<f32>,
) -> bool {
    let (direction, overflow, max_height) = if single_line {
        (
            FlexDirection::Row,
            ScrollAxis::Horizontal.overflow(),
            max_height_dp
                .filter(|height| height.is_finite() && *height > 0.0)
                .map_or(Val::Auto, Val::Px),
        )
    } else {
        (
            FlexDirection::Column,
            ScrollAxis::Vertical.overflow(),
            max_height_dp
                .filter(|height| height.is_finite() && *height > 0.0)
                .map_or(Val::Auto, Val::Px),
        )
    };
    node.flex_direction == direction
        && node.overflow == overflow
        && node.flex_basis == Val::Px(0.0)
        && (node.flex_grow - 1.0).abs() <= f32::EPSILON
        && (node.flex_shrink - 1.0).abs() <= f32::EPSILON
        && node.min_width == Val::Px(0.0)
        && node.min_height == Val::Px(0.0)
        && node.max_height == max_height
}

/// Writes the caret/selection absolute insets: `right` mirroring
/// under RTL (legacy convention), `left` otherwise; `top` only when
/// a layout snapshot supplied a line offset.
pub(super) fn set_insets(node: &mut Mut<'_, Node>, rtl: bool, x: f32, top: Option<f32>) {
    if rtl {
        if node.right != Val::Px(x) {
            node.right = Val::Px(x);
        }
        if node.left != Val::Auto {
            node.left = Val::Auto;
        }
    } else {
        if node.right != Val::Auto {
            node.right = Val::Auto;
        }
        if node.left != Val::Px(x) {
            node.left = Val::Px(x);
        }
    }
    if let Some(top) = top
        && node.top != Val::Px(top)
    {
        node.top = Val::Px(top);
    }
}

/// Visible part of the text of a field, in logical pixels.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ValueViewport {
    /// How far the text is scrolled.
    pub(super) offset: Vec2,
    /// Size of the viewport, zero before the first layout.
    pub(super) size: Vec2,
    /// Place in the row that also holds the caret, the selection, and the
    /// handles. Unknown before the first layout.
    pub(super) origin: Option<Vec2>,
}

impl ValueViewport {
    /// Whether positions are estimated from the right edge: in RTL, until
    /// the text and its viewport have a layout.
    pub(super) const fn mirrored(self, rtl: bool, has_line: bool) -> bool {
        rtl && !(has_line && self.origin.is_some())
    }
}

/// Where a laid out node starts within the padding box of its parent, in
/// logical pixels. This is the place an absolute sibling gets with these
/// values as `left` and `top`.
pub(super) fn origin_in_parent(
    entity: Entity,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform, Option<&ChildOf>)>,
) -> Option<Vec2> {
    // Sixteenths of a pixel hide the rounding noise of moving ancestors.
    const STEPS: f32 = 16.0;
    let (node, transform, parent) = nodes.get(entity).ok()?;
    let (parent_node, parent_transform, _) = nodes.get(parent?.parent()).ok()?;
    if node.size().x <= 0.0 || parent_node.size().x <= 0.0 {
        return None;
    }
    let corner = transform.transform_point2(node.size() * -0.5);
    let local = parent_transform.try_inverse()?.transform_point2(corner) + parent_node.size() * 0.5
        - parent_node.border.min_inset;
    let physical = (local * STEPS).round() / STEPS;
    Some(physical * sanitized_inverse(node.inverse_scale_factor))
}

/// Place of the caret or of a selection handle, in logical pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct InsertionPoint {
    /// Inset from the start edge of the content row.
    pub(super) x: f32,
    /// Top of the line, unknown before the first layout.
    pub(super) top: Option<f32>,
    /// Height of the line, unknown before the first layout.
    pub(super) height: Option<f32>,
    /// Whether the place is within the viewport.
    pub(super) in_view: bool,
    /// Whether `x` is an inset from the right edge.
    pub(super) mirrored: bool,
}

/// Whether a position is within `0.0..=extent`, with the tolerance of
/// Flutter's `RenderEditable` for rounded lines. A viewport without a
/// layout contains everything.
pub(super) fn in_extent(position: f32, extent: f32) -> bool {
    const SLOP: f32 = 0.5;
    extent <= 0.0 || (-SLOP..=extent + SLOP).contains(&position)
}

/// Start and length of the part of a span within `0.0..extent`. A viewport
/// without a layout does not clip.
fn clip_span(start: f32, length: f32, extent: f32) -> (f32, f32) {
    if extent <= 0.0 {
        return (start, length.max(0.0));
    }
    let clipped = start.clamp(0.0, extent);
    let end = (start + length).clamp(0.0, extent);
    (clipped, end - clipped)
}

/// Union bounding box across every rect in `remaining` (an empty
/// slice folds to a zero rect at the origin). Intermediate lines
/// are fully considered, not only the first and last: a full-width
/// middle line can extend further left/right and taller than both
/// edge lines of a multi-line selection.
#[must_use]
fn fold_selection_rects(remaining: &[TextLayoutSelectionRect]) -> TextLayoutSelectionRect {
    let Some(first) = remaining.first() else {
        return TextLayoutSelectionRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    };
    let mut min_x = first.x;
    let mut min_y = first.y;
    let mut max_right = first.x + first.width;
    let mut max_bottom = first.y + first.height;
    for rect in remaining.iter().skip(1) {
        min_x = min_x.min(rect.x);
        min_y = min_y.min(rect.y);
        max_right = max_right.max(rect.x + rect.width);
        max_bottom = max_bottom.max(rect.y + rect.height);
    }
    TextLayoutSelectionRect {
        x: min_x,
        y: min_y,
        width: (max_right - min_x).max(0.0),
        height: (max_bottom - min_y).max(0.0),
    }
}

/// Rectangle for one selection-pool block: `(show, left, width,
/// top, height)` in logical pixels.
///
/// With layout metrics (LTR) each
/// block paints its line's rect (overflow folds into the last
/// block); under RTL or without metrics only block 0 paints the
/// legacy proportional span, with the metrics top/height when
/// available.
#[allow(
    clippy::too_many_arguments,
    reason = "one paint derivation from the already-collected snapshot facts"
)]
pub(super) fn selection_rect_for(
    block: &Md3TextFieldSelectionBlock,
    snapshot: &CaretSnapshot,
    metrics_entry: Option<&(TextLayoutMetrics, f32)>,
    layout: Option<&TextLayoutInfo>,
    font_size: f32,
    viewport: ValueViewport,
    mirrored: bool,
) -> (bool, f32, f32, Option<f32>, Option<f32>) {
    let offset = viewport.offset;
    // Display-text coordinates: the metrics layout includes any
    // IME preedit segment (md-inputs WP-7).
    let Some((start, end)) = snapshot.display_selection else {
        return (false, 0.0, 0.0, None, None);
    };
    if end <= start {
        return (false, 0.0, 0.0, None, None);
    }
    if !mirrored && let Some((metrics, scale)) = metrics_entry {
        let rects = metrics.selection_rects(start, end);
        if rects.is_empty() {
            return (false, 0.0, 0.0, None, None);
        }
        let origin = viewport
            .origin
            .unwrap_or_else(|| Vec2::new(prefix_offset_px(snapshot, font_size, 1.0), 0.0));
        let rect = if block.index >= rects.len() {
            return (false, 0.0, 0.0, None, None);
        } else if block.index + 1 == MD3_TEXT_SELECTION_POOL_SIZE
            && rects.len() > MD3_TEXT_SELECTION_POOL_SIZE
        {
            // Fold the remaining lines into the last pool block.
            fold_selection_rects(&rects[block.index..])
        } else {
            rects[block.index]
        };
        // A selection ending at the text end excludes the trailing
        // letter spacing the shaped advances carry after the last
        // glyph (see `measure_grapheme_x`): only the rect holding
        // the text end shrinks, by one spacing unit.
        let ends_at_text_end = end >= snapshot.display_total_graphemes
            && end > 0
            && (block.index + 1 == rects.len()
                || (block.index + 1 == MD3_TEXT_SELECTION_POOL_SIZE
                    && rects.len() > MD3_TEXT_SELECTION_POOL_SIZE));
        let rect_width = if ends_at_text_end {
            (rect.width / scale - body_large_letter_spacing(font_size)).max(0.0)
        } else {
            rect.width / scale
        };
        let (x, width) = clip_span(rect.x / scale - offset.x, rect_width, viewport.size.x);
        let (y, height) = clip_span(
            rect.y / scale - offset.y,
            rect.height / scale,
            viewport.size.y,
        );
        return (
            width > 0.0 && height > 0.0,
            origin.x + x,
            width,
            Some(origin.y + y),
            Some(height),
        );
    }
    // Legacy fallback (RTL x convention and pre-layout hosts):
    // only the primary block paints.
    if block.index != 0 {
        return (false, 0.0, 0.0, None, None);
    }
    let base = prefix_offset_px(snapshot, font_size, 0.5);
    let x1 = base + measure_grapheme_x(layout, start, snapshot.display_total_graphemes, font_size);
    let x2 = base + measure_grapheme_x(layout, end, snapshot.display_total_graphemes, font_size);
    let (top, height) = metrics_entry
        .and_then(|(metrics, scale)| {
            metrics
                .selection_rects(start, end)
                .first()
                .map(|rect| (rect.y / scale - offset.y, rect.height / scale))
        })
        .map_or((None, None), |(y, height)| (Some(y), Some(height)));
    (true, x1.min(x2), (x2 - x1).abs().max(0.0), top, height)
}

#[cfg(test)]
mod tests {
    use super::{TextLayoutSelectionRect, clip_span, fold_selection_rects, in_extent};

    #[test]
    fn positions_outside_the_viewport_are_not_in_view() {
        assert!(in_extent(-0.4, 100.0) && in_extent(100.4, 100.0));
        assert!(!in_extent(-1.0, 100.0) && !in_extent(101.0, 100.0));
        assert!(in_extent(500.0, 0.0), "no layout");
    }

    #[test]
    fn selection_spans_stay_within_the_viewport() {
        assert_eq!(clip_span(10.0, 20.0, 100.0), (10.0, 20.0));
        assert_eq!(clip_span(-30.0, 200.0, 100.0), (0.0, 100.0));
        assert_eq!(clip_span(90.0, 20.0, 100.0), (90.0, 10.0));
        assert_eq!(clip_span(-30.0, 20.0, 100.0), (0.0, 0.0), "scrolled out");
        assert_eq!(clip_span(-30.0, 20.0, 0.0), (-30.0, 20.0), "no layout");
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> TextLayoutSelectionRect {
        TextLayoutSelectionRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn caret_paint_helpers_fold_covers_intermediate_line_beyond_first_and_last() {
        // Regression: folding only the first and last lines clipped
        // a full-width intermediate line down to the edges' span
        // (width 80 instead of 300 here).
        let folded = fold_selection_rects(&[
            rect(50.0, 10.0, 50.0, 20.0),
            rect(0.0, 20.0, 300.0, 60.0),
            rect(20.0, 40.0, 80.0, 20.0),
        ]);
        assert_eq!(folded, rect(0.0, 10.0, 300.0, 70.0));
    }

    #[test]
    fn caret_paint_helpers_fold_single_rect_is_its_own_union() {
        assert_eq!(
            fold_selection_rects(&[rect(12.0, 7.0, 34.0, 19.0)]),
            rect(12.0, 7.0, 34.0, 19.0)
        );
    }

    #[test]
    fn caret_paint_helpers_fold_two_rects_union_both_edges() {
        let folded =
            fold_selection_rects(&[rect(30.0, 5.0, 40.0, 10.0), rect(10.0, 12.0, 50.0, 18.0)]);
        assert_eq!(folded, rect(10.0, 5.0, 60.0, 25.0));
    }

    #[test]
    fn caret_paint_helpers_fold_empty_slice_is_zero_rect() {
        assert_eq!(fold_selection_rects(&[]), rect(0.0, 0.0, 0.0, 0.0));
    }
}
