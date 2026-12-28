//! Material Design 3 state-layer opacity tokens and priority resolution.
//!
//! A state layer is a translucent foreground overlay tinted with the widget's
//! `on*` color. Material Design 3 shows at most one state layer at a time;
//! [`StateLayerTokens::opacity_for`] applies the official precedence.
//!
//! The precedence follows Flutter's `ButtonStyle` resolution order
//! (pressed → hovered → focused, `elevated_button.dart:551-560`): a hovered
//! layer (`0.08`) therefore wins over the focused layer (`0.10`) when the
//! pointer rests on a focused widget.
//!
//! The dragged layer (`0.16`) outranks pressed, matching Flutter's
//! `WidgetState.dragged` (`widget_state.dart:187-191`).

use bevy::color::Alpha as _;
use bevy::prelude::Color;

use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::Md3ColorScheme;

/// State-layer opacity while a pointer hovers the widget.
pub const HOVER_OPACITY: f32 = 0.08;
/// State-layer opacity while the widget owns keyboard focus.
pub const FOCUS_OPACITY: f32 = 0.10;
/// State-layer opacity while the widget is pressed.
pub const PRESSED_OPACITY: f32 = 0.10;
/// State-layer opacity while the widget is dragged.
pub const DRAGGED_OPACITY: f32 = 0.16;
/// Content opacity of a disabled widget.
pub const DISABLED_CONTENT_OPACITY: f32 = 0.38;
/// Container opacity of a disabled widget.
pub const DISABLED_CONTAINER_OPACITY: f32 = 0.12;

