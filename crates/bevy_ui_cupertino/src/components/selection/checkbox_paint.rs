//! Cupertino checkbox painting split out of `checkbox.rs` for the
//! 1000-line LOC limit: the binary paint table, the indicator/stroke
//! paint pass, and the check/dash stroke placements (CUP-01).

use super::checkbox::{
    CHECKBOX_DEFAULT_BORDER_COLOR, CHECKBOX_DEFAULT_CHECK_COLOR, CHECKBOX_DISABLED_BORDER_COLOR,
    CHECKBOX_DISABLED_CHECK_COLOR, CHECKBOX_SIZE_DP, CHECKBOX_STROKE_DP, CupertinoCheckboxState,
};
use super::shared::{CupertinoControlPart, PartVisuals, blend_over_dynamic};
use crate::foundations::colors::{CupertinoDynamicColor, alpha_blend_color};
use bevy::color::Color;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Query;
use bevy::ui::{BorderRadius, Display, UiRect, Val};

/// Placements `(left, top, width, angle_radians)` of the three mark
/// strokes inside the 14 dp box, in box coordinates.
///
/// Flutter strokes one path for the check — `start (0.22w, 0.54w)` →
/// `mid (0.40w, 0.75w)` → `end (0.78w, 0.25w)` as two subpaths
/// (`_drawCheck`, `checkbox.dart:606-618`) — and one line for the
/// dash, `(0.25w, 0.5w)` → `(0.75w, 0.5w)` (`_drawDash`,
/// `checkbox.dart:622-628`), both at stroke width 2 with round caps.
/// Each placement is the rotated-rectangle capsule covering one
/// segment including its round caps (the segment length plus one
/// stroke radius at each end), returned as
/// `[short leg, long leg, dash]`.
pub(super) fn checkbox_stroke_placements() -> [(f32, f32, f32, f32); 3] {
    let w = CHECKBOX_SIZE_DP;
    let capsule = |from: (f32, f32), to: (f32, f32)| {
        let dir = (to.0 - from.0, to.1 - from.1);
        let len = dir.0.hypot(dir.1);
        let unit = (dir.0 / len, dir.1 / len);
        let width = len + CHECKBOX_STROKE_DP;
        let centre = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
        (
            width.mul_add(-0.5, centre.0),
            CHECKBOX_STROKE_DP.mul_add(-0.5, centre.1),
            width,
            unit.1.atan2(unit.0),
        )
    };
    let start = (w * 0.22, w * 0.54);
    let mid = (w * 0.40, w * 0.75);
    let end = (w * 0.78, w * 0.25);
    [
        capsule(start, mid),
        capsule(mid, end),
        capsule((w * 0.25, w * 0.5), (w * 0.75, w * 0.5)),
    ]
}
/// Binary paint table of a checkbox (`_CheckboxPainter.paint`,
/// `checkbox.dart:604-643`).
///
/// The box paints from the *value* alone — no fill tween (the retained
/// `progress` curve is timer-only) — with the state/appearance colour
/// tables:
///
/// * fill: disabled → white at 50 %, selected → `active_color`,
///   unchecked → `fill_color`;
/// * border: an explicit `side_color` while unchecked, else
///   transparent while selected-and-enabled, the disabled border
///   while disabled, else the default 209-grey border;
/// * glyph: transparent while unchecked, the disabled check colour
///   while selected-and-disabled (unless `check_color` was set
///   explicitly — the sentinel default detects that), else
///   `check_color`.
///
/// A held pointer blends the pressed overlay over the fill.
pub(super) fn checkbox_paint(
    state: &CupertinoCheckboxState,
) -> (
    CupertinoDynamicColor,
    CupertinoDynamicColor,
    f32,
    CupertinoDynamicColor,
) {
    let selected = state.value != Some(false);
    let mut fill = state.fill_color_for_states(state.widget_states());
    if state.pressed_overlay_active() {
        fill = blend_over_dynamic(state.pressed_overlay_color, fill);
    }
    let (border, border_width) = if !selected && let Some(side) = state.side_color {
        (side, state.side_width)
    } else if selected && !state.disabled {
        (CupertinoDynamicColor::new(Color::NONE), 0.0)
    } else if state.disabled {
        (CHECKBOX_DISABLED_BORDER_COLOR, state.side_width)
    } else {
        (CHECKBOX_DEFAULT_BORDER_COLOR, state.side_width)
    };
    let glyph = if !selected {
        CupertinoDynamicColor::new(Color::NONE)
    } else if state.disabled && state.check_color == CHECKBOX_DEFAULT_CHECK_COLOR {
        CHECKBOX_DISABLED_CHECK_COLOR
    } else {
        state.check_color
    };
    // Solve the mark opaque against fill-over-surface: Flutter
    // strokes one path, so a translucent mark (the disabled check)
    // has one even tone, while the kit's two leg capsules overlap
    // at the joint and would double-blend darker there (measured:
    // legs (224,224,224) against a (197,197,197) joint and Flutter's
    // uniform (191,191,191) for the disabled checked box). The
    // opaque result paints identically over the assumed scaffold.
    let glyph = glyph_over_fill(glyph, fill, state.surface_color);
    (fill, border, border_width, glyph)
}

