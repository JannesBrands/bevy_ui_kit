//! Outlined notch and label spawn for [`super::Md3TextField`]
//! (split from `mod.rs` for the line limit; issue #20 placement).
//!
//! Outlined labelled fields always spawn the absolute label and the
//! three notch segments; `super::super::outlined_sync` then drives
//! both from the shared geometry as the label progress changes.

use bevy::color::Color;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::picking::Pickable;
use bevy::text::{FontSize, LetterSpacing, LineHeight, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{
    BorderColor, BorderRadius, Node, Overflow, PositionType, UiRect, UiTransform, Val, Val2,
};

use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::theme::{ThemeBorderTopTransparent, ThemeTextColor};

use super::super::markers::{
    Md3TextFieldLabelText, Md3TextFieldNotchCorner, Md3TextFieldNotchSegment,
};
use super::super::motion::{
    LABEL_LINE_HEIGHT_FACTOR, LABEL_ROW_HEIGHT_DP, VALUE_ROW_HEIGHT_DP, label_is_floating,
};
use super::super::outlined_sync::{
    CornerPiecePaint, corner_piece_paint, outlined_label_geometry, px_of,
};
use super::super::text_state::Md3TextFieldState;

/// Spawn inputs for the outlined notch and the floating label.
pub(super) struct Inputs<'a> {
    /// Spawn-time field state (the floating-label snapshot).
    pub(super) state: &'a Md3TextFieldState,
    /// Whether the input decoration is enabled.
    pub(super) decoration: bool,
    /// Whether the resolved border is an outline.
    pub(super) outlined: bool,
    /// Border colour used for the notch while disabled.
    pub(super) disabled_border: Color,
    /// Decorated-container padding (the shared notch/label inset).
    pub(super) shell_padding: UiRect,
    /// Container padding before a prefix icon replaced its side: the
    /// floated label returns to this start edge.
    pub(super) base_padding: UiRect,
    /// Resolved spawn border width in logical pixels.
    pub(super) border_width: f32,
    /// Resolved spawn border colour role (the notch token); `None`
    /// while disabled, when the notch uses `disabled_border` unbound.
    pub(super) border_token: Option<SemanticToken>,
    /// Resolved container corner radii (the corner pieces' outer radii).
    pub(super) border_radius: BorderRadius,
    /// Resolved shell minimum height (the inline label centre basis).
    pub(super) shell_min_height: Val,
    /// Colour scheme for the notch segments.
    pub(super) scheme: &'a Md3ColorScheme,
    /// Label text; when empty, neither notch nor label spawns.
    pub(super) label: &'a str,
    /// Resolved (themed) label font size in logical pixels.
    pub(super) label_font_size: f32,
    /// Resolved label colour.
    pub(super) label_color: Color,
    /// Spawn-time vertical travel offset of the label (filled fields).
    pub(super) label_offset: f32,
    /// Flutter's `inputGap` past the container padding for the
    /// in-flow (filled) label (`input_decorator.dart:1513-1519,
    /// 2636-2640`), signed for direction in `spawn_label`. Unused by
    /// the absolute outlined label, whose geometry carries the inset.
    pub(super) input_gap: f32,
    /// Effective text scale.
    pub(super) text_scale: f32,
    /// Theme token bound to the label when no themed colour wins;
    /// `None` while disabled.
    pub(super) label_token: Option<SemanticToken>,
    /// Themed label colour, when the input theme supplies one.
    pub(super) themed_label: Option<Color>,
    /// Whether the theme direction is right-to-left.
    pub(super) rtl: bool,
}

/// Spawns the outlined top-border notch and the label below `child`
/// (WP-4/T1, issue #20; extracted from `Md3TextField::spawn`).
pub(super) fn spawn_notch_and_label(child: &mut ChildSpawnerCommands<'_>, spawn: &Inputs<'_>) {
    // Outlined labelled fields always spawn the absolute label and the
    // notch (inline or floated); the runtime sync moves them between
    // the two positions, so every state keeps the same 56 dp shell.
    let outlined_labelled = spawn.decoration && spawn.outlined && !spawn.label.is_empty();
    let geometry = outlined_labelled.then(|| {
        let progress = if label_is_floating(spawn.state) {
            1.0
        } else {
            0.0
        };
        let pad_start = px_of(if spawn.rtl {
            spawn.shell_padding.right
        } else {
            spawn.shell_padding.left
        });
        let base_pad_start = px_of(if spawn.rtl {
            spawn.base_padding.right
        } else {
            spawn.base_padding.left
        });
        let full_gap = spawn
            .label_font_size
            .mul_add(crate::usize_to_f32(spawn.label.chars().count()) * 0.6, 8.0);
        // The outlined label box is its line box: height and line
        // height both equal the (animated) font size, so centring the
        // box centres the text line (see `spawn_label`).
        outlined_label_geometry(
            progress,
            pad_start,
            base_pad_start,
            spawn.border_width,
            spawn.label_font_size,
            spawn_shell_height(spawn),
            full_gap,
        )
    });
    if geometry.is_some() {
        // The container's theme border binding follows the token on
        // all sides; the marker holds its top transparent for the
        // notch pieces (see `ThemeBorderTopTransparent`).
        let container = child.target_entity();
        child
            .commands()
            .entity(container)
            .insert(ThemeBorderTopTransparent);
    }
    if let Some(geometry) = &geometry {
        spawn_notch(child, spawn, geometry);
    }
    spawn_label(child, spawn, geometry.as_ref());
}

