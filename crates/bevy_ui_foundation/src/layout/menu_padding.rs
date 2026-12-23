//! Density- and text-scale-aware menu row padding (Flutter `_scaledPadding`).
//!
//! Flutter's menu item button derives its horizontal padding in
//! `_MenuItemButtonState._scaledPadding` (`menu_anchor.dart:4196-4225`):
//! the theme's visual density contributes its `baseSizeAdjustment.dx`
//! (density × 4 dp, `theme_data.dart:3307-3314`) only when it is not
//! positive.
//!
//! A positive density is zeroed because `ButtonStyleButton` already widens
//! padding for it, and this helper must still be able to *shrink* padding
//! on compact desktop densities.
//!
//! The resulting one-, two-, and three-times geometries then interpolate
//! through [`scaled_padding_dp`] (the scalar form of
//! `ButtonStyleButton.scaledPadding`, `button_style_button.dart:294-306`)
//! keyed by the font-size ratio (the scaled 14 dp label size divided by
//! 14 dp, so for a 14 sp menu label the ratio is the text scale itself).

use crate::numeric::finite_or;

/// Flutter's menu view padding floor (`_kMenuViewPadding`,
/// `menu_anchor.dart:86`): menu row padding never drops below 8 dp.
pub const MENU_VIEW_PADDING_DP: f32 = 8.0;

/// Scalar form of `ButtonStyleButton.scaledPadding`
/// (`button_style_button.dart:294-306`).
///
/// A font-size ratio of at most 1 uses the 1x geometry, ratios below 2
/// lerp 1x→2x, ratios below 3 lerp 2x→3x, and anything at or above 3
/// uses the 3x geometry. A `NaN` ratio falls back to the 1x geometry so
/// a sanitised-away scale keeps the authored padding.
#[must_use]
pub const fn scaled_padding_dp(
    geometry_1x_dp: f32,
    geometry_2x_dp: f32,
    geometry_3x_dp: f32,
    font_size_ratio: f32,
) -> f32 {
    if font_size_ratio.is_nan() || font_size_ratio <= 1.0 {
        geometry_1x_dp
    } else if font_size_ratio < 2.0 {
        (geometry_2x_dp - geometry_1x_dp).mul_add(font_size_ratio - 1.0, geometry_1x_dp)
    } else if font_size_ratio < 3.0 {
        (geometry_3x_dp - geometry_2x_dp).mul_add(font_size_ratio - 2.0, geometry_2x_dp)
    } else {
        geometry_3x_dp
    }
}

/// Menu row padding per Flutter's `_scaledPadding`
/// (`menu_anchor.dart:4196-4225`), for a 14 sp label.
///
/// `density_horizontal` is Flutter's `VisualDensity.horizontal`; only a
/// negative value takes effect (`dx = density × 4` dp, zeroed when
/// positive), and both the 1x geometry (`base + dx`) and the 2x geometry
/// (`8 + dx`) are floored at [`MENU_VIEW_PADDING_DP`].
///
/// `text_scale` is the font-size ratio `scaledFontSize / 14` — for the
/// 14 sp menu label that is the effective text scale. Non-finite
/// densities and scales sanitise to the neutral case (density `0`, ratio
/// `1` in the `NaN` branch of [`scaled_padding_dp`], the 3x floor for
/// `+∞`).
#[must_use]
pub const fn scaled_menu_padding_dp(base_dp: f32, density_horizontal: f32, text_scale: f32) -> f32 {
    let density_dx = if density_horizontal.is_finite() && density_horizontal < 0.0 {
        density_horizontal * 4.0
    } else {
        0.0
    };
    let base = finite_or(base_dp, MENU_VIEW_PADDING_DP);
    let geometry_1x = (base + density_dx).max(MENU_VIEW_PADDING_DP);
    let geometry_2x = (MENU_VIEW_PADDING_DP + density_dx).max(MENU_VIEW_PADDING_DP);
    scaled_padding_dp(geometry_1x, geometry_2x, MENU_VIEW_PADDING_DP, text_scale)
}

#[cfg(test)]
mod tests {
    use super::{scaled_menu_padding_dp, scaled_padding_dp};

