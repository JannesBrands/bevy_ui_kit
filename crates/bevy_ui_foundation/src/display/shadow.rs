//! Conversion of Flutter's shadow values to Bevy's.

use bevy::color::{Alpha, Color, Srgba};
use bevy::math::Vec2;
use bevy::ui::{BoxShadow, ShadowStyle, Val};

/// Builds a shadow from the values of a Flutter `BoxShadow`, so that both
/// look the same.
///
/// The values cannot be passed through:
///
/// - Bevy's `blur_radius` is the standard deviation of the blur. Flutter
///   derives that from its radius (`Shadow.convertRadiusToSigma`), so the
///   same number gives a much wider and weaker shadow in Bevy.
/// - Bevy blends in linear space and Flutter in sRGB. The same alpha of
///   black is much weaker in Bevy, on every background.
#[must_use]
pub fn flutter_box_shadow(
    color: Color,
    offset: Vec2,
    blur_radius: f32,
    spread_radius: f32,
) -> ShadowStyle {
    ShadowStyle {
        color: color.with_alpha(linear_alpha_of_black(color.alpha())),
        x_offset: Val::Px(offset.x),
        y_offset: Val::Px(offset.y),
        spread_radius: Val::Px(spread_radius),
        blur_radius: Val::Px(blur_sigma(blur_radius)),
    }
}

/// Builds the shadow of a Flutter `Canvas.drawShadow` elevation as two
/// Bevy [`BoxShadow`] layers: Skia's symmetric ambient shadow under the
/// directional spot shadow.
///
/// `Material` and `PhysicalModel`/`PhysicalShape` do not paint
/// `BoxShadow`s for their elevation; the engine calls `drawShadow`
/// (`PhysicalModel` in `rendering/proxy_box.dart`), which Skia renders
/// as an ambient term (alpha `0.039` of the shadow colour, centred on
/// the shape, blur growing with the occluder height) plus a spot term
/// (alpha `0.25`, the shape projected down from a light at
/// `(0, -1, 600)` with radius `800` — `SkShadowUtils`, wired in
/// `dl_sk_dispatcher.cc`). Converting the separate `kElevationToShadow`
/// table instead would paint the wrong profile: that table only
/// describes widgets that really use `BoxDecoration` shadows.
///
/// Bevy has no shadow mesh, so each term becomes one Gaussian-blurred
/// rounded rect (`blur_radius` is the blur sigma, as in
/// `bevy_ui_render`'s `box_shadow.wesl`). The alphas keep Skia's
/// `ComputeTonalColors` adjustment and the same linear-space alpha
/// conversion as [`flutter_box_shadow`]. The geometry terms are linear
/// in the elevation in dp — spot offset `1.2986·e`, spot spread
/// `-0.20·e`, spot sigma `1.0156·e - 0.1763`, ambient spread
/// `0.3165·e - 0.5326`, ambient sigma `0.1793·e + 0.4068` — fitted
/// against Flutter's rendered reference at 1/3/6/12 dp (the
/// `widget_parity` elevated-button and card cases, device pixel ratio
/// 2): a measured darkness error of about `0.003` (under one 8-bit
/// step RMS), where the uncalibrated Skia radii (`σ = 0.77·e` spot)
/// leave about `0.009`. The dominant terms are proportional to the
/// elevation, so they are device-pixel-ratio independent in logical
/// pixels; only the small intercepts were fitted at ratio 2.
///
/// Non-positive or non-finite elevations paint nothing (the empty
/// [`BoxShadow`]), matching `drawShadow` at elevation `0`.
#[must_use]
pub fn flutter_draw_shadow(elevation_dp: f32, color: Color) -> BoxShadow {
    if !elevation_dp.is_finite() || elevation_dp <= 0.0 {
        return BoxShadow::default();
    }
    let srgb = color.to_srgba();
    let ambient_sigma = 0.1793_f32.mul_add(elevation_dp, 0.4068);
    let ambient_spread = 0.3165_f32.mul_add(elevation_dp, -0.5326);
    let spot_sigma = (1.0156_f32.mul_add(elevation_dp, -0.1763)).max(0.05);
    let spot_spread = (-0.20_f32).mul_add(elevation_dp, 0.0028);
    let spot_offset_y = 1.2986 * elevation_dp;
    BoxShadow(vec![
        ShadowStyle {
            color: tonal_layer_color(srgb, AMBIENT_ALPHA),
            x_offset: Val::Px(0.0),
            y_offset: Val::Px(0.0),
            spread_radius: Val::Px(ambient_spread),
            blur_radius: Val::Px(ambient_sigma),
        },
        ShadowStyle {
            color: tonal_layer_color(srgb, SPOT_ALPHA),
            x_offset: Val::Px(0.0),
            y_offset: Val::Px(spot_offset_y),
            spread_radius: Val::Px(spot_spread),
            blur_radius: Val::Px(spot_sigma),
        },
    ])
}