/// Spawn-time shell height: the resolved minimum, else the content sum
/// (padding + one value line, border inside) an absolute label leaves
/// behind.
fn spawn_shell_height(spawn: &Inputs<'_>) -> f32 {
    match spawn.shell_min_height {
        Val::Px(px) if px > 0.0 => px,
        _ => VALUE_ROW_HEIGHT_DP.mul_add(
            spawn.text_scale,
            px_of(spawn.shell_padding.top) + px_of(spawn.shell_padding.bottom),
        ),
    }
}

/// Absolute left/right offsets of the three notch pieces (start,
/// gap, end) in padding-box coordinates, mirrored for RTL.
fn notch_offsets(
    rtl: bool,
    bw: f32,
    geometry: &super::super::outlined_sync::OutlinedLabelGeometry,
) -> (Val, Val, Val, Val, Val, Val) {
    let gap_end = geometry.gap_start + geometry.gap_width;
    let neg_bw = Val::Px(-bw);
    if rtl {
        (
            Val::Auto,
            neg_bw,
            Val::Auto,
            Val::Px(geometry.gap_start),
            neg_bw,
            Val::Px(gap_end),
        )
    } else {
        (
            neg_bw,
            Val::Auto,
            Val::Px(geometry.gap_start),
            Val::Auto,
            Val::Px(gap_end),
            neg_bw,
        )
    }
}

