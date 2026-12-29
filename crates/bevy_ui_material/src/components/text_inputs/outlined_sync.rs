//! Runtime geometry of the outlined-field label and notch (issue #20).
//!
//! The outlined label never joins the row flow: spawn places it absolute
//! (see `text_field::outlined_label`) and this system drives it — and the
//! three notch pieces — from the shared pure [`outlined_label_geometry`]
//! every frame, writing only on a mismatch so idle frames mark nothing.

use bevy::color::Color;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, Or, QueryData, With};
use bevy::ecs::system::{Local, Query, Res};
use bevy::text::{FontSize, LineHeight, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{
    BorderColor, BorderRadius, ComputedNode, CornerRadius, Node, PositionType, UiRect, UiTransform,
    Val, Val2,
};

use crate::foundations::theme::Md3Theme;

use super::markers::{
    Md3TextFieldContainer, Md3TextFieldLabelText, Md3TextFieldNotchCorner,
    Md3TextFieldNotchSegment, Md3TextFieldShellStyle,
};
use super::motion::{Md3TextFieldMotion, VALUE_ROW_HEIGHT_DP, label_is_floating};
use super::text_state::Md3TextFieldState;
use super::visual_sync::visit_descendants;

/// Filter of the outlined-field part query: containers, labels,
/// notch segments, and their inner corner nodes.
type OutlinedPartFilter = Or<(
    With<Md3TextFieldLabelText>,
    With<Md3TextFieldNotchSegment>,
    With<Md3TextFieldContainer>,
    With<Md3TextFieldNotchCorner>,
)>;

/// One outlined-field part (container, label, segment, or corner)
/// as read and written by the sync passes.
#[derive(QueryData)]
#[query_data(mutable)]
pub(super) struct OutlinedPart<'a> {
    node: &'a mut Node,
    border_color: Option<&'a mut BorderColor>,
    computed: Option<&'a ComputedNode>,
    font: Option<&'a TextFont>,
    line_height: Option<&'a mut LineHeight>,
    text: Option<&'a Text>,
    transform: Option<&'a mut UiTransform>,
    has_label: Has<Md3TextFieldLabelText>,
    has_segment: Has<Md3TextFieldNotchSegment>,
    has_container: Has<Md3TextFieldContainer>,
}

/// Label and notch geometry in container padding-box coordinates (the
/// origin absolutely positioned children of the container resolve
/// against).
///
/// `start` is measured from the inline-start padding edge; the caller
/// maps it to `left` (LTR) or `right` (RTL). The corner pieces reach
/// past the padding box by the border width to cover the container's
/// outer corners.
pub(super) struct OutlinedLabelGeometry {
    /// Start-edge offset of the label's inline-start side.
    pub(super) start: f32,
    /// Top offset of the label box.
    pub(super) top: f32,
    /// Start-edge offset of the gap's start side.
    pub(super) gap_start: f32,
    /// Open gap width (`0.0` while inline, full once floated).
    pub(super) gap_width: f32,
}

