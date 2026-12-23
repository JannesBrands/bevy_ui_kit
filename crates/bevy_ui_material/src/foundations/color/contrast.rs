//! Contrast curves and dynamic tone resolution.

use super::roles::sanitize_contrast_value;
use crate::foundations::hct::{f32_from_f64, sanitize_tone, tone_contrast_ratio};
use bevy_ui_foundation::numeric::lerp;
use material_colors::contrast::{darker as candidate_darker, lighter as candidate_lighter};

/// Requirement curve for accent fills resolved against `highestSurface`.
///
/// Upstream `ContrastCurve(3, 4.5, 7, 7)` (low, normal, medium, high).
pub(super) const ACCENT_MAIN_CONTRAST: ContrastCurve = ContrastCurve::new(3.0, 4.5, 7.0, 7.0);

/// Requirement curve for accent containers, upstream
/// `ContrastCurve(1, 1, 3, 4.5)`.
pub(super) const ACCENT_CONTAINER_CONTRAST: ContrastCurve = ContrastCurve::new(1.0, 1.0, 3.0, 4.5);

/// Requirement curve for foregrounds on accent fills, upstream
/// `ContrastCurve(4.5, 7, 11, 21)`.
pub(super) const ON_ACCENT_CONTRAST: ContrastCurve = ContrastCurve::new(4.5, 7.0, 11.0, 21.0);

/// Requirement curve for foregrounds on containers, upstream
/// `ContrastCurve(3, 4.5, 7, 11)`.
pub(super) const ON_CONTAINER_CONTRAST: ContrastCurve = ContrastCurve::new(3.0, 4.5, 7.0, 11.0);

/// Requirement curve for `OnSurface`, upstream `ContrastCurve(4.5, 7, 11, 21)`.
pub(super) const ON_SURFACE_CONTRAST: ContrastCurve = ContrastCurve::new(4.5, 7.0, 11.0, 21.0);

/// Requirement curve for `OnSurfaceVariant`, upstream
/// `ContrastCurve(3, 4.5, 7, 11)`.
pub(super) const ON_SURFACE_VARIANT_CONTRAST: ContrastCurve =
    ContrastCurve::new(3.0, 4.5, 7.0, 11.0);

/// Requirement curve for `Outline`, upstream `ContrastCurve(1.5, 3, 4.5, 7)`.
pub(super) const OUTLINE_CONTRAST: ContrastCurve = ContrastCurve::new(1.5, 3.0, 4.5, 7.0);

/// Requirement curve for `OutlineVariant`, upstream
/// `ContrastCurve(1, 1, 3, 4.5)`.
pub(super) const OUTLINE_VARIANT_CONTRAST: ContrastCurve = ContrastCurve::new(1.0, 1.0, 3.0, 4.5);

/// Requirement curve for the fixed accent fills, upstream
/// `ContrastCurve(1, 1, 3, 4.5)`.
pub(super) const FIXED_CONTRAST: ContrastCurve = ContrastCurve::new(1.0, 1.0, 3.0, 4.5);

/// Requirement curve for `InverseOnSurface`, upstream
/// `ContrastCurve(4.5, 7, 11, 21)`.
pub(super) const INVERSE_ON_SURFACE_CONTRAST: ContrastCurve =
    ContrastCurve::new(4.5, 7.0, 11.0, 21.0);

/// Requirement curve for `InversePrimary`, upstream
/// `ContrastCurve(3, 4.5, 7, 7)`.
pub(super) const INVERSE_PRIMARY_CONTRAST: ContrastCurve = ContrastCurve::new(3.0, 4.5, 7.0, 7.0);

/// Light `SurfaceDim` tones, upstream `ContrastCurve(87, 87, 80, 75)`.
pub(super) const SURFACE_DIM_LIGHT_CONTRAST: ContrastCurve =
    ContrastCurve::new(87.0, 87.0, 80.0, 75.0);

/// Dark `SurfaceBright` tones, upstream `ContrastCurve(24, 24, 29, 34)`.
pub(super) const SURFACE_BRIGHT_DARK_CONTRAST: ContrastCurve =
    ContrastCurve::new(24.0, 24.0, 29.0, 34.0);

/// Dark `SurfaceContainerLowest`, upstream `ContrastCurve(4, 4, 2, 0)`.
pub(super) const SURFACE_CONTAINER_LOWEST_DARK_CONTRAST: ContrastCurve =
    ContrastCurve::new(4.0, 4.0, 2.0, 0.0);

