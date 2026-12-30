//! sRGB-matched translucency solves shared by both design systems.
//!
//! Flutter composites translucent colours in encoded sRGB space
//! (`Color.alphaBlend`, `withOpacity` paints), while Bevy composites
//! in linear space, where the same alpha of a dark tint over a light
//! backdrop barely darkens and a light tint over a dark backdrop
//! overshoots. The solves here return the alpha (or opaque colour)
//! whose *linear* blend over an assumed backdrop lands on Flutter's
//! sRGB blend over that backdrop, so a widget sitting on a plain
//! scaffold paints byte-identical colours on both renderers.
//!
//! The backdrop is an assumption (usually the theme's page surface):
//! over other backdrops the error grows smoothly, and callers that
//! must track a changing backdrop exactly belong on a per-backdrop
//! paint path instead. Foreground RGB is never altered by the
//! alpha solves, so explicit host colours keep their hue and only
//! the effective coverage changes.

use bevy::color::{Alpha as _, Srgba};
use bevy::prelude::Color;

/// Returns the alpha that makes Bevy's linear-space blend of `fg` over
/// `backdrop` land on Flutter's sRGB blend of `fg` at `nominal_alpha`.
///
/// The returned alpha is the least-squares fit of `fg` over
/// `backdrop` in linear space against the wanted sRGB result.
/// Keeping `fg`'s RGB and moving only the alpha stays well-behaved
/// when the real backdrop differs from the assumed one (no
/// recoloured hue to drag across an edge).
///
/// The match is exact (within a byte) only over the assumed
/// `backdrop`; at glyph edges (coverage below 1) no single alpha
/// can match every coverage — the solved alpha still reduces the
/// error at every coverage level, just not to zero.
#[must_use]
pub fn srgb_matched_alpha(fg: Color, backdrop: Color, nominal_alpha: f32) -> f32 {
    let nominal = nominal_alpha.clamp(0.0, 1.0);
    if nominal <= 0.0 || nominal >= 1.0 {
        return nominal;
    }
    let fg_srgb = fg.to_srgba();
    let bg_srgb = backdrop.to_srgba();
    let desired = Color::Srgba(Srgba::new(
        nominal.mul_add(fg_srgb.red - bg_srgb.red, bg_srgb.red),
        nominal.mul_add(fg_srgb.green - bg_srgb.green, bg_srgb.green),
        nominal.mul_add(fg_srgb.blue - bg_srgb.blue, bg_srgb.blue),
        1.0,
    ));
    srgb_matched_alpha_to(fg, backdrop, desired, nominal)
}

/// Returns the alpha landing Bevy's linear blend of `fg` over
/// `backdrop` on the opaque `target` colour.
///
/// This is the least-squares fit of [`srgb_matched_alpha`] with the
/// wanted result given directly instead of as a nominal alpha over
/// `backdrop`, for paint stacks whose layering differs from
/// Flutter's. `fallback_nominal` is returned when foreground and
/// backdrop coincide (every alpha paints the same colour).
#[must_use]
pub fn srgb_matched_alpha_to(
    fg: Color,
    backdrop: Color,
    target: Color,
    fallback_nominal: f32,
) -> f32 {
    let desired = target.to_linear();
    let fg_linear = fg.to_linear();
    let bg_linear = backdrop.to_linear();
    let mut numerator = 0.0_f32;
    let mut denominator = 0.0_f32;
    for (fg_c, bg_c, desired_c) in [
        (fg_linear.red, bg_linear.red, desired.red),
        (fg_linear.green, bg_linear.green, desired.green),
        (fg_linear.blue, bg_linear.blue, desired.blue),
    ] {
        let delta = fg_c - bg_c;
        numerator = delta.mul_add(desired_c - bg_c, numerator);
        denominator = delta.mul_add(delta, denominator);
    }
    if denominator <= f32::EPSILON {
        return fallback_nominal.clamp(0.0, 1.0);
    }
    (numerator / denominator).clamp(0.0, 1.0)
}

