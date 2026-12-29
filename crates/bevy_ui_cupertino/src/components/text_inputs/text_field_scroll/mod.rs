//! Caret positioning and scroll reveal for Cupertino text fields
//! (WP-5, C04/C05/C54 `scroll_padding` wiring).
//!
//! The caret is an absolute node inside the field's stack
//! (`super::text_field_stack`), so its position is fully derived here from
//! the value text's `TextLayoutInfo` glyphs.
//!
//! That is the caret's glyph boundary (logical px within the text layout)
//! plus the value's start inset, minus the horizontal scroll offset on
//! single-line fields.
//!
//! An empty field therefore parks the caret at the text start (offset `0`)
//! instead of behind the placeholder. Flutter stacks the placeholder under
//! the editable text and paints the caret into the (empty) text
//! (`cupertino/text_field.dart:1398-1411,1563-1568`).
//!
//! On single-line fields the value scrolls horizontally in a foundation
//! `ScrollView`; multiline fields scroll vertically. While the field is
//! focused this system keeps the caret rect inside the viewport with a
//! minimal-scroll adjustment.
//!
//! The caret rect is inflated on both sides by the state's
//! `scroll_padding_dp` (Flutter `scrollPadding`, default
//! `EdgeInsets.all(20.0)`, `cupertino/text_field.dart:290`).
//!
//! This is the same reveal-rect rule Flutter's
//! `EditableText.showCaretOnScreen` applies
//! (`widgets/editable_text.dart:4644-4660`: "Enlarge the target rect by
//! scrollPadding to ensure that caret is not positioned directly at the
//! edge after scrolling").
//!
//! The offset is written to both `ScrollViewState` and `ScrollPosition`:
//! the foundation scroll sync adopts the state write when the foundation
//! plugin is present, and headless hosts without it still get the
//! `ScrollPosition` Bevy layout reads.
//!
//! Manual host scrolling of a focused field is overridden by the next
//! reveal pass: the caret must stay visible while editing, as in Flutter.
//!
//! The system also maintains the stack's reserved height (`min_height`
//! from the value insets plus the laid-out line height, for one line or
//! `min_lines` on multiline fields), which replaces the height the in-flow
//! placeholder used to give an empty field before the stacking change (C04).

use super::text_field::text_justify;
use super::text_field_handles::{
    CupertinoSelectionHandleKind, CupertinoTextFieldSelectionHandle,
    CupertinoTextFieldSelectionHandlePart, cupertino_selection_handle_insets,
    cupertino_selection_handle_size, handle_rotation,
};
use super::text_field_magnifier::{CupertinoTextMagnifier, CupertinoTextMagnifierContent};
use super::text_field_paint::shaped_display_text;
use super::text_field_stack::{
    CupertinoTextFieldScrollHold, CupertinoTextFieldStackPadding, configure_value_scroll_node,
    reserved_line_count, value_scroll_node_matches,
};
use super::{
    BackgroundColor, CARET_HEIGHT_BONUS_DP, CARET_WIDTH_DP, Color, CupertinoColors,
    CupertinoTextFieldCaret, CupertinoTextFieldScrollView, CupertinoTextFieldStack,
    CupertinoTextFieldState, CupertinoTextFieldValueText, CupertinoThemeData, Display, Entity,
    Node, PositionType, Query, Res, TEXT_FIELD_LINE_HEIGHT_FACTOR, Text, TextColor, TextFont,
    TextLayout, UiOpacity, UiTransform, Val, With, Without,
};
use bevy::ecs::change_detection::Mut;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::text::{ComputedTextBlock, Justify, TextLayoutInfo};
use bevy::time::Time;
use bevy::ui::{ComputedNode, ScrollPosition};
use bevy_ui_foundation::numeric::{finite_or, positive_or};
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{
    AxisDirection, DimmedColors, ScrollAxis, ScrollViewState, SelectionHandleSide, TextAffinity,
    TextLayoutMetrics, UiMotionConfig,
};

mod geometry;
use geometry::{CaretGlyphPosition, boundary_position_for, sanitized_inverse};

/// Laid-out line height in logical pixels, preferring shaped line
/// metrics (including empty lines) over the proportional glyph fallback.
pub(super) fn line_height_dp_for_value(
    state: &CupertinoTextFieldState,
    block: Option<&ComputedTextBlock>,
    layout: &TextLayoutInfo,
    inverse_scale_factor: f32,
) -> Option<f32> {
    geometry::line_height_dp_for_value(state, block, layout, inverse_scale_factor)
}

mod magnifier;
use magnifier::paint_text_magnifiers;

/// Minimal horizontal scroll offset revealing the caret rect
/// `[caret_start, caret_start + caret_width]` inflated by `padding`
/// on both sides (Flutter `scrollPadding.inflateRect`,
/// `widgets/editable_text.dart:4660-4690`), clamped into
/// `0..=max(0, content − viewport)`.
///
/// All inputs are logical px in scroll-content coordinates. A
/// non-finite `current` reads as `0`; non-finite geometry reads as
/// `0` (empty viewport/content leaves the clamped offset at `0`).
#[must_use]
pub(super) fn minimal_scroll_offset_x(
    current: f32,
    caret_start: f32,
    caret_width: f32,
    viewport: f32,
    content: f32,
    padding: f32,
) -> f32 {
    minimal_scroll_offset(
        current,
        caret_start,
        caret_width,
        viewport,
        content,
        padding,
    )
}

/// Vertical counterpart of [`minimal_scroll_offset_x`] for the
/// multiline value viewport (found-text-input WP-28-1/TXT-04 rest).
#[must_use]
pub(super) fn minimal_scroll_offset_y(
    current: f32,
    caret_start: f32,
    caret_height: f32,
    viewport: f32,
    content: f32,
    padding: f32,
) -> f32 {
    minimal_scroll_offset(
        current,
        caret_start,
        caret_height,
        viewport,
        content,
        padding,
    )
}

