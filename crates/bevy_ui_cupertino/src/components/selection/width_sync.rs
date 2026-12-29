//! Width sync for percentage-width controls: sliders and sliding
//! segmented controls adopt their resolved layout width and repaint.
//! Extracted from the menu module, which previously hosted this system
//! (its only coupling to slider/segmented painting).

use super::segmented_shared::{CupertinoSegmentLabels, label_intrinsic_width, text_layout_width};
use super::shared::{CupertinoControlPart, PartVisuals, resized_width, text_direction_scoped};
use super::slider::{CupertinoSliderState, paint_slider};
use super::sliding_segmented::{
    CupertinoSlidingSegmentedControlState, SLIDING_SEGMENTED_FONT_DP,
    SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT, SLIDING_SEGMENTED_MIN_PADDING_DP,
    SLIDING_SEGMENTED_PADDING_DP, SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP,
    SlidingSegmentContentVisuals, SlidingSegmentMeasureProbe, paint_sliding_segments,
};
use crate::components::shared::{
    TextScaleInputs, effective_text_style, project_text_font, scaled_size_for_factor,
    write_font_size_if_changed,
};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::theme::CupertinoThemeData;
use crate::usize_to_f32;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Query, Res};
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, Val};

/// Adopts the resolved root width of percentage-width controls.
///
/// Sliders and sliding segmented controls fill their parent by default,
/// like their Flutter counterparts under tight constraints. Their track,
/// thumb, and pointer math need the width in logical pixels, which only
/// layout knows; the authored fallback is kept until layout resolves a
/// size (and in headless harnesses without a UI layout pass).
///
/// Sliding segments additionally track scaled/measured label intrinsic
/// widths (CUP-16/17). `TextScale` changes and shaped text layouts
/// refresh `label_widths`, a resolved layout width wider than the
/// intrinsic sum marks the control tight (stretched/tight parent without
/// an authored width), and the Flutter-clamped per-segment widths
/// (`segment_width_at`) are written back as each segment's `flex_basis`.
///
/// The laid-out root height is adopted into `laid_out_height`, so layout
/// and painted geometry agree in tight parents and scaled labels.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "Bevy system bundles layout, text-scale, scope, and paint queries for sliders and sliding segments"
)]
pub(super) fn sync_cupertino_control_width_system(
    theme: Option<Res<CupertinoThemeData>>,
    // WP-26-5/CUP-F02: direction resolves per control through the
    // nearest theme scope, not only the global theme.
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    mut sliders: Query<(Entity, &mut CupertinoSliderState, &ComputedNode, &Children)>,
    mut sliding: Query<(
        Entity,
        &mut CupertinoSlidingSegmentedControlState,
        &ComputedNode,
        &Children,
        Option<&CupertinoSegmentLabels>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut content: Query<SlidingSegmentContentVisuals<'_>>,
    segment_parts: Query<&CupertinoControlPart>,
    clip_children: Query<&Children>,
    probes: Query<&SlidingSegmentMeasureProbe>,
    computed_nodes: Query<&ComputedNode>,
    registry: Option<Res<CupertinoFontRegistry>>,
    text_layouts: Query<&TextLayoutInfo>,
) {
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let scale_dirty = scale_inputs.dirty(
        theme_changed,
        theme
            .as_deref()
            .map(CupertinoThemeData::effective_text_scale),
    );
    for (entity, mut state, computed, children) in &mut sliders {
        if let Some(width) = resized_width(computed, state.width) {
            state.width = width;
            paint_slider(
                children,
                &state,
                text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
                &mut parts,
            );
        }
    }
    for (entity, mut state, computed, children, labels) in &mut sliding {
        let width_changed = resized_width(computed, state.width);
        let resolved_width = computed.size().x * computed.inverse_scale_factor;
        let has_resolved_width = resolved_width.is_finite() && resolved_width > 0.0;
        if let Some(width) = width_changed {
            state.width = width;
        }
        // CUP-19: adopt the resolved root height for the thumb and
        // separator geometry (the root is auto-height above its
        // min-height floor).
        let height = computed.size().y * computed.inverse_scale_factor;
        let height_changed =
            height.is_finite() && height > 0.0 && (height - state.laid_out_height).abs() > 0.5;
        if height_changed {
            state.laid_out_height = height;
        }
        // The tight check below compares the adopted layout width
        // (laid out from the *previous* label widths) against the
        // intrinsic total, so it reads the pre-refresh widths —
        // using this frame's just-refreshed widths misreads a
        // shrink as a parent stretch and locks the old widths in.
        let pre_refresh_intrinsic_total = {
            let count = state.values.len().max(1);
            let separators = usize_to_f32(count - 1) * SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
            let segments = if state.proportional_width {
                state.label_widths.iter().copied().sum::<f32>()
            } else {
                state.label_widths.iter().copied().fold(0.0_f32, f32::max) * usize_to_f32(count)
            };
            2.0f32.mul_add(SLIDING_SEGMENTED_PADDING_DP, segments) + separators
        };
        // Hidden w600 probes (Flutter's IndexedStack hidden child):
        // project their fonts on the added/scale-dirty frames only
        // (the `is_added` read marks nothing), then measure them
        // below for the intrinsic widths.
        let mut probe_entities: Vec<(Entity, u32)> = Vec::new();
        if let Some(theme) = theme.as_deref() {
            for child in children.iter().copied() {
                let Ok(probe) = probes.get(child) else {
                    continue;
                };
                probe_entities.push((child, probe.0));
                let probe_theme = scale_inputs.theme_for(child, theme);
                let style = effective_text_style(&probe_theme.text_theme.text, &probe_theme);
                let size = scaled_size_for_factor(
                    SLIDING_SEGMENTED_FONT_DP,
                    scale_inputs.factor(child, theme),
                );
                if let Ok((_, Some(mut font))) = content.get_mut(child)
                    && (scale_dirty || font.is_added())
                {
                    write_font_size_if_changed(&mut font, size);
                    project_text_font(
                        font.reborrow(),
                        &style,
                        scale_inputs.bold_text(),
                        registry.as_deref(),
                        Some(bevy::text::FontWeight(
                            SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT,
                        )),
                    );
                }
            }
        }
        // CUP-16/17: refresh intrinsic label widths from the effective
        // text scale and any shaped text layout, so TextScale changes
        // grow the intrinsic basis instead of clipping the label.
        let mut labels_changed = false;
        if let Some(labels) = labels {
            for child in children.iter().copied() {
                let Ok(CupertinoControlPart::SlidingSegment(value)) = segment_parts.get(child)
                else {
                    continue;
                };
                let Some(index) = state.values.iter().position(|candidate| candidate == value)
                else {
                    continue;
                };
                let Some(label) = labels.0.get(index).map(String::as_str) else {
                    continue;
                };
                let layout_info = text_layouts.get(child).ok();
                let measured = layout_info.and_then(text_layout_width);
                // The hidden w600 probe measures the intrinsic width
                // Flutter lays out from; the painted segment's own
                // layout is only the fallback when no probe layout
                // exists yet (headless harnesses without text layout).
                let probe_layout = probe_entities
                    .iter()
                    .find(|(_, probe_value)| *probe_value == *value)
                    .and_then(|(probe_entity, _)| text_layouts.get(*probe_entity).ok());
                let probe_measured = probe_layout.and_then(text_layout_width);
                if !scale_dirty && probe_measured.is_none() && measured.is_none() {
                    continue;
                }
                // A single-line layout measures the true unwrapped
                // intrinsic (the classic segmented precedent); a
                // wrapped layout stays floored at the approximation.
                let single_line = layout_info.is_some_and(|layout| {
                    !layout.glyphs.is_empty()
                        && layout
                            .glyphs
                            .iter()
                            .map(|glyph| glyph.line_index)
                            .max()
                            .is_none_or(|max_line| max_line == 0)
                });
                let effective = theme
                    .as_deref()
                    .map_or(SLIDING_SEGMENTED_FONT_DP, |root_theme| {
                        scaled_size_for_factor(
                            SLIDING_SEGMENTED_FONT_DP,
                            scale_inputs.factor(child, root_theme),
                        )
                    });
                let probe_single_line = probe_layout.is_some_and(|layout| {
                    !layout.glyphs.is_empty()
                        && layout
                            .glyphs
                            .iter()
                            .map(|glyph| glyph.line_index)
                            .max()
                            .is_none_or(|max_line| max_line == 0)
                });
                let intrinsic = match probe_measured {
                    Some(width) if probe_single_line => width,
                    _ => match measured {
                        Some(width) if single_line => width,
                        other => label_intrinsic_width(label, effective, other),
                    },
                };
                let width = 2.0f32.mul_add(SLIDING_SEGMENTED_MIN_PADDING_DP, intrinsic);
                if let Some(slot) = state.label_widths.get_mut(index)
                    && (*slot - width).abs() > 0.5
                {
                    *slot = width;
                    labels_changed = true;
                }
            }
        }
        // CUP-16/17: derive tightness from the resolved layout width.
        // A control stretched by a tight parent resolves wider than its
        // intrinsic content (label widths + padding + separators); a
        // loose control shrink-wraps to that intrinsic width (or is
        // clamped down by the parent's max width, where the tight and
        // loose formulas agree).
        let tight_changed = if has_resolved_width {
            let tight = state.width_is_authored || state.width > pre_refresh_intrinsic_total + 0.5;
            // Clamped loose: the parent's content width is narrower
            // than the intrinsic total (Flutter clamps segment
            // widths to `maxWidth / childCount` there). Reading the
            // parent directly matters because Taffy resolves a
            // fit-content root past a narrower parent, so the
            // adopted root width alone never shows the clamp. The
            // adopted-width check remains as the fallback for
            // parents without a computed layout (fake-layout tests).
            let parent_content_width = parents
                .get(entity)
                .ok()
                .and_then(|parent| computed_nodes.get(parent.parent()).ok())
                .map(|computed| {
                    // Border-box size minus padding/border (not
                    // `content_size()`, whose scrollbar reservation
                    // shrinks as the child overflows).
                    let content = computed.size().x
                        - computed.padding.min_inset.x
                        - computed.padding.max_inset.x
                        - computed.border.min_inset.x
                        - computed.border.max_inset.x;
                    content * computed.inverse_scale_factor
                })
                .filter(|width| *width > 0.0);
            let clamped = !state.width_is_authored
                && (parent_content_width
                    .is_some_and(|width| width < pre_refresh_intrinsic_total - 0.5)
                    || (parent_content_width.is_none()
                        && state.width < pre_refresh_intrinsic_total - 0.5));
            // While clamped, the available width derives from the
            // parent's content box (the constraint Flutter clamps
            // to), not the adopted root width: the adopted width
            // loses up to a physical pixel per segment to layout
            // rounding each frame and would spiral the widths down
            // (the parent width is constant, a stable fixed point).
            let clamped_available = if clamped {
                let count = state.values.len().max(1);
                let separators = usize_to_f32(count - 1) * SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
                let padding = 2.0 * SLIDING_SEGMENTED_PADDING_DP;
                parent_content_width
                    .map(|width| width - padding - separators)
                    .filter(|available| *available > 0.0)
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            let changed = state.width_is_tight != tight
                || state.width_is_clamped != clamped
                || (state.clamped_available_width - clamped_available).abs() > 0.5;
            state.width_is_tight = tight;
            state.width_is_clamped = clamped;
            state.clamped_available_width = clamped_available;
            changed
        } else {
            false
        };
        // CUP-17: write the clamped per-segment widths back as the flex
        // basis so the laid-out nodes match `segment_width_at` (layout
        // and painted thumb/drag geometry agree in tight parents).
        let widths = state.segment_widths();
        let mut basis_changed = false;
        for child in children.iter().copied() {
            let Ok((part, node, ..)) = parts.get_mut(child) else {
                continue;
            };
            let CupertinoControlPart::SlidingSegment(value) = *part else {
                continue;
            };
            let Some(index) = state
                .values
                .iter()
                .position(|candidate| candidate == &value)
            else {
                continue;
            };
            let Some(width) = widths.get(index).copied() else {
                continue;
            };
            let Some(mut node) = node else {
                continue;
            };
            if node.flex_grow != 0.0 {
                node.flex_grow = 0.0;
                basis_changed = true;
            }
            if !matches!(node.flex_basis, Val::Px(current) if (current - width).abs() <= 0.5) {
                node.flex_basis = Val::Px(width);
                basis_changed = true;
            }
        }
        let geometry_changed =
            width_changed.is_some() || labels_changed || tight_changed || basis_changed;
        if geometry_changed {
            // Retarget the spring at the resized rects, preserving the
            // current rect and resetting velocity (Flutter restarts the
            // spring simulation on retarget, CUP-61).
            state.retarget_thumb();
        }
        if geometry_changed || height_changed {
            paint_sliding_segments(
                children,
                &state,
                text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
                &mut parts,
                &mut content,
                &clip_children,
            );
        }
    }
}