/// Returns `fg` at Flutter's nominal `nominal_alpha`, re-solved so
/// Bevy's linear blend over `backdrop` equals Flutter's sRGB blend
/// over that backdrop (see [`srgb_matched_alpha`]).
#[must_use]
pub fn srgb_matched_color(fg: Color, backdrop: Color, nominal_alpha: f32) -> Color {
    fg.with_alpha(srgb_matched_alpha(fg, backdrop, nominal_alpha))
}

/// Returns `fg` at the alpha that lands Bevy's linear blend over
/// `backdrop` on the opaque `target` colour (see
/// [`srgb_matched_alpha_to`]).
#[must_use]
pub fn srgb_matched_color_to(
    fg: Color,
    backdrop: Color,
    target: Color,
    fallback_nominal: f32,
) -> Color {
    fg.with_alpha(srgb_matched_alpha_to(
        fg,
        backdrop,
        target,
        fallback_nominal,
    ))
}

/// Returns the opaque sRGB blend of `fg` at `nominal_alpha` over
/// `backdrop` — Flutter's `Color.alphaBlend(fg.withOpacity(a), backdrop)`.
///
/// Some Flutter defaults pre-blend their translucent colour against
/// a surface instead of painting it translucent, so the paint is
/// opaque and uniform over whatever sits underneath. That result
/// cannot be expressed as a translucent tint: solving the alpha
/// against `backdrop` would still composite over the real
/// underlay. The blend is computed in encoded sRGB space and
/// returned as an opaque colour, so Bevy paints the same bytes
/// over any backdrop.
#[must_use]
pub fn srgb_blended_color(fg: Color, backdrop: Color, nominal_alpha: f32) -> Color {
    let nominal = nominal_alpha.clamp(0.0, 1.0);
    let fg = fg.to_srgba();
    let bg = backdrop.to_srgba();
    Color::srgb(
        nominal.mul_add(fg.red - bg.red, bg.red),
        nominal.mul_add(fg.green - bg.green, bg.green),
        nominal.mul_add(fg.blue - bg.blue, bg.blue),
    )
}

/// Returns a colour landing **exactly** on Flutter's sRGB blend
/// of `fg` at `nominal_alpha` over `backdrop`.
///
/// The solve takes the smallest alpha `a` for which
/// `F = (T - (1-a)*B) / a` (linear channels, `T` the sRGB-blend
/// target, `B` the backdrop) lies in `[0, 1]` in every channel,
/// and paints `F` at `a`. Unlike [`srgb_matched_alpha`], which
/// only moves the alpha and
/// so cannot land a saturated foreground exactly (one alpha cannot
/// satisfy every channel), this solve also moves the RGB — the
/// minimum-alpha `F` is in-gamut by construction. Over the assumed
/// `backdrop` the linear blend reproduces `T` byte-for-byte;
/// over any other backdrop the hue shifts slightly (the solved
/// `F` is a different colour than `fg`), so this is for kit
/// defaults painted on the page surface, not for explicit host
/// colours. When the target equals the backdrop (nominal 0, or
/// `fg` over itself) the result is transparent.
#[must_use]
pub fn srgb_exact_color(fg: Color, backdrop: Color, nominal_alpha: f32) -> Color {
    let nominal = nominal_alpha.clamp(0.0, 1.0);
    let fg_srgb = fg.to_srgba();
    let bg_srgb = backdrop.to_srgba();
    let target_srgb = Srgba::new(
        nominal.mul_add(fg_srgb.red - bg_srgb.red, bg_srgb.red),
        nominal.mul_add(fg_srgb.green - bg_srgb.green, bg_srgb.green),
        nominal.mul_add(fg_srgb.blue - bg_srgb.blue, bg_srgb.blue),
        1.0,
    );
    let target = Color::Srgba(target_srgb).to_linear();
    let bg = backdrop.to_linear();
    let needed = |t: f32, b: f32| {
        if t < b {
            if b > 0.0 { (b - t) / b } else { 0.0 }
        } else if t > b {
            if b < 1.0 { (t - b) / (1.0 - b) } else { 0.0 }
        } else {
            0.0
        }
    };
    let alpha = needed(target.red, bg.red)
        .max(needed(target.green, bg.green))
        .max(needed(target.blue, bg.blue))
        .clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return Color::NONE;
    }
    let channel = |t: f32, b: f32| ((1.0 - alpha).mul_add(-b, t) / alpha).clamp(0.0, 1.0);
    Color::LinearRgba(bevy::color::LinearRgba::new(
        channel(target.red, bg.red),
        channel(target.green, bg.green),
        channel(target.blue, bg.blue),
        alpha,
    ))
}

