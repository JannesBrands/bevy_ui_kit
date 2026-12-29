//! Slider paint colours: scaffold-solved track/thumb fills and
//! the thumb shadows/border rim, split from `inner.rs` for the LOC
//! limit. Every part's nominal alpha is multiplied by the
//! disabled factor (Flutter's whole-widget `Opacity(0.5)`) and
//! re-solved against the scaffold so Bevy's linear blend lands on
//! Flutter's sRGB blend over the page.

use super::super::segmented_shared::{
    exact_against_backdrop_dynamic, solved_against_backdrop_dynamic,
};
use super::CupertinoSliderState;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use bevy::color::{Alpha as _, Color};
use bevy::math::Vec2;
use bevy::ui::{BoxShadow, Outline, Val};
use bevy_ui_foundation::flutter_box_shadow;

/// Nominal-alpha factor of the whole-slider disabled opacity
/// (`_kDisabledOpacity` 0.5, `slider.dart:20-21`): Flutter wraps a
/// disabled slider in `Opacity(0.5)`, halving every part's alpha.
const fn slider_paint_factor(state: &CupertinoSliderState) -> f32 {
    if state.disabled { 0.5 } else { 1.0 }
}

/// Paint colour of the inactive track: `systemFill` at its nominal
/// alpha times the disabled factor, re-solved against the scaffold
/// so Bevy's linear blend lands on Flutter's sRGB blend over the
/// page (`slider.dart:346,610-618`).
pub(super) fn slider_track_paint_color(state: &CupertinoSliderState) -> CupertinoDynamicColor {
    exact_against_backdrop_dynamic(
        &state.scaffold_color,
        &CupertinoColors::SYSTEM_FILL,
        slider_paint_factor(state),
    )
}

/// Paint colour of the active (filled) track, solved like
/// [`slider_track_paint_color`] (`slider.dart:303-306`: theme
/// primary by default — the exact solve applies while the colour
/// is theme-derived; an explicit host `activeColor` keeps its RGB
/// under the matched solve).
pub(super) fn slider_active_paint_color(state: &CupertinoSliderState) -> CupertinoDynamicColor {
    if state.active_color_from_theme {
        exact_against_backdrop_dynamic(
            &state.scaffold_color,
            &state.active_color,
            slider_paint_factor(state),
        )
    } else {
        solved_against_backdrop_dynamic(
            &state.scaffold_color,
            &state.active_color,
            slider_paint_factor(state),
        )
    }
}

/// Paint colour of the thumb fill, solved like
/// [`slider_track_paint_color`] (`thumb_painter.dart:67-68`); the
/// default white thumb takes the exact solve, an explicit host
/// colour the matched solve.
///
/// A thumb colour equal to the scaffold colour in a quadrant (the
/// default white thumb on the light scaffold) stays opaque there:
/// in Flutter's opacity layer the opaque thumb composite is white
/// over the layer's transparent backdrop and the layer blend over
/// the page is still white, while a translucent solve would show
/// the track beneath the thumb.
pub(super) fn slider_thumb_paint_color(state: &CupertinoSliderState) -> CupertinoDynamicColor {
    let exact = state.thumb_color == CupertinoColors::WHITE;
    let factor = slider_paint_factor(state);
    state
        .thumb_color
        .solved_against_backdrop(&state.scaffold_color, |fg, bg, _| {
            let nominal = (fg.alpha() * factor).clamp(0.0, 1.0);
            if fg.with_alpha(1.0) == bg.with_alpha(1.0) || nominal >= 1.0 {
                fg.with_alpha(1.0)
            } else if exact {
                bevy_ui_foundation::srgb_exact_color(fg, bg, nominal)
            } else {
                fg.with_alpha(bevy_ui_foundation::srgb_matched_alpha(fg, bg, nominal))
            }
        })
}

/// Thumb shadows (`thumb_painter.dart:20-24`: black at alphas
/// 38/41/26 with offsets/blurs below) and the 0.5 dp inflated
/// border rim (`thumb_painter.dart:13,67`: black at alpha 10),
/// each re-solved against the resolved scaffold colour at the
/// disabled factor.
pub(super) fn slider_thumb_shadow_paint(state: &CupertinoSliderState) -> (BoxShadow, Outline) {
    let factor = slider_paint_factor(state);
    // `flutter_box_shadow` itself re-solves a black shadow's alpha
    // for Bevy's linear blending, so the shadows carry the nominal
    // (disabled-halved) alpha into it; only the outline border —
    // a plain colour paint — is solved here.
    let nominal_black =
        |alpha_u8: u8| Color::srgba(0.0, 0.0, 0.0, f32::from(alpha_u8) / 255.0 * factor);
    let shadow = BoxShadow(vec![
        flutter_box_shadow(nominal_black(38), Vec2::new(0.0, 3.0), 8.0, 0.0),
        flutter_box_shadow(nominal_black(41), Vec2::new(0.0, 1.0), 1.0, 0.0),
        flutter_box_shadow(nominal_black(26), Vec2::new(0.0, 3.0), 1.0, 0.0),
    ]);
    let border_color = bevy_ui_foundation::srgb_exact_color(
        Color::srgba(0.0, 0.0, 0.0, 1.0),
        state.resolved_scaffold,
        10.0 / 255.0 * factor,
    );
    let border = Outline::new(Val::Px(0.5), Val::Px(0.5), border_color);
    (shadow, border)
}
