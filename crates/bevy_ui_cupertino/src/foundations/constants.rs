//! Shared Cupertino constants, mirroring Flutter's
//! `packages/flutter/lib/src/cupertino/constants.dart`.
//!
//! These are the foundation-wide values components reference instead of
//! duplicating literals:
//!
//! * the 44 pt minimum interactive dimension,
//! * the focus-halo HSL transformation inputs and ring width,
//! * the tinted-button background opacities,
//! * the default button icon size,
//! * the per-size button padding / corner-radius / minimum-size maps,
//! * the button tap-move slop.
//!
//! Values that merely coincide numerically (for example a 44 dp
//! navigation-bar height) keep their own component constants.
//!
//! The button maps below are the single canonical source for those
//! values: the button component re-exports them (so the historical
//! `components::actions` paths keep working) instead of defining its
//! own copies, and hosts may also reference the constants directly.

/// Minimum dimension of any interactive region in logical pixels
/// (`kMinInteractiveDimensionCupertino`, `cupertino/constants.dart:29`).
pub const CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP: f32 = 44.0;

/// Opacity applied to the basis colour before the focus-halo HSL
/// transformation (`kCupertinoFocusColorOpacity`, `constants.dart:40-42`).
pub const CUPERTINO_FOCUS_COLOR_OPACITY: f32 = 0.80;

/// Lightness forced by the focus-halo HSL transformation
/// (`kCupertinoFocusColorBrightness`, `constants.dart:40-42`).
pub const CUPERTINO_FOCUS_COLOR_LIGHTNESS: f32 = 0.69;

/// Saturation forced by the focus-halo HSL transformation
/// (`kCupertinoFocusColorSaturation`, `constants.dart:40-42`).
pub const CUPERTINO_FOCUS_COLOR_SATURATION: f32 = 0.835;

/// Width of the focus halo ring in logical pixels (the 3.5 pt
/// `BorderSide` in `cupertino/cupertino_focus_halo.dart:126-135`).
pub const CUPERTINO_FOCUS_HALO_WIDTH_DP: f32 = 3.5;

/// Light-appearance opacity of a tinted button background
/// (`kCupertinoButtonTintedOpacityLight`, `constants.dart:51`).
pub const CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT: f32 = 0.18;

/// Dark-appearance opacity of a tinted button background
/// (`kCupertinoButtonTintedOpacityDark`, `constants.dart:49`).
pub const CUPERTINO_BUTTON_TINTED_OPACITY_DARK: f32 = 0.26;

/// Default size of icons inside a Cupertino button in logical pixels
/// (`kCupertinoButtonDefaultIconSize`, `constants.dart:57`).
pub const CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP: f32 = 20.0;

/// Horizontal content padding of a small button in logical pixels
/// (`kCupertinoButtonPadding[small]`, `constants.dart:62-68`: 12 dp).
pub const CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP: f32 = 12.0;

/// Vertical content padding of a small button in logical pixels
/// (`kCupertinoButtonPadding[small]`, `constants.dart:62-68`: 6 dp).
pub const CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP: f32 = 6.0;

/// Horizontal content padding of a medium button in logical pixels
/// (`kCupertinoButtonPadding[medium]`, `constants.dart:62-68`: 15 dp).
pub const CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP: f32 = 15.0;

/// Vertical content padding of a medium button in logical pixels
/// (`kCupertinoButtonPadding[medium]`, `constants.dart:62-68`: 10 dp).
pub const CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP: f32 = 10.0;

/// Horizontal content padding of a large button in logical pixels
/// (`kCupertinoButtonPadding[large]`, `constants.dart:62-68`: 20 dp).
pub const CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP: f32 = 20.0;

/// Vertical content padding of a large button in logical pixels
/// (`kCupertinoButtonPadding[large]`, `constants.dart:62-68`: 16 dp).
pub const CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP: f32 = 16.0;

/// Corner radius of a large button in logical pixels
/// (`kCupertinoButtonSizeBorderRadius[large]`, `constants.dart:72-79`:
/// 12 dp).
pub const CUPERTINO_BUTTON_BORDER_RADIUS_DP: f32 = 12.0;

/// Corner radius of small and medium (capsule) buttons in logical
/// pixels (`kCupertinoButtonSizeBorderRadius[small|medium]`,
/// `constants.dart:72-79`: 40 dp).
pub const CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP: f32 = 40.0;

/// Minimum edge length of a small button in logical pixels
/// (`kCupertinoButtonMinSize[small]`, `constants.dart:82-88`: 28 dp).
pub const CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP: f32 = 28.0;

