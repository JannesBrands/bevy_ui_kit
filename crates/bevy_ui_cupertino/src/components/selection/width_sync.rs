//! Width sync for percentage-width controls: sliders and sliding
//! segmented controls adopt their resolved layout width and repaint.
//! Extracted from the menu module, which previously hosted this system
//! (its only coupling to slider/segmented painting).

use super::segmented_shared::{CupertinoSegmentLabels, label_intrinsic_width, text_layout_width};
use super::shared::{CupertinoControlPart, PartVisuals, resized_width, text_direction_scoped};
use super::slider::{CupertinoSliderState, paint_slider};
use super::sliding_segmented::{
    CupertinoSlidingSegmentedControlState, SLIDING_SEGMENTED_FONT_DP,
    SLIDING_SEGMENTED_MIN_PADDING_DP, SLIDING_SEGMENTED_PADDING_DP,
    SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP, SlidingSegmentContentVisuals, paint_sliding_segments,
};
use crate::components::shared::{TextScaleInputs, scaled_size_for_factor};
use crate::foundations::colors::CupertinoThemeScope;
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
                let measured = text_layouts.get(child).ok().and_then(text_layout_width);
                if !scale_dirty && measured.is_none() {
                    continue;
                }
                let effective = theme
                    .as_deref()
                    .map_or(SLIDING_SEGMENTED_FONT_DP, |root_theme| {
                        scaled_size_for_factor(
                            SLIDING_SEGMENTED_FONT_DP,
                            scale_inputs.factor(child, root_theme),
                        )
                    });
                let width = 2.0f32.mul_add(
                    SLIDING_SEGMENTED_MIN_PADDING_DP,
                    label_intrinsic_width(label, effective, measured),
                );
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
            let count = state.values.len().max(1);
            let separators = usize_to_f32(count - 1) * SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
            let segments = if state.proportional_width {
                state.label_widths.iter().copied().sum::<f32>()
            } else {
                state.label_widths.iter().copied().fold(0.0_f32, f32::max) * usize_to_f32(count)
            };
            let intrinsic_total =
                2.0f32.mul_add(SLIDING_SEGMENTED_PADDING_DP, segments) + separators;
            let tight = state.width_is_authored || state.width > intrinsic_total + 0.5;
            if state.width_is_tight == tight {
                false
            } else {
                state.width_is_tight = tight;
                true
            }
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
            );
        }
    }
}