/// Returns a colour landing on Flutter's sRGB blend of `fg` at
/// `nominal_alpha` over BOTH `backdrop` and `ink` backdrops, with
/// one shared alpha and per-channel foreground RGB solved in
/// linear space.
///
/// A translucent bar painted over a page surface and over the
/// label ink beneath it (the picker selection overlay over the
/// centred row) composites against two different backdrops in
/// Flutter; solving for the page alone saturates the foreground
/// RGB to hit that one backdrop byte-exactly, which then tints
/// the ink beneath it. Here the shared alpha and the per-channel
/// foreground RGB minimise the maximum byte error across both
/// ends (each channel's implied alpha differs slightly, so no
/// single alpha is exact everywhere; the minimax keeps every
/// channel within a couple of byte levels at both ends for
/// near-neutral fills). `ink` is treated as opaque.
#[must_use]
pub fn srgb_matched_color_two_backdrops(
    fg: Color,
    backdrop: Color,
    ink: Color,
    nominal_alpha: f32,
) -> Color {
    let nominal = nominal_alpha.clamp(0.0, 1.0);
    if nominal <= 0.0 {
        return Color::NONE;
    }
    if nominal >= 1.0 {
        return fg.with_alpha(1.0);
    }
    let fg_srgb = fg.to_srgba();
    let bg_srgb = backdrop.to_srgba();
    let ink_srgb = ink.to_srgba();
    // Flutter's sRGB-blend targets over each backdrop, in linear space.
    let blend = |bg: Srgba| {
        Color::Srgba(Srgba::new(
            nominal.mul_add(fg_srgb.red - bg.red, bg.red),
            nominal.mul_add(fg_srgb.green - bg.green, bg.green),
            nominal.mul_add(fg_srgb.blue - bg.blue, bg.blue),
            1.0,
        ))
        .to_linear()
    };
    let out_bg = blend(bg_srgb);
    let out_ink = blend(ink_srgb);
    let bg = backdrop.to_linear();
    let ink_lin = ink.to_linear();
    let delta_bg = [
        bg.red - ink_lin.red,
        bg.green - ink_lin.green,
        bg.blue - ink_lin.blue,
    ];
    let den: f32 = delta_bg.iter().map(|b| b * b).sum();
    if den <= f32::EPSILON {
        return srgb_matched_color(fg, backdrop, nominal);
    }
    // Byte-space targets and channels for the minimax search.
    let backs = [
        [bg.red, bg.green, bg.blue],
        [ink_lin.red, ink_lin.green, ink_lin.blue],
    ];
    let wants = [linear_rgb_to_bytes(out_bg), linear_rgb_to_bytes(out_ink)];
    // Coarse-to-fine search over the shared alpha.
    let mut best_alpha = nominal;
    let mut best = two_backdrop_score((backs, wants), nominal);
    let mut step = 0.05_f32;
    for _ in 0..7 {
        for candidate in [best_alpha - step, best_alpha + step] {
            let candidate = candidate.clamp(0.001, 0.999);
            let scored = two_backdrop_score((backs, wants), candidate);
            if scored.0 < best.0 {
                best = scored;
                best_alpha = candidate;
            }
        }
        step /= 2.0;
    }
    let (_, values) = best;
    Color::LinearRgba(bevy::color::LinearRgba::new(
        values[0], values[1], values[2], best_alpha,
    ))
}

