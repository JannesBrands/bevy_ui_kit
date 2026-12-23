//! Magnifier loupe paint pass of `super::sync_text_field_caret_scroll_system`.
//!
//! Split out of `text_field_scroll.rs` for the file-size limit
//! (found-text-input WP-21-3/CUP-17), and updated for vertical multiline
//! scroll offsets in WP-28-1/TXT-04 rest.

use super::super::text_field_magnifier::{
    CupertinoTextMagnifier, CupertinoTextMagnifierContent, cupertino_magnifier_focal_adjustment_y,
    cupertino_magnifier_focal_point, cupertino_magnifier_in_out_translation_y,
    cupertino_magnifier_position, cupertino_magnifier_should_hide,
};
use super::super::{
    Color, CupertinoTextFieldCaret, CupertinoTextFieldSelectionHandle, CupertinoTextFieldStack,
    CupertinoTextFieldState, CupertinoTextFieldValueText, Display, Entity, FontSize, Node,
    PositionType, Query, TEXT_MAGNIFIER_DRAG_ANIMATION_SECS, TEXT_MAGNIFIER_HEIGHT_DP,
    TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP, TEXT_MAGNIFIER_WIDTH_DP, Text, TextColor, TextFont,
    TextLayout, UiOpacity, UiTransform, Val, Val2, Without,
};
use super::CaretScrollSnapshot;
use bevy::math::Vec2;
use bevy::text::LineBreak;
use bevy_ui_foundation::{DimmedColors, EasingCurve, SelectionHandleSide, TimedCurve};

