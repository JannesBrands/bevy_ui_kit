//! Scaffold-backdrop sRGB solves for button fills and the press
//! fade: Flutter blends translucent colours in encoded sRGB while
//! Bevy blends in linear space, so the nominal alphas are
//! re-solved against the theme scaffold colour (the assumed
//! backdrop) quadrant by quadrant.

use bevy::color::{Alpha as _, Color};

use super::button::{CupertinoButton, CupertinoButtonVariant};
use crate::foundations::colors::{
    CupertinoBrightness, CupertinoDynamicColor, CupertinoUserInterfaceLevel,
};
use crate::foundations::theme::CupertinoThemeData;

/// Re-solves `color`'s alpha quadrant by quadrant against the
/// theme's scaffold colour, applying `solve` to each
/// (foreground, scaffold, brightness) triple.
///
/// The scaffold is the assumed backdrop: a button normally sits on
/// the page background, so solving against it lands Flutter's sRGB
/// blend byte-for-byte there (within the least-squares fit) and
/// degrades smoothly over other backdrops. The foreground RGB is
/// never altered. Because every appearance quadrant is solved
/// against its own quadrant's scaffold, a light/dark switch
/// re-solves through the ordinary binding resolution with no
/// extra system.
pub(super) fn solved_against_scaffold(
    color: &CupertinoDynamicColor,
    theme: &CupertinoThemeData,
    solve: impl Fn(Color, Color, CupertinoBrightness) -> Color,
) -> CupertinoDynamicColor {
    use CupertinoBrightness::{Dark, Light};
    use CupertinoUserInterfaceLevel::{Base, Elevated};
    let scaffold = &theme.scaffold_background_color;
    let quadrant = |brightness: CupertinoBrightness,
                    high_contrast: bool,
                    level: CupertinoUserInterfaceLevel| {
        solve(
            color.resolve(brightness, high_contrast, level),
            scaffold.resolve(brightness, high_contrast, level),
            brightness,
        )
    };
    CupertinoDynamicColor {
        color: quadrant(Light, false, Base),
        dark_color: quadrant(Dark, false, Base),
        high_contrast_color: quadrant(Light, true, Base),
        dark_high_contrast_color: quadrant(Dark, true, Base),
        elevated_color: quadrant(Light, false, Elevated),
        dark_elevated_color: quadrant(Dark, false, Elevated),
        high_contrast_elevated_color: quadrant(Light, true, Elevated),
        dark_high_contrast_elevated_color: quadrant(Dark, true, Elevated),
    }
}

/// Returns the tinted background for `primary`: 18 % alpha in light mode and
/// 26 % in dark mode (`kCupertinoButtonTintedOpacityLight/Dark`,
/// `constants.dart:51`), each re-solved against the scaffold colour
/// (see [`solved_against_scaffold`]) so Bevy's linear blend lands
/// on Flutter's sRGB blend over the page background.
pub(super) fn tinted_background(
    primary: &CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> CupertinoDynamicColor {
    solved_against_scaffold(primary, theme, |fg, bg, brightness| {
        let nominal = match brightness {
            CupertinoBrightness::Light => {
                crate::foundations::constants::CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT
            }
            CupertinoBrightness::Dark => {
                crate::foundations::constants::CUPERTINO_BUTTON_TINTED_OPACITY_DARK
            }
        };
        fg.with_alpha(bevy_ui_foundation::srgb_matched_alpha(fg, bg, nominal))
    })
}

/// Returns the Bevy `UiOpacity` value whose linear blend over the
/// scaffold backdrop lands on Flutter's `FadeTransition` result at
/// `nominal_opacity` (`button.dart:342-349`, sRGB opacity).
///
/// The fade composites the whole button over the page, so one
/// representative colour stands for it: the resolved background
/// when the button has one (its solved alpha `a_s` already encodes
/// the rest-state tint), else the label foreground. The needed
/// product alpha for Flutter's `nominal * rest_alpha` blend is
/// solved against the scaffold and divided by `a_s`, because
/// `UiOpacity` multiplies the already-solved alpha. Fill pixels
/// then match Flutter's fade exactly (within the least-squares
/// fit); label pixels over a contrasting fill follow the same
/// scalar and stay close. Explicit colours keep their RGB.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared with the fade step in context_menu_runtime"
)]
pub(crate) fn solved_fade_opacity(
    button: &CupertinoButton,
    theme: &CupertinoThemeData,
    nominal_opacity: f32,
) -> f32 {
    let nominal = nominal_opacity.clamp(0.0, 1.0);
    if nominal <= 0.0 || nominal >= 1.0 {
        return nominal;
    }
    let scaffold = theme.resolved_scaffold_background_color();
    let (fg, rest_alpha) = button.resolved_background(theme).map_or_else(
        || {
            (
                theme.resolved_color(&button.resolved_foreground(theme)),
                1.0,
            )
        },
        |background| {
            let resolved = theme.resolved_color(&background);
            let rest_alpha = if !button.disabled && button.variant == CupertinoButtonVariant::Tinted
            {
                match theme.resolved_brightness() {
                    CupertinoBrightness::Light => {
                        crate::foundations::constants::CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT
                    }
                    CupertinoBrightness::Dark => {
                        crate::foundations::constants::CUPERTINO_BUTTON_TINTED_OPACITY_DARK
                    }
                }
            } else {
                resolved.alpha()
            };
            (resolved, rest_alpha)
        },
    );
    let bevy_alpha = fg.alpha();
    if bevy_alpha <= 0.0 {
        return nominal;
    }
    let product = bevy_ui_foundation::srgb_matched_alpha(fg, scaffold, nominal * rest_alpha);
    (product / bevy_alpha).clamp(0.0, 1.0)
}