/// Pure shared geometry for spawn and the runtime sync.
///
/// Inline the label sits at the value start, vertically centred in
/// the shell. Floated it is centred on the top border
/// (`border_width / 2` from the outer edge, i.e. `-border_width / 2`
/// from the padding-box top).
///
/// Horizontally the label does not travel: Flutter lays it out at
/// `contentPadding.start + inputGap` from the container's outer start
/// edge (`input_decorator.dart:1513-1519`) and floats it from that
/// same x (`floatStartX = startX`, `input_decorator.dart:1634`), so
/// in padding-box coordinates both positions are
/// `pad_start + gap - border_width` (the padding box starts inside
/// the border). The notch gap opens `gapPadding` (4 dp) before the
/// label (`borderGap.start`, `input_decorator.dart:1574-1578`), i.e.
/// at `pad_start - border_width` in the same coordinates.
///
/// `label_height` is the text line height (the outlined label box
/// equals its line box), `shell_height` the container's border-box
/// height.
///
/// `progress` is the eased [`Md3TextFieldMotion::label_progress`]
/// travel (and Flutter's `gapPercentage`): the gap opens from
/// `pad_start + 4` in proportion, exactly like
/// `OutlineInputBorder.paint`.
#[must_use]
pub(super) const fn outlined_label_geometry(
    progress: f32,
    pad_start: f32,
    base_pad_start: f32,
    border_width: f32,
    label_height: f32,
    shell_height: f32,
    full_gap_width: f32,
) -> OutlinedLabelGeometry {
    let progress = progress.clamp(0.0, 1.0);
    let inline_top = (shell_height - label_height).mul_add(0.5, -border_width);
    let floated_top = -(border_width + label_height) * 0.5;
    let top_delta = floated_top - inline_top;
    // With a prefix icon the inline label sits after the icon box
    // (`pad_start` then carries the icon width), but Flutter floats
    // it from the standard start edge: the paint transform pulls
    // the floated label back by the icon width less the content
    // padding (`input_decorator.dart:1673-1680`). The notch gap
    // follows the same travel.
    let inline_start = pad_start + super::decoration::INPUT_GAP_DP - border_width;
    let floated_start = base_pad_start + super::decoration::INPUT_GAP_DP - border_width;
    let inline_gap = pad_start - border_width;
    let floated_gap = base_pad_start - border_width;
    OutlinedLabelGeometry {
        start: (floated_start - inline_start).mul_add(progress, inline_start),
        top: top_delta.mul_add(progress, inline_top),
        gap_start: (floated_gap - inline_gap).mul_add(progress, inline_gap),
        gap_width: full_gap_width * progress,
    }
}

/// Extracts the pixel payload of a `Val`, treating non-px as zero.
pub(super) const fn px_of(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        _ => 0.0,
    }
}

/// Container values the geometry and piece paint derive from.
struct ContainerSnapshot {
    border_width: f32,
    pad_start: f32,
    base_pad_start: f32,
    border_color: Color,
    border_radius: BorderRadius,
    /// Laid-out top corner radii in logical pixels, when a layout
    /// has happened. Bevy clamps each radius axis to half the
    /// container size, so the corner pieces carry this resolved
    /// value instead of the requested style radius.
    resolved_radius: Option<BorderRadius>,
    shell_height: f32,
}

/// The container's laid-out top corner radii in logical pixels.
fn resolved_top_radius(computed: Option<&ComputedNode>) -> Option<BorderRadius> {
    let computed = computed.filter(|computed| computed.inverse_scale_factor > 0.0)?;
    let inverse = computed.inverse_scale_factor;
    let radius = computed.border_radius();
    let corner = |value: bevy::math::Vec2| CornerRadius {
        x: Val::Px(value.x * inverse),
        y: Val::Px(value.y * inverse),
    };
    Some(BorderRadius {
        top_left: corner(radius.top_left),
        top_right: corner(radius.top_right),
        ..BorderRadius::ZERO
    })
}

/// Label values the geometry derives from. `measured_width` is the
/// laid-out label width at the current animated font size, when a
/// layout has happened.
struct LabelSnapshot {
    font_px: f32,
    measured_width: Option<f32>,
    char_count: usize,
}

/// Everything [`apply_field`] needs for one outlined field.
struct FieldPlan {
    container: Entity,
    label: Entity,
    /// Notch pieces in spawn order: start wrapper, gap, end wrapper.
    segments: [Entity; 3],
    /// Inner corner nodes of the outer wrappers: start, end.
    corners: [Entity; 2],
    snapshot: ContainerSnapshot,
    label_snapshot: LabelSnapshot,
    progress: f32,
    shake_offset: f32,
}