/// Paints the magnifier loupes and their cloned contents.
///
/// This is phase 6 of [`super::sync_text_field_caret_scroll_system`]
/// (WP-21-3/CUP-17, `super::super::text_field_magnifier`).
///
/// The loupe shows only while a pointer drag is live
/// ([`CupertinoTextMagnifier::dragging`]) on an enabled, focused field whose
/// gesture has not passed the hide-below threshold under the focal
/// endpoint's line.
///
/// Its position glides to each drag target over 45 ms (`easeOut`) and
/// fades/translates in/out over 150 ms. The hidden→shown edge snaps the
/// glide curves to the target so the loupe never flies in from the origin.
///
/// The cloned content is offset inside the loupe so the focal endpoint's
/// caret point sits under the loupe focal point.
#[allow(
    clippy::too_many_arguments,
    reason = "one paint pass over the magnifier queries and the per-owner snapshots"
)]
pub(super) fn paint_text_magnifiers(
    magnifiers: &mut Query<
        '_,
        '_,
        (
            &mut CupertinoTextMagnifier,
            &mut Node,
            &mut UiTransform,
            &mut UiOpacity,
        ),
        (
            Without<CupertinoTextFieldStack>,
            Without<CupertinoTextFieldCaret>,
            Without<CupertinoTextFieldSelectionHandle>,
            Without<CupertinoTextMagnifierContent>,
        ),
    >,
    contents: &mut Query<
        '_,
        '_,
        (
            &CupertinoTextMagnifierContent,
            &mut Text,
            &mut TextFont,
            &mut Node,
            &mut TextColor,
            Option<&mut TextLayout>,
            DimmedColors,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldStack>,
            Without<CupertinoTextFieldCaret>,
            Without<CupertinoTextFieldSelectionHandle>,
            Without<CupertinoTextMagnifier>,
        ),
    >,
    fields: &Query<&CupertinoTextFieldState>,
    snapshots: &[CaretScrollSnapshot],
    scroll_offsets: &[(Entity, Vec2)],
    dt_secs: f32,
    reduced_motion: bool,
    label_color: Color,
) {
    // Per-owner clone offsets in loupe-local coordinates, filled by
    // the loupe loop and consumed by the content loop below.
    let mut content_offsets: Vec<(Entity, Vec2)> = Vec::new();
    for (mut magnifier, mut node, mut transform, mut opacity) in magnifiers.iter_mut() {
        let snapshot = snapshots
            .iter()
            .find(|entry| entry.owner == magnifier.owner)
            .copied();
        let state = fields.get(magnifier.owner).ok();
        let scroll_offset = scroll_offsets
            .iter()
            .find(|(owner, _)| *owner == magnifier.owner)
            .map_or(Vec2::ZERO, |(_, offset)| *offset);
        let (shown, target, adjustment) = match (snapshot, state) {
            (Some(snapshot), Some(state)) => {
                magnifier_show_target(&magnifier, &snapshot, state, scroll_offset)
            }
            _ => (
                false,
                Vec2::new(magnifier.position_x.to, magnifier.position_y.to),
                0.0,
            ),
        };

        let progress =
            step_magnifier_curves(&mut magnifier, shown, target, dt_secs, reduced_motion);
        let left = magnifier.position_x.value();
        let top = magnifier.position_y.value();
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        let expected_display = if progress <= f32::EPSILON && !shown {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != expected_display {
            node.display = expected_display;
        }
        let expected_left = Val::Px(left);
        if node.left != expected_left {
            node.left = expected_left;
        }
        let expected_top = Val::Px(top);
        if node.top != expected_top {
            node.top = expected_top;
        }
        let expected_width = Val::Px(TEXT_MAGNIFIER_WIDTH_DP);
        if node.width != expected_width {
            node.width = expected_width;
        }
        let expected_height = Val::Px(TEXT_MAGNIFIER_HEIGHT_DP);
        if node.height != expected_height {
            node.height = expected_height;
        }
        if (opacity.0 - progress).abs() > f32::EPSILON {
            opacity.0 = progress;
        }
        let expected_translation =
            Val2::px(0.0, cupertino_magnifier_in_out_translation_y(progress));
        if transform.translation != expected_translation {
            transform.translation = expected_translation;
        }

        if let Some(snapshot) = snapshot {
            let scroll_offset = scroll_offsets
                .iter()
                .find(|(owner, _)| *owner == magnifier.owner)
                .map_or(Vec2::ZERO, |(_, offset)| *offset);
            let focal = cupertino_magnifier_focal_point(progress, adjustment);
            content_offsets.push((
                magnifier.owner,
                Vec2::new(
                    snapshot.padding_left - scroll_offset.x - focal.x - left,
                    snapshot.padding_top - scroll_offset.y - focal.y - top,
                ),
            ));
        }
    }

    paint_magnifier_contents(contents, fields, snapshots, &content_offsets, label_color);
}

/// Advances one loupe's drag-glide (45 ms) and in/out (150 ms)
/// curves and returns the in/out progress: the glide snaps to the
/// target on the hidden→shown edge and otherwise retargets its
/// `easeOut` curves at the live drag target.
fn step_magnifier_curves(
    magnifier: &mut CupertinoTextMagnifier,
    shown: bool,
    target: Vec2,
    dt_secs: f32,
    reduced_motion: bool,
) -> f32 {
    if shown && !magnifier.shown {
        magnifier.position_x = TimedCurve::new(
            target.x,
            target.x,
            TEXT_MAGNIFIER_DRAG_ANIMATION_SECS,
            EasingCurve::EaseOut,
        );
        magnifier.position_y = TimedCurve::new(
            target.y,
            target.y,
            TEXT_MAGNIFIER_DRAG_ANIMATION_SECS,
            EasingCurve::EaseOut,
        );
    } else {
        if (magnifier.position_x.to - target.x).abs() > f32::EPSILON {
            magnifier.position_x.set_target(target.x);
        }
        if (magnifier.position_y.to - target.y).abs() > f32::EPSILON {
            magnifier.position_y.set_target(target.y);
        }
    }
    magnifier.shown = shown;
    let in_out_target = if shown { 1.0 } else { 0.0 };
    if !magnifier.in_out.targets_same(in_out_target) {
        magnifier.in_out.set_target(in_out_target);
    }
    let _ = magnifier.in_out.step(dt_secs, reduced_motion);
    let _ = magnifier.position_x.step(dt_secs, reduced_motion);
    let _ = magnifier.position_y.step(dt_secs, reduced_motion);
    magnifier.in_out.value()
}

/// The loupe's show decision, glide target, and focal adjustment
/// for one snapshot (phase 6 of
/// [`super::sync_text_field_caret_scroll_system`]): shown only for a live
/// drag on an enabled, focused field whose gesture sits within
/// the hide-below threshold of the focal endpoint's line centre.
fn magnifier_show_target(
    magnifier: &CupertinoTextMagnifier,
    snapshot: &CaretScrollSnapshot,
    state: &CupertinoTextFieldState,
    scroll_offset: Vec2,
) -> (bool, Vec2, f32) {
    let glyph = match magnifier.focus_side {
        Some(SelectionHandleSide::Start) => snapshot.selection_start,
        Some(SelectionHandleSide::End) => snapshot.selection_end,
        _ => snapshot.glyph,
    };
    let glyph_height = glyph.height_or(snapshot.line_height_dp);
    let center_y = f32::mul_add(
        glyph_height,
        0.5,
        snapshot.padding_top + glyph.line_top_dp - scroll_offset.y,
    );
    let gesture = magnifier.gesture_layout_dp.map(|gesture| {
        Vec2::new(
            snapshot.padding_left + gesture.x - scroll_offset.x,
            snapshot.padding_top + gesture.y - scroll_offset.y,
        )
    });
    let below = gesture.is_some_and(|gesture| {
        cupertino_magnifier_should_hide(gesture.y, center_y, TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP)
    });
    let shown = snapshot.magnifier_enabled
        && snapshot.focused
        && !state.disabled
        && magnifier.dragging
        && gesture.is_some()
        && glyph.has_glyphs
        && !below;
    let target = gesture.map_or_else(
        || Vec2::new(magnifier.position_x.to, magnifier.position_y.to),
        |gesture| cupertino_magnifier_position(gesture, center_y, snapshot.field_width_dp),
    );
    let adjustment = gesture.map_or(0.0, |gesture| {
        cupertino_magnifier_focal_adjustment_y(center_y, gesture.y)
    });
    (shown, target, adjustment)
}

/// Paints the cloned contents inside the loupes (phase 6 of
/// [`super::sync_text_field_caret_scroll_system`]): text, font, wrap
/// policy, and label colour follow the owning field; the offset
/// (computed by the loupe loop) puts the focal caret point under
/// the loupe focal point.
#[allow(
    clippy::too_many_arguments,
    reason = "one content pass over the magnifier content query and the per-owner snapshots"
)]
fn paint_magnifier_contents(
    contents: &mut Query<
        '_,
        '_,
        (
            &CupertinoTextMagnifierContent,
            &mut Text,
            &mut TextFont,
            &mut Node,
            &mut TextColor,
            Option<&mut TextLayout>,
            DimmedColors,
        ),
        (
            Without<CupertinoTextFieldValueText>,
            Without<CupertinoTextFieldStack>,
            Without<CupertinoTextFieldCaret>,
            Without<CupertinoTextFieldSelectionHandle>,
            Without<CupertinoTextMagnifier>,
        ),
    >,
    fields: &Query<&CupertinoTextFieldState>,
    snapshots: &[CaretScrollSnapshot],
    content_offsets: &[(Entity, Vec2)],
    label_color: Color,
) {
    for (content, mut text, mut font, mut node, mut color, mut layout, dimmed) in
        contents.iter_mut()
    {
        let Some((_, offset)) = content_offsets
            .iter()
            .find(|(owner, _)| *owner == content.owner)
        else {
            continue;
        };
        let offset = *offset;
        let Some(state) = fields.get(content.owner).ok() else {
            continue;
        };
        let snapshot = snapshots
            .iter()
            .find(|entry| entry.owner == content.owner)
            .copied();
        let desired_text = state.display_text();
        if text.0 != desired_text {
            text.0 = desired_text;
        }
        if let Some(snapshot) = snapshot {
            let expected_font = FontSize::Px(snapshot.font_size_dp);
            if font.font_size != expected_font {
                font.font_size = expected_font;
            }
            if snapshot.layout_width_dp > 0.0 {
                let expected_width = Val::Px(snapshot.layout_width_dp);
                if node.width != expected_width {
                    node.width = expected_width;
                }
            }
            if let Some(layout) = layout.as_mut() {
                let expected_linebreak = if state.is_multi_line() {
                    LineBreak::WordBoundary
                } else {
                    LineBreak::NoWrap
                };
                if layout.linebreak != expected_linebreak {
                    layout.linebreak = expected_linebreak;
                }
            }
        }
        if !dimmed.shows_text(&color, label_color) {
            color.0 = label_color;
        }
        let expected_left = Val::Px(offset.x);
        if node.left != expected_left {
            node.left = expected_left;
        }
        let expected_top = Val::Px(offset.y);
        if node.top != expected_top {
            node.top = expected_top;
        }
    }
}