/// Skia ambient alpha factor of `drawShadow` (`kAmbientAlpha`).
const AMBIENT_ALPHA: f32 = 0.039;
/// Skia spot alpha factor of `drawShadow` (`kSpotAlpha`).
const SPOT_ALPHA: f32 = 0.25;

/// One `drawShadow` layer colour: `ComputeTonalColors` for a black-or-
/// coloured shadow whose alpha is scaled by `alpha_factor`, with the
/// resulting sRGB alpha converted for Bevy's linear blending exactly
/// like [`flutter_box_shadow`] does for a plain `BoxShadow`.
fn tonal_layer_color(srgb: Srgba, alpha_factor: f32) -> Color {
    let in_alpha = (alpha_factor * srgb.alpha).clamp(0.0, 1.0);
    let max_channel = srgb.red.max(srgb.green).max(srgb.blue);
    let min_channel = srgb.red.min(srgb.green).min(srgb.blue);
    let luminance = f32::midpoint(max_channel, min_channel);
    let alpha_adjust = 1.06667_f32
        .mul_add(in_alpha, -2.66667)
        .mul_add(in_alpha, 2.6)
        * in_alpha;
    let color_alpha = (2.3466_f32
        .mul_add(luminance, -4.891_428)
        .mul_add(luminance, 3.544_762)
        * luminance
        * alpha_adjust)
        .clamp(0.0, 1.0);
    let greyscale_alpha = (in_alpha * 0.4_f32.mul_add(-luminance, 1.0)).clamp(0.0, 1.0);
    let color_scale = color_alpha * (1.0 - greyscale_alpha);
    let tonal_alpha = color_scale + greyscale_alpha;
    let unpremul_scale = if tonal_alpha > 0.0 {
        color_scale / tonal_alpha
    } else {
        0.0
    };
    Color::from(Srgba {
        red: unpremul_scale * srgb.red,
        green: unpremul_scale * srgb.green,
        blue: unpremul_scale * srgb.blue,
        alpha: linear_alpha_of_black(tonal_alpha),
    })
}

/// Flutter's `Shadow.convertRadiusToSigma`.
fn blur_sigma(radius: f32) -> f32 {
    if radius > 0.0 {
        radius.mul_add(0.577_35, 0.5)
    } else {
        0.0
    }
}

/// Alpha that darkens in linear space as much as `alpha` does in sRGB.
///
/// Black with alpha `a` leaves `1 - a` of an sRGB value. With the usual
/// gamma of 2.2 that is `(1 - a)^2.2` of the linear value, whatever the
/// background is.
fn linear_alpha_of_black(alpha: f32) -> f32 {
    1.0 - (1.0 - alpha.clamp(0.0, 1.0)).powf(2.2)
}

#[cfg(test)]
mod tests {
    use super::{flutter_box_shadow, flutter_draw_shadow};
    use bevy::color::{Alpha, Color, LinearRgba, Srgba};
    use bevy::math::Vec2;
    use bevy::ui::Val;

    #[test]
    fn a_shadow_darkens_like_flutter_on_every_grey() {
        for alpha in [0.0_f32, 0.12, 0.2, 0.5, 1.0] {
            let shadow = flutter_box_shadow(Color::BLACK.with_alpha(alpha), Vec2::ZERO, 4.0, 0.0);
            for grey in [0.4_f32, 0.8, 1.0] {
                let background = LinearRgba::from(Srgba::rgb(grey, grey, grey)).red;
                let linear = background * (1.0 - shadow.color.alpha());
                let painted = Srgba::from(LinearRgba::rgb(linear, linear, linear)).red;
                let flutter = grey * (1.0 - alpha);
                assert!(
                    (painted - flutter).abs() < 0.02,
                    "alpha {alpha} on {grey}: {painted} instead of {flutter}"
                );
            }
        }
    }