/// Returns `glyph` alpha-blended over `fill` over `surface` per
/// appearance variant, as an opaque colour (the blend's own alpha
/// accumulation ends at 1.0 over the opaque surface composite).
fn glyph_over_fill(
    glyph: CupertinoDynamicColor,
    fill: CupertinoDynamicColor,
    surface: CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    let solve = |fg: Color, fill: Color, surface: Color| {
        alpha_blend_color(fg, alpha_blend_color(fill, surface))
    };
    CupertinoDynamicColor {
        color: solve(glyph.color, fill.color, surface.color),
        dark_color: solve(glyph.dark_color, fill.dark_color, surface.dark_color),
        high_contrast_color: solve(
            glyph.high_contrast_color,
            fill.high_contrast_color,
            surface.high_contrast_color,
        ),
        dark_high_contrast_color: solve(
            glyph.dark_high_contrast_color,
            fill.dark_high_contrast_color,
            surface.dark_high_contrast_color,
        ),
        elevated_color: solve(
            glyph.elevated_color,
            fill.elevated_color,
            surface.elevated_color,
        ),
        dark_elevated_color: solve(
            glyph.dark_elevated_color,
            fill.dark_elevated_color,
            surface.dark_elevated_color,
        ),
        high_contrast_elevated_color: solve(
            glyph.high_contrast_elevated_color,
            fill.high_contrast_elevated_color,
            surface.high_contrast_elevated_color,
        ),
        dark_high_contrast_elevated_color: solve(
            glyph.dark_high_contrast_elevated_color,
            fill.dark_high_contrast_elevated_color,
            surface.dark_high_contrast_elevated_color,
        ),
    }
}

/// Paints a checkbox indicator and glyph from its state.
pub(super) fn paint_checkbox(
    children: &Children,
    state: &CupertinoCheckboxState,
    parts: &mut Query<PartVisuals<'_>>,
) {
    // Binary paint (see `checkbox_paint`): value + pressed state only.
    let (fill, border_color, border_width, glyph_color) = checkbox_paint(state);
    for child in children.iter().copied() {
        let Ok((part, node, _, _, background, border, _text, _, _text_color, _)) =
            parts.get_mut(child)
        else {
            continue;
        };
        match *part {
            CupertinoControlPart::CheckboxIndicator => {
                if let Some(mut background) = background {
                    background.0 = fill;
                }
                if let Some(mut border) = border {
                    border.0 = border_color;
                }
                if let Some(mut node) = node {
                    node.border = UiRect::all(Val::Px(border_width));
                    node.border_radius = BorderRadius::all(Val::Px(state.shape_radius.max(0.0)));
                }
            }
            CupertinoControlPart::CheckboxCheckShort | CupertinoControlPart::CheckboxCheckLong => {
                if let Some(mut node) = node {
                    node.display = if state.value == Some(true) {
                        Display::Flex
                    } else {
                        Display::None
                    };
                }
                if let Some(mut background) = background {
                    background.0 = glyph_color;
                }
            }
            CupertinoControlPart::CheckboxDash => {
                if let Some(mut node) = node {
                    node.display = if state.value.is_none() {
                        Display::Flex
                    } else {
                        Display::None
                    };
                }
                if let Some(mut background) = background {
                    background.0 = glyph_color;
                }
            }
            _ => {}
        }
    }
}