/// Dark `SurfaceContainerLow`, upstream `ContrastCurve(10, 10, 11, 12)`.
pub(super) const SURFACE_CONTAINER_LOW_DARK_CONTRAST: ContrastCurve =
    ContrastCurve::new(10.0, 10.0, 11.0, 12.0);

/// Light `SurfaceContainerLow`, upstream `ContrastCurve(96, 96, 96, 95)`.
pub(super) const SURFACE_CONTAINER_LOW_LIGHT_CONTRAST: ContrastCurve =
    ContrastCurve::new(96.0, 96.0, 96.0, 95.0);

/// Dark `SurfaceContainer`, upstream `ContrastCurve(12, 12, 16, 20)`.
pub(super) const SURFACE_CONTAINER_DARK_CONTRAST: ContrastCurve =
    ContrastCurve::new(12.0, 12.0, 16.0, 20.0);

/// Light `SurfaceContainer`, upstream `ContrastCurve(94, 94, 92, 90)`.
pub(super) const SURFACE_CONTAINER_LIGHT_CONTRAST: ContrastCurve =
    ContrastCurve::new(94.0, 94.0, 92.0, 90.0);

/// Dark `SurfaceContainerHigh`, upstream `ContrastCurve(17, 17, 21, 25)`.
pub(super) const SURFACE_CONTAINER_HIGH_DARK_CONTRAST: ContrastCurve =
    ContrastCurve::new(17.0, 17.0, 21.0, 25.0);

/// Light `SurfaceContainerHigh`, upstream `ContrastCurve(92, 92, 88, 85)`.
pub(super) const SURFACE_CONTAINER_HIGH_LIGHT_CONTRAST: ContrastCurve =
    ContrastCurve::new(92.0, 92.0, 88.0, 85.0);

/// Dark `SurfaceContainerHighest`, upstream `ContrastCurve(22, 22, 26, 30)`.
pub(super) const SURFACE_CONTAINER_HIGHEST_DARK_CONTRAST: ContrastCurve =
    ContrastCurve::new(22.0, 22.0, 26.0, 30.0);

/// Light `SurfaceContainerHighest`, upstream `ContrastCurve(90, 90, 84, 80)`.
pub(super) const SURFACE_CONTAINER_HIGHEST_LIGHT_CONTRAST: ContrastCurve =
    ContrastCurve::new(90.0, 90.0, 84.0, 80.0);

/// A contrast requirement across the continuous contrast range.
///
/// Mirrors `material_color_utilities`' `ContrastCurve`, which stores
/// values for the levels `-1.0` (low), `0.0` (normal/standard), `0.5`
/// (medium), and `1.0` (high).
///
/// Intermediate levels interpolate piecewise-linearly between the
/// neighbouring anchors (upstream `ContrastCurve.get`, driven by Flutter's
/// `contrastLevel` in `color_scheme.dart:1973-1977`).
#[derive(Debug, Clone, Copy)]
pub(super) struct ContrastCurve {
    /// Requirement at low contrast (`-1.0`).
    low: f32,
    /// Requirement at standard contrast (`0.0`).
    standard: f32,
    /// Requirement at medium contrast (`0.5`).
    medium: f32,
    /// Requirement at high contrast (`1.0`).
    high: f32,
}

impl ContrastCurve {
    /// Builds a curve from its `low`, `standard`, `medium`, and `high`
    /// requirements.
    const fn new(low: f32, standard: f32, medium: f32, high: f32) -> Self {
        Self {
            low,
            standard,
            medium,
            high,
        }
    }

    /// Returns the requirement at the continuous `contrast` level.
    ///
    /// Piecewise-linear between the `-1.0`/`0.0`/`0.5`/`1.0` anchors,
    /// exactly like upstream `ContrastCurve.get`: at or below `-1.0`
    /// the `low` value, between `-1.0` and `0.0` a `low`→`standard`
    /// blend, then `standard`→`medium`, then `medium`→`high`, and at
    /// or above `1.0` the `high` value.
    ///
    /// The input is sanitised onto `-1.0..=1.0` first (`NaN` counts as
    /// standard `0.0`), so the preset levels return their anchors
    /// bit-exactly.
    pub(super) fn at_value(self, contrast: f32) -> f32 {
        let contrast = sanitize_contrast_value(contrast);
        if contrast <= -1.0 {
            self.low
        } else if contrast < 0.0 {
            lerp(self.low, self.standard, contrast + 1.0)
        } else if contrast < 0.5 {
            lerp(self.standard, self.medium, contrast / 0.5)
        } else if contrast < 1.0 {
            lerp(self.medium, self.high, (contrast - 0.5) / 0.5)
        } else {
            self.high
        }
    }
}

