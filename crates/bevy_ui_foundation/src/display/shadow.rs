//! Conversion of Flutter's shadow values to Bevy's.

use bevy::color::{Alpha, Color};
use bevy::math::Vec2;
use bevy::ui::{ShadowStyle, Val};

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
    use super::flutter_box_shadow;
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
