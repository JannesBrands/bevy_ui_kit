//! Cupertino backdrop-filter parameters (Flutter `BackdropFilter`
//! usage in `cupertino/dialog.dart`, `cupertino/nav_bar.dart` and
//! `cupertino/bottom_tab_bar.dart`).
//!
//! `bevy_ui` 0.20 cannot paint a backdrop filter (see
//! `bevy_ui_foundation::display::backdrop` for the verified
//! limitation), so this module owns the Cupertino-side half of the
//! contract: the exact sigma and saturation matrices Flutter
//! composes, and the pure helpers that fold each surface's own
//! enable conditions into a [`UiBackdropFilter`] spec stamped on
//! the surface entity at spawn.
//!
//! A host backdrop pass consumes the spec; without one the
//! translucent fill remains the documented fallback (no fake blur
//! is painted here).
//!
//! WP-31/CUPF-02, stated explicitly so no host mistakes a spec for
//! paint: **Bevy Ui 0.20 cannot paint backdrop blur.** The
//! [`UiBackdropFilter`] specs built here (and the Flutter
//! saturation matrices above) are host-consumed data only.
//!
//! A host that wants the blur must run its own backdrop pass over
//! the stamped specs; navigation bars, tab bars, and popup/dialog
//! surfaces in a plain `bevy_ui` app keep their translucent fill.

use bevy_ui_foundation::UiBackdropFilter;

use super::colors::CupertinoBrightness;

/// Saturation matrix composed under the popup blur in the light
/// appearance (`_lightSaturationMatrix`,
/// `cupertino/dialog.dart:600-627`).
pub const CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT: [f32; 20] = [
    1.74, -0.40, -0.17, 0.00, 0.00, -0.26, 1.60, -0.17, 0.00, 0.00, -0.26, -0.40, 1.83, 0.00, 0.00,
    0.00, 0.00, 0.00, 1.00, 0.00,
];

/// Saturation matrix composed under the popup blur in the dark
/// appearance (`_darkSaturationMatrix`,
/// `cupertino/dialog.dart:629-669`).
pub const CUPERTINO_POPUP_SATURATION_MATRIX_DARK: [f32; 20] = [
    1.39, -0.56, -0.11, 0.00, 0.30, -0.32, 1.14, -0.11, 0.00, 0.30, -0.32, -0.56, 1.59, 0.00, 0.30,
    0.00, 0.00, 0.00, 1.00, 0.00,
];

/// Default backdrop blur sigma of the popup surface in logical
/// pixels (Flutter `CupertinoPopupSurface.defaultBlurSigma` = 30.0,
/// `cupertino/dialog.dart:571`).
pub const CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP: f32 = 30.0;

/// Backdrop blur sigma of the navigation and tab bars in logical
/// pixels (`ImageFilter.blur(sigmaX: 10.0, sigmaY: 10.0)`,
/// `cupertino/nav_bar.dart:252-255`,
/// `cupertino/bottom_tab_bar.dart:198-203`).
pub const CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP: f32 = 10.0;

/// Builds the popup-surface backdrop specification for `brightness`
/// at `blur_sigma_dp`.
///
/// Mirrors `_buildFilter` (`cupertino/dialog.dart:684-710`): the
/// saturation colour filter (dark matrix in the dark appearance,
/// light matrix otherwise, `null` included) is composed *inside*
/// the blur, so a `0.0` sigma still paints the saturation half.
///
/// Vibrance is not gated here — Flutter's release behaviour always
/// paints it (`debugIsVibrancePainted` is asserted-on debug state).
#[must_use]
pub const fn cupertino_popup_backdrop_filter(
    brightness: Option<CupertinoBrightness>,
    blur_sigma_dp: f32,
) -> UiBackdropFilter {
    let matrix = match brightness {
        Some(CupertinoBrightness::Dark) => CUPERTINO_POPUP_SATURATION_MATRIX_DARK,
        _ => CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT,
    };
    UiBackdropFilter::new(blur_sigma_dp, matrix, true)
}

/// Builds the translucent-bar backdrop specification (navigation
/// bar / tab bar), folding Flutter's enable conditions.
///
/// Mirrors `_wrapWithBackground` (`cupertino/nav_bar.dart:252-255`)
/// and the tab bar's `opaque()` gate
/// (`cupertino/bottom_tab_bar.dart:139-143,198-203`): the blur
/// (sigma 10, no colour matrix) is enabled only while the surface
/// background is not fully opaque (`alpha < 1.0`) — and, for the
/// navigation bar, while `enableBackgroundFilterBlur` holds.
#[must_use]
pub const fn cupertino_bar_backdrop_filter(
    blur_enabled: bool,
    background_alpha: f32,
) -> UiBackdropFilter {
    UiBackdropFilter::new(
        CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP,
        bevy_ui_foundation::IDENTITY_COLOR_MATRIX,
        blur_enabled && background_alpha < 1.0,
    )
}

