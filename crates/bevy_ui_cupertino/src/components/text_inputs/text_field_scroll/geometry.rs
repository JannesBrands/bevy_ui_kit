//! Caret/handle glyph geometry for Cupertino fields (found-text-input
//! WP-29-1/TXT-28; split from `text_field_scroll` for the file-size
//! limit): shaped line metrics from `ComputedTextBlock` first, with the
//! proportional `TextLayoutInfo` mapping as the headless fallback.

use super::super::text_field_paint::shaped_display_text;
use super::super::{CupertinoTextFieldState, u32_to_f32};
use bevy::text::{ComputedTextBlock, TextLayoutInfo};
#[cfg(test)]
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{TextAffinity, TextLayoutMetrics, proportional_glyph_ordinal};

/// Caret boundary inside the value's text layout, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CaretGlyphPosition {
    /// Boundary X from the layout's left edge (physical glyph
    /// positions already encode justification and direction: in RTL
    /// the logical start sits at the layout's right edge).
    pub(super) x_dp: f32,
    /// Top of the caret's line from the layout's top edge.
    pub(super) line_top_dp: f32,
    /// Height of the caret's line, when the layout metrics provide it
    /// (`0` falls back to the snapshot's nominal line height).
    pub(super) line_height_dp: f32,
    /// Whether glyph layout data backed the position (an empty value
    /// reports `false` with a zero position; callers mirror the
    /// empty caret to the logical start edge themselves).
    pub(super) has_glyphs: bool,
}

impl CaretGlyphPosition {
    /// Line height of this position, falling back to `fallback` when
    /// the position carries no measured line height.
    pub(super) fn height_or(&self, fallback: f32) -> f32 {
        if self.line_height_dp.is_finite() && self.line_height_dp > 0.0 {
            self.line_height_dp
        } else if fallback.is_finite() && fallback > 0.0 {
            fallback
        } else {
            0.0
        }
    }
}

/// Sanitizes an inverse scale factor (non-finite/non-positive → `1.0`).
pub(super) fn sanitized_inverse(inverse_scale_factor: f32) -> f32 {
    if inverse_scale_factor.is_finite() && inverse_scale_factor > 0.0 {
        inverse_scale_factor
    } else {
        1.0
    }
}

/// Laid-out line height (logical px) of a value text, or `None` without
/// glyphs: the text block's physical height split over its visual
/// lines, converted by the node's inverse scale factor (Flutter's
/// default caret height is the line height, `text_field.dart:717-718`).
pub(super) fn layout_line_height_dp(
    layout: &TextLayoutInfo,
    inverse_scale_factor: f32,
) -> Option<f32> {
    if layout.size.y <= 0.0 || layout.glyphs.is_empty() {
        return None;
    }
    // Bevy/Parley line indices are visual-line ordinals that keep
    // gaps for empty lines (`"a\n\nb"` has glyphs on lines 0 and 2),
    // so the line count is the highest ordinal plus one — not the
    // number of distinct glyph lines (found-text-input
    // WP-29-1/TXT-28). Shaped metrics in [`line_height_dp_for_value`]
    // remain the exact source, including trailing empty lines.
    let max_line = layout
        .glyphs
        .iter()
        .map(|glyph| glyph.line_index)
        .max()
        .unwrap_or(0);
    let count_u32 = max_line.saturating_add(1).max(1);
    let count = u32_to_f32(count_u32);
    let height = layout.size.y / count * sanitized_inverse(inverse_scale_factor);
    height.is_finite().then_some(height)
}

/// Laid-out line height in logical pixels, preferring the shaped
/// [`TextLayoutMetrics`] lines (which include empty lines, so
/// `"a\n\nb"` yields one line's height) and falling back to the
/// proportional glyph layout (found-text-input WP-29-1/TXT-28).
pub(super) fn line_height_dp_for_value(
    state: &CupertinoTextFieldState,
    block: Option<&ComputedTextBlock>,
    layout: &TextLayoutInfo,
    inverse_scale_factor: f32,
) -> Option<f32> {
    let inverse = sanitized_inverse(inverse_scale_factor);
    if let Some(block) = block {
        let text = shaped_display_text(state);
        if let Some(metrics) = TextLayoutMetrics::from_computed_text_block(block, &text) {
            let height = metrics
                .lines()
                .iter()
                .map(|line| line.height)
                .find(|height| height.is_finite() && *height > 0.0);
            if let Some(height) = height {
                let height = height * inverse;
                if height.is_finite() && height > 0.0 {
                    return Some(height);
                }
            }
        }
    }
    layout_line_height_dp(layout, inverse_scale_factor)
}