/// Shared logic behind [`minimal_scroll_offset_x`] and
/// [`minimal_scroll_offset_y`]: sanitizes the inputs, then minimally
/// scrolls to reveal the caret extent inflated by `padding`.
fn minimal_scroll_offset(
    current: f32,
    caret_start: f32,
    caret_extent: f32,
    viewport: f32,
    content: f32,
    padding: f32,
) -> f32 {
    let finite_or = |value: f32, fallback: f32| finite_or(value, fallback);
    let viewport = finite_or(viewport, 0.0).max(0.0);
    let content = finite_or(content, 0.0).max(0.0);
    let caret_extent = finite_or(caret_extent, 0.0).max(0.0);
    let padding = finite_or(padding, 0.0).max(0.0);
    let max_offset = (content - viewport).max(0.0);
    let mut desired = finite_or(current, 0.0).clamp(0.0, max_offset);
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

/// Per-owner snapshot the scroll/caret pass works from (collected
/// before any mutable query runs, mirroring the caret-blink pass).
#[derive(Clone, Copy)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "cohesive per-owner layout snapshot; the bools are independent layout facts"
)]
struct CaretScrollSnapshot {
    owner: Entity,
    padding_left: f32,
    padding_right: f32,
    padding_top: f32,
    padding_bottom: f32,
    glyph: CaretGlyphPosition,
    /// Selection start endpoint boundary (WP-19-1/CUP-18); zero /
    /// glyph-less without a live selection or layout.
    selection_start: CaretGlyphPosition,
    /// Selection end endpoint boundary (WP-19-1/CUP-18).
    selection_end: CaretGlyphPosition,
    /// Whether the selection handles show for this field
    /// ([`CupertinoTextFieldState::should_show_selection_handles`]).
    show_selection_handles: bool,
    /// Whether the magnifier loupe is enabled for this field
    /// (`CupertinoTextFieldState::magnifier_enabled`, WP-21-3/CUP-17).
    magnifier_enabled: bool,
    /// Body font size (logical px) the magnifier clone paints at.
    font_size_dp: f32,
    /// Stack width (logical px) bounding the loupe's horizontal
    /// edge clamp; `0` pre-layout (the magnifier position then
    /// falls back to the padded layout width).
    field_width_dp: f32,
    layout_width_dp: f32,
    layout_height_dp: f32,
    has_layout: bool,
    multiline: bool,
    rtl: bool,
    /// Physical alignment of the text.
    justify: Justify,
    focused: bool,
    scroll_padding_dp: f32,
    caret_width_dp: f32,
    line_height_dp: f32,
    /// Painted caret height: the explicit cursor height or the
    /// preferred line height, plus the iOS prototype bonus
    /// (`rendering/editable.dart` `_computeCaretPrototype`).
    caret_height_dp: f32,
    reserved_lines: usize,
    /// Multiline viewport bounds (TXT-27/TXT-29): `expands` keeps the
    /// zero-basis fill shape, regular multiline grows with content up
    /// to `max_lines`.
    expands: bool,
    max_lines: Option<usize>,
    /// State signature for the explicit macOS scroll hold
    /// (WP-27-1/TXT-04); see `CupertinoTextFieldState::scroll_signature`.
    signature: u64,
}

/// Reserved stack height in logical px for `snapshot`: the value's
/// vertical insets plus the reserved line count at the laid-out
/// line height.
fn stack_reserved_height(snapshot: &CaretScrollSnapshot) -> f32 {
    let lines_f = super::u32_to_f32(u32::try_from(snapshot.reserved_lines).unwrap_or(u32::MAX));
    lines_f.mul_add(
        snapshot.line_height_dp,
        snapshot.padding_top + snapshot.padding_bottom,
    )
}