    #[test]
    fn scaled_padding_interpolates_like_button_style_button() {
        // `button_style_button.dart:294-306`: <=1 -> 1x, <2 lerp 1x->2x,
        // <3 lerp 2x->3x, >=3 -> 3x. Reference geometries are Flutter's
        // menu geometries at density 0 (12 / 8 / 8).
        assert_eq!(scaled_padding_dp(12.0, 8.0, 8.0, 0.8), 12.0);
        assert_eq!(scaled_padding_dp(12.0, 8.0, 8.0, 1.0), 12.0);
        assert_eq!(scaled_padding_dp(12.0, 8.0, 8.0, 1.5), 10.0);
        assert_eq!(scaled_padding_dp(12.0, 8.0, 8.0, 2.0), 8.0);
        assert_eq!(scaled_padding_dp(12.0, 8.0, 8.0, 2.5), 8.0);
        assert_eq!(scaled_padding_dp(12.0, 8.0, 8.0, 3.0), 8.0);
        // Distinct 2x/3x geometries exercise the second lerp leg.
        assert_eq!(scaled_padding_dp(20.0, 12.0, 4.0, 2.5), 8.0);
        assert_eq!(scaled_padding_dp(20.0, 12.0, 4.0, 1.25), 18.0);
    }

    #[test]
    fn scaled_menu_padding_at_neutral_and_large_scales() {
        // Density 0: 1x geometry is the authored 12 dp label spacing
        // (`_kLabelItemDefaultSpacing`, `menu_anchor.dart:63`).
        for (scale, expected) in [(0.8, 12.0), (1.0, 12.0), (1.5, 10.0), (2.5, 8.0)] {
            assert_eq!(
                scaled_menu_padding_dp(12.0, 0.0, scale),
                expected,
                "scale {scale}"
            );
        }
        // The 16 dp dropdown start padding follows the same legs.
        assert_eq!(scaled_menu_padding_dp(16.0, 0.0, 1.0), 16.0);
        assert_eq!(scaled_menu_padding_dp(16.0, 0.0, 1.5), 12.0);
    }

    #[test]
    fn scaled_menu_padding_applies_negative_density_with_floor() {
        // `baseSizeAdjustment.dx = density * 4` (`theme_data.dart:3307`):
        // density -1 lowers the 12 dp base to the 8 dp floor, density -2
        // (Flutter compact) would go below it and is floored.
        assert_eq!(scaled_menu_padding_dp(12.0, -1.0, 1.0), 8.0);
        assert_eq!(scaled_menu_padding_dp(12.0, -2.0, 1.0), 8.0);
        assert_eq!(scaled_menu_padding_dp(12.0, -1.0, 0.8), 8.0);
        // A wider base keeps the density-shifted remainder at scale 1
        // and lerps from there towards the floor at larger scales.
        assert_eq!(scaled_menu_padding_dp(16.0, -1.0, 1.0), 12.0);
        assert_eq!(scaled_menu_padding_dp(16.0, -1.0, 1.5), 10.0);
    }

    #[test]
    fn scaled_menu_padding_ignores_positive_density() {
        // `_scaledPadding` zeroes a positive horizontal density because
        // `ButtonStyleButton` already handles the widening
        // (`menu_anchor.dart:4202-4207`).
        assert_eq!(scaled_menu_padding_dp(12.0, 1.0, 1.0), 12.0);
        assert_eq!(scaled_menu_padding_dp(12.0, 2.0, 1.5), 10.0);
    }

    #[test]
    fn scaled_menu_padding_sanitises_non_finite_inputs() {
        assert_eq!(scaled_menu_padding_dp(12.0, f32::NAN, 1.0), 12.0);
        assert_eq!(scaled_menu_padding_dp(12.0, f32::INFINITY, 1.0), 12.0);
        assert_eq!(scaled_menu_padding_dp(12.0, 0.0, f32::NAN), 12.0);
        assert_eq!(scaled_menu_padding_dp(12.0, 0.0, f32::INFINITY), 8.0);
        assert_eq!(scaled_menu_padding_dp(f32::NAN, 0.0, 1.0), 8.0);
        // A base below the view padding floors at 8 dp (`max(8, ...)`).
        assert_eq!(scaled_menu_padding_dp(4.0, 0.0, 1.0), 8.0);
    }
}
