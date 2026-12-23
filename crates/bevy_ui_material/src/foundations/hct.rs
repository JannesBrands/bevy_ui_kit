//! `HCT` color space: `CAM16` hue/chroma paired with `CIELAB` tone.
//!
//! The `CAM16` appearance model, `HCT` solver, gamut mapping, and `sRGB` /
//! `XYZ` / `Lab` conversions are delegated to the `material-colors` crate
//! (its `Hct`, `TonalPalette`, contrast, and color modules), which is an
//! `f64` port of upstream `material_color_utilities`. Its `quantize`
//! feature stays off; only the solver is used.
//!
//! This module is an adapter: the repository types keep their `f32` fields
//! and store the *requested* (raw) chroma, whereas
//! `material_colors::Hct::from` gamut-maps on construction, so resolution to
//! `sRGB` happens on demand in [`HctColor::to_color`] /
//! [`TonalPalette::tone_f32`].
//!
//! The one conversion that stays hand-rolled is `WCAG` relative luminance:
//! the candidate crate has no `RGB -> WCAG` contrast function (only tone
//! ratios), so [`relative_luminance`] / [`contrast_ratio`] keep the
//! repository implementation, including delegating the `sRGB`
//! electro-optical transfer function to `bevy_color`.
//!
//! Two things make `HCT` useful for UI theming:
//!
//! * **Tone** is the `CIELAB` `L*` of a color (0 = black, 100 = white), which
//!   makes contrast predictable: two colors with the same tone always have the
//!   same [`relative_luminance`] regardless of hue or chroma.
//! * **Hue** and **chroma** are perceptual `CAM16` quantities, so a
//!   [`TonalPalette`] keeps its identity across the whole light-to-dark range.
//!
//! [`ensure_contrast`] builds on that property to solve for the exact tone that
//! satisfies a `WCAG 2.1` contrast threshold instead of guessing one.

#![allow(
    clippy::cast_possible_truncation,
    reason = "candidate solver values (hue, chroma, tone, Lab, ratios) are bounded and converting f64 to the repo's f32 API is intended rounding"
)]

use bevy::color::{Color, LinearRgba, Srgba};
use bevy_ui_foundation::numeric::non_negative_or;
use material_colors::color::{Lab as CandidateLab, Rgb as CandidateRgb};
use material_colors::contrast::ratio_of_tones as candidate_ratio_of_tones;
use material_colors::hct::Hct as CandidateHct;
use material_colors::palette::TonalPalette as CandidateTonalPalette;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A color in the `HCT` space.
///
/// * `hue` — `CAM16` hue in degrees, normalised to `[0, 360)`.
/// * `chroma` — `CAM16` chroma, clamped to `>= 0`. Zero yields a neutral gray.
/// * `tone` — `CIELAB` `L*`, clamped to `[0, 100]`.
///
/// The fields are public so colors can be built ergonomically, but the
/// canonical constructor is [`HctColor::new`], which performs the clamping.
/// Every method re-normalises its inputs, so manually written out-of-range
/// fields cannot produce `NaN` colors.
///
/// Note that `chroma` is the *requested* chroma: it is stored raw and only
/// gamut-mapped when the color is resolved to `sRGB` via
/// [`HctColor::to_color`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct HctColor {
    /// `CAM16` hue in degrees, normalised to `[0, 360)`.
    pub hue: f32,
    /// `CAM16` chroma. `0.0` produces a neutral gray.
    pub chroma: f32,
    /// `CIELAB` tone (`L*`), clamped to `[0, 100]`.
    pub tone: f32,
}

impl HctColor {
    /// Creates an `HCT` color with normalised components.
    ///
    /// Non-finite inputs collapse to zero. Hue wraps into `[0, 360)`, chroma is
    /// clamped to `>= 0`, and tone is clamped to `[0, 100]`.
    #[must_use]
    pub fn new(hue: f32, chroma: f32, tone: f32) -> Self {
        Self {
            hue: sanitize_hue(hue),
            chroma: sanitize_chroma(chroma),
            tone: sanitize_tone(tone),
        }
    }

    /// Measures the `HCT` coordinates of an `sRGB` color.
    ///
    /// The alpha channel of `color` is ignored. The color is quantised to
    /// the 8-bit grid the candidate solver works on, matching upstream's
    /// `Hct.fromInt`.
    #[must_use]
    pub fn from_color(color: Color) -> Self {
        let candidate = CandidateHct::new(candidate_rgb_from_color(color));
        Self {
            hue: sanitize_hue(f32_from_f64(candidate.get_hue())),
            chroma: sanitize_chroma(f32_from_f64(candidate.get_chroma())),
            tone: sanitize_tone(f32_from_f64(candidate.get_tone())),
        }
    }