/// Builds the container snapshot, or `None` when the container border
/// width is not a positive pixel value.
fn container_snapshot(
    node: &Node,
    border_color: Color,
    computed: Option<&ComputedNode>,
    min_height: Option<Val>,
    base_padding: UiRect,
    rtl: bool,
    text_scale: f32,
) -> Option<ContainerSnapshot> {
    let border_width = px_of(node.border.left);
    if border_width <= 0.0 {
        return None;
    }
    let pad_top = px_of(node.padding.top);
    let pad_bottom = px_of(node.padding.bottom);
    let min_px = min_height.and_then(|value| match value {
        Val::Px(px) if px > 0.0 => Some(px),
        _ => None,
    });
    let content = VALUE_ROW_HEIGHT_DP.mul_add(text_scale, pad_top + pad_bottom);
    let computed_height =
        computed.map(|computed| computed.size().y * computed.inverse_scale_factor);
    // Fallback total: padding + one 24 dp line, border inside (the
    // laid-out height above already includes it as a border box).
    let shell_height = computed_height
        .filter(|height| *height > 0.0)
        .or(min_px)
        .unwrap_or(content);
    Some(ContainerSnapshot {
        border_width,
        pad_start: if rtl {
            px_of(node.padding.right)
        } else {
            px_of(node.padding.left)
        },
        base_pad_start: if rtl {
            px_of(base_padding.right)
        } else {
            px_of(base_padding.left)
        },
        border_color,
        border_radius: node.border_radius,
        resolved_radius: resolved_top_radius(computed),
        shell_height,
    })
}

/// Builds the label snapshot, or `None` when the label is not the
/// absolute outlined one this system drives.
fn label_snapshot(
    node: &Node,
    font: Option<&TextFont>,
    computed: Option<&ComputedNode>,
    text: Option<&Text>,
    text_scale: f32,
    progress: f32,
) -> Option<LabelSnapshot> {
    if node.position_type != PositionType::Absolute {
        return None;
    }
    let scale_factor = (-0.25_f32).mul_add(progress, 1.0);
    let fallback_font = 16.0 * text_scale * scale_factor;
    let font_px = font
        .and_then(|font| match font.font_size {
            FontSize::Px(px) => Some(px),
            _ => None,
        })
        .unwrap_or(fallback_font);
    let measured_width = computed
        .filter(|computed| computed.size().x > 0.0)
        .map(|computed| computed.size().x * computed.inverse_scale_factor);
    Some(LabelSnapshot {
        font_px,
        measured_width,
        char_count: text.map_or(0, |text| text.0.chars().count()),
    })
}

/// Writes the label box, its line height, and shake translation when
/// they differ. Height and line height both equal the animated font
/// size, so the box is the text line box at every progress value —
/// no measured-height lag during the font-size travel.
fn write_label_node(
    node: &mut Mut<'_, Node>,
    transform: Option<Mut<'_, UiTransform>>,
    line_height: Option<Mut<'_, LineHeight>>,
    geometry: &OutlinedLabelGeometry,
    font_px: f32,
    rtl: bool,
    shake_offset: f32,
) {
    let desired_height = Val::Px(font_px);
    let (desired_start, desired_end) = if rtl {
        (Val::Auto, Val::Px(geometry.start))
    } else {
        (Val::Px(geometry.start), Val::Auto)
    };
    if node.height != desired_height {
        node.height = desired_height;
    }
    if node.left != desired_start {
        node.left = desired_start;
    }
    if node.right != desired_end {
        node.right = desired_end;
    }
    let desired_top = Val::Px(geometry.top);
    if node.top != desired_top {
        node.top = desired_top;
    }
    if let Some(mut line_height) = line_height
        && *line_height != LineHeight::Px(font_px)
    {
        *line_height = LineHeight::Px(font_px);
    }
    let desired_translation = Val2::px(shake_offset, 0.0);
    if let Some(mut transform) = transform
        && transform.translation != desired_translation
    {
        transform.translation = desired_translation;
    }
}

/// Writes a node's absolute offsets and size when they differ.
fn write_box(node: &mut Mut<'_, Node>, left: Val, right: Val, top: Val, width: Val, height: Val) {
    if node.left != left {
        node.left = left;
    }
    if node.right != right {
        node.right = right;
    }
    if node.top != top {
        node.top = top;
    }
    if node.width != width {
        node.width = width;
    }
    if node.height != height {
        node.height = height;
    }
}