/// Publishes the extents of one internal value scroll view from its
/// snapshot, minimally scrolls the caret into view while focused,
/// mirrors the offset into `ScrollPosition`, and returns the offset:
/// horizontal for single-line fields, vertical for multiline fields
/// (found-text-input WP-28-1/TXT-04 rest).
fn update_scroll_view(
    state: &mut ScrollViewState,
    scroll_position: &mut Mut<ScrollPosition>,
    computed: Option<&ComputedNode>,
    snapshot: &CaretScrollSnapshot,
    hold_active: bool,
) -> Vec2 {
    // TXT-29: the wrapper keeps its spawn shape, so a runtime
    // `max_lines` flip between single-line and multiline changes the
    // active axis here: reset the cross-axis offset (and old extents)
    // like Flutter rebuilding the Scrollable/Viewport.
    let desired_axis = if snapshot.multiline {
        ScrollAxis::Vertical
    } else {
        ScrollAxis::Horizontal
    };
    if state.axis != desired_axis {
        state.axis = desired_axis;
        state.axis_direction = if snapshot.multiline {
            AxisDirection::Down
        } else {
            AxisDirection::Right
        };
        let _ = state.jump_to(Vec2::ZERO);
        state.viewport_extent = Vec2::ZERO;
        state.content_extent = Vec2::ZERO;
    }
    if snapshot.multiline {
        if state.offset.x != 0.0 {
            let _ = state.jump_to(Vec2::new(0.0, state.offset.y));
        }
    } else if state.offset.y != 0.0 {
        let _ = state.jump_to(Vec2::new(state.offset.x, 0.0));
    }
    let glyph_height = snapshot.glyph.height_or(snapshot.line_height_dp);
    if snapshot.has_layout
        && let Some(computed) = computed
    {
        let inverse = sanitized_inverse(computed.inverse_scale_factor);
        if snapshot.multiline {
            let viewport_height = (computed.size().y * inverse).max(0.0);
            if viewport_height > 0.0 {
                let content_height =
                    snapshot.padding_top + snapshot.layout_height_dp + snapshot.padding_bottom;
                let mut viewport = state.viewport_extent;
                viewport.x = 0.0;
                viewport.y = viewport_height;
                let mut content = state.content_extent;
                content.x = 0.0;
                content.y = content_height;
                state.set_extents(viewport, content);
                // WP-27-1/TXT-04: an explicit macOS scroll hold stands
                // the caret reveal down until the signature changes.
                if snapshot.focused && !hold_active {
                    let caret_content_y = snapshot.padding_top + snapshot.glyph.line_top_dp;
                    let desired = minimal_scroll_offset_y(
                        state.offset.y,
                        caret_content_y,
                        glyph_height,
                        viewport_height,
                        content_height,
                        snapshot.scroll_padding_dp,
                    );
                    if (desired - state.offset.y).abs() > f32::EPSILON {
                        let _ = state.jump_to(Vec2::new(0.0, desired));
                    }
                }
            }
        } else {
            let viewport_width = (computed.size().x * inverse).max(0.0);
            if viewport_width > 0.0 {
                let content_width =
                    snapshot.padding_left + snapshot.layout_width_dp + snapshot.padding_right;
                let mut viewport = state.viewport_extent;
                viewport.x = viewport_width;
                viewport.y = 0.0;
                let mut content = state.content_extent;
                content.x = content_width;
                content.y = 0.0;
                state.set_extents(viewport, content);
                // WP-27-1/TXT-04: an explicit macOS scroll hold stands
                // the caret reveal down until the signature changes.
                if snapshot.focused && !hold_active {
                    let caret_content_x = snapshot.padding_left + snapshot.glyph.x_dp;
                    let desired = minimal_scroll_offset_x(
                        state.offset.x,
                        caret_content_x,
                        snapshot.caret_width_dp,
                        viewport_width,
                        content_width,
                        snapshot.scroll_padding_dp,
                    );
                    if (desired - state.offset.x).abs() > f32::EPSILON {
                        let _ = state.jump_to(Vec2::new(desired, 0.0));
                    }
                }
            }
        }
    }
    if (scroll_position.0.x - state.offset.x).abs() > f32::EPSILON
        || (scroll_position.0.y - state.offset.y).abs() > f32::EPSILON
    {
        scroll_position.0 = state.offset;
    }
    state.offset
}

/// Absolute caret insets in the stack for `snapshot` at
/// `scroll_offset`: `(left, right, top)`. An empty field insets to
/// where its text will start: from the right for right-aligned text (the
/// default in RTL), in the middle for centred text. Every other case
/// insets from the left at the caret glyph boundary minus the scroll
/// offset, and the top inset subtracts the vertical multiline scroll offset.
fn caret_insets(snapshot: &CaretScrollSnapshot, scroll_offset: Vec2) -> (Val, Val, Val) {
    // Flutter centres the iOS caret within the full line height
    // (`getLocalRectForCaret`, iOS branch): the prototype is taller
    // than the line by the bonus, so its top sits half the excess
    // above the line top.
    let glyph_height = snapshot.glyph.height_or(snapshot.line_height_dp);
    let centered_top = snapshot.glyph.line_top_dp + (glyph_height - snapshot.caret_height_dp) / 2.0;
    let top = Val::Px(snapshot.padding_top + centered_top - scroll_offset.y);
    if !snapshot.glyph.has_glyphs {
        match snapshot.justify {
            Justify::Right | Justify::End => {
                return (Val::Auto, Val::Px(snapshot.padding_right), top);
            }
            Justify::Center => {
                let center = f32::midpoint(
                    snapshot.padding_left,
                    snapshot.field_width_dp - snapshot.padding_right,
                );
                return (Val::Px(center), Val::Auto, top);
            }
            _ => {}
        }
    }
    (
        Val::Px(snapshot.padding_left + snapshot.glyph.x_dp - scroll_offset.x),
        Val::Auto,
        top,
    )
}

/// Stack padding recorded for `owner`, or all-zero when the field has
/// no stack (a value without a stack predates the stacking slot).
fn padding_for(
    paddings: &[(Entity, CupertinoTextFieldStackPadding)],
    owner: Entity,
) -> CupertinoTextFieldStackPadding {
    paddings
        .iter()
        .find(|(candidate, _)| *candidate == owner)
        .map_or(
            CupertinoTextFieldStackPadding {
                left: 0.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            },
            |(_, padding)| *padding,
        )
}