    /// Resolves this `HCT` color to the closest in-gamut `sRGB` color.
    ///
    /// The requested tone is preserved exactly; if the requested chroma cannot
    /// be represented at that tone, chroma is reduced until the color fits into
    /// the `sRGB` gamut.
    ///
    /// Resolution goes through the candidate solver (`Hct::from`, the same
    /// entry point the candidate's `TonalPalette::tone` uses), so the result is
    /// an 8-bit `sRGB` color.
    #[must_use]
    pub fn to_color(&self) -> Color {
        let rgb = self.resolved_rgb();
        Color::srgb_u8(rgb.red, rgb.green, rgb.blue)
    }

    /// Returns the `CIELAB` `(L*, a*, b*)` coordinates of this color.
    ///
    /// The color is first resolved to `sRGB` and quantised to the 8-bit grid
    /// that `material_color_utilities` uses for `Hct.toInt()`, then converted
    /// through `XYZ` and the `D65` white point by the candidate `Lab`
    /// conversion. The warm/cool temperature used by Material's
    /// `TemperatureCache` is derived from these coordinates.
    #[must_use]
    pub fn lab(&self) -> [f32; 3] {
        let lab = CandidateLab::from(self.resolved_rgb());
        [
            f32_from_f64(lab.l),
            f32_from_f64(lab.a),
            f32_from_f64(lab.b),
        ]
    }

    /// Resolves the requested triple through the candidate solver.
    fn resolved_rgb(&self) -> CandidateRgb {
        let normalized = Self::new(self.hue, self.chroma, self.tone);
        CandidateRgb::from(CandidateHct::from(
            f64::from(normalized.hue),
            f64::from(normalized.chroma),
            f64::from(normalized.tone),
        ))
    }
}

impl Default for HctColor {
    /// Mid gray (`tone = 50`, no chroma), a neutral starting point.
    fn default() -> Self {
        Self {
            hue: 0.0,
            chroma: 0.0,
            tone: 50.0,
        }
    }
}

/// A hue/chroma pair that resolves any tone from `0` to `100`.
///
/// Tonal palettes are the backbone of Material Design 3 dynamic color: a scheme
/// picks a handful of palettes from the seed color and then addresses roles by
/// tone, which keeps contrast independent of the palette's hue.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct TonalPalette {
    /// `CAM16` hue in degrees, normalised to `[0, 360)`.
    pub hue: f32,
    /// `CAM16` chroma of the palette. `0.0` yields a gray scale.
    pub chroma: f32,
}

impl TonalPalette {
    /// Creates a palette, normalising hue and clamping chroma.
    #[must_use]
    pub fn new(hue: f32, chroma: f32) -> Self {
        Self {
            hue: sanitize_hue(hue),
            chroma: sanitize_chroma(chroma),
        }
    }

    /// Resolves the palette color at `tone`, saturating at `100`.
    #[must_use]
    pub fn tone(&self, tone: u8) -> Color {
        // Integer tones go through the candidate `TonalPalette`, whose
        // `tone` is `Hct::from(hue, chroma, tone)` solver resolution.
        let normalized = Self::new(self.hue, self.chroma);
        let candidate =
            CandidateTonalPalette::of(f64::from(normalized.hue), f64::from(normalized.chroma));
        let rgb = candidate.tone(i32::from(tone.min(100)));
        Color::srgb_u8(rgb.red, rgb.green, rgb.blue)
    }

    /// Resolves the palette color at a fractional `tone`.
    ///
    /// Tones below `0` clamp to black, tones above `100` clamp to white.
    #[must_use]
    pub fn tone_f32(&self, tone: f32) -> Color {
        HctColor::new(self.hue, self.chroma, tone).to_color()
    }
}

impl Default for TonalPalette {
    /// A neutral gray palette.
    fn default() -> Self {
        Self {
            hue: 0.0,
            chroma: 0.0,
        }
    }
}

/// Returns the `WCAG 2.1` relative luminance of a color.
///
/// The result is in `[0, 1]`: `0.0` for black and `1.0` for white. Alpha is
/// ignored, matching the `WCAG` definition that assumes an opaque color.
/// The candidate crate has no `RGB` luminance, so this stays hand-rolled
/// (with the transfer function delegated to `bevy_color`).
#[must_use]
pub fn relative_luminance(color: Color) -> f32 {
    let linear = linear_from_srgb(color.to_srgba());
    // The weighted sum stays hand-rolled: `bevy_color`'s `Luminance`
    // implementation sums in a different order without fusion, which drifts
    // by up to 2 ulp. The fused form below is bit-identical to the previous
    // implementation because the linear channels are.
    0.0722f32
        .mul_add(
            linear.blue,
            0.7152f32.mul_add(linear.green, 0.2126 * linear.red),
        )
        .clamp(0.0, 1.0)
}