/// Caret geometry from a shaped line snapshot, in logical pixels.
fn metrics_position(
    metrics: &TextLayoutMetrics,
    grapheme: usize,
    affinity: TextAffinity,
    inverse_scale_factor: f32,
) -> Option<CaretGlyphPosition> {
    let inverse = sanitized_inverse(inverse_scale_factor);
    let position = metrics.caret_position(grapheme, affinity)?;
    let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
    Some(CaretGlyphPosition {
        x_dp: finite(position.x * inverse),
        line_top_dp: finite(position.y * inverse),
        line_height_dp: finite(position.height * inverse).max(0.0),
        has_glyphs: true,
    })
}

/// Half the step from glyph `from` toward its neighbour `to` when both
/// share a line (physical px; signed, so RTL steps stay negative).
fn half_step(glyphs: &[bevy::text::PositionedGlyph], from: usize, to: usize) -> f32 {
    if glyphs[from].line_index == glyphs[to].line_index {
        (glyphs[to].position.x - glyphs[from].position.x) * 0.5
    } else {
        0.0
    }
}

/// Caret boundary position inside `layout` for `state`'s caret
/// (unit-tested fallback; production callers go through
/// [`boundary_position_for`]).
#[cfg(test)]
#[must_use]
pub(super) fn caret_glyph_position(
    state: &CupertinoTextFieldState,
    layout: &TextLayoutInfo,
    inverse_scale_factor: f32,
) -> CaretGlyphPosition {
    let total_display = state.grapheme_len() + grapheme_count(&state.preedit);
    glyph_boundary_position(state.cursor, total_display, layout, inverse_scale_factor)
}