/// Desired paint of one outer notch segment, shared by spawn and
/// the runtime sync.
///
/// The wrapper owns the visible extent up to the gap and clips its
/// inner corner node. The inner node is sized at least twice the
/// resolved radius in both directions so Bevy's half-shorter-side
/// radius clamp cannot shrink it, and paints only its top colour (the
/// container paints the below-diagonal arc half and the side border).
pub(super) struct CornerPiecePaint {
    /// Wrapper inline-start offset.
    pub(super) wrapper_left: Val,
    /// Wrapper inline-end offset.
    pub(super) wrapper_right: Val,
    /// Wrapper width (`Auto` stretches to the outer edge).
    pub(super) wrapper_width: Val,
    /// Wrapper height: the resolved arc extent plus the border.
    pub(super) wrapper_height: Val,
    /// Inner corner inline-start offset (`Px(0)` at the outer corner).
    pub(super) inner_left: Val,
    /// Inner corner inline-end offset.
    pub(super) inner_right: Val,
    /// Inner corner width.
    pub(super) inner_width: Val,
    /// Inner corner height.
    pub(super) inner_height: Val,
    /// Inner corner top + outer-side border widths.
    pub(super) inner_border: UiRect,
    /// Inner corner radius: the container's resolved corner only.
    pub(super) inner_radius: BorderRadius,
}

/// Writes one segment wrapper's box when it differs. The wrapper
/// carries no border and clips its inner corner (`Overflow::clip`
/// set at spawn, never rewritten here).
fn paint_corner_wrapper(node: &mut Mut<'_, Node>, desired: &CornerPiecePaint, border_width: f32) {
    write_box(
        node,
        desired.wrapper_left,
        desired.wrapper_right,
        Val::Px(-border_width),
        desired.wrapper_width,
        desired.wrapper_height,
    );
}

/// Writes one inner corner node's box, border widths/radius, and
/// top colour when they differ.
fn paint_corner_inner(
    node: &mut Mut<'_, Node>,
    border_color: Option<Mut<'_, BorderColor>>,
    desired: &CornerPiecePaint,
    color: Color,
) {
    write_box(
        node,
        desired.inner_left,
        desired.inner_right,
        Val::Px(0.0),
        desired.inner_width,
        desired.inner_height,
    );
    if node.border != desired.inner_border {
        node.border = desired.inner_border;
    }
    if node.border_radius != desired.inner_radius {
        node.border_radius = desired.inner_radius;
    }
    if let Some(mut border_color) = border_color {
        let desired_color = BorderColor {
            left: Color::NONE,
            top: color,
            right: Color::NONE,
            bottom: Color::NONE,
        };
        if *border_color != desired_color {
            *border_color = desired_color;
        }
    }
}

/// Corner-only radius value for a physical top corner.
const fn corner_radius(radius: BorderRadius, physical_left: bool) -> BorderRadius {
    if physical_left {
        BorderRadius {
            top_left: radius.top_left,
            ..BorderRadius::ZERO
        }
    } else {
        BorderRadius {
            top_right: radius.top_right,
            ..BorderRadius::ZERO
        }
    }
}

/// Applies one field's plan: container top colour off, label line-box
/// geometry, and the three notch pieces (corners + gap).
fn apply_field(
    parts: &mut Query<'_, '_, OutlinedPart<'_>, OutlinedPartFilter>,
    plan: &FieldPlan,
    rtl: bool,
) {
    let progress = plan.progress.clamp(0.0, 1.0);
    let font_px = plan.label_snapshot.font_px;
    // Gap width at the floated size: the laid-out label width at the
    // current animated scale, rescaled to the final 0.75 scale, plus
    // 4 dp padding per side. Before the first layout the character
    // estimate at the final size stands in.
    let scale_factor = (-0.25_f32).mul_add(progress, 1.0);
    let final_ratio = 0.75 / scale_factor;
    let full_gap_width = plan.label_snapshot.measured_width.map_or_else(
        || {
            (font_px * final_ratio * crate::usize_to_f32(plan.label_snapshot.char_count))
                .mul_add(0.6, 8.0)
        },
        |width| width.mul_add(final_ratio, 8.0),
    );
    let border_width = plan.snapshot.border_width;
    let geometry = outlined_label_geometry(
        progress,
        plan.snapshot.pad_start,
        plan.snapshot.base_pad_start,
        border_width,
        font_px,
        plan.snapshot.shell_height,
        full_gap_width,
    );
    // The container top colour stays transparent so the gap is a real
    // hole and the corner arc halves never double-paint; widths stay
    // full so the corner bands keep their uniform thickness.
    if let Ok(part) = parts.get_mut(plan.container)
        && let Some(mut border_color) = part.border_color
        && border_color.top != Color::NONE
    {
        border_color.top = Color::NONE;
    }
    if let Ok(mut part) = parts.get_mut(plan.label) {
        write_label_node(
            &mut part.node,
            part.transform,
            part.line_height,
            &geometry,
            font_px,
            rtl,
            plan.shake_offset,
        );
    }
    paint_notch_pieces(parts, plan, &geometry, rtl);
}