/// Builds the per-owner snapshot the caret/scroll pass works from:
/// caret glyph boundary and layout width from the value's
/// `TextLayoutInfo` (empty without glyphs), plus the state's caret
/// geometry and scroll padding.
#[allow(
    clippy::too_many_arguments,
    reason = "one snapshot per owner from the already-collected layout facts"
)]
fn build_snapshot(
    owner: Entity,
    state: &CupertinoTextFieldState,
    theme: &CupertinoThemeData,
    padding: CupertinoTextFieldStackPadding,
    layout: Option<&TextLayoutInfo>,
    block: Option<&ComputedTextBlock>,
    inverse_scale_factor: f32,
    fallback_line_height: f32,
    font_size_dp: f32,
    bounds_width_dp: f32,
) -> CaretScrollSnapshot {
    let no_glyphs = CaretGlyphPosition {
        x_dp: 0.0,
        line_top_dp: 0.0,
        line_height_dp: 0.0,
        has_glyphs: false,
    };
    let (
        glyph,
        selection_start,
        selection_end,
        layout_width_dp,
        layout_height_dp,
        has_layout,
        laid_line_height,
    ) = layout.map_or(
        (no_glyphs, no_glyphs, no_glyphs, 0.0, 0.0, false, None),
        |layout| {
            let inverse = sanitized_inverse(inverse_scale_factor);
            let total_display = state.grapheme_len() + grapheme_count(&state.preedit);
            // TXT-28: prefer the shaped line snapshot from
            // `ComputedTextBlock` (real line/empty-line metrics and
            // cluster-accurate x), falling back to the proportional
            // glyph mapping only when no shaped block exists
            // (headless fixtures before layout).
            let metrics = block.filter(|_| total_display > 0).and_then(|block| {
                let text = shaped_display_text(state);
                let metrics = TextLayoutMetrics::from_computed_text_block(block, &text)?;
                (metrics.grapheme_len() >= total_display).then(|| metrics.aligned_to(layout))
            });
            let position_for = |grapheme: usize, affinity: TextAffinity| {
                boundary_position_for(
                    grapheme,
                    affinity,
                    metrics.as_ref(),
                    total_display,
                    layout,
                    inverse_scale_factor,
                )
            };
            let caret = position_for(state.cursor, state.caret_affinity());
            let (start, end) =
                state
                    .selection_range()
                    .map_or((no_glyphs, no_glyphs), |(start, end)| {
                        (
                            position_for(start, TextAffinity::Downstream),
                            position_for(end, TextAffinity::Downstream),
                        )
                    });
            let laid_line_height =
                line_height_dp_for_value(state, block, layout, inverse_scale_factor);
            (
                caret,
                start,
                end,
                (layout.size.x * inverse).max(0.0),
                (layout.size.y * inverse).max(0.0),
                true,
                laid_line_height,
            )
        },
    );
    // Loupe bounds: the stack's computed width when known, else
    // the padded layout width (pre-layout hosts).
    let field_width_dp = if bounds_width_dp.is_finite() && bounds_width_dp > 0.0 {
        bounds_width_dp
    } else {
        padding.left + layout_width_dp + padding.right
    };
    let rtl = state.resolved_text_direction(theme.direction).is_rtl();
    CaretScrollSnapshot {
        owner,
        padding_left: padding.left,
        padding_right: padding.right,
        padding_top: padding.top,
        padding_bottom: padding.bottom,
        glyph,
        selection_start,
        selection_end,
        show_selection_handles: state.should_show_selection_handles(),
        // WP-23-11/CUP-08: the desktop form factor gates the
        // loupe off (Flutter's desktop magnifier builder is null).
        magnifier_enabled: state.magnifier_effectively_enabled(),
        font_size_dp,
        field_width_dp,
        layout_width_dp,
        layout_height_dp,
        has_layout,
        multiline: state.is_multi_line(),
        rtl,
        justify: text_justify(state.text_align, rtl),
        focused: state.focused,
        scroll_padding_dp: positive_or(state.scroll_padding_dp, 0.0),
        caret_width_dp: positive_or(state.cursor_width_dp, CARET_WIDTH_DP),
        caret_height_dp: {
            let line = laid_line_height.unwrap_or(fallback_line_height);
            state
                .cursor_height_dp
                .unwrap_or(line)
                .mul_add(1.0, CARET_HEIGHT_BONUS_DP)
        },
        line_height_dp: laid_line_height.unwrap_or(fallback_line_height),
        reserved_lines: reserved_line_count(state),
        expands: state.expands,
        max_lines: state.max_lines,
        signature: state.scroll_signature(),
    }
}