#[cfg(test)]
mod tests {
    use bevy::color::Alpha as _;

    use super::{
        CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP, CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
        CUPERTINO_POPUP_SATURATION_MATRIX_DARK, CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT,
        cupertino_bar_backdrop_filter, cupertino_popup_backdrop_filter,
    };
    use crate::foundations::colors::CupertinoBrightness;

    #[test]
    fn popup_matrices_match_flutter_dialog_dart() {
        // `cupertino/dialog.dart:600-627` (light) and `:629-669`
        // (dark), row-major 4x5 colour matrices.
        let light: [f32; 20] = [
            1.74, -0.40, -0.17, 0.0, 0.0, -0.26, 1.60, -0.17, 0.0, 0.0, -0.26, -0.40, 1.83, 0.0,
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ];
        let dark: [f32; 20] = [
            1.39, -0.56, -0.11, 0.0, 0.30, -0.32, 1.14, -0.11, 0.0, 0.30, -0.32, -0.56, 1.59, 0.0,
            0.30, 0.0, 0.0, 0.0, 1.0, 0.0,
        ];
        for (actual, expected) in CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT
            .iter()
            .zip(light.iter())
            .chain(
                CUPERTINO_POPUP_SATURATION_MATRIX_DARK
                    .iter()
                    .zip(dark.iter()),
            )
        {
            assert_eq!(actual.to_bits(), expected.to_bits());
        }
        assert_eq!(
            CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP.to_bits(),
            30.0f32.to_bits()
        );
        assert_eq!(
            CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP.to_bits(),
            10.0f32.to_bits()
        );
    }

    /// Bit-exact matrix comparison (the `float_cmp_const` lint
    /// rejects `assert_eq!` on constant float arrays).
    fn assert_matrix_bits(actual: [f32; 20], expected: [f32; 20]) {
        for (actual, expected) in actual.iter().zip(expected.iter()) {
            assert_eq!(actual.to_bits(), expected.to_bits());
        }
    }

    #[test]
    fn popup_filter_selects_matrix_by_brightness_and_keeps_saturation_at_zero_sigma() {
        let dark = cupertino_popup_backdrop_filter(
            Some(CupertinoBrightness::Dark),
            CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
        );
        assert_matrix_bits(dark.color_matrix, CUPERTINO_POPUP_SATURATION_MATRIX_DARK);
        assert_eq!(dark.sigma_dp.to_bits(), 30.0f32.to_bits());
        assert!(dark.paints());

        for brightness in [Some(CupertinoBrightness::Light), None] {
            let light = cupertino_popup_backdrop_filter(brightness, 0.0);
            assert_matrix_bits(light.color_matrix, CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT);
            assert_eq!(light.sigma_dp, 0.0);
            assert!(light.paints(), "sigma 0 still paints the saturation filter");
        }
    }

    #[test]
    fn bar_filter_folds_the_opacity_and_opt_in_gates() {
        // Translucent background + opt-in: blur paints.
        let active = cupertino_bar_backdrop_filter(true, 0.5);
        assert!(active.enabled && active.paints());
        assert_eq!(active.sigma_dp.to_bits(), 10.0f32.to_bits());
        assert_matrix_bits(
            active.color_matrix,
            bevy_ui_foundation::IDENTITY_COLOR_MATRIX,
        );

        // Fully opaque background: Flutter disables the filter.
        let opaque = cupertino_bar_backdrop_filter(true, 1.0);
        assert!(!opaque.enabled && !opaque.paints());

        // Opt-in off (`enableBackgroundFilterBlur == false`).
        let opted_out = cupertino_bar_backdrop_filter(false, 0.5);
        assert!(!opted_out.enabled && !opted_out.paints());

        // NaN alpha is not `< 1.0`, so the gate stays closed.
        assert!(!cupertino_bar_backdrop_filter(true, f32::NAN).enabled);

        // The alpha the gates read is the resolved colour's alpha.
        let resolved = bevy::color::Color::srgba_u8(0, 0, 0, 128);
        assert!(cupertino_bar_backdrop_filter(true, resolved.alpha()).enabled);
    }
}