/// Returns the `WCAG 2.1` contrast ratio between two colors.
///
/// The ratio is symmetric, ranges from `1.0` (identical luminance) to `21.0`
/// (black against white), and is the quantity `WCAG` AA needs to be `>= 4.5`
/// for body text and `>= 3.0` for large text and UI boundaries.
#[must_use]
pub fn contrast_ratio(first: Color, second: Color) -> f32 {
    let first_luminance = relative_luminance(first);
    let second_luminance = relative_luminance(second);
    let (lighter, darker) = if first_luminance >= second_luminance {
        (first_luminance, second_luminance)
    } else {
        (second_luminance, first_luminance)
    };
    (lighter + 0.05) / (darker + 0.05)
}

/// Returns the `WCAG 2.1` contrast ratio between two `CIELAB` tones.
///
/// Two colors with the same tone always share their [`relative_luminance`], so
/// the ratio between two tones is palette- and hue-independent. This mirrors
/// `material_color_utilities`' `Contrast.ratioOfTones` and delegates to the
/// candidate `contrast::ratio_of_tones`.
#[must_use]
pub fn tone_contrast_ratio(first_tone: f32, second_tone: f32) -> f32 {
    f32_from_f64(candidate_ratio_of_tones(
        f64::from(sanitize_tone(first_tone)),
        f64::from(sanitize_tone(second_tone)),
    ))
}

/// Finds a palette tone whose contrast against `background` reaches `min_ratio`.
///
/// The background's tone is measured once with [`HctColor::from_color`] and
/// the foreground tone is then solved in tone space through the same
/// `lighter`/`darker` machinery dynamic colour resolution uses
/// (`directional_foreground_tone`): two colours with the same tone always
/// share their relative luminance, so the tone ratio is palette- and
/// hue-independent and no per-tone solver runs are needed.
///
/// `prefer_darker` biases the search towards black (`darker_tone` first) and
/// otherwise towards white; when the preferred side cannot reach the ratio
/// the other side is used, and when neither side can (for example `7:1`
/// against a mid gray) the higher-contrast extreme wins.
///
/// The `±0.4` tone safety margin inside the candidate `lighter`/`darker`
/// solves absorbs the one-8-bit-step luminance drift of the materialised
/// foreground colour, so the returned colour reaches `min_ratio` in
/// realised `sRGB` contrast as well.
#[must_use]
pub fn ensure_contrast(
    fg_palette: &TonalPalette,
    bg_color: Color,
    min_ratio: f32,
    prefer_darker: bool,
) -> Color {
    let target = if min_ratio.is_finite() {
        min_ratio.max(1.0)
    } else {
        f32::MAX
    };
    let background_tone = HctColor::from_color(bg_color).tone;
    let tone = crate::foundations::color::directional_foreground_tone(
        background_tone,
        target,
        prefer_darker,
    );
    fg_palette.tone_f32(tone)
}

/// Converts a Bevy color to the candidate 8-bit `Rgb`, quantising channels.
fn candidate_rgb_from_color(color: Color) -> CandidateRgb {
    let srgb = color.to_srgba();
    CandidateRgb::new(
        channel_u8(srgb.red),
        channel_u8(srgb.green),
        channel_u8(srgb.blue),
    )
}

/// Rounds a normalised channel to the nearest 8-bit step.
fn channel_u8(channel: f32) -> u8 {
    crate::foundations::color::quantise_channel_u8(channel)
}

/// Applies the `sRGB` electro-optical transfer function via `bevy_color`.
///
/// `bevy_color`'s `Srgba -> LinearRgba` conversion uses the same piecewise
/// formulas (`0.04045` knee, `/12.92` segment, `((c + 0.055) / 1.055)^2.4`
/// segment) as the hand-rolled helper it replaces and is bit-identical for
/// in-gamut channels.
///
/// The hand-rolled helper clamped its input to `[0, 1]` first while
/// `bevy_color` passes out-of-range values through, so the clamp is kept here
/// to preserve the previous semantics for `HDR` inputs. Only
/// [`relative_luminance`] still needs this; every `XYZ`/`Lab` conversion now
/// goes through the candidate crate.
fn linear_from_srgb(srgb: Srgba) -> LinearRgba {
    let clamped = Srgba::new(
        srgb.red.clamp(0.0, 1.0),
        srgb.green.clamp(0.0, 1.0),
        srgb.blue.clamp(0.0, 1.0),
        srgb.alpha,
    );
    clamped.into()
}

/// Normalises an angle in degrees into `[0, 360)`.
fn sanitize_hue(hue: f32) -> f32 {
    if hue.is_finite() {
        hue.rem_euclid(360.0)
    } else {
        0.0
    }
}

/// Clamps a chroma to `>= 0`, collapsing non-finite inputs to zero.
const fn sanitize_chroma(chroma: f32) -> f32 {
    non_negative_or(chroma, 0.0)
}