/// Spawns the three top-border notch pieces (start wrapper + corner,
/// gap, end wrapper + corner) as absolute children over the
/// container's border box.
///
/// Geometry offsets are padding-box coordinates; pieces reach past
/// the padding box by the border width (`-bw`) to the outer edges.
/// The start piece anchors at the start outer edge with width
/// `gap_start + bw`; the end piece anchors at both its gap edge and
/// the end outer edge, so it stretches to the outer edge at any
/// container width.
///
/// Each outer piece is a clip wrapper holding one inner corner node
/// sized at least twice the container radius, so Bevy's radius clamp
/// cannot shrink the arc (see [`Md3TextFieldNotchCorner`]).
///
/// The inner node carries its own top + side border widths and the
/// container's radius on its physical top corner, but paints only its
/// top colour: the container (top colour transparent, full widths)
/// paints the below-diagonal half of the same uniform arc band, so the
/// side border is never drawn twice.
///
/// Spawn and the sync share [`corner_piece_paint`]; the sync
/// (`outlined_sync`) owns the pieces from here.
fn spawn_notch(
    child: &mut ChildSpawnerCommands<'_>,
    spawn: &Inputs<'_>,
    geometry: &super::super::outlined_sync::OutlinedLabelGeometry,
) {
    let segment_color = spawn
        .border_token
        .map_or(spawn.disabled_border, |token| spawn.scheme.color(token));
    let bw = spawn.border_width;
    let top_color = BorderColor {
        left: Color::NONE,
        top: segment_color,
        right: Color::NONE,
        bottom: Color::NONE,
    };
    let neg_bw = Val::Px(-bw);
    let (start_left, start_right, gap_left, gap_right, end_left, end_right) =
        notch_offsets(spawn.rtl, bw, geometry);
    // Physical corners: the start piece sits at the inline-start top
    // corner, the end piece at the inline-end top corner. Spawn has
    // no layout yet, so the style radius stands in for the resolved
    // radius the sync derives after the first layout.
    let start_paint = corner_piece_paint(
        start_left,
        start_right,
        Val::Px(geometry.gap_start + bw),
        !spawn.rtl,
        spawn.border_radius,
        bw,
    );
    spawn_corner(child, &start_paint, top_color, bw);
    child.spawn((
        Md3TextFieldNotchSegment,
        Node {
            position_type: PositionType::Absolute,
            left: gap_left,
            right: gap_right,
            top: neg_bw,
            width: Val::Px(geometry.gap_width),
            height: Val::Px(bw),
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    let end_paint = corner_piece_paint(
        end_left,
        end_right,
        Val::Auto,
        spawn.rtl,
        spawn.border_radius,
        bw,
    );
    spawn_corner(child, &end_paint, top_color, bw);
}

/// Spawns one outer notch segment: the clip wrapper over the visible
/// extent up to the gap, with its inner corner node anchored to the
/// outer corner.
fn spawn_corner(
    child: &mut ChildSpawnerCommands<'_>,
    paint: &CornerPiecePaint,
    top_color: BorderColor,
    bw: f32,
) {
    let mut wrapper = child.spawn((
        Md3TextFieldNotchSegment,
        Node {
            position_type: PositionType::Absolute,
            left: paint.wrapper_left,
            right: paint.wrapper_right,
            top: Val::Px(-bw),
            width: paint.wrapper_width,
            height: paint.wrapper_height,
            overflow: Overflow::clip(),
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    wrapper.with_children(|inner| {
        inner.spawn((
            Md3TextFieldNotchCorner,
            Node {
                position_type: PositionType::Absolute,
                left: paint.inner_left,
                right: paint.inner_right,
                top: Val::Px(0.0),
                width: paint.inner_width,
                // The width keeps the radius from being clamped; the
                // straight line still has to reach the gap.
                min_width: Val::Percent(100.0),
                height: paint.inner_height,
                border: paint.inner_border,
                border_radius: paint.inner_radius,
                ..Node::default()
            },
            top_color,
            Pickable::IGNORE,
        ));
    });
}

/// Spawn-time label node height: the font size for outlined fields
/// (the box is the line box), the fixed label row for filled fields
/// (Flutter's `floatingLabelHeight` row).
fn node_height(spawn: &Inputs<'_>, outlined: bool) -> f32 {
    if outlined {
        spawn.label_font_size
    } else {
        LABEL_ROW_HEIGHT_DP * spawn.text_scale
    }
}

/// Spawns the label node (absolute for outlined fields, in-flow else).
fn spawn_label(
    child: &mut ChildSpawnerCommands<'_>,
    spawn: &Inputs<'_>,
    geometry: Option<&super::super::outlined_sync::OutlinedLabelGeometry>,
) {
    if !spawn.decoration || spawn.label.is_empty() {
        return;
    }
    let (position_type, top, left, right, translation) = geometry.map_or_else(
        || {
            (
                PositionType::Relative,
                Val::Auto,
                Val::Auto,
                Val::Auto,
                Val2::px(
                    if spawn.rtl {
                        -spawn.input_gap
                    } else {
                        spawn.input_gap
                    },
                    spawn.label_offset,
                ),
            )
        },
        |geometry| {
            (
                PositionType::Absolute,
                Val::Px(geometry.top),
                if spawn.rtl {
                    Val::Auto
                } else {
                    Val::Px(geometry.start)
                },
                if spawn.rtl {
                    Val::Px(geometry.start)
                } else {
                    Val::Auto
                },
                Val2::px(0.0, 0.0),
            )
        },
    );
    let label_entity = child
        .spawn((
            Md3TextFieldLabelText,
            // Decorative floating label: never take the hit from the
            // field shell (same pattern as `spawn_text` labels).
            Pickable::IGNORE,
            Text::new(spawn.label.to_owned()),
            TextFont {
                font_size: FontSize::Px(spawn.label_font_size),
                ..TextFont::default()
            },
            TextColor(spawn.label_color),
            // Filled fields keep a layout row of a fixed height, so
            // value and helper stay on Flutter's raster independently
            // of Bevy's font line metrics. Outlined fields instead
            // size the box to the text line itself — height and line
            // height both equal the font size — so centring the box
            // on the border or the shell centres the real line box;
            // the sync re-derives both from the animated font size.
            Node {
                height: Val::Px(node_height(spawn, geometry.is_some())),
                position_type,
                top,
                left,
                right,
                ..Node::default()
            },
            UiTransform::from_translation(translation),
        ))
        .id();
    let line_height = if geometry.is_some() {
        LineHeight::Px(spawn.label_font_size)
    } else {
        LineHeight::RelativeToFont(LABEL_LINE_HEIGHT_FACTOR)
    };
    child.commands().entity(label_entity).insert(line_height);
    // The label style is `bodyLarge` (16 sp, tracking 0.5 sp,
    // `typography.dart:2109`); Flutter lays the label out at that
    // tracking and scales the whole box when floated, so the
    // effective spacing scales with the animated font size
    // (`0.5 * font_size / 16`, driven per frame by the animation
    // system from this spawn value).
    child
        .commands()
        .entity(label_entity)
        .insert(LetterSpacing::Px(
            super::super::motion::label_letter_spacing(spawn.label_font_size),
        ));
    if spawn.themed_label.is_none()
        && let Some(token) = spawn.label_token
    {
        child
            .commands()
            .entity(label_entity)
            .insert(ThemeTextColor::new(token));
    }
}