    #[allow(
        clippy::panic,
        reason = "unit-test helper extracts pixel geometry; a non-pixel variant must fail the test"
    )]
    fn px(value: Val) -> f32 {
        match value {
            Val::Px(px) => px,
            other => panic!("expected pixel geometry, got {other:?}"),
        }
    }

    #[test]
    fn draw_shadow_paints_skia_ambient_and_spot_layers() {
        // `Canvas.drawShadow` at 6 dp for an opaque black shadow colour:
        // a centred ambient layer (sRGB alpha 0.039, converted for
        // linear blending) under a spot layer (0.25) projected down
        // and blurred, with the calibrated geometry. A single generic
        // BoxShadow (the old `PhysicalModel` mapping) has one layer at
        // half the elevation with the colour's own alpha instead.
        let shadow = flutter_draw_shadow(6.0, Color::BLACK);
        assert_eq!(shadow.0.len(), 2, "ambient + spot");
        let linear = |alpha: f32| 1.0 - (1.0 - alpha).powf(2.2);
        let (ambient, spot) = (&shadow.0[0], &shadow.0[1]);
        assert!((ambient.color.alpha() - linear(0.039)).abs() < 1e-6);
        assert!((spot.color.alpha() - linear(0.25)).abs() < 1e-6);
        assert_eq!(px(ambient.y_offset), 0.0);
        assert!((px(ambient.blur_radius) - 1.4826).abs() < 1e-3);
        assert!((px(ambient.spread_radius) - 1.3664).abs() < 1e-3);
        assert!((px(spot.y_offset) - 7.7916).abs() < 1e-3);
        assert!((px(spot.spread_radius) - (-1.1972)).abs() < 1e-3);
        assert!((px(spot.blur_radius) - 5.9174).abs() < 1e-3);
        assert_eq!(spot.x_offset, Val::Px(0.0));
    }

    #[test]
    fn draw_shadow_is_empty_without_elevation() {
        for elevation in [0.0, -3.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                flutter_draw_shadow(elevation, Color::BLACK).0.len(),
                0,
                "elevation {elevation} paints nothing"
            );
        }
        // A fully transparent shadow colour stays invisible.
        let transparent = flutter_draw_shadow(6.0, Color::NONE);
        assert!(transparent.0.iter().all(|layer| layer.color.alpha() == 0.0));
    }

    #[test]
    fn draw_shadow_tonal_alpha_keeps_black_simple_and_colours_saturated() {
        // `ComputeTonalColors`: for black the tonal alpha is the raw
        // factor × colour alpha; for saturated red at the spot factor
        // the tonal alpha rises above the input alpha while the red
        // component is scaled down (the Impeller/Skia port values).
        let srgb = |color: Color| color.to_srgba();
        let black_spot = flutter_draw_shadow(6.0, Color::BLACK).0[1].color;
        assert!((srgb(black_spot).red - 0.0).abs() < 1e-6);
        let red = Color::srgb(1.0, 0.0, 0.0);
        let red_spot = srgb(flutter_draw_shadow(6.0, red).0[1].color);
        assert!(
            (red_spot.red - 0.628).abs() < 0.01,
            "spot red scaled by tonal unpremultiply: {}",
            red_spot.red
        );
        // Stored alpha is the linear-space conversion of tonal ≈ 0.537.
        let expected = 1.0 - (1.0_f32 - 0.537).powf(2.2);
        assert!(
            (red_spot.alpha - expected).abs() < 0.01,
            "spot tonal alpha converted: {} instead of {expected}",
            red_spot.alpha
        );
    }

    #[test]
    fn draw_shadow_geometry_is_continuous_and_linear_in_elevation() {
        // Hover/press tweens (1 → 3 dp, 1 → 6 dp) sample every
        // intermediate elevation, so no parameter may jump or kink:
        // a quarter-dp step changes the spot offset by at most the
        // per-dp slope × step (plus float slack), and the second
        // difference stays at zero across the whole 0.5..12 dp range
        // (the old `kElevationToShadow` anchor interpolation kinked
        // at every anchor). Spot/ambient sigmas grow monotonically.
        let params = |e: f32| {
            let shadow = flutter_draw_shadow(e, Color::BLACK);
            [
                px(shadow.0[0].blur_radius),
                px(shadow.0[0].spread_radius),
                px(shadow.0[1].blur_radius),
                px(shadow.0[1].spread_radius),
                px(shadow.0[1].y_offset),
            ]
        };
        let mut previous = params(0.5);
        let mut e = 0.5;
        for _ in 1..=46 {
            e += 0.25;
            let current = params(e);
            for (now, before) in current.iter().zip(previous.iter()) {
                assert!(
                    (now - before).abs() <= 0.45,
                    "jump at {e} dp: {before} -> {now}"
                );
            }
            previous = current;
        }
        for index in 0..5 {
            let second =
                2.0_f32.mul_add(-params(6.0)[index], params(6.25)[index]) + params(5.75)[index];
            assert!(second.abs() < 1e-3, "kink at 6 dp in parameter {index}");
        }
        let mut last_spot_sigma = 0.0;
        let mut last_spot_y = 0.0;
        for step in 1..=48_u16 {
            let e = 0.25 * f32::from(step);
            let [_, _, sigma, _, y] = params(e);
            assert!(sigma >= last_spot_sigma, "spot sigma shrinks at {e} dp");
            assert!(y >= last_spot_y, "spot offset shrinks at {e} dp");
            last_spot_sigma = sigma;
            last_spot_y = y;
        }
    }

    #[test]
    fn the_blur_radius_becomes_a_standard_deviation() {
        let blur =
            |radius| flutter_box_shadow(Color::BLACK, Vec2::new(1.0, 2.0), radius, 3.0).blur_radius;
        assert_eq!(blur(0.0), Val::Px(0.0));
        assert_eq!(blur(10.0), Val::Px(10.0_f32.mul_add(0.577_35, 0.5)));
        let shadow = flutter_box_shadow(Color::BLACK, Vec2::new(1.0, 2.0), 4.0, 3.0);
        assert_eq!(shadow.x_offset, Val::Px(1.0));
        assert_eq!(shadow.y_offset, Val::Px(2.0));
        assert_eq!(shadow.spread_radius, Val::Px(3.0));
    }
}