/// Minimum edge length of a medium button in logical pixels
/// (`kCupertinoButtonMinSize[medium]`, `constants.dart:82-88`: 32 dp).
pub const CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP: f32 = 32.0;

/// Minimum edge length of a large button in logical pixels
/// (`kCupertinoButtonMinSize[large]`, `constants.dart:82-88`: 44 dp).
///
/// Numerically equal to
/// [`CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP`] but a distinct Flutter
/// source value (`kCupertinoButtonMinSize`), so it keeps its own
/// constant.
pub const CUPERTINO_BUTTON_MIN_SIZE_DP: f32 = 44.0;

/// Distance a pressed button may move before its pressed opacity changes,
/// in logical pixels (`kCupertinoButtonTapMoveSlop`, `constants.dart:94`).
pub const CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP: f32 = 70.0;

/// Platform default Cupertino button tap-move slop for `platform`
/// in logical pixels.
///
/// Flutter's `CupertinoButton.tapMoveSlop()` (`button.dart:301-308`):
/// 70 dp on iOS/Android/Fuchsia, 0 (exact bounds) on every other
/// platform. Widgets resolve this from the theme's effective target
/// platform ([`super::theme::CupertinoThemeData::effective_target_platform`]);
/// builders keep an explicit override, so hosts can pin either
/// behaviour on any platform.
#[must_use]
pub const fn cupertino_button_default_press_slop(
    platform: super::theme::CupertinoTargetPlatform,
) -> f32 {
    if platform.is_mobile() {
        CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP
    } else {
        0.0
    }
}

/// Compile-target default Cupertino button tap-move slop in logical
/// pixels: [`cupertino_button_default_press_slop`] for
/// [`super::theme::CupertinoTargetPlatform::current`].
pub const CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP: f32 =
    cupertino_button_default_press_slop(super::theme::CupertinoTargetPlatform::current());

#[cfg(test)]
mod tests {
    use super::{
        CUPERTINO_BUTTON_BORDER_RADIUS_DP, CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
        CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP, CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP,
        CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP,
        CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP,
        CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MIN_SIZE_DP,
        CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP, CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP,
        CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP,
        CUPERTINO_BUTTON_TINTED_OPACITY_DARK, CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT,
        CUPERTINO_FOCUS_COLOR_LIGHTNESS, CUPERTINO_FOCUS_COLOR_OPACITY,
        CUPERTINO_FOCUS_COLOR_SATURATION, CUPERTINO_FOCUS_HALO_WIDTH_DP,
        CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP,
    };

    #[test]
    fn constants_match_flutter_constants_dart() {
        // `cupertino/constants.dart:29,40-42,49,57,62-88,94` and the
        // 3.5 pt ring in `cupertino/cupertino_focus_halo.dart:126-135`.
        // The button maps are `kCupertinoButtonPadding` (small 12x6,
        // medium 15x10, large 20x16), `kCupertinoButtonSizeBorderRadius`
        // (small/medium 40, large 12), and `kCupertinoButtonMinSize`
        // (small 28, medium 32, large 44).
        let cases: [(f32, f32); 21] = [
            (CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP, 44.0),
            (CUPERTINO_FOCUS_COLOR_OPACITY, 0.80),
            (CUPERTINO_FOCUS_COLOR_LIGHTNESS, 0.69),
            (CUPERTINO_FOCUS_COLOR_SATURATION, 0.835),
            (CUPERTINO_FOCUS_HALO_WIDTH_DP, 3.5),
            (CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT, 0.18),
            (CUPERTINO_BUTTON_TINTED_OPACITY_DARK, 0.26),
            (CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP, 20.0),
            (CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP, 12.0),
            (CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP, 6.0),
            (CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP, 15.0),
            (CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP, 10.0),
            (CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP, 20.0),
            (CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP, 16.0),
            (CUPERTINO_BUTTON_BORDER_RADIUS_DP, 12.0),
            (CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP, 40.0),
            (CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP, 28.0),
            (CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP, 32.0),
            (CUPERTINO_BUTTON_MIN_SIZE_DP, 44.0),
            (CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP, 70.0),
            (
                CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP,
                if crate::foundations::theme::CupertinoTargetPlatform::current().is_mobile() {
                    70.0
                } else {
                    0.0
                },
            ),
        ];
        for (actual, expected) in cases {
            assert_eq!(actual.to_bits(), expected.to_bits());
        }
    }

