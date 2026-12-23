//! Motion & Animation foundation samples (FND-M01 through FND-M28).

mod common;
mod controllers;
mod curves_springs;
mod implicit_a;
mod implicit_b;
mod media_tween;

use crate::runtime::SampleContext;

/// Dispatches a route to the matching Motion & Animation sample.
///
/// Returns whether a sample handled the route.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "foundation-animatedbox" => implicit_a::animated_box(cx),
        "foundation-animatedopacity" => implicit_a::animated_opacity(cx),
        "foundation-animatedpadding" => implicit_a::animated_padding(cx),
        "foundation-animatedpositioned" => implicit_a::animated_positioned(cx),
        "foundation-animatedphysicalmodel" => implicit_a::animated_physical_model(cx),
        "foundation-animatedfractionallysizedbox" => {
            implicit_a::animated_fractionally_sized_box(cx)
        }
        "foundation-animateddefaulttextstyle-animatedtextstyle" => {
            implicit_a::animated_default_text_style(cx)
        }
        "foundation-animatedrotation" => implicit_b::animated_rotation(cx),
        "foundation-animatedscale" => implicit_b::animated_scale(cx),
        "foundation-animatedslide" => implicit_b::animated_slide(cx),
        "foundation-animatedsize" => implicit_b::animated_size(cx),
        "foundation-animatedcrossfade" => implicit_b::animated_cross_fade(cx),
        "foundation-animatedswitcher" => implicit_b::animated_switcher(cx),
        "foundation-animatedvisibility" => implicit_b::animated_visibility(cx),
        "foundation-hero" => media_tween::hero(cx),
        "foundation-fadeinimage" => media_tween::fade_in_image(cx),
        "foundation-tweenanimationbuilder" => media_tween::tween_animation_builder(cx),
        "foundation-tweencoloranimationbuilder" => media_tween::tween_color_animation_builder(cx),
        "foundation-animationcontroller" => controllers::animation_controller(cx),
        "foundation-animationvalue-explicit-handles" => {
            controllers::animation_value_explicit_handles(cx)
        }
        "foundation-fadetransition" => controllers::fade_transition(cx),
        "foundation-slidetransition" => controllers::slide_transition(cx),
        "foundation-scaletransition" => controllers::scale_transition(cx),
        "foundation-tweens-tweensequence" => curves_springs::tweens_tween_sequence(cx),
        "foundation-easingcurve-curvedanimation" => {
            curves_springs::easing_curve_curved_animation(cx)
        }
        "foundation-springs-simulations" => curves_springs::springs_simulations(cx),
        "foundation-uimotionconfig-reducedmotion" => {
            curves_springs::ui_motion_config_reduced_motion(cx)
        }
        "foundation-animatedtransformstate-transform-interpolation" => {
            curves_springs::animated_transform_state(cx)
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUTES: [&str; 28] = [
        "foundation-animatedbox",
        "foundation-animatedopacity",
        "foundation-animatedpadding",
        "foundation-animatedpositioned",
        "foundation-animatedphysicalmodel",
        "foundation-animatedfractionallysizedbox",
        "foundation-animateddefaulttextstyle-animatedtextstyle",
        "foundation-animatedrotation",
        "foundation-animatedscale",
        "foundation-animatedslide",
        "foundation-animatedsize",
        "foundation-animatedcrossfade",
        "foundation-animatedswitcher",
        "foundation-animatedvisibility",
        "foundation-hero",
        "foundation-fadeinimage",
        "foundation-tweenanimationbuilder",
        "foundation-tweencoloranimationbuilder",
        "foundation-animationcontroller",
        "foundation-animationvalue-explicit-handles",
        "foundation-fadetransition",
        "foundation-slidetransition",
        "foundation-scaletransition",
        "foundation-tweens-tweensequence",
        "foundation-easingcurve-curvedanimation",
        "foundation-springs-simulations",
        "foundation-uimotionconfig-reducedmotion",
        "foundation-animatedtransformstate-transform-interpolation",
    ];

    #[test]
    fn motion_routes_are_unique() {
        assert_eq!(ROUTES.len(), 28);
        for (index, route) in ROUTES.iter().enumerate() {
            assert!(
                !ROUTES[..index].contains(route),
                "duplicate motion route {route}"
            );
        }
    }
}