/// Clamps a tone to `[0, 100]`, collapsing non-finite inputs to zero.
pub(crate) const fn sanitize_tone(tone: f32) -> f32 {
    if tone.is_finite() {
        tone.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

/// Converts a candidate `f64` solver value to the repo's `f32` API.
pub(crate) const fn f32_from_f64(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the `sRGB` bytes of a color.
    fn bytes(color: Color) -> [u8; 3] {
        let srgb = color.to_srgba();
        [
            channel_u8(srgb.red),
            channel_u8(srgb.green),
            channel_u8(srgb.blue),
        ]
    }

    #[test]
    fn white_and_black_are_extremes() {
        assert_eq!(HctColor::from_color(Color::WHITE).tone, 100.0);
        assert_eq!(HctColor::from_color(Color::BLACK).tone, 0.0);
        assert_eq!(bytes(TonalPalette::default().tone(100)), [255, 255, 255]);
        assert_eq!(bytes(TonalPalette::default().tone(0)), [0, 0, 0]);
    }

    #[test]
    fn primary_hues_match_reference() {
        let red = HctColor::from_color(Color::srgb(1.0, 0.0, 0.0));
        assert!((red.hue - 27.408).abs() < 0.5, "hue {red:?}");
        assert!((red.chroma - 113.358).abs() < 1.0, "chroma {red:?}");
        assert!((red.tone - 53.233).abs() < 0.01, "tone {red:?}");

        let green = HctColor::from_color(Color::srgb(0.0, 1.0, 0.0));
        assert!((green.hue - 142.14).abs() < 0.5, "hue {green:?}");

        let blue = HctColor::from_color(Color::srgb(0.0, 0.0, 1.0));
        assert!((blue.hue - 282.788).abs() < 0.5, "hue {blue:?}");
    }

    #[test]
    fn hct_round_trips_srgb() {
        for [r, g, b] in [
            [255_u8, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [103, 80, 164],
            [128, 128, 128],
            [56, 142, 60],
        ] {
            let original = Color::srgb_u8(r, g, b);
            let round_trip = HctColor::from_color(original).to_color();
            let [rr, rg, rb] = bytes(round_trip);
            assert!(
                rr.abs_diff(r) <= 2 && rg.abs_diff(g) <= 2 && rb.abs_diff(b) <= 2,
                "{original:?} -> {round_trip:?}"
            );
        }
    }

    #[test]
    fn tone_controls_luminance() {
        let palette = TonalPalette::new(298.98, 36.0);
        for tone in [10_u8, 30, 50, 70, 90] {
            let expected = relative_luminance(TonalPalette::default().tone(tone));
            let actual = relative_luminance(palette.tone(tone));
            // The candidate solver materialises 8-bit sRGB, so a tone's
            // realised luminance can sit about one quantisation step away
            // from the exact-math value (about 1.0e-3 at T30 for this
            // palette); the previous continuous solver hit it exactly.
            assert!(
                (expected - actual).abs() < 2.5e-3,
                "tone {tone}: {actual} vs {expected}"
            );
        }
    }

    #[test]
    fn wcag_contrast_extremes() {
        assert!((relative_luminance(Color::WHITE) - 1.0).abs() < 1.0e-6);
        assert!(relative_luminance(Color::BLACK).abs() < 1.0e-6);
        assert!((contrast_ratio(Color::WHITE, Color::BLACK) - 21.0).abs() < 1.0e-4);
        assert!((contrast_ratio(Color::WHITE, Color::WHITE) - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn lab_coordinates_match_cielab_primaries() {
        let white = HctColor::from_color(Color::WHITE).lab();
        assert!((white[0] - 100.0).abs() < 0.1, "{white:?}");
        assert!(white[1].abs() < 0.1 && white[2].abs() < 0.1, "{white:?}");

        let black = HctColor::from_color(Color::BLACK).lab();
        assert!(black[0].abs() < 0.1, "{black:?}");

        // CIELAB of sRGB red: L* 53.23, a* 80.11, b* 67.22.
        let red = HctColor::from_color(Color::srgb(1.0, 0.0, 0.0)).lab();
        assert!((red[0] - 53.23).abs() < 1.0, "{red:?}");
        assert!((red[1] - 80.11).abs() < 1.0, "{red:?}");
        assert!((red[2] - 67.22).abs() < 1.0, "{red:?}");
    }

    #[test]
    fn ensure_contrast_reaches_target() {
        let palette = TonalPalette::new(298.98, 36.0);
        let background = palette.tone(95);
        let foreground = ensure_contrast(&palette, background, 7.0, true);
        assert!(contrast_ratio(foreground, background) >= 7.0);

        let background = palette.tone(10);
        let foreground = ensure_contrast(&palette, background, 7.0, false);
        assert!(contrast_ratio(foreground, background) >= 7.0);
    }
}
