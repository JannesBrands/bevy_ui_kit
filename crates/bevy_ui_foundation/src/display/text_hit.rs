//! Glyph hit-testing for headless text fields (found-text-input WP-6/T14).
//!
//! The native `bevy_ui_widgets::TextInputPlugin` owns pointer caret
//! placement on its `EditableText` entity whenever it is installed.
//! Hosts without that plugin (headless `MinimalPlugins`, tests, tooling)
//! route presses and drags through the design crates' observers instead,
//! and every such observer needs the same question answered: which
//! grapheme boundary sits under the pointer? This module is that single
//! answer, ported from the Cupertino pointer mapping so the Material and
//! Cupertino headless paths can never diverge again.
//!
//! The mapping consumes the glyphs Bevy/Parley already shaped into a
//! [`TextLayoutInfo`]: the line nearest the pointer wins, and within it
//! the caret boundary is the count of glyph centres on the reading side
//! of the pointer (visual order detected from the glyph x direction, so
//! RTL lines map back to logical order). The boundary is then converted
//! per section — glyphs before the boundary in each section scale
//! proportionally to that section's grapheme count, which is exact when
//! glyphs and clusters line up and a proportional approximation for
//! ligatures/combined clusters ([`PositionedGlyph`] carries no byte
//! range or advance width to do better).
//!
//! Flutter reference for the interaction itself: tap places the caret
//! under the pointer, drag extends the selection, double-tap selects
//! the word and triple-tap the paragraph
//! (`widgets/editable_text.dart:1668-1678`,
//! `widgets/text_selection.dart:2958-2970,3083`). At a soft-wrap boundary
//! the hit lands upstream (the end of the preceding line, Flutter's
//! `TextAffinity.upstream`, `services/text_editing.dart:18,30`): a
//! boundary past the last glyph of a line that has a following line
//! reports [`TextAffinity::Upstream`] so the caret paints at that
//! line's end instead of the next line's start.
//!
//! [`TextLayoutInfo`]: bevy::text::TextLayoutInfo
//! [`PositionedGlyph`]: bevy::text::PositionedGlyph

use crate::numeric::{f32_to_usize, usize_to_f32};
use crate::text_edit_selection::TextAffinity;
use bevy::math::Vec2;
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, UiGlobalTransform};

/// One glyph-hit result: the grapheme boundary under the pointer plus
/// the caret affinity that boundary carries on its visual line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextGlyphHit {
    /// Grapheme-cluster index of the caret boundary (0-based from the
    /// logical start of the displayed text).
    pub grapheme: usize,
    /// Affinity of the boundary: [`TextAffinity::Upstream`] at the end
    /// of a line that wraps to a following line, downstream elsewhere.
    pub affinity: TextAffinity,
}