/// Positions carets absolutely in their stacks and keeps them visible.
///
/// For single-line fields this also keeps the caret inside the horizontal
/// scroll view (see the module docs).
///
/// It runs after [`super::text_field_sync::sync_text_field_visuals_system`]
/// and the caret-blink pass in the plugin chain, so focus flags and caret
/// geometry are already settled.
///
/// The pass owns only:
///
/// * the caret node's `left`/`right`/`top` insets,
/// * the stack's reserved `min_height`,
/// * the value scroll view's offset/extents,
/// * the selection handles' position/display/colour (WP-19-1/CUP-18,
///   `super::text_field_handles`),
/// * the magnifier loupe's position/display/opacity and its cloned content
///   offset (WP-21-3/CUP-17, `super::text_field_magnifier`).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive caret/scroll/handle/magnifier paint pass (WP-27-1 hold check added in phase 3)"
)]
pub(super) fn sync_text_field_caret_scroll_system(
    time: Option<Res<Time>>,
    motion: Option<Res<UiMotionConfig>>,
    theme: Res<CupertinoThemeData>,
    fields: Query<&CupertinoTextFieldState>,
    values: Query<(
        &CupertinoTextFieldValueText,
        Option<&TextLayoutInfo>,
        Option<&ComputedTextBlock>,
        Option<&ComputedNode>,
    )>,
    mut stacks: Query<
        (
            &CupertinoTextFieldStack,
            &CupertinoTextFieldStackPadding,
            &mut Node,
            Option<&ComputedNode>,
        ),
        (
            Without<CupertinoTextFieldCaret>,
            Without<CupertinoTextFieldSelectionHandle>,
            Without<CupertinoTextMagnifier>,
        ),
    >,
    mut scrolls: Query<
        (
            Entity,
            &CupertinoTextFieldScrollView,
            &mut ScrollViewState,
            &mut ScrollPosition,
            Option<&ComputedNode>,
            Option<&CupertinoTextFieldScrollHold>,
            &mut Node,
        ),
        (
            Without<CupertinoTextFieldStack>,
            Without<CupertinoTextFieldCaret>,
            Without<CupertinoTextFieldSelectionHandle>,
            Without<CupertinoTextMagnifier>,
            Without<CupertinoTextMagnifierContent>,
        ),
    >,
    mut carets: Query<
        (&CupertinoTextFieldCaret, &mut Node),
        (
            Without<CupertinoTextFieldStack>,
            Without<CupertinoTextFieldSelectionHandle>,
            Without<CupertinoTextMagnifier>,
        ),
    >,
    mut handles: Query<
        (
            &CupertinoTextFieldSelectionHandle,
            &mut Node,
            &mut UiTransform,
        ),
        (
            Without<CupertinoTextFieldStack>,
            Without<CupertinoTextFieldCaret>,
            Without<CupertinoTextMagnifier>,
        ),
    >,
    mut handle_parts: Query<&mut BackgroundColor, With<CupertinoTextFieldSelectionHandlePart>>,
    mut magnifiers: Query<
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
    mut magnifier_contents: Query<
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
    mut commands: Commands,
) {
    // Phase 1: snapshot per owner from the (read-only) value layout
    // plus the stack padding recorded at spawn.
    let font_size_dp = theme.scaled_style_size(&theme.text_theme.text);
    let fallback_line_height = font_size_dp * TEXT_FIELD_LINE_HEIGHT_FACTOR;
    let mut paddings: Vec<(Entity, CupertinoTextFieldStackPadding)> = Vec::new();
    let mut widths: Vec<(Entity, f32)> = Vec::new();
    for (stack, padding, _node, computed) in &stacks {
        paddings.push((stack.owner, *padding));
        if let Some(computed) = computed {
            let inverse = sanitized_inverse(computed.inverse_scale_factor);
            widths.push((stack.owner, (computed.size().x * inverse).max(0.0)));
        }
    }
    let mut snapshots: Vec<CaretScrollSnapshot> = Vec::new();
    for (marker, layout, block, computed) in &values {
        let Ok(state) = fields.get(marker.owner) else {
            continue;
        };
        let inverse = computed.map_or(1.0, |computed| computed.inverse_scale_factor);
        let padding = padding_for(&paddings, marker.owner);
        let bounds_width = widths
            .iter()
            .find(|(owner, _)| *owner == marker.owner)
            .map_or(0.0, |(_, width)| *width);
        snapshots.push(build_snapshot(
            marker.owner,
            state,
            &theme,
            padding,
            layout,
            block,
            inverse,
            fallback_line_height,
            font_size_dp,
            bounds_width,
        ));
    }
    let snapshot_for = |owner: Entity| snapshots.iter().find(|s| s.owner == owner).copied();

    // Phase 2: stack reserved heights (one+ lines even when empty).
    for (stack, _padding, mut node, _computed) in &mut stacks {
        let Some(snapshot) = snapshot_for(stack.owner) else {
            continue;
        };
        let expected = Val::Px(stack_reserved_height(&snapshot).max(0.0));
        if node.min_height != expected {
            node.min_height = expected;
        }
    }

    // Phase 3: internal value viewport offsets + extents.
    let mut scroll_offsets: Vec<(Entity, Vec2)> = Vec::new();
    for (
        scroll_entity,
        scroll_marker,
        mut state,
        mut scroll_position,
        computed,
        scroll_hold,
        mut node,
    ) in &mut scrolls
    {
        if let Some(snapshot) = snapshot_for(scroll_marker.owner) {
            // TXT-27/TXT-29: keep the spawn-shaped wrapper laid out
            // for the live single/multiline axis (auto basis growth
            // for regular multiline, zero-basis fill for `expands`,
            // max_lines cap and matching overflow/flex direction).
            let shape_matches = value_scroll_node_matches(
                &node,
                snapshot.multiline,
                snapshot.expands,
                snapshot.max_lines,
                snapshot.font_size_dp,
                snapshot.padding_top + snapshot.padding_bottom,
            );
            if !shape_matches {
                configure_value_scroll_node(
                    &mut node,
                    snapshot.multiline,
                    snapshot.expands,
                    snapshot.max_lines,
                    snapshot.font_size_dp,
                    snapshot.padding_top + snapshot.padding_bottom,
                );
            }
            // WP-27-1/TXT-04: an explicit macOS scroll hold stands
            // the reveal down while the signature is unchanged; the
            // first change retires it.
            let hold_active = match scroll_hold {
                Some(hold) if hold.signature == snapshot.signature => true,
                Some(_) => {
                    commands
                        .entity(scroll_entity)
                        .remove::<CupertinoTextFieldScrollHold>();
                    false
                }
                None => false,
            };
            let offset = update_scroll_view(
                &mut state,
                &mut scroll_position,
                computed,
                &snapshot,
                hold_active,
            );
            scroll_offsets.push((scroll_marker.owner, offset));
        }
    }

    // Phase 4: absolute caret insets in the stack.
    for (caret, mut node) in &mut carets {
        let Some(snapshot) = snapshot_for(caret.owner) else {
            continue;
        };
        let scroll_offset = scroll_offsets
            .iter()
            .find(|(owner, _)| *owner == caret.owner)
            .map_or(Vec2::ZERO, |(_, offset)| *offset);
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        // `caret_insets` covers the empty-RTL right-edge case (the
        // logical text start, where the placeholder is mirrored).
        let (expected_left, expected_right, expected_top) = caret_insets(&snapshot, scroll_offset);
        if node.left != expected_left {
            node.left = expected_left;
        }
        if node.right != expected_right {
            node.right = expected_right;
        }
        if node.top != expected_top {
            node.top = expected_top;
        }
        if node.bottom != Val::Auto {
            node.bottom = Val::Auto;
        }
        // Epsilon-guarded: the laid-out line height is derived
        // through float metrics that can jitter in the last bits
        // between frames, and an unconditional write would dirty
        // the node every idle frame.
        let expected_height = snapshot.caret_height_dp.max(0.0);
        let current_height = match node.height {
            Val::Px(px) => px,
            _ => f32::NEG_INFINITY,
        };
        if (current_height - expected_height).abs() > 0.01 {
            node.height = Val::Px(expected_height);
        }
    }

    // Phase 5: selection handles (WP-19-1/CUP-18).
    paint_selection_handles(
        &mut handles,
        &mut handle_parts,
        &snapshots,
        &scroll_offsets,
        theme.resolved_selection_handle_color(),
    );

    // Phase 6: text magnifier loupe (WP-21-3/CUP-17).
    let dt_secs = time.as_deref().map_or_default(Time::delta_secs);
    let reduced = crate::components::shared::reduced_motion(Some(&theme), motion.as_deref());
    paint_text_magnifiers(
        &mut magnifiers,
        &mut magnifier_contents,
        &fields,
        &snapshots,
        &scroll_offsets,
        dt_secs,
        reduced,
        theme.resolved_color(&CupertinoColors::LABEL),
    );
}