/// Boundary position inside `layout` for the grapheme index
/// `grapheme` (the caret, or a selection endpoint for the handle
/// pass, WP-19-1/CUP-18).
///
/// Single-layout approximation over the value's `TextLayoutInfo`
/// glyphs in layout order (the same glyph model the pointer mapping
/// in `super::super::text_field_pointer` uses): the grapheme maps
/// proportionally to a glyph ordinal (by `total_display`, the
/// committed value plus IME preedit), and the boundary is the
/// midpoint between neighbouring glyph positions — positions carry
/// no advance widths to do better. Endpoints sit half a step before
/// the first / after the last glyph on their line; a boundary at a
/// line wrap sits half a step before the next line's first glyph.
/// Affinity is not modelled (a selection end at a wrap boundary
/// resolves downstream like the caret does).
#[must_use]
pub(super) fn glyph_boundary_position(
    grapheme: usize,
    total_display: usize,
    layout: &TextLayoutInfo,
    inverse_scale_factor: f32,
) -> CaretGlyphPosition {
    let inverse = sanitized_inverse(inverse_scale_factor);
    let glyphs = &layout.glyphs;
    if glyphs.is_empty() || layout.size.x <= 0.0 || total_display == 0 {
        return CaretGlyphPosition {
            x_dp: 0.0,
            line_top_dp: 0.0,
            line_height_dp: 0.0,
            has_glyphs: false,
        };
    }
    let line_height = layout_line_height_dp(layout, inverse).unwrap_or(0.0);
    // Line indices are visual-line ordinals: multiplying directly by
    // the line height keeps empty lines' vertical space instead of
    // compressing the distinct glyph lines together (TXT-28).
    let line_top_for = |glyph_index: usize| -> f32 {
        let line = u32_to_f32(glyphs[glyph_index].line_index);
        line * line_height
    };

    let device = |physical_x: f32| -> f32 {
        let dp = physical_x * inverse;
        if dp.is_finite() { dp } else { 0.0 }
    };

    if grapheme == 0 {
        let step = if glyphs.len() > 1 {
            half_step(glyphs, 0, 1)
        } else {
            0.0
        };
        return CaretGlyphPosition {
            x_dp: device(glyphs[0].position.x - step),
            line_top_dp: line_top_for(0),
            line_height_dp: line_height,
            has_glyphs: true,
        };
    }
    if grapheme >= total_display {
        let last = glyphs.len() - 1;
        let step = if last > 0 {
            half_step(glyphs, last, last - 1)
        } else {
            0.0
        };
        return CaretGlyphPosition {
            x_dp: device(glyphs[last].position.x - step),
            line_top_dp: line_top_for(last),
            line_height_dp: line_height,
            has_glyphs: true,
        };
    }
    // `proportional_glyph_ordinal` guards `glyphs.len() < 2` before
    // any clamp (the `1..=0` panic class, CUP-01): a single glyph
    // with an inner grapheme boundary (`0 < grapheme <
    // total_display`) resolves to that glyph's own position, matching
    // the endpoint branches above (which also resolve to that glyph).
    // (`total_display == 0` already returned above, so `None` here
    // means exactly the single-glyph case.)
    let Some(ordinal) = proportional_glyph_ordinal(grapheme, total_display, glyphs.len()) else {
        return CaretGlyphPosition {
            x_dp: device(glyphs[0].position.x),
            line_top_dp: line_top_for(0),
            line_height_dp: line_height,
            has_glyphs: true,
        };
    };
    let previous = &glyphs[ordinal - 1];
    let next = &glyphs[ordinal];
    let boundary_x = if previous.line_index == next.line_index {
        f32::midpoint(previous.position.x, next.position.x)
    } else {
        // Wrap boundary: the caret starts the next line, half a step
        // before that line's first glyph (toward its successor).
        let step = if ordinal + 1 < glyphs.len() {
            half_step(glyphs, ordinal, ordinal + 1)
        } else {
            0.0
        };
        next.position.x - step
    };
    CaretGlyphPosition {
        x_dp: device(boundary_x),
        line_top_dp: line_top_for(ordinal),
        line_height_dp: line_height,
        has_glyphs: true,
    }
}

/// Resolves the caret/selection position for `grapheme` from the
/// shaped line snapshot when available, falling back to the
/// proportional glyph boundary otherwise.
#[must_use]
pub(super) fn boundary_position_for(
    grapheme: usize,
    affinity: TextAffinity,
    metrics: Option<&TextLayoutMetrics>,
    total_display: usize,
    layout: &TextLayoutInfo,
    inverse_scale_factor: f32,
) -> CaretGlyphPosition {
    if let Some(metrics) = metrics
        && total_display > 0
        && let Some(position) = metrics_position(metrics, grapheme, affinity, inverse_scale_factor)
    {
        return position;
    }
    glyph_boundary_position(grapheme, total_display, layout, inverse_scale_factor)
}

#[cfg(test)]
mod tests {
    use super::glyph_boundary_position;
    use bevy::asset::AssetId;
    use bevy::math::{Rect, Vec2};
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};

    #[test]
    fn caret_position_handles_single_glyph_with_inner_grapheme() {
        let glyph = PositionedGlyph {
            position: Vec2::new(10.0, 8.0),
            atlas_info: GlyphAtlasInfo {
                texture: AssetId::default(),
                rect: Rect::new(0.0, 0.0, 20.0, 16.0),
                offset: Vec2::ZERO,
                is_alpha_mask: false,
            },
            section_index: 0,
            line_index: 0,
        };
        let info = TextLayoutInfo {
            size: Vec2::new(20.0, 16.0),
            glyphs: vec![glyph],
            ..TextLayoutInfo::default()
        };
        // `0 < grapheme < total_display` with a single glyph must not
        // clamp into the empty `1..=0` range.
        let pos = glyph_boundary_position(1, 2, &info, 1.0);
        assert!(pos.has_glyphs);
        assert!(pos.x_dp.is_finite());
        assert_eq!(pos.x_dp, 10.0);
    }
}