/// Maps a pointer position over laid-out glyphs to a grapheme boundary.
///
/// `pointer` is normalised to the value layout's top-left in units of
/// the layout size (so no scale guessing is involved). `glyphs` are
/// `(section, line, normalised_position)` triples in layout order;
/// `segment_graphemes` gives the grapheme count of each painted segment
/// (main text, then selection/remainder/preedit spans) in section
/// order. See the module docs for the mapping rules. An empty glyph
/// list (or zero total) reports the end of the text, mirroring the
/// former Cupertino behaviour for presses before the first layout.
#[must_use]
pub fn grapheme_hit_from_glyphs(
    pointer: Vec2,
    glyphs: &[(u32, u32, Vec2)],
    segment_graphemes: &[usize],
    total_graphemes: usize,
) -> TextGlyphHit {
    if glyphs.is_empty() || total_graphemes == 0 {
        return TextGlyphHit {
            grapheme: total_graphemes,
            affinity: TextAffinity::Downstream,
        };
    }
    // Nearest line by glyph-centre distance in y.
    let Some(nearest) = glyphs.iter().min_by(|a, b| {
        (a.2.y - pointer.y)
            .abs()
            .total_cmp(&(b.2.y - pointer.y).abs())
    }) else {
        return TextGlyphHit {
            grapheme: total_graphemes,
            affinity: TextAffinity::Downstream,
        };
    };
    let line = glyphs
        .iter()
        .filter(|glyph| glyph.1 == nearest.1)
        .collect::<Vec<_>>();
    // A boundary past the last glyph centre of a line that wraps to a
    // following line is that line's end: upstream affinity (Flutter
    // `TextAffinity` at a soft wrap, `services/text_editing.dart:30`).
    // At a hard break the same assignment is harmless — the boundary
    // grapheme then precedes the terminator, so both affinities resolve
    // to the same line in `TextLayoutMetrics`.
    let wraps = glyphs.iter().any(|glyph| glyph.1 > nearest.1);
    let rtl = line
        .first()
        .is_some_and(|first| line.last().is_some_and(|last| first.2.x > last.2.x));
    let boundary = if rtl {
        line.iter().filter(|glyph| glyph.2.x > pointer.x).count()
    } else {
        line.iter().filter(|glyph| glyph.2.x < pointer.x).count()
    };
    let affinity = if wraps && boundary == line.len() {
        TextAffinity::Upstream
    } else {
        TextAffinity::Downstream
    };
    // Global glyph ordinal of the boundary: glyphs stored on earlier
    // lines precede it in layout order, and within the line the
    // reading-side count is the stored-order prefix (an RTL line is
    // stored logical-first, rightmost first). Sections are counted
    // over the whole block so a section spanning a soft wrap maps
    // across its lines instead of restarting per line; for a
    // single-line block this reduces to the per-line mapping.
    let ordinal = glyphs.iter().filter(|glyph| glyph.1 < nearest.1).count() + boundary;
    let mut sections: Vec<(u32, usize)> = Vec::new();
    for glyph in glyphs {
        match sections.iter_mut().find(|(section, _)| *section == glyph.0) {
            Some((_, count)) => *count += 1,
            None => sections.push((glyph.0, 1)),
        }
    }
    if sections.len() != segment_graphemes.len() {
        // Section bookkeeping does not line up with the painted segments
        // (foreign spans, partial layout): fall back to a global
        // proportional map over all glyphs.
        if glyphs.is_empty() {
            return TextGlyphHit {
                grapheme: 0,
                affinity: TextAffinity::Downstream,
            };
        }
        let fraction = usize_to_f32(ordinal) / usize_to_f32(glyphs.len());
        let grapheme =
            f32_to_usize(fraction.mul_add(usize_to_f32(total_graphemes), 0.5)).min(total_graphemes);
        return TextGlyphHit { grapheme, affinity };
    }
    let mut glyphs_before = 0_usize;
    let mut graphemes_before = 0_usize;
    for ((_, section_glyphs), section_graphemes) in
        sections.iter().zip(segment_graphemes.iter().copied())
    {
        if ordinal <= glyphs_before + *section_glyphs {
            let local = ordinal - glyphs_before;
            let offset = if *section_glyphs == 0 {
                0
            } else {
                f32_to_usize(
                    usize_to_f32(local) * usize_to_f32(section_graphemes)
                        / usize_to_f32(*section_glyphs)
                        + 0.5,
                )
                .min(section_graphemes)
            };
            return TextGlyphHit {
                grapheme: (graphemes_before + offset).min(total_graphemes),
                affinity,
            };
        }
        glyphs_before += *section_glyphs;
        graphemes_before += section_graphemes;
    }
    TextGlyphHit {
        grapheme: total_graphemes,
        affinity,
    }
}

/// The pointer position in text-layout coordinates.
///
/// `pointer_position` is in physical pixels like the node itself:
/// convert a picking event's `pointer.position` with
/// [`PointerSpace`](crate::PointerSpace) first. The result counts
/// physical pixels from the layout's top-left content edge, for
/// callers that need raw gesture geometry rather than a grapheme
/// hit — the Cupertino text magnifier (WP-21-3/CUP-17) follows the
/// gesture point itself. `None` when the node's global transform
/// cannot be inverted (a singular transform).
#[must_use]
pub fn text_layout_pointer_position(
    pointer_position: Vec2,
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
) -> Option<Vec2> {
    let local = transform.try_inverse()?.transform_point2(pointer_position);
    Some(local + computed.size() * 0.5 - computed.content_inset().min_inset)
}

/// Maps a pointer position over laid-out glyphs to a grapheme index;
/// the index-only form of [`grapheme_hit_from_glyphs`] (the signature
/// the Cupertino pointer path used before this extraction).
#[must_use]
pub fn grapheme_index_from_glyphs(
    pointer: Vec2,
    glyphs: &[(u32, u32, Vec2)],
    segment_graphemes: &[usize],
    total_graphemes: usize,
) -> usize {
    grapheme_hit_from_glyphs(pointer, glyphs, segment_graphemes, total_graphemes).grapheme
}