/// Returns the lightest tone at or above `tone` that reaches `ratio`.
///
/// Delegates to the candidate `contrast::lighter`, including its `+0.4`
/// tone safety margin for gamut mapping. `None` means the ratio is
/// unreachable from `tone` towards white.
#[allow(
    clippy::cast_possible_truncation,
    reason = "candidate lighter tone lies in 0..=100; rounding it to the repo's f32 tone API is intended"
)]
fn lighter_tone(tone: f32, ratio: f32) -> Option<f32> {
    candidate_lighter(f64::from(tone), f64::from(ratio))
        .map(|value| sanitize_tone(f32_from_f64(value)))
}

/// Returns the darkest tone at or below `tone` that reaches `ratio`.
///
/// Delegates to the candidate `contrast::darker`, including its `-0.4`
/// tone safety margin for gamut mapping. `None` means the ratio is
/// unreachable from `tone` towards black.
#[allow(
    clippy::cast_possible_truncation,
    reason = "candidate darker tone lies in 0..=100; rounding it to the repo's f32 tone API is intended"
)]
fn darker_tone(tone: f32, ratio: f32) -> Option<f32> {
    candidate_darker(f64::from(tone), f64::from(ratio))
        .map(|value| sanitize_tone(f32_from_f64(value)))
}

/// Returns `true` when people prefer a light foreground on `tone`.
///
/// Mirrors `DynamicColor.tonePrefersLightForeground`: tones up to `T59` read
/// better with light content, `T60` and above with dark content.
const fn tone_prefers_light_foreground(tone: f32) -> bool {
    tone.round() < 60.0
}

/// Finds a foreground tone that reaches `ratio` against `background_tone`.
///
/// Mirrors `DynamicColor.foregroundTone`, including the preference for a light
/// or dark foreground based on the background's perceived lightness.
pub(super) fn foreground_tone(background_tone: f32, ratio: f32) -> f32 {
    let lighter = lighter_tone(background_tone, ratio).unwrap_or(100.0);
    let darker = darker_tone(background_tone, ratio).unwrap_or(0.0);
    let lighter_ratio = tone_contrast_ratio(lighter, background_tone);
    let darker_ratio = tone_contrast_ratio(darker, background_tone);

    if tone_prefers_light_foreground(background_tone) {
        let negligible_difference = (lighter_ratio - darker_ratio).abs() < 0.1
            && lighter_ratio < ratio
            && darker_ratio < ratio;
        if lighter_ratio >= ratio || lighter_ratio >= darker_ratio || negligible_difference {
            lighter
        } else {
            darker
        }
    } else if darker_ratio >= ratio || darker_ratio >= lighter_ratio {
        darker
    } else {
        lighter
    }
}

/// Finds a foreground tone reaching `ratio` against `background_tone`,
/// preferring the dark side (`prefer_darker`) or the light side.
///
/// This is the directional counterpart of [`foreground_tone`] for callers
/// (such as `ensure_contrast`) that carry an explicit polarity preference
/// instead of the tone-based light-foreground heuristic.
///
/// The preferred side's `lighter`/`darker` solve wins when it reaches
/// `ratio`; otherwise the opposite side is tried. When neither side reaches
/// it, the higher-contrast extreme (`0.0` or `100.0`) is returned so the
/// result is always the best achievable tone.
#[allow(
    clippy::redundant_pub_crate,
    reason = "the pub(crate) visibility is widened through the color module re-export used by foundations::hct"
)]
pub(crate) fn directional_foreground_tone(
    background_tone: f32,
    ratio: f32,
    prefer_darker: bool,
) -> f32 {
    let preferred = if prefer_darker {
        darker_tone(background_tone, ratio)
    } else {
        lighter_tone(background_tone, ratio)
    };
    if let Some(tone) = preferred
        && tone_contrast_ratio(tone, background_tone) >= ratio
    {
        return tone;
    }
    let fallback = foreground_tone(background_tone, ratio);
    // `foreground_tone` already falls back to the stronger extreme when the
    // ratio is unreachable from the background tone, which is exactly the
    // degradation contract callers of this helper rely on.
    if tone_contrast_ratio(fallback, background_tone) >= ratio {
        return fallback;
    }
    if tone_contrast_ratio(100.0, background_tone) > tone_contrast_ratio(0.0, background_tone) {
        100.0
    } else {
        0.0
    }
}