/// Desired paint of one outer segment at a physical top corner,
/// shared by spawn and the runtime sync.
///
/// `radius` is the container's resolved corner radius (the style radius
/// before the first layout): the wrapper height covers the arc plus the
/// border, and the inner corner is at least twice the radius in both
/// directions so its resolved radius is never clamped below the
/// container's.
pub(super) fn corner_piece_paint(
    wrapper_left: Val,
    wrapper_right: Val,
    wrapper_width: Val,
    physical_left: bool,
    radius: BorderRadius,
    border_width: f32,
) -> CornerPiecePaint {
    let corner = if physical_left {
        radius.top_left
    } else {
        radius.top_right
    };
    let radius_x = px_of(corner.x);
    let radius_y = px_of(corner.y);
    let side = Val::Px(border_width);
    let blank = Val::Px(0.0);
    let (inner_left, inner_right) = if physical_left {
        (Val::Px(0.0), Val::Auto)
    } else {
        (Val::Auto, Val::Px(0.0))
    };
    CornerPiecePaint {
        wrapper_left,
        wrapper_right,
        wrapper_width,
        wrapper_height: Val::Px(radius_y + border_width),
        inner_left,
        inner_right,
        inner_width: Val::Px((2.0 * radius_x).max(border_width)),
        inner_height: Val::Px((2.0 * radius_y).max(border_width)),
        inner_border: if physical_left {
            UiRect::new(side, blank, side, blank)
        } else {
            UiRect::new(blank, side, side, blank)
        },
        inner_radius: corner_radius(radius, physical_left),
    }
}

/// Writes the three notch pieces (start wrapper + corner, gap, end
/// wrapper + corner) from the shared geometry and the container
/// snapshot.
fn paint_notch_pieces(
    parts: &mut Query<'_, '_, OutlinedPart<'_>, OutlinedPartFilter>,
    plan: &FieldPlan,
    geometry: &OutlinedLabelGeometry,
    rtl: bool,
) {
    let border_width = plan.snapshot.border_width;
    let neg_bw = Val::Px(-border_width);
    // The pieces carry the container's resolved radius (its style
    // radius before the first layout), so a clamped container (for
    // example a stadium outline) still matches its corners.
    let radius = plan
        .snapshot
        .resolved_radius
        .unwrap_or(plan.snapshot.border_radius);
    let gap_end = geometry.gap_start + geometry.gap_width;
    // Start piece: anchored at the start edge, width to the gap.
    let (start_left, start_right) = if rtl {
        (Val::Auto, neg_bw)
    } else {
        (neg_bw, Val::Auto)
    };
    let start_paint = corner_piece_paint(
        start_left,
        start_right,
        Val::Px(geometry.gap_start + border_width),
        !rtl,
        radius,
        border_width,
    );
    if let Ok(mut part) = parts.get_mut(plan.segments[0]) {
        paint_corner_wrapper(&mut part.node, &start_paint, border_width);
    }
    if let Ok(mut part) = parts.get_mut(plan.corners[0]) {
        paint_corner_inner(
            &mut part.node,
            part.border_color,
            &start_paint,
            plan.snapshot.border_color,
        );
    }
    // Gap piece: transparent hole between the corners.
    let (gap_left, gap_right) = if rtl {
        (Val::Auto, Val::Px(geometry.gap_start))
    } else {
        (Val::Px(geometry.gap_start), Val::Auto)
    };
    if let Ok(mut part) = parts.get_mut(plan.segments[1]) {
        write_box(
            &mut part.node,
            gap_left,
            gap_right,
            neg_bw,
            Val::Px(geometry.gap_width),
            Val::Px(border_width),
        );
    }
    // End piece: anchored at the gap edge and the end edge.
    let (end_left, end_right) = if rtl {
        (neg_bw, Val::Px(gap_end))
    } else {
        (Val::Px(gap_end), neg_bw)
    };
    let end_paint = corner_piece_paint(end_left, end_right, Val::Auto, rtl, radius, border_width);
    if let Ok(mut part) = parts.get_mut(plan.segments[2]) {
        paint_corner_wrapper(&mut part.node, &end_paint, border_width);
    }
    if let Ok(mut part) = parts.get_mut(plan.corners[1]) {
        paint_corner_inner(
            &mut part.node,
            part.border_color,
            &end_paint,
            plan.snapshot.border_color,
        );
    }
}