/// sRGB byte value (0..=255) of a linear-space channel.
fn linear_to_byte(linear: f32) -> f32 {
    let srgb = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055_f32.mul_add(linear.powf(1.0 / 2.4), -0.055)
    };
    srgb.clamp(0.0, 1.0) * 255.0
}

fn linear_rgb_to_bytes(color: bevy::color::LinearRgba) -> [f32; 3] {
    [
        linear_to_byte(color.red),
        linear_to_byte(color.green),
        linear_to_byte(color.blue),
    ]
}

/// Inputs to [`two_backdrop_score`]: per-backdrop linear channels and
/// the byte-space targets for each backdrop.
type TwoBackdropInputs = ([[f32; 3]; 2], [[f32; 3]; 2]);

/// For a fixed shared alpha, each channel's foreground value
/// minimising the larger of its two byte errors equalises the
/// signed errors (both grow monotonically with the value).
fn best_channel_value(
    (backs, wants): &TwoBackdropInputs,
    alpha: f32,
    channel: usize,
) -> (f32, f32) {
    let err = |value: f32| -> (f32, f32) {
        let mix = |back: f32| linear_to_byte(alpha.mul_add(value - back, back));
        (
            mix(backs[0][channel]) - wants[0][channel],
            mix(backs[1][channel]) - wants[1][channel],
        )
    };
    let (lo_e1, lo_e2) = err(0.0);
    if lo_e1 + lo_e2 >= 0.0 {
        return (0.0, lo_e1.abs().max(lo_e2.abs()));
    }
    let (hi_e1, hi_e2) = err(1.0);
    if hi_e1 + hi_e2 <= 0.0 {
        return (1.0, hi_e1.abs().max(hi_e2.abs()));
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mid = f32::midpoint(lo, hi);
        let (e1, e2) = err(mid);
        if e1 + e2 > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let value = f32::midpoint(lo, hi);
    let (e1, e2) = err(value);
    (value, e1.abs().max(e2.abs()))
}

/// Worst byte error across both backdrops and all channels at
/// `alpha`, with the per-channel foreground values achieving it.
fn two_backdrop_score(inputs: TwoBackdropInputs, alpha: f32) -> (f32, [f32; 3]) {
    let mut worst = 0.0_f32;
    let mut values = [0.0_f32; 3];
    for (channel, slot) in values.iter_mut().enumerate() {
        let (value, error) = best_channel_value(&inputs, alpha, channel);
        *slot = value;
        worst = worst.max(error);
    }
    (worst, values)
}

#[cfg(test)]
mod tests {
    use bevy::color::Alpha as _;
    use bevy::prelude::Color;

    use super::{
        srgb_blended_color, srgb_exact_color, srgb_matched_alpha, srgb_matched_alpha_to,
        srgb_matched_color, srgb_matched_color_to, srgb_matched_color_two_backdrops,
    };

    /// Linear-space blend of `fg` at `alpha` over `bg`, back in sRGB
    /// bytes — what Bevy paints where Flutter paints the sRGB blend.
    #[allow(clippy::cast_possible_truncation, reason = "byte rounding helper")]
    fn painted(fg: Color, alpha: f32, bg: Color) -> [i32; 3] {
        let fg = fg.to_linear();
        let bg = bg.to_linear();
        let mix = |f: f32, b: f32| {
            let linear = alpha.mul_add(f - b, b);
            let srgb = if linear <= 0.003_130_8 {
                linear * 12.92
            } else {
                1.055f32.mul_add(linear.powf(1.0 / 2.4), -0.055)
            };
            (srgb.clamp(0.0, 1.0) * 255.0).round() as i32
        };
        [
            mix(fg.red, bg.red),
            mix(fg.green, bg.green),
            mix(fg.blue, bg.blue),
        ]
    }

    /// Flutter's sRGB blend of `fg` at `alpha` over `bg`, in bytes.
    #[allow(clippy::cast_possible_truncation, reason = "byte rounding helper")]
    fn flutter_painted(fg: Color, alpha: f32, bg: Color) -> [i32; 3] {
        let fg = fg.to_srgba();
        let bg = bg.to_srgba();
        let mix = |f: f32, b: f32| (alpha.mul_add(f - b, b) * 255.0).round() as i32;
        [
            mix(fg.red, bg.red),
            mix(fg.green, bg.green),
            mix(fg.blue, bg.blue),
        ]
    }

    #[test]
    fn srgb_matched_alpha_reproduces_flutter_blends_light_and_dark() {
        let pairs = [
            (
                Color::srgb_u8(0x1D, 0x1B, 0x20),
                Color::srgb_u8(0xFE, 0xF7, 0xFF),
            ),
            (
                Color::srgb_u8(0xE8, 0xE3, 0xEB),
                Color::srgb_u8(0x14, 0x13, 0x17),
            ),
            // The Cupertino tinted pair (system blue over white) and
            // the activity-tick pair (tick grey over white).
            (Color::srgb_u8(0, 122, 255), Color::WHITE),
            (Color::srgb_u8(0x3C, 0x3C, 0x44), Color::WHITE),
        ];
        // Near-neutral pairs solve almost exactly; the saturated
        // blue pair trades channels in the least-squares fit (one
        // alpha cannot land both the red and green channels), so
        // it is checked at the Cupertino nominal alphas with its
        // measured fit bound, still far under the nominal miss
        // asserted below.
        let tolerances = [1, 1, 10, 2];
        let nominals: [&[f32]; 4] = [
            &[0.04, 0.12, 0.18, 0.26, 0.38, 0.58],
            &[0.04, 0.12, 0.18, 0.26, 0.38, 0.58],
            &[0.12, 0.18, 0.26],
            &[0.12, 0.18, 0.26, 0.38, 0.58],
        ];
        for (index, ((fg, bg), tolerance)) in pairs.iter().zip(tolerances).enumerate() {
            for &nominal in nominals[index] {
                let solved = srgb_matched_alpha(*fg, *bg, nominal);
                let got = painted(*fg, solved, *bg);
                let want = flutter_painted(*fg, nominal, *bg);
                let solved_miss = got
                    .iter()
                    .zip(want)
                    .map(|(g, w)| (g - w).abs())
                    .max()
                    .unwrap_or(0);
                for (g, w) in got.iter().zip(want) {
                    assert!(
                        (g - w).abs() <= tolerance,
                        "nominal {nominal}: solved alpha {solved} paints {got:?}, Flutter {want:?}"
                    );
                }
                let naive = painted(*fg, nominal, *bg);
                let miss = naive
                    .iter()
                    .zip(want)
                    .map(|(g, w)| (g - w).abs())
                    .max()
                    .unwrap_or(0);
                assert!(miss >= 2, "nominal {nominal} unexpectedly matches Flutter");
                assert!(
                    solved_miss < miss,
                    "nominal {nominal}: solved miss {solved_miss} not better than nominal {miss}"
                );
            }
        }
        // The colour form keeps the foreground RGB.
        let fg = Color::srgb_u8(0, 122, 255);
        let solved = srgb_matched_color(fg, Color::WHITE, 0.18);
        assert_eq!(solved.to_srgba().red, fg.to_srgba().red, "RGB kept");
        assert!(solved.alpha() > 0.18, "light backdrop raises the alpha");
    }

    #[test]
    fn srgb_matched_alpha_keeps_nominal_at_the_edges() {
        let fg = Color::srgb_u8(0x1D, 0x1B, 0x20);
        let bg = Color::srgb_u8(0xFE, 0xF7, 0xFF);
        assert_eq!(srgb_matched_alpha(fg, bg, 0.0), 0.0);
        assert_eq!(srgb_matched_alpha(fg, bg, 1.0), 1.0);
        // Identical colours: every alpha paints the same byte.
        assert_eq!(srgb_matched_alpha(fg, fg, 0.38), 0.38);
        assert_eq!(srgb_matched_alpha_to(fg, fg, bg, 0.38), 0.38);
    }

    #[test]
    fn srgb_blended_color_is_the_opaque_flutter_blend() {
        let fg = Color::srgb_u8(0x1D, 0x1B, 0x20);
        let bg = Color::srgb_u8(0xFE, 0xF7, 0xFF);
        let blended = srgb_blended_color(fg, bg, 0.38);
        assert_eq!(blended.alpha(), 1.0, "pre-blend is opaque");
        let srgb = blended.to_srgba();
        #[allow(clippy::cast_possible_truncation, reason = "byte rounding helper")]
        let got = [
            (srgb.red * 255.0).round() as i32,
            (srgb.green * 255.0).round() as i32,
            (srgb.blue * 255.0).round() as i32,
        ];
        let want = flutter_painted(fg, 0.38, bg);
        assert_eq!(got, want, "bytes equal Flutter's alphaBlend");
        // Edges: 0 % is the backdrop, 100 % is the foreground.
        assert_eq!(
            painted(srgb_blended_color(fg, bg, 0.0), 1.0, bg),
            [0xFE, 0xF7, 0xFF]
        );
        assert_eq!(
            painted(srgb_blended_color(fg, bg, 1.0), 1.0, bg),
            [0x1D, 0x1B, 0x20]
        );
    }

    #[test]
    fn srgb_exact_color_lands_exactly_on_the_srgb_blend() {
        // Light: system blue at 18% over white (the Cupertino
        // tinted fill). The minimum exact alpha is the red
        // channel's need; the solved colour is (0,178,255) at
        // alpha 0.362 and lands byte-exact.
        let fg = Color::srgb_u8(0, 122, 255);
        let solved = srgb_exact_color(fg, Color::WHITE, 0.18);
        assert!(
            (solved.alpha() - 0.362).abs() < 0.002,
            "exact alpha: {}",
            solved.alpha()
        );
        assert_eq!(
            painted(solved, solved.alpha(), Color::WHITE),
            flutter_painted(fg, 0.18, Color::WHITE),
            "exact colour lands on the sRGB blend (209,231,255)"
        );
        // Dark: system blue at 26% over black (the dark tinted
        // fill arithmetic): alpha 0.055, colour (32,148,255),
        // lands exactly on (3,34,66).
        let dark_fg = Color::srgb_u8(10, 132, 255);
        let dark_solved = srgb_exact_color(dark_fg, Color::BLACK, 0.26);
        assert!(
            (dark_solved.alpha() - 0.055).abs() < 0.002,
            "dark exact alpha: {}",
            dark_solved.alpha()
        );
        assert_eq!(
            painted(dark_solved, dark_solved.alpha(), Color::BLACK),
            flutter_painted(dark_fg, 0.26, Color::BLACK),
            "dark exact colour lands on the sRGB blend (3,34,66)"
        );
        // Near-neutral pairs land exactly too, at every nominal.
        for nominal in [0.04, 0.12, 0.38, 0.58] {
            let grey = Color::srgb_u8(0x3C, 0x3C, 0x44);
            let exact = srgb_exact_color(grey, Color::WHITE, nominal);
            assert_eq!(
                painted(exact, exact.alpha(), Color::WHITE),
                flutter_painted(grey, nominal, Color::WHITE),
                "grey exact at {nominal}"
            );
        }
        // The alpha-only solve cannot do this for saturated blue:
        // its residual is the reason the exact solve exists.
        let alpha_only = srgb_matched_alpha(fg, Color::WHITE, 0.18);
        let miss = painted(fg, alpha_only, Color::WHITE)
            .iter()
            .zip(flutter_painted(fg, 0.18, Color::WHITE))
            .map(|(g, w)| (g - w).abs())
            .max()
            .unwrap_or(0);
        assert!(miss >= 4, "alpha-only miss {miss} unexpectedly exact");
    }

    #[test]
    fn srgb_exact_color_is_transparent_when_target_is_backdrop() {
        let fg = Color::srgb_u8(0, 122, 255);
        assert_eq!(
            srgb_exact_color(fg, Color::WHITE, 0.0).alpha(),
            0.0,
            "nominal 0 paints nothing"
        );
        assert_eq!(
            srgb_exact_color(fg, fg, 0.38).alpha(),
            0.0,
            "foreground over itself needs no paint"
        );
        // Nominal 1 lands on the foreground itself.
        let full = srgb_exact_color(fg, Color::WHITE, 1.0);
        assert_eq!(
            painted(full, full.alpha(), Color::WHITE),
            [0, 122, 255],
            "nominal 1 is the foreground"
        );
    }

    /// A translucent bar over both the page surface and the black
    /// label ink beneath it: one shared alpha/RGB must land within
    /// a couple of byte levels at both ends (the picker selection
    /// overlay over the centred row).
    #[test]
    fn two_backdrops_lands_on_both_ends_light_and_dark() {
        // Light: tertiarySystemFill-like grey-blue at 12% over a
        // white scaffold and over black ink.
        let fg = Color::srgb(118.0 / 255.0, 118.0 / 255.0, 128.0 / 255.0);
        let solved = srgb_matched_color_two_backdrops(fg, Color::WHITE, Color::BLACK, 0.12);
        let alpha = solved.alpha();
        assert!((0.05..0.30).contains(&alpha), "shared alpha {alpha}");
        for (backdrop, name) in [(Color::WHITE, "scaffold"), (Color::BLACK, "ink")] {
            let got = painted(solved, alpha, backdrop);
            let want = flutter_painted(fg, 0.12, backdrop);
            for (g, w) in got.iter().zip(want) {
                assert!(
                    (g - w).abs() <= 2,
                    "light {name}: painted {got:?}, Flutter {want:?}"
                );
            }
        }
        // Dark: the same fill family stronger over a near-black
        // scaffold and under white ink.
        let dark_bg = Color::srgb(0.07, 0.07, 0.07);
        let solved_dark = srgb_matched_color_two_backdrops(fg, dark_bg, Color::WHITE, 0.32);
        let alpha_dark = solved_dark.alpha();
        for (backdrop, name) in [(dark_bg, "scaffold"), (Color::WHITE, "ink")] {
            let got = painted(solved_dark, alpha_dark, backdrop);
            let want = flutter_painted(fg, 0.32, backdrop);
            for (g, w) in got.iter().zip(want) {
                assert!(
                    (g - w).abs() <= 2,
                    "dark {name}: painted {got:?}, Flutter {want:?}"
                );
            }
        }
        // Degenerate ends stay sane.
        assert_eq!(
            srgb_matched_color_two_backdrops(fg, Color::WHITE, Color::BLACK, 0.0),
            Color::NONE
        );
        assert_eq!(
            srgb_matched_color_two_backdrops(fg, Color::WHITE, Color::BLACK, 1.0).alpha(),
            1.0
        );
    }

    #[test]
    fn srgb_matched_color_to_hits_the_target_over_another_backdrop() {
        let fg = Color::srgb_u8(0x1D, 0x1B, 0x20);
        let surface = Color::srgb_u8(0xFE, 0xF7, 0xFF);
        let inactive_painted = srgb_blended_color(fg, surface, 0.12);
        let target = srgb_blended_color(fg, surface, 0.38);
        let solved = srgb_matched_color_to(fg, inactive_painted, target, 0.38);
        let got = painted(fg, solved.alpha(), inactive_painted);
        let want = flutter_painted(fg, 0.38, surface);
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g - w).abs() <= 1,
                "target-solved paints {got:?}, Flutter {want:?}"
            );
        }
    }
}