/// Resolves a tone against one background using an upstream contrast curve.
///
/// Mirrors `DynamicColor`'s "no contrast pair" case, including the `T50..T59`
/// awkward-zone adjustment for background roles.
///
/// At a decreasing (negative) contrast level the nominal tone is always
/// replaced by the foreground tone for the interpolated requirement --
/// upstream's `decreasing_contrast` branch (`color_spec_2021` tone case 2).
/// So low-contrast schemes actually soften toward the background instead of
/// keeping standard nominals that merely pass the lower curve.
pub(super) fn resolve_tone_against(
    background_tone: f32,
    nominal_tone: f32,
    curve: ContrastCurve,
    contrast: f32,
    is_background: bool,
) -> f32 {
    let contrast = sanitize_contrast_value(contrast);
    let desired_ratio = curve.at_value(contrast);
    let mut tone = nominal_tone;
    if contrast < 0.0 || tone_contrast_ratio(background_tone, tone) < desired_ratio {
        tone = foreground_tone(background_tone, desired_ratio);
    }
    if is_background && (50.0..60.0).contains(&tone) {
        tone = if tone_contrast_ratio(49.0, background_tone) >= desired_ratio {
            49.0
        } else {
            60.0
        };
    }
    tone
}

/// Resolves a tone against two backgrounds, as the fixed roles require.
///
/// Mirrors `DynamicColor`'s dual-background case: the tone must reach the
/// curve against both the fixed fill and its dimmed variant. Like
/// [`resolve_tone_against`], a decreasing contrast level always
/// re-solves through the foreground tone first (upstream tone case 2
/// feeding case 3's dual-background adjustment).
pub(super) fn resolve_tone_against_two(
    first_background_tone: f32,
    second_background_tone: f32,
    nominal_tone: f32,
    curve: ContrastCurve,
    contrast: f32,
) -> f32 {
    let contrast = sanitize_contrast_value(contrast);
    let desired_ratio = curve.at_value(contrast);
    let mut tone = nominal_tone;
    if contrast < 0.0 || tone_contrast_ratio(first_background_tone, tone) < desired_ratio {
        tone = foreground_tone(first_background_tone, desired_ratio);
    }

    let upper = first_background_tone.max(second_background_tone);
    let lower = first_background_tone.min(second_background_tone);
    if tone_contrast_ratio(upper, tone) >= desired_ratio
        && tone_contrast_ratio(lower, tone) >= desired_ratio
    {
        return tone;
    }

    let light_option = lighter_tone(upper, desired_ratio);
    let dark_option = darker_tone(lower, desired_ratio);
    if tone_prefers_light_foreground(first_background_tone)
        || tone_prefers_light_foreground(second_background_tone)
    {
        return light_option.unwrap_or(100.0);
    }
    match (light_option, dark_option) {
        (Some(light), None) => light,
        (_, Some(dark)) => dark,
        (None, None) => 0.0,
    }
}