    #[test]
    fn button_map_constants_are_single_sourced_across_public_paths() {
        // WP-9/C-12: the foundations constants are canonical; the
        // historical `components::actions` path and the crate-root path
        // must resolve to the very same values (re-exports, not copies)
        // — including the tap-move slop, which used to be defined twice
        // (Flutter `kCupertinoButtonTapMoveSlop`, `constants.dart:94`).
        use crate::CUPERTINO_BUTTON_BORDER_RADIUS_DP as ROOT_BORDER_RADIUS_DP;
        use crate::CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP as ROOT_CAPSULE_RADIUS_DP;
        use crate::CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP as ROOT_LARGE_PADDING_H_DP;
        use crate::CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP as ROOT_LARGE_PADDING_V_DP;
        use crate::CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP as ROOT_MEDIUM_MIN_SIZE_DP;
        use crate::CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP as ROOT_MEDIUM_PADDING_H_DP;
        use crate::CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP as ROOT_MEDIUM_PADDING_V_DP;
        use crate::CUPERTINO_BUTTON_MIN_SIZE_DP as ROOT_MIN_SIZE_DP;
        use crate::CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP as ROOT_SMALL_MIN_SIZE_DP;
        use crate::CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP as ROOT_SMALL_PADDING_H_DP;
        use crate::CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP as ROOT_SMALL_PADDING_V_DP;
        use crate::CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP as ROOT_TAP_MOVE_SLOP_DP;
        use crate::components::actions::CUPERTINO_BUTTON_BORDER_RADIUS_DP as ACTIONS_BORDER_RADIUS_DP;
        use crate::components::actions::CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP as ACTIONS_CAPSULE_RADIUS_DP;
        use crate::components::actions::CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP as ACTIONS_LARGE_PADDING_H_DP;
        use crate::components::actions::CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP as ACTIONS_LARGE_PADDING_V_DP;
        use crate::components::actions::CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP as ACTIONS_MEDIUM_MIN_SIZE_DP;
        use crate::components::actions::CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP as ACTIONS_MEDIUM_PADDING_H_DP;
        use crate::components::actions::CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP as ACTIONS_MEDIUM_PADDING_V_DP;
        use crate::components::actions::CUPERTINO_BUTTON_MIN_SIZE_DP as ACTIONS_MIN_SIZE_DP;
        use crate::components::actions::CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP as ACTIONS_SMALL_MIN_SIZE_DP;
        use crate::components::actions::CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP as ACTIONS_SMALL_PADDING_H_DP;
        use crate::components::actions::CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP as ACTIONS_SMALL_PADDING_V_DP;
        use crate::components::actions::CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP as ACTIONS_TAP_MOVE_SLOP_DP;

        let cases: [(f32, f32, f32); 12] = [
            (
                CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP,
                ACTIONS_SMALL_PADDING_H_DP,
                ROOT_SMALL_PADDING_H_DP,
            ),
            (
                CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP,
                ACTIONS_SMALL_PADDING_V_DP,
                ROOT_SMALL_PADDING_V_DP,
            ),
            (
                CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP,
                ACTIONS_MEDIUM_PADDING_H_DP,
                ROOT_MEDIUM_PADDING_H_DP,
            ),
            (
                CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP,
                ACTIONS_MEDIUM_PADDING_V_DP,
                ROOT_MEDIUM_PADDING_V_DP,
            ),
            (
                CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP,
                ACTIONS_LARGE_PADDING_H_DP,
                ROOT_LARGE_PADDING_H_DP,
            ),
            (
                CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP,
                ACTIONS_LARGE_PADDING_V_DP,
                ROOT_LARGE_PADDING_V_DP,
            ),
            (
                CUPERTINO_BUTTON_BORDER_RADIUS_DP,
                ACTIONS_BORDER_RADIUS_DP,
                ROOT_BORDER_RADIUS_DP,
            ),
            (
                CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
                ACTIONS_CAPSULE_RADIUS_DP,
                ROOT_CAPSULE_RADIUS_DP,
            ),
            (
                CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
                ACTIONS_SMALL_MIN_SIZE_DP,
                ROOT_SMALL_MIN_SIZE_DP,
            ),
            (
                CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP,
                ACTIONS_MEDIUM_MIN_SIZE_DP,
                ROOT_MEDIUM_MIN_SIZE_DP,
            ),
            (
                CUPERTINO_BUTTON_MIN_SIZE_DP,
                ACTIONS_MIN_SIZE_DP,
                ROOT_MIN_SIZE_DP,
            ),
            (
                CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP,
                ACTIONS_TAP_MOVE_SLOP_DP,
                ROOT_TAP_MOVE_SLOP_DP,
            ),
        ];
        for (foundation, actions, root) in cases {
            assert_eq!(foundation.to_bits(), actions.to_bits());
            assert_eq!(foundation.to_bits(), root.to_bits());
        }
    }
}