/// Paints the selection-handle parts and positions the handle
/// roots (phase 5 of [`sync_text_field_caret_scroll_system`],
/// WP-19-1/CUP-18).
///
/// The parts always carry the theme's resolved handle colour
/// (Flutter paints `selectionHandleColor`,
/// `text_selection.dart:124-126`); the roots show only for a live,
/// non-keyboard selection on a focused field and sit on their
/// endpoint's glyph boundary, minus the single-line scroll offset
/// like the caret.
#[allow(
    clippy::too_many_arguments,
    reason = "one paint pass over the handle queries and the per-owner snapshots"
)]
fn paint_selection_handles(
    handles: &mut Query<
        '_,
        '_,
        (
            &CupertinoTextFieldSelectionHandle,
            &mut Node,
            &mut UiTransform,
        ),
        (
            Without<CupertinoTextFieldStack>,
            Without<CupertinoTextFieldCaret>,
            Without<CupertinoTextMagnifier>,
        ),
    >,
    handle_parts: &mut Query<
        '_,
        '_,
        &mut BackgroundColor,
        With<CupertinoTextFieldSelectionHandlePart>,
    >,
    snapshots: &[CaretScrollSnapshot],
    scroll_offsets: &[(Entity, Vec2)],
    handle_color: Color,
) {
    for mut background in handle_parts.iter_mut() {
        if background.0 != handle_color {
            background.0 = handle_color;
        }
    }
    for (handle, mut node, mut transform) in handles.iter_mut() {
        let hide = |node: &mut Mut<'_, Node>| {
            if node.display != Display::None {
                node.display = Display::None;
            }
        };
        let snapshot = snapshots.iter().find(|s| s.owner == handle.owner).copied();
        let Some(snapshot) = snapshot else {
            hide(&mut node);
            continue;
        };
        let glyph = match handle.side {
            SelectionHandleSide::Start => snapshot.selection_start,
            SelectionHandleSide::End => snapshot.selection_end,
            _ => {
                hide(&mut node);
                continue;
            }
        };
        if !snapshot.show_selection_handles || !glyph.has_glyphs {
            hide(&mut node);
            continue;
        }
        let kind = CupertinoSelectionHandleKind::for_side(handle.side, snapshot.rtl);
        let (handle_w, handle_h) = cupertino_selection_handle_size(snapshot.line_height_dp);
        let scroll_offset = scroll_offsets
            .iter()
            .find(|(owner, _)| *owner == handle.owner)
            .map_or(Vec2::ZERO, |(_, offset)| *offset);
        // Endpoint point: bottom of the endpoint's line at its
        // glyph boundary (Flutter `boxes.bottom` endpoints,
        // `rendering/editable.dart:1745-1754`). The endpoint's own
        // shaped line height keeps empty/wrapped lines accurate.
        let glyph_height = glyph.height_or(snapshot.line_height_dp);
        let endpoint_x = snapshot.padding_left + glyph.x_dp - scroll_offset.x;
        let endpoint_y = snapshot.padding_top + glyph.line_top_dp + glyph_height - scroll_offset.y;
        let (left, top) = cupertino_selection_handle_insets(
            kind,
            (endpoint_x, endpoint_y),
            snapshot.line_height_dp,
        );
        if node.position_type != PositionType::Absolute {
            node.position_type = PositionType::Absolute;
        }
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        let expected_left = Val::Px(left);
        if node.left != expected_left {
            node.left = expected_left;
        }
        let expected_top = Val::Px(top);
        if node.top != expected_top {
            node.top = expected_top;
        }
        let expected_width = Val::Px(handle_w);
        if node.width != expected_width {
            node.width = expected_width;
        }
        let expected_height = Val::Px(handle_h);
        if node.height != expected_height {
            node.height = expected_height;
        }
        let rotation = handle_rotation(kind);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::super::text_field_stack::CupertinoTextFieldScrollView;
    use super::super::{
        CupertinoTextDirection, CupertinoTextField, CupertinoTextFieldCaret,
        CupertinoTextFieldPlaceholderText, CupertinoTextFieldState, CupertinoTextFieldValueText,
    };
    use super::geometry::caret_glyph_position;
    use super::*;
    use crate::components::text_inputs::test_support::find_one;
    use bevy::app::App;
    use bevy::asset::AssetId;
    use bevy::math::Rect;
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{GlyphAtlasInfo, LineBreak, PositionedGlyph, TextLayout};
    use bevy::ui::{ComputedNode, Node as UiNode, PositionType};
    use bevy::{ecs::hierarchy::ChildOf, input_focus::InputFocus};

    /// Synthetic glyphs: `count` glyph centres `step` px apart on one
    /// line (reversed for RTL), in a `count * step` by `line_height`
    /// layout box.
    fn synthetic_layout(
        count: usize,
        step: f32,
        line_height: f32,
        rtl: bool,
        lines: u32,
    ) -> TextLayoutInfo {
        let glyphs = (0..count)
            .map(|index| {
                let along = (super::super::u32_to_f32(u32::try_from(index).unwrap_or(u32::MAX))
                    + 0.5)
                    * step;
                let line = if lines > 1 {
                    u32::try_from(index / (count / usize::try_from(lines).unwrap_or(1)).max(1))
                        .unwrap_or(0)
                } else {
                    0
                };
                let x = if rtl {
                    super::super::u32_to_f32(u32::try_from(count).unwrap_or(u32::MAX))
                        .mul_add(step, -along)
                } else {
                    along
                };
                PositionedGlyph {
                    position: Vec2::new(x, line_height * 0.5),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, step, line_height),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: line,
                }
            })
            .collect();
        TextLayoutInfo {
            scale_factor: 1.0,
            glyphs,
            size: Vec2::new(
                super::super::u32_to_f32(u32::try_from(count).unwrap_or(u32::MAX)) * step,
                line_height * super::super::u32_to_f32(lines),
            ),
            ..TextLayoutInfo::default()
        }
    }

    #[test]
    fn minimal_scroll_reveals_caret_inflated_by_scroll_padding() {
        // Flutter `scrollPadding` is EdgeInsets.all(20.0)
        // (`cupertino/text_field.dart:290`); `showCaretOnScreen`
        // inflates the caret rect by it before revealing
        // (`widgets/editable_text.dart:4644-4690`).
        // Caret already inside (inflated) window: no move.
        assert_eq!(
            minimal_scroll_offset_x(0.0, 50.0, 2.0, 200.0, 400.0, 20.0),
            0.0
        );
        assert_eq!(
            minimal_scroll_offset_x(100.0, 150.0, 2.0, 200.0, 400.0, 20.0),
            100.0
        );
        // Past the right edge: reveal_end (250+2+20) - viewport = 72.
        assert_eq!(
            minimal_scroll_offset_x(0.0, 250.0, 2.0, 200.0, 400.0, 20.0),
            72.0
        );
        // Before the left edge: reveal_start (100-20) = 80.
        assert_eq!(
            minimal_scroll_offset_x(150.0, 100.0, 2.0, 200.0, 400.0, 20.0),
            80.0
        );
        // Clamped to the legal range at both ends.
        assert_eq!(
            minimal_scroll_offset_x(0.0, 390.0, 2.0, 200.0, 400.0, 20.0),
            200.0
        );
        assert_eq!(
            minimal_scroll_offset_x(80.0, 5.0, 2.0, 200.0, 400.0, 20.0),
            0.0
        );
        // Content fits the viewport: never scrolls.
        assert_eq!(
            minimal_scroll_offset_x(50.0, 90.0, 2.0, 200.0, 150.0, 20.0),
            0.0
        );
    }

    #[test]
    fn caret_glyph_position_endpoints_and_rtl_mirror() {
        // 11 glyphs, centres at 5, 15, ..., 105 in a 110-wide layout.
        let layout = synthetic_layout(11, 10.0, 20.0, false, 1);
        let mut state = CupertinoTextFieldState::with_value("hello world");
        state.cursor = 0;
        assert_eq!(caret_glyph_position(&state, &layout, 1.0).x_dp, 0.0);
        state.cursor = 6;
        assert_eq!(caret_glyph_position(&state, &layout, 1.0).x_dp, 60.0);
        state.cursor = 11;
        assert_eq!(caret_glyph_position(&state, &layout, 1.0).x_dp, 110.0);

        // RTL: logical start is the physical right edge.
        let rtl_layout = synthetic_layout(11, 10.0, 20.0, true, 1);
        state.cursor = 0;
        assert_eq!(caret_glyph_position(&state, &rtl_layout, 1.0).x_dp, 110.0);
        state.cursor = 11;
        assert_eq!(caret_glyph_position(&state, &rtl_layout, 1.0).x_dp, 0.0);

        // Empty value: no glyphs, zero position (caller mirrors RTL).
        let empty = CupertinoTextFieldState::new();
        let pos = caret_glyph_position(&empty, &layout, 1.0);
        assert!(!pos.has_glyphs);
        assert_eq!(pos.x_dp, 0.0);
    }

    fn wp5_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(crate::components::text_inputs::CupertinoTextInputsPlugin);
        app
    }

    /// C04 regression: an empty focused field parks the caret at the
    /// text start (the value slot's start inset), not after the
    /// placeholder text that used to share its flex row.
    #[test]
    fn empty_field_caret_sits_at_text_start_not_after_placeholder() {
        let mut app = wp5_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(UiNode::default()).id();
            CupertinoTextField::new()
                .placeholder("Type something long")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let caret = find_one::<CupertinoTextFieldCaret>(&mut app);
        let caret_node = app.world().get::<UiNode>(caret).unwrap().clone();
        assert_eq!(caret_node.position_type, PositionType::Absolute);
        // TEXT_FIELD_PADDING_DP = 7 (`EdgeInsets.all(7.0)` default),
        // less the 1dp hairline border inset at scale 1: the caret
        // is at the text start (effective inset 6), not behind the
        // placeholder, centred on the line (top = 6 − 1 bonus).
        assert_eq!(caret_node.left, Val::Px(6.0));
        assert_eq!(caret_node.top, Val::Px(5.0));

        // The placeholder is an absolute underlay on the same slot:
        // sibling of the caret under the stack, inset to all edges.
        let placeholder = find_one::<CupertinoTextFieldPlaceholderText>(&mut app);
        let placeholder_node = app.world().get::<UiNode>(placeholder).unwrap().clone();
        assert_eq!(placeholder_node.position_type, PositionType::Absolute);
        assert_eq!(placeholder_node.left, Val::Px(0.0));
        assert_eq!(placeholder_node.right, Val::Px(0.0));
        let caret_parent = app.world().get::<ChildOf>(caret).unwrap().parent();
        let placeholder_parent = app.world().get::<ChildOf>(placeholder).unwrap().parent();
        assert_eq!(caret_parent, placeholder_parent, "same stacked slot");

        // The (empty) value stays in flow so the slot keeps its
        // height; the placeholder paints over it.
        let value = find_one::<CupertinoTextFieldValueText>(&mut app);
        assert_eq!(
            app.world().get::<UiNode>(value).unwrap().display,
            Display::Flex
        );
    }

    /// C04/RTL: in an empty RTL field the logical text start is the
    /// slot's right edge, so the caret insets from the right padding
    /// instead of the left (Flutter mirrors the placeholder and the
    /// caret to the start edge, `cupertino/text_field.dart:1398-1411`).
    #[test]
    fn empty_rtl_field_caret_sits_at_right_text_start() {
        let mut app = wp5_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(UiNode::default()).id();
            CupertinoTextField::new()
                .placeholder("Type something long")
                .text_direction(CupertinoTextDirection::Rtl)
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let caret = find_one::<CupertinoTextFieldCaret>(&mut app);
        let caret_node = app.world().get::<UiNode>(caret).unwrap().clone();
        assert_eq!(caret_node.position_type, PositionType::Absolute);
        // Effective inset 6 (authored 7 less the 1dp border at
        // scale 1) on every side: the caret hugs the right inset
        // (the RTL text start), not the left edge.
        assert_eq!(caret_node.right, Val::Px(6.0));
        assert_eq!(caret_node.left, Val::Auto);
        assert_eq!(caret_node.top, Val::Px(5.0));
    }

    /// C05: a long single-line value does not wrap; the horizontal
    /// scroll offset follows the caret to the field end (with the
    /// `scrollPadding` reserve clamped by the legal range), and
    /// returning the caret home scrolls back to the start.
    #[test]
    fn single_line_long_value_scrolls_to_caret() {
        let mut app = wp5_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let long_value = "a".repeat(100);
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(UiNode::default()).id();
            CupertinoTextField::new()
                .value(long_value)
                .placeholder("ignored")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let value = find_one::<CupertinoTextFieldValueText>(&mut app);
        let scroll = find_one::<CupertinoTextFieldScrollView>(&mut app);
        assert_ne!(scroll, Entity::PLACEHOLDER, "single-line field scrolls");

        // Deterministic layout: 100 glyphs of 8 px in an 800x20 box,
        // value node 814x34 (plus 7 px insets), viewport 200x34.
        let layout = synthetic_layout(100, 8.0, 20.0, false, 1);
        let value_computed = ComputedNode {
            size: Vec2::new(814.0, 34.0),
            content_size: Vec2::new(800.0, 20.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        };
        app.world_mut()
            .entity_mut(value)
            .insert((layout, value_computed));
        app.world_mut().entity_mut(scroll).insert(ComputedNode {
            size: Vec2::new(200.0, 34.0),
            content_size: Vec2::new(200.0, 34.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let state = app.world().get::<ScrollViewState>(scroll).unwrap();
        // Content 812 (insets are the effective 6dp at scale 1),
        // viewport 200: max offset 612 (the inflated caret rect
        // would want more; the legal clamp wins, as in Flutter's
        // `ScrollPosition` range).
        assert_eq!(state.offset.x, 612.0);
        assert_eq!(state.content_extent.x, 812.0);
        assert_eq!(state.viewport_extent.x, 200.0);
        assert_eq!(
            app.world().get::<ScrollPosition>(scroll).unwrap().0.x,
            612.0
        );

        // Caret sits at the revealed end position in the slot:
        // start inset 6 + glyph end 800 - scroll 612 = 194.
        let caret = find_one::<CupertinoTextFieldCaret>(&mut app);
        assert_eq!(
            app.world().get::<UiNode>(caret).unwrap().left,
            Val::Px(194.0)
        );

        // No wrap on the single line.
        let text_layout = app.world().get::<TextLayout>(value).unwrap();
        assert_eq!(text_layout.linebreak, LineBreak::NoWrap);

        // Caret home: scroll returns to the start.
        app.world_mut()
            .get_mut::<CupertinoTextFieldState>(root)
            .unwrap()
            .move_cursor_home();
        app.update();
        assert_eq!(
            app.world().get::<ScrollViewState>(scroll).unwrap().offset.x,
            0.0
        );
        assert_eq!(app.world().get::<UiNode>(caret).unwrap().left, Val::Px(6.0));
    }

    /// WP-28-1/TXT-04 rest: multiline fields keep wrapping and now
    /// carry a vertical internal value viewport capped to `max_lines`
    /// (no horizontal scroll view).
    #[test]
    fn multiline_field_has_vertical_scroll_view_without_wrap_change() {
        let mut app = wp5_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(UiNode::default()).id();
            CupertinoTextField::new()
                .value("one two three four five six")
                .max_lines(Some(3))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();
        let scroll = find_one::<CupertinoTextFieldScrollView>(&mut app);
        let state = app.world().get::<ScrollViewState>(scroll).unwrap();
        assert_eq!(
            state.axis,
            ScrollAxis::Vertical,
            "multiline fields scroll vertically"
        );
        let scroll_node = app.world().get::<UiNode>(scroll).unwrap();
        assert!(
            scroll_node.max_height != Val::Auto,
            "viewport is capped to max_lines"
        );
        let binding = app
            .world()
            .get::<super::super::text_field_stack::CupertinoTextFieldScrollBinding>(root)
            .unwrap();
        assert_eq!(binding.scroll_view, scroll);
        let value = find_one::<CupertinoTextFieldValueText>(&mut app);
        assert_eq!(
            app.world().get::<TextLayout>(value).unwrap().linebreak,
            LineBreak::WordBoundary
        );
        // Stack reserves height for the effective insets (2*6 at
        // scale 1, the authored 2*7 less the border inset) + one
        // line (20.4 at the default 17pt body).
        let caret = find_one::<CupertinoTextFieldCaret>(&mut app);
        let stack = app.world().get::<ChildOf>(caret).unwrap().parent();
        let stack_node = app.world().get::<UiNode>(stack).unwrap().clone();
        assert_eq!(stack_node.min_height, Val::Px(12.0 + 20.4));
    }
}