/// Drives the outlined label position and the notch pieces from the
/// label progress, the container border, and the label text.
///
/// Runs after the visual sync, the theme colour mirror, and the label
/// transition system, so the lerped border width/colour it copies onto
/// the pieces is the container's current paint. Every write is
/// compare-before-write: a settled field marks no component changed.
pub(super) fn sync_outlined_text_field_system(
    theme: Option<Res<Md3Theme>>,
    children: Query<&Children>,
    fields: Query<(
        Entity,
        &Md3TextFieldState,
        Option<&Md3TextFieldMotion>,
        Option<&Md3TextFieldShellStyle>,
    )>,
    mut parts: Query<'_, '_, OutlinedPart<'_>, OutlinedPartFilter>,
    mut descendant_stack: Local<Vec<Entity>>,
) {
    let text_scale = theme.as_deref().map_or(1.0, Md3Theme::effective_text_scale);
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    for (entity, state, motion, shell_style) in &fields {
        // Collect this field's container, label, and pieces (in spawn
        // order) before reading any of them.
        let mut container = None;
        let mut label = None;
        let mut slots: [Option<Entity>; 3] = [None, None, None];
        let mut slot_count = 0_usize;
        visit_descendants(entity, &children, &mut descendant_stack, |child| {
            let Ok(part) = parts.get_mut(child) else {
                return;
            };
            if part.has_container {
                container = Some(child);
            } else if part.has_label {
                label = Some(child);
            } else if part.has_segment && slot_count < 3 {
                slots[slot_count] = Some(child);
                slot_count += 1;
            }
        });
        let (Some(container), Some(label)) = (container, label) else {
            continue;
        };
        let [Some(start_piece), Some(gap_piece), Some(end_piece)] = slots else {
            continue;
        };
        // Each outer wrapper's only child is its inner corner node.
        let corner_child = |wrapper: Entity| {
            children
                .get(wrapper)
                .ok()
                .and_then(|children| children.iter().next().copied())
        };
        let (Some(start_corner), Some(end_corner)) =
            (corner_child(start_piece), corner_child(end_piece))
        else {
            continue;
        };
        if !state.decoration_enabled {
            continue;
        }
        let float_target = if label_is_floating(state) { 1.0 } else { 0.0 };
        let progress = motion.map_or(float_target, Md3TextFieldMotion::label_progress);
        let shake_offset = motion.map_or(0.0, Md3TextFieldMotion::shake_offset_dp);
        let snapshot = {
            let Ok(part) = parts.get_mut(container) else {
                continue;
            };
            let Some(border_color) = part.border_color else {
                continue;
            };
            let Some(snapshot) = container_snapshot(
                &part.node,
                border_color.left,
                part.computed,
                shell_style.map(|style| style.min_height),
                shell_style.map_or(part.node.padding, |style| style.base_padding),
                rtl,
                text_scale,
            ) else {
                continue;
            };
            snapshot
        };
        let label_snapshot = {
            let Ok(part) = parts.get_mut(label) else {
                continue;
            };
            let Some(snapshot) = label_snapshot(
                &part.node,
                part.font,
                part.computed,
                part.text,
                text_scale,
                progress,
            ) else {
                continue;
            };
            snapshot
        };
        let plan = FieldPlan {
            container,
            label,
            segments: [start_piece, gap_piece, end_piece],
            corners: [start_corner, end_corner],
            snapshot,
            label_snapshot,
            progress,
            shake_offset,
        };
        apply_field(&mut parts, &plan, rtl);
    }
}