/// Resolves a `ToneDeltaPair`: a nearer and a farther role sharing a background.
///
/// Mirrors `DynamicColor.getTone`'s pair branch, including the delta
/// expansion, the contraction fallback, and the `T50..T59` awkward-zone
/// handling.
///
/// At a decreasing contrast level both nominals are always re-solved through
/// the foreground tone (upstream's `decreasing_contrast` branch in tone case
/// 1) before the delta is applied. Returns `(nearer_tone, farther_tone)`.
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors upstream ToneDeltaPair.getTone's nine inputs (background, nearer/farther nominals and curves, delta, direction, stay-together, level); grouping them would hide the table mapping"
)]
pub(super) fn resolve_tone_pair(
    background_tone: f32,
    nearer_nominal: f32,
    nearer_curve: ContrastCurve,
    farther_nominal: f32,
    farther_curve: ContrastCurve,
    delta: f32,
    expansion_direction: f32,
    stay_together: bool,
    contrast: f32,
) -> (f32, f32) {
    let contrast = sanitize_contrast_value(contrast);
    let nearer_contrast = nearer_curve.at_value(contrast);
    let farther_contrast = farther_curve.at_value(contrast);
    let decreasing = contrast < 0.0;

    let mut nearer =
        if !decreasing && tone_contrast_ratio(background_tone, nearer_nominal) >= nearer_contrast {
            nearer_nominal
        } else {
            foreground_tone(background_tone, nearer_contrast)
        };
    let mut farther = if !decreasing
        && tone_contrast_ratio(background_tone, farther_nominal) >= farther_contrast
    {
        farther_nominal
    } else {
        foreground_tone(background_tone, farther_contrast)
    };

    if (farther - nearer) * expansion_direction < delta {
        // Expand the farther role to satisfy the delta.
        farther = delta.mul_add(expansion_direction, nearer).clamp(0.0, 100.0);
        if (farther - nearer) * expansion_direction < delta {
            // Otherwise contract the nearer role.
            nearer = delta
                .mul_add(-expansion_direction, farther)
                .clamp(0.0, 100.0);
        }
    }

    let nearer_in_awkward_zone = (50.0..60.0).contains(&nearer);
    let farther_in_awkward_zone = (50.0..60.0).contains(&farther);
    if nearer_in_awkward_zone && expansion_direction > 0.0 {
        nearer = 60.0;
        farther = farther.max(delta.mul_add(expansion_direction, nearer));
    } else if nearer_in_awkward_zone {
        nearer = 49.0;
        farther = farther.min(delta.mul_add(expansion_direction, nearer));
    } else if farther_in_awkward_zone && stay_together && expansion_direction > 0.0 {
        nearer = 60.0;
        farther = farther.max(delta.mul_add(expansion_direction, nearer));
    } else if farther_in_awkward_zone && stay_together {
        nearer = 49.0;
        farther = farther.min(delta.mul_add(expansion_direction, nearer));
    } else if farther_in_awkward_zone && expansion_direction > 0.0 {
        farther = 60.0;
    } else if farther_in_awkward_zone {
        farther = 49.0;
    }

    (nearer, farther)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundations::color::roles::ContrastLevel;

    #[test]
    fn at_value_interpolates_piecewise_like_upstream() {
        // Upstream `ContrastCurve(4.5, 7, 11, 21)` for `OnSurface`
        // (`material_color_utilities` `color_spec_2021`): anchors at
        // -1/0/0.5/1 with linear blends at -0.5 (low↔normal midpoint),
        // 0.25 (normal↔medium midpoint) and 0.75 (medium↔high midpoint).
        let curve = ON_SURFACE_CONTRAST;
        let expected = [
            (-1.0, 4.5),
            (-0.5, 5.75),
            (0.0, 7.0),
            (0.25, 9.0),
            (0.5, 11.0),
            (0.75, 16.0),
            (1.0, 21.0),
        ];
        for (contrast, want) in expected {
            let got = curve.at_value(contrast);
            assert!(
                (got - want).abs() < 1.0e-6,
                "contrast {contrast}: {got} vs {want}"
            );
        }

        // `AccentMain` upstream `ContrastCurve(3, 4.5, 7, 7)`: the
        // medium→high segment is flat, so 0.75 already reads `7.0`.
        let accent = ACCENT_MAIN_CONTRAST;
        assert!((accent.at_value(-1.0) - 3.0).abs() < 1.0e-6);
        assert!((accent.at_value(-0.5) - 3.75).abs() < 1.0e-6);
        assert!((accent.at_value(0.25) - 5.75).abs() < 1.0e-6);
        assert!((accent.at_value(0.75) - 7.0).abs() < 1.0e-6);
    }

    #[test]
    fn at_value_clamps_and_presets_hit_their_anchors() {
        // Flutter asserts `contrastLevel` within -1..1
        // (`color_scheme.dart:1976-1977`); out-of-range and non-finite
        // inputs sanitise onto the range instead of propagating.
        let curve = ON_SURFACE_CONTRAST;
        assert_eq!(curve.at_value(-2.0), curve.at_value(-1.0));
        assert_eq!(curve.at_value(2.0), curve.at_value(1.0));
        assert_eq!(curve.at_value(f32::NAN), curve.at_value(0.0));
        assert_eq!(curve.at_value(f32::INFINITY), curve.at_value(1.0));
        assert_eq!(curve.at_value(f32::NEG_INFINITY), curve.at_value(-1.0));

        for level in ContrastLevel::ALL {
            let anchor = match level {
                ContrastLevel::Low => curve.low,
                ContrastLevel::Standard => curve.standard,
                ContrastLevel::Medium => curve.medium,
                ContrastLevel::High => curve.high,
            };
            assert_eq!(curve.at_value(level.value()), anchor, "{level:?}");
        }
    }

    #[test]
    fn decreasing_contrast_resolves_towards_the_background() {
        // Upstream tone case 2 with `decreasing_contrast`: even a
        // nominal that passes the low requirement is re-solved to the
        // bare foreground tone for that requirement. `OnSurface` light
        // nominal T10 against `highestSurface` T87 passes 4.5 easily,
        // yet at -1 it must soften instead of staying at T10.
        let standard = resolve_tone_against(87.0, 10.0, ON_SURFACE_CONTRAST, 0.0, false);
        let low = resolve_tone_against(87.0, 10.0, ON_SURFACE_CONTRAST, -1.0, false);
        assert_eq!(standard, 10.0);
        assert!(low > standard, "low {low} must soften towards T87");
    }
}