/// Returns the alpha that makes Bevy's linear-space blend of `fg` over
/// `backdrop` land on Flutter's sRGB blend of `fg` at `nominal_alpha`.
///
/// Flutter composites translucent colours in encoded sRGB space
/// (`Color.alphaBlend`, `withOpacity` paints), while Bevy composites
/// in linear space, where the same alpha of a dark tint over a light
/// surface barely darkens (light scheme: `onSurface` at `0.38` over
/// `surface` paints about 37/255 too pale) and a light tint over a
/// dark surface overshoots in the other direction. The returned
/// alpha is the least-squares fit of `fg` over `backdrop` in linear
/// space against the wanted sRGB result — the CPU analogue of
/// `hover_layer_color` (text inputs) and of the ripple shader's
/// `for_linear_target`, both of which re-solve per backdrop. Keeping
/// `fg`'s RGB and moving only the alpha stays well-behaved when the
/// real backdrop differs from the assumed one (no recoloured hue to
/// drag across an edge).
///
/// The match is exact (within a byte) only over the assumed
/// `backdrop`; over other backdrops the error grows smoothly, which
/// callers accept by solving against the scheme `surface` (see
/// [`disabled_color`]). At glyph edges (coverage below 1) no single
/// alpha can match every coverage — the core-solved alpha still
/// reduces the error at every coverage level, just not to zero.
#[must_use]
pub fn srgb_matched_alpha(fg: Color, backdrop: Color, nominal_alpha: f32) -> f32 {
    let nominal = nominal_alpha.clamp(0.0, 1.0);
    if nominal <= 0.0 || nominal >= 1.0 {
        return nominal;
    }
    let fg_srgb = fg.to_srgba();
    let bg_srgb = backdrop.to_srgba();
    let desired = Color::Srgba(bevy::color::Srgba::new(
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
/// Flutter's: Flutter
/// paints the slider's active and inactive spans disjointly over
/// the surface, while the kit composites the active segment over
/// the inactive track node — target is Flutter's blend over the
/// surface, backdrop is the kit's real underlay. `fallback_nominal`
/// is returned when foreground and backdrop coincide (every alpha
/// paints the same colour).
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

/// Returns the disabled `onSurface` tint at Flutter's nominal
/// `nominal_alpha`, re-solved so Bevy's linear blend over the scheme
/// `surface` equals Flutter's sRGB blend over that surface.
///
/// This is the disabled-paint counterpart of the ripple shader's
/// per-backdrop solve: the scheme surface is the backdrop a widget
/// on a plain scaffold actually sits on, and solving at resolution
/// time (spawn, state sync, theme sync) keeps idle frames free of
/// any recomputation. Host backdrops far from `surface` (a coloured
/// card, a photo) shift the painted result by single-digit bytes —
/// far less than the 13–51/255 error of the nominal alpha — but a
/// widget that must track a changing backdrop exactly belongs on a
/// per-backdrop paint path (the ripple material) instead.
#[must_use]
pub fn disabled_color(scheme: &Md3ColorScheme, nominal_alpha: f32) -> Color {
    disabled_color_for(scheme, scheme.on_surface, nominal_alpha)
}

/// Returns `fg` at Flutter's nominal `nominal_alpha`, re-solved so
/// Bevy's linear blend over `backdrop` equals Flutter's sRGB blend
/// over that backdrop (see [`srgb_matched_alpha`]).
///
/// For the disabled default tints whose foreground is not `onSurface`
/// (a themed token, `surfaceContainerHighest`, `onSurfaceVariant`, …)
/// or whose real backdrop is not the scheme `surface` (a snack bar's
/// `inverseSurface`, a card fill, a menu panel): solving against the
/// scheme surface there would aim at the wrong backdrop and can move
/// the painted result the wrong way, so callers pass the backdrop
/// they paint over.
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
/// the surface instead of painting it translucent (the 2023/M2
/// slider's `disabledThumbColor` is
/// `alphaBlend(onSurface.withOpacity(0.38), surface)`), so the paint
/// is opaque and uniform over whatever sits underneath (the slider
/// track). That result cannot be expressed as a translucent tint:
/// solving the alpha against `backdrop` would still composite over
/// the real underlay. The blend is computed in encoded sRGB space
/// and returned as an opaque colour, so Bevy paints the same bytes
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

/// Returns the disabled tint of foreground `fg` at Flutter's nominal
/// `nominal_alpha`, re-solved against the scheme `surface` (see
/// [`disabled_color`] for the backdrop caveat).
#[must_use]
pub fn disabled_color_for(scheme: &Md3ColorScheme, fg: Color, nominal_alpha: f32) -> Color {
    srgb_matched_color(fg, scheme.surface, nominal_alpha)
}

/// Per-surface state-layer alphas fed into [`StateLayerTokens::resolve`].
///
/// The resolver owns the *order* (disabled > dragged > pressed > hovered >
/// focused); callers supply only the *values* their surface kind paints.
/// M3 buttons/FAB use [`Self::M3`] (`0.08`/`0.10`/`0.16`/`0.10`).
///
/// Plain Flutter `InkWell` surfaces use their fade component's hover/focus
/// targets (`0.04`/`0.12` from `ThemeData.hoverColor`/`focusColor`,
/// `theme_data.dart:467-468`) with the pressed/dragged tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateLayerAlphas {
    /// Alpha while the widget is dragged.
    pub dragged: f32,
    /// Alpha while the widget is pressed.
    pub pressed: f32,
    /// Alpha while the widget is hovered.
    pub hovered: f32,
    /// Alpha while the widget owns keyboard focus.
    pub focused: f32,
}

impl StateLayerAlphas {
    /// The Material Design 3 button/FAB alphas (`0.16`/`0.10`/`0.08`/`0.10`).
    pub const M3: Self = Self {
        dragged: DRAGGED_OPACITY,
        pressed: PRESSED_OPACITY,
        hovered: HOVER_OPACITY,
        focused: FOCUS_OPACITY,
    };

    /// Creates per-surface alphas in priority order: dragged, pressed,
    /// hovered, focused.
    #[must_use]
    pub const fn new(dragged: f32, pressed: f32, hovered: f32, focused: f32) -> Self {
        Self {
            dragged,
            pressed,
            hovered,
            focused,
        }
    }
}

/// Namespace for the Material Design 3 state-layer opacity tokens.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StateLayerTokens;

impl StateLayerTokens {
    /// Hover opacity, `0.08`.
    pub const HOVER: f32 = HOVER_OPACITY;
    /// Focus opacity, `0.10`.
    pub const FOCUS: f32 = FOCUS_OPACITY;
    /// Pressed opacity, `0.10`.
    pub const PRESSED: f32 = PRESSED_OPACITY;
    /// Dragged opacity, `0.16`.
    pub const DRAGGED: f32 = DRAGGED_OPACITY;
    /// Disabled content opacity, `0.38`.
    pub const DISABLED_CONTENT: f32 = DISABLED_CONTENT_OPACITY;
    /// Disabled container opacity, `0.12`.
    pub const DISABLED_CONTAINER: f32 = DISABLED_CONTAINER_OPACITY;

    /// Creates the (zero-sized) token helper.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Resolves the single active state layer for `state` from per-surface
    /// `alphas`.
    ///
    /// This is the one priority definition every paint path delegates to:
    /// disabled (`0.0`, content/container opacity applies instead), then
    /// dragged, pressed, hovered, focused, and finally enabled (`0.0`).
    ///
    /// It mirrors Flutter's `ButtonStyle` overlay resolution
    /// (`elevated_button.dart:548-560`: pressed → hovered → focused, so a
    /// hovered+focused widget paints the hover alpha).
    #[must_use]
    pub const fn resolve(state: &Md3InteractionState, alphas: StateLayerAlphas) -> f32 {
        if state.disabled {
            0.0
        } else if state.dragged {
            alphas.dragged
        } else if state.pressed {
            alphas.pressed
        } else if state.hovered {
            alphas.hovered
        } else if state.focused {
            alphas.focused
        } else {
            0.0
        }
    }

    /// Resolves the M3 button/FAB state layer for `state`.
    ///
    /// Priority: disabled (`0.0`, content/container opacity applies instead),
    /// then dragged (`0.16`), pressed (`0.10`), hovered (`0.08`), focused
    /// (`0.10`), and finally enabled (`0.0`); delegates to [`Self::resolve`]
    /// with [`StateLayerAlphas::M3`].
    #[must_use]
    pub const fn opacity_for(state: &Md3InteractionState) -> f32 {
        Self::resolve(state, StateLayerAlphas::M3)
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Color;

    use super::{StateLayerAlphas, StateLayerTokens};
    use crate::core::interaction::Md3InteractionState;

    #[test]
    fn token_values_match_m3() {
        assert_eq!(StateLayerTokens::HOVER.to_bits(), 0.08f32.to_bits());
        assert_eq!(StateLayerTokens::FOCUS.to_bits(), 0.10f32.to_bits());
        assert_eq!(StateLayerTokens::PRESSED.to_bits(), 0.10f32.to_bits());
        assert_eq!(StateLayerTokens::DRAGGED.to_bits(), 0.16f32.to_bits());
        assert_eq!(
            StateLayerTokens::DISABLED_CONTENT.to_bits(),
            0.38f32.to_bits()
        );
        assert_eq!(
            StateLayerTokens::DISABLED_CONTAINER.to_bits(),
            0.12f32.to_bits()
        );
    }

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
        use bevy::color::Alpha as _;

        use super::{disabled_color, srgb_matched_alpha};
        use crate::foundations::color::Md3ColorScheme;

        // The parity scheme pair (seed #6750A4): light `onSurface`
        // #1D1B20 over near-white `surface`, and its dark inverse.
        let pairs = [
            (
                Color::srgb_u8(0x1D, 0x1B, 0x20),
                Color::srgb_u8(0xFE, 0xF7, 0xFF),
            ),
            (
                Color::srgb_u8(0xE8, 0xE3, 0xEB),
                Color::srgb_u8(0x14, 0x13, 0x17),
            ),
        ];
        for (fg, bg) in pairs {
            for nominal in [0.04, 0.12, 0.38] {
                let solved = srgb_matched_alpha(fg, bg, nominal);
                let got = painted(fg, solved, bg);
                let want = flutter_painted(fg, nominal, bg);
                for (g, w) in got.iter().zip(want) {
                    assert!(
                        (g - w).abs() <= 1,
                        "nominal {nominal}: solved alpha {solved} paints {got:?}, Flutter {want:?}"
                    );
                }
                // The nominal alpha itself must miss by a wide margin,
                // or this test would pass on the old behaviour too.
                let naive = painted(fg, nominal, bg);
                let miss = naive
                    .iter()
                    .zip(want)
                    .map(|(g, w)| (g - w).abs())
                    .max()
                    .unwrap_or(0);
                assert!(miss >= 4, "nominal {nominal} unexpectedly matches Flutter");
            }
        }

        // `disabled_color` solves against the scheme surface and keeps
        // the foreground RGB: a light scheme raises the alpha above
        // nominal, a dark scheme lowers it below.
        let light = Md3ColorScheme::default_light();
        let raised = disabled_color(&light, 0.38);
        assert!(
            raised.alpha() > 0.38,
            "light disabled alpha rises: {raised:?}"
        );
        let dark = Md3ColorScheme::default_dark();
        let lowered = disabled_color(&dark, 0.38);
        assert!(
            lowered.alpha() < 0.38,
            "dark disabled alpha falls: {lowered:?}"
        );
        assert_eq!(
            raised.to_srgba().red,
            light.on_surface.to_srgba().red,
            "foreground RGB is kept"
        );
    }

    #[test]
    fn disabled_helpers_match_flutter_for_other_foregrounds_and_backdrops() {
        use bevy::color::Alpha as _;

        use super::{disabled_color_for, srgb_matched_color};
        use crate::foundations::color::{Md3ColorScheme, SemanticToken};

        let light = Md3ColorScheme::default_light();
        // A non-`onSurface` foreground (`onSurfaceVariant`, the bar/drawer
        // disabled role) solved against the scheme surface.
        for token in [SemanticToken::OnSurfaceVariant, SemanticToken::OnPrimary] {
            let fg = light.color(token);
            for nominal in [0.12, 0.38] {
                let solved = disabled_color_for(&light, fg, nominal);
                assert_eq!(solved.to_srgba().red, fg.to_srgba().red, "RGB kept");
                let got = painted(fg, solved.alpha(), light.surface);
                let want = flutter_painted(fg, nominal, light.surface);
                for (g, w) in got.iter().zip(want) {
                    assert!(
                        (g - w).abs() <= 1,
                        "{token:?} nominal {nominal}: solved paints {got:?}, Flutter {want:?}"
                    );
                }
            }
        }
        // An inverted backdrop (snack-bar action on `inverseSurface`):
        // solving against the light scheme `surface` instead would aim
        // at the wrong backdrop, the explicit-backdrop helper lands on
        // Flutter's blend.
        let fg = light.color(SemanticToken::InverseOnSurface);
        let bg = light.color(SemanticToken::InverseSurface);
        let solved = srgb_matched_color(fg, bg, 0.38);
        let got = painted(fg, solved.alpha(), bg);
        let want = flutter_painted(fg, 0.38, bg);
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g - w).abs() <= 1,
                "inverse backdrop: solved paints {got:?}, Flutter {want:?}"
            );
        }
        let naive = painted(fg, 0.38, bg);
        let miss = naive
            .iter()
            .zip(want)
            .map(|(g, w)| (g - w).abs())
            .max()
            .unwrap_or(0);
        assert!(miss >= 4, "nominal 0.38 unexpectedly matches Flutter");
    }

    #[test]
    fn srgb_blended_color_is_the_opaque_flutter_blend() {
        use bevy::color::Alpha as _;

        use super::srgb_blended_color;

        // The 2023 slider thumb: `alphaBlend(onSurface@38%, surface)` is
        // opaque, so it paints the same (168,163,170)-class bytes over
        // the active track as over the surface — a translucent solved
        // tint would darken over the track instead.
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
        // Opaque: painting it over the dark disabled active track
        // still lands on the same bytes (the uniform Flutter thumb).
        let track = Color::srgb_u8(0xA8, 0xA3, 0xAA);
        assert_eq!(painted(blended, 1.0, track), want);
        // Edges: 0 % is the backdrop, 100 % is the foreground (byte-wise;
        // the sRGB round-trip through linear is not float-exact).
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
    fn srgb_matched_color_to_hits_the_surface_target_over_another_backdrop() {
        use bevy::color::Alpha as _;

        use super::{srgb_blended_color, srgb_matched_alpha, srgb_matched_color_to};

        // The disabled slider stack: Flutter paints the active span
        // as onSurface@38% over the surface (168,163,170-class bytes),
        // the kit composites it over the painted inactive track
        // (onSurface@12% over surface). Solving the nominal alpha
        // against the inactive backdrop targets the wrong bytes
        // (151-class); solving *to* the surface-blend target over
        // the inactive backdrop lands on Flutter's bytes.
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
        // The surface-solved alpha (the pre-fix behaviour) misses
        // wide over this backdrop, or this test proves nothing.
        let naive_alpha = srgb_matched_alpha(fg, surface, 0.38);
        let naive = painted(fg, naive_alpha, inactive_painted);
        let miss = naive
            .iter()
            .zip(want)
            .map(|(g, w)| (g - w).abs())
            .max()
            .unwrap_or(0);
        assert!(
            miss >= 4,
            "surface-solved alpha unexpectedly matches: {naive:?}"
        );
        // And the nominal-over-backdrop solve targets the blend over
        // the inactive colour instead — equally off the Flutter bytes.
        let wrong = painted(
            fg,
            srgb_matched_alpha(fg, inactive_painted, 0.38),
            inactive_painted,
        );
        let miss = wrong
            .iter()
            .zip(want)
            .map(|(g, w)| (g - w).abs())
            .max()
            .unwrap_or(0);
        assert!(
            miss >= 4,
            "backdrop-nominal solve unexpectedly matches: {wrong:?}"
        );
    }

    #[test]
    fn srgb_matched_alpha_keeps_nominal_at_the_edges() {
        use super::srgb_matched_alpha;

        let fg = Color::srgb_u8(0x1D, 0x1B, 0x20);
        let bg = Color::srgb_u8(0xFE, 0xF7, 0xFF);
        assert_eq!(srgb_matched_alpha(fg, bg, 0.0), 0.0);
        assert_eq!(srgb_matched_alpha(fg, bg, 1.0), 1.0);
        // Identical colours: every alpha paints the same byte.
        assert_eq!(srgb_matched_alpha(fg, fg, 0.38), 0.38);
    }

    #[test]
    fn priority_prefers_disabled_then_dragged_then_pressed() {
        let mut state = Md3InteractionState {
            hovered: true,
            focused: true,
            pressed: true,
            dragged: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.16);

        state.dragged = false;
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.10);

        state.disabled = true;
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.0);
    }

    #[test]
    fn hover_is_the_lowest_interactive_layer() {
        let state = Md3InteractionState {
            hovered: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.08);
    }

    #[test]
    fn resolve_pins_the_full_priority_matrix_over_all_32_combinations() {
        // Distinct per-surface alphas prove `resolve` dispatches on the
        // single-source priority (disabled > dragged > pressed > hovered >
        // focused, Flutter `elevated_button.dart:548-560`) and returns the
        // caller's values, never baked-in M3 constants.
        let alphas = StateLayerAlphas::new(0.41, 0.31, 0.21, 0.11);
        for bits in 0_u32..32 {
            let state = Md3InteractionState {
                disabled: bits & 0b1_0000 != 0,
                dragged: bits & 0b1000 != 0,
                pressed: bits & 0b0100 != 0,
                hovered: bits & 0b0010 != 0,
                focused: bits & 0b0001 != 0,
                ..Md3InteractionState::default()
            };
            let expected = if state.disabled {
                0.0
            } else if state.dragged {
                alphas.dragged
            } else if state.pressed {
                alphas.pressed
            } else if state.hovered {
                alphas.hovered
            } else if state.focused {
                alphas.focused
            } else {
                0.0
            };
            assert_eq!(
                StateLayerTokens::resolve(&state, alphas).to_bits(),
                expected.to_bits(),
                "combination {bits:05b}"
            );
            // The M3 façade resolves the same combination through `M3`.
            assert_eq!(
                StateLayerTokens::opacity_for(&state).to_bits(),
                StateLayerTokens::resolve(&state, StateLayerAlphas::M3).to_bits(),
                "M3 façade disagrees for combination {bits:05b}"
            );
        }
    }

    #[test]
    fn hover_beats_focus_following_flutter_priority() {
        // Flutter resolves pressed → hovered → focused
        // (`elevated_button.dart:551-560`): a hovered+focused widget paints
        // the 0.08 hover layer, not the 0.10 focus layer.
        let state = Md3InteractionState {
            hovered: true,
            focused: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.08);
    }
}