/// Resolves the grapheme hit under a pointer position from a value
/// node's [`TextLayoutInfo`], falling back to a proportional
/// content-width mapping when no glyphs are shaped yet.
///
/// `pointer_position` is in physical pixels, see
/// [`text_layout_pointer_position`]. `segment_graphemes` and
/// `total_graphemes` describe the displayed text in section order (see
/// [`grapheme_hit_from_glyphs`]); the result clamps to
/// `committed_graphemes`, the grapheme count of the committed value
/// (the display may be longer while an IME preedit is spliced in).
/// Returns `None` when no usable layout exists (headless hosts without
/// a layout pass): callers then only focus.
#[must_use]
pub fn grapheme_hit_at_pointer(
    pointer_position: Vec2,
    layout: &TextLayoutInfo,
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
    segment_graphemes: &[usize],
    total_graphemes: usize,
    committed_graphemes: usize,
) -> Option<TextGlyphHit> {
    let content = text_layout_pointer_position(pointer_position, computed, transform)?;
    if !layout.glyphs.is_empty() && layout.size.x > 0.0 && layout.size.y > 0.0 {
        let pointer = content / layout.size;
        let glyphs: Vec<(u32, u32, Vec2)> = layout
            .glyphs
            .iter()
            .map(|glyph| {
                (
                    glyph.section_index,
                    glyph.line_index,
                    glyph.position / layout.size,
                )
            })
            .collect();
        let hit = grapheme_hit_from_glyphs(pointer, &glyphs, segment_graphemes, total_graphemes);
        return Some(TextGlyphHit {
            grapheme: hit.grapheme.min(committed_graphemes),
            affinity: hit.affinity,
        });
    }
    let content_size = computed.content_size();
    if content_size.x > 0.0 && total_graphemes > 0 {
        let fraction = (content.x / content_size.x).clamp(0.0, 1.0);
        let grapheme = f32_to_usize(fraction.mul_add(usize_to_f32(total_graphemes), 0.5))
            .min(committed_graphemes);
        return Some(TextGlyphHit {
            grapheme,
            affinity: TextAffinity::Downstream,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "fixture layouts are present by construction"
    )]
    use super::{
        TextGlyphHit, grapheme_hit_at_pointer, grapheme_hit_from_glyphs,
        grapheme_index_from_glyphs, text_layout_pointer_position,
    };
    use crate::text_edit_selection::TextAffinity;
    use bevy::asset::AssetId;
    use bevy::math::{Rect, Vec2};
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    /// Synthetic single-line glyphs: `count` glyphs in `section`, centres
    /// evenly spread over the normalised line (optionally reversed for RTL).
    fn glyphs(section: u32, count: usize, rtl: bool) -> Vec<(u32, u32, Vec2)> {
        (0..count)
            .map(|index| {
                let along = (crate::numeric::usize_to_f32(index) + 0.5)
                    / crate::numeric::usize_to_f32(count);
                let x = if rtl { 1.0 - along } else { along };
                (section, 0, Vec2::new(x, 0.5))
            })
            .collect()
    }

    #[test]
    fn pointer_mapping_counts_glyph_centres_and_scales_per_section() {
        // One section, one glyph per cluster.
        let line = glyphs(0, 11, false);
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(0.3, 0.5), &line, &[11], 11),
            3,
            "centres left of the pointer bound the caret"
        );
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(-0.5, 0.5), &line, &[11], 11),
            0
        );
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(1.5, 0.5), &line, &[11], 11),
            11
        );

        // Two sections with two glyphs per cluster: proportional inside
        // the second section (2 glyphs into it = 1 grapheme in). Centres
        // are evenly spread over the combined 22-glyph line.
        let mut two: Vec<(u32, u32, Vec2)> = (0..12)
            .map(|index| {
                (
                    0,
                    0,
                    Vec2::new((crate::numeric::usize_to_f32(index) + 0.5) / 22.0, 0.5),
                )
            })
            .collect();
        two.extend((0..10).map(|index| {
            (
                1,
                0,
                Vec2::new((crate::numeric::usize_to_f32(index + 12) + 0.5) / 22.0, 0.5),
            )
        }));
        let pointer = Vec2::new(14.0_f32 / 22.0, 0.5);
        assert_eq!(grapheme_index_from_glyphs(pointer, &two, &[6, 5], 11), 7);

        // RTL line: visual order reversed, logical index still counts
        // from the logical start (right edge).
        let rtl_line = glyphs(0, 11, true);
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(0.9, 0.5), &rtl_line, &[11], 11),
            1
        );
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(0.01, 0.5), &rtl_line, &[11], 11),
            11
        );
    }

    #[test]
    fn wrap_boundary_hit_is_upstream_midline_and_end_are_downstream() {
        // Two soft-wrapped lines of 4 glyphs ("aaaa" / "bbbb"):
        // Flutter `TextAffinity` — grapheme 4 is both line 0's end
        // (upstream) and line 1's start (downstream)
        // (`services/text_editing.dart:18,30`).
        let mut wrapped: Vec<(u32, u32, Vec2)> = (0..4)
            .map(|index| {
                (
                    0,
                    0,
                    Vec2::new((crate::numeric::usize_to_f32(index) + 0.5) / 4.0, 0.25),
                )
            })
            .collect();
        wrapped.extend((0..4).map(|index| {
            (
                0,
                1,
                Vec2::new((crate::numeric::usize_to_f32(index) + 0.5) / 4.0, 0.75),
            )
        }));
        // Past the last glyph centre of line 0: the wrap boundary.
        assert_eq!(
            grapheme_hit_from_glyphs(Vec2::new(0.99, 0.25), &wrapped, &[8], 8),
            TextGlyphHit {
                grapheme: 4,
                affinity: TextAffinity::Upstream,
            },
            "the soft-wrap end paints on the preceding line"
        );
        // Mid-line on line 0 stays downstream.
        assert_eq!(
            grapheme_hit_from_glyphs(Vec2::new(0.4, 0.25), &wrapped, &[8], 8),
            TextGlyphHit {
                grapheme: 2,
                affinity: TextAffinity::Downstream,
            }
        );
        // The document end on the last line is downstream (no wrap).
        assert_eq!(
            grapheme_hit_from_glyphs(Vec2::new(0.99, 0.75), &wrapped, &[8], 8),
            TextGlyphHit {
                grapheme: 8,
                affinity: TextAffinity::Downstream,
            }
        );
        // Start of line 1 is downstream at the same grapheme offset the
        // wrap boundary reported upstream from the other side.
        assert_eq!(
            grapheme_hit_from_glyphs(Vec2::new(-0.1, 0.75), &wrapped, &[8], 8),
            TextGlyphHit {
                grapheme: 4,
                affinity: TextAffinity::Downstream,
            }
        );
    }

    #[test]
    fn hit_at_pointer_maps_window_position_through_the_layout() {
        // 11 glyphs of 10px in a 110x20 box (the Cupertino fixture).
        let layout = TextLayoutInfo {
            scale_factor: 1.0,
            glyphs: (0..11)
                .map(|index| PositionedGlyph {
                    position: Vec2::new((crate::numeric::usize_to_f32(index) + 0.5) * 10.0, 10.0),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                })
                .collect(),
            size: Vec2::new(110.0, 20.0),
            ..TextLayoutInfo::default()
        };
        let computed = ComputedNode {
            size: Vec2::new(110.0, 20.0),
            content_size: Vec2::new(110.0, 20.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        };
        let transform = UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0));
        // Press at x=65: six glyph centres (5..55) are left of it.
        let hit = grapheme_hit_at_pointer(
            Vec2::new(65.0, 10.0),
            &layout,
            &computed,
            &transform,
            &[11],
            11,
            11,
        )
        .expect("layout present");
        assert_eq!(hit.grapheme, 6);
        assert_eq!(hit.affinity, TextAffinity::Downstream);
        // The committed-length clamp wins over the display total.
        let clamped = grapheme_hit_at_pointer(
            Vec2::new(500.0, 10.0),
            &layout,
            &computed,
            &transform,
            &[11],
            11,
            8,
        )
        .expect("layout present");
        assert_eq!(clamped.grapheme, 8);
    }

    // WP-21-3/CUP-17: the magnifier gesture helper returns the same
    // layout-space point the grapheme hit maps from (the 110x20 box
    // centred at (55, 10): window x=65 is layout x=65, no insets).
    #[test]
    fn layout_pointer_position_matches_the_hit_mapping_origin() {
        let computed = ComputedNode {
            size: Vec2::new(110.0, 20.0),
            content_size: Vec2::new(110.0, 20.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        };
        let transform = UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0));
        assert_eq!(
            text_layout_pointer_position(Vec2::new(65.0, 10.0), &computed, &transform),
            Some(Vec2::new(65.0, 10.0))
        );
        assert_eq!(
            text_layout_pointer_position(Vec2::new(0.0, 0.0), &computed, &transform),
            Some(Vec2::new(0.0, 0.0))
        );
    }

    #[test]
    fn empty_glyphs_report_the_text_end() {
        assert_eq!(
            grapheme_hit_from_glyphs(Vec2::new(0.5, 0.5), &[], &[11], 11),
            TextGlyphHit {
                grapheme: 11,
                affinity: TextAffinity::Downstream,
            }
        );
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(0.5, 0.5), &[], &[0], 0),
            0
        );
    }
}
