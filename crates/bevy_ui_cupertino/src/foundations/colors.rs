//! Cupertino dynamic colors (`colors.dart`, `interface_level.dart`).
//!
//! [`CupertinoDynamicColor`] stores the eight variants Flutter resolves
//! from the ambient appearance: brightness (light/dark), accessibility
//! contrast (normal/high), and interface elevation (base/elevated).
//!
//! [`CupertinoColors`] mirrors Flutter's public palette with the exact
//! 8-bit `ARGB` values from
//! `packages/flutter/lib/src/cupertino/colors.dart`.
//!
//! Resolution is pure: pass the appearance inputs to
//! [`CupertinoDynamicColor::resolve`] (or the [`CupertinoColors::resolve`]
//! forwarder).
//!
//! # Runtime resolution
//!
//! Runtime resolution reads the theme's own flags (brightness, high
//! contrast, interface level).
//!
//! It keeps the [`CupertinoInterfaceLevel`] resource and the theme's
//! `interface_level` field bidirectionally in sync: whichever changed
//! since the previous frame wins, and only unequal values are written,
//! so the pair converges without a write loop. Hosts may drive either
//! entry point.
//!
//! For one subtree, attach [`CupertinoInterfaceLevelScope`] to an
//! ancestor. Runtime colour bindings then resolve against the nearest
//! ancestor-or-self scope, walking the `ChildOf` chain within
//! `bevy_ui_foundation::MAX_ANCESTOR_WALK` steps and falling back to the
//! theme field when no scope is in reach.
//!
//! This mirrors Flutter's nearest-`CupertinoUserInterfaceLevel` lookup
//! with a base fallback (`interface_level.dart:41-49`,
//! `colors.dart:1017-1019`). Dialog, sheet, action-sheet, and popup roots
//! carry an elevated scope by default.
//!
//! For a whole-subtree appearance override, attach [`CupertinoThemeScope`]
//! to an ancestor instead. Runtime colour bindings then resolve against
//! the nearest ancestor-or-self scope's theme snapshot (same bounded walk,
//! global theme resource as fallback).
//!
//! The two axes compose independently like Flutter's separate inherited
//! lookups: a nearer interface-level scope still wins the elevation
//! quadrant while the theme scope supplies brightness/contrast.
//!
//! A scope changes only runtime *bindings* (the semantic colour
//! components the sync system re-resolves). Values a builder already
//! authored at spawn from the theme it was handed — plain
//! `BackgroundColor`/`TextColor` components and cloned themes passed to
//! builders — stay as authored.
//!
//! # Intentional divergences from Flutter
//!
//! Flutter's `withOpacity`/`withAlpha`/`withRed`/`withValues`/`Color.lerp`
//! collapse a dynamic colour to the colours of the *current* appearance.
//!
//! The Bevy ports deliberately keep all eight variants (`with_alpha`,
//! `with_red`/`with_green`/`with_blue`/`with_values`, `scaled_alpha`,
//! `lerped`, `with_brightness_alpha` transform every quadrant): a colour
//! binding must stay dynamic until resolution, or a runtime light/dark
//! switch would leave a baked-in stale colour behind.
//!
//! Static (non-binding) contexts that need Flutter's collapse-on-transform
//! semantics use the explicit `resolved_with_*` helpers instead:
//!
//! * [`CupertinoDynamicColor::resolved_with_alpha`],
//! * [`CupertinoDynamicColor::resolved_with_red`],
//! * [`CupertinoDynamicColor::resolved_with_green`],
//! * [`CupertinoDynamicColor::resolved_with_blue`],
//! * [`CupertinoDynamicColor::resolved_with_values`],
//! * [`CupertinoDynamicColor::resolved_lerped`].
//!
//! They resolve against a theme first and only then apply the channel
//! transform / lerp, returning a plain [`Color`].
//!
//! The axis predicates
//! ([`CupertinoDynamicColor::is_brightness_dependent`],
//! [`CupertinoDynamicColor::is_high_contrast_dependent`],
//! [`CupertinoDynamicColor::is_interface_elevation_dependent`]) exist so
//! hosts can ask which axes a colour actually varies along.
//!
//! # Beyond Flutter
//!
//! Extensions with no Flutter counterpart, kept because the ECS/Bevy
//! model needs them:
//!
//! * `CupertinoColors::ACTIVE_RED` and the `GREY`/`GREY2`…`GREY6` aliases
//!   (Flutter spells them `systemRed`/`systemGray…` only).
//! * `CupertinoColors::SYSTEM_MATERIAL_LIGHT` / `SYSTEM_MATERIAL_DARK`
//!   (the translucent navigation-bar materials from `theme.dart`).
//! * The theme's `grouped_background_color`, `reduced_motion`, and
//!   `locale` fields (grouped backgrounds are a `CupertinoPageScaffold`
//!   concern here, motion/locale are host resources in this model).

use bevy::color::Alpha;
use bevy::prelude::{Color, Component, Resource};

use super::theme::CupertinoThemeData;

/// Builds an opaque `sRGB` color from 8-bit channels.
const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color::srgb_u8(red, green, blue)
}

/// Builds an `sRGB` color from 8-bit channels in Flutter's `Color.fromARGB` order.
const fn argb(alpha: u8, red: u8, green: u8, blue: u8) -> Color {
    Color::srgba_u8(red, green, blue, alpha)
}

/// Applies optional sRGB channel replacements to one concrete color
/// (the shared core of [`CupertinoDynamicColor::with_values`] and its
/// `resolved_*` static siblings).
///
/// With no RGB replacement the original color-space variant is preserved
/// via [`Alpha::with_alpha`]; any RGB replacement works in sRGB like
/// Flutter's component setters.
fn color_with_channels(
    color: Color,
    alpha: Option<f32>,
    red: Option<f32>,
    green: Option<f32>,
    blue: Option<f32>,
) -> Color {
    if red.is_none() && green.is_none() && blue.is_none() {
        return alpha.map_or(color, |alpha| color.with_alpha(alpha));
    }
    let mut srgb = color.to_srgba();
    if let Some(red) = red {
        srgb.red = red;
    }
    if let Some(green) = green {
        srgb.green = green;
    }
    if let Some(blue) = blue {
        srgb.blue = blue;
    }
    if let Some(alpha) = alpha {
        srgb.alpha = alpha;
    }
    Color::Srgba(srgb)
}

/// Light or dark appearance, mirroring Flutter's `Brightness` as used by the
/// Cupertino library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoBrightness {
    /// Light appearance (the default).
    #[default]
    Light,
    /// Dark appearance.
    Dark,
}

/// Visual elevation of a piece of content, mirroring Flutter's
/// `CupertinoUserInterfaceLevelData`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoUserInterfaceLevel {
    /// The level for the window's main content (the default).
    #[default]
    Base,
    /// The level for content visually above [`Self::Base`].
    Elevated,
}

/// A color that adapts to brightness, accessibility contrast, and interface
/// elevation, mirroring Flutter's `CupertinoDynamicColor`.
///
/// The eight fields are the full cross product of the three appearance axes.
/// [`Self::resolve`] selects the matching variant.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoDynamicColor {
    /// Light appearance, normal contrast, base elevation.
    pub color: Color,
    /// Dark appearance, normal contrast, base elevation.
    pub dark_color: Color,
    /// Light appearance, high contrast, base elevation.
    pub high_contrast_color: Color,
    /// Dark appearance, high contrast, base elevation.
    pub dark_high_contrast_color: Color,
    /// Light appearance, normal contrast, elevated.
    pub elevated_color: Color,
    /// Dark appearance, normal contrast, elevated.
    pub dark_elevated_color: Color,
    /// Light appearance, high contrast, elevated.
    pub high_contrast_elevated_color: Color,
    /// Dark appearance, high contrast, elevated.
    pub dark_high_contrast_elevated_color: Color,
}

/// Flutter's `Color.alphaBlend(foreground, background)` in straight-alpha
/// sRGB.
///
/// An opaque foreground wins outright, a transparent one shows the
/// background, otherwise channels composite over the background. The
/// single implementation behind
/// [`CupertinoDynamicColor::blend_over`] and the selection blends.
#[must_use]
pub fn alpha_blend_color(foreground: Color, background: Color) -> Color {
    let fg = foreground.to_srgba();
    let bg = background.to_srgba();
    if fg.alpha >= 1.0 {
        return foreground;
    }
    if fg.alpha <= 0.0 {
        return background;
    }
    let out_alpha = bg.alpha.mul_add(1.0 - fg.alpha, fg.alpha);
    if out_alpha <= 0.0 {
        return Color::NONE;
    }
    let channel = |fg_channel: f32, bg_channel: f32| {
        (fg_channel.mul_add(fg.alpha, bg_channel * bg.alpha * (1.0 - fg.alpha))) / out_alpha
    };
    Color::srgba(
        channel(fg.red, bg.red),
        channel(fg.green, bg.green),
        channel(fg.blue, bg.blue),
        out_alpha,
    )
}

impl CupertinoDynamicColor {
    /// Creates a color that is identical in every appearance.
    #[must_use]
    pub const fn new(color: Color) -> Self {
        Self {
            color,
            dark_color: color,
            high_contrast_color: color,
            dark_high_contrast_color: color,
            elevated_color: color,
            dark_elevated_color: color,
            high_contrast_elevated_color: color,
            dark_high_contrast_elevated_color: color,
        }
    }

    /// Creates a color with a dark variant and no contrast or elevation
    /// variants (Flutter's `CupertinoDynamicColor.withBrightness`).
    #[must_use]
    pub const fn with_dark(color: Color, dark: Color) -> Self {
        Self {
            color,
            dark_color: dark,
            high_contrast_color: color,
            dark_high_contrast_color: dark,
            elevated_color: color,
            dark_elevated_color: dark,
            high_contrast_elevated_color: color,
            dark_high_contrast_elevated_color: dark,
        }
    }

    /// Creates a color from its four base quadrants; the elevated quadrants
    /// mirror the base ones (Flutter's `withBrightnessAndContrast`).
    #[must_use]
    pub const fn with_brightness_and_contrast(
        color: Color,
        dark: Color,
        high_contrast: Color,
        dark_high_contrast: Color,
    ) -> Self {
        Self {
            color,
            dark_color: dark,
            high_contrast_color: high_contrast,
            dark_high_contrast_color: dark_high_contrast,
            elevated_color: color,
            dark_elevated_color: dark,
            high_contrast_elevated_color: high_contrast,
            dark_high_contrast_elevated_color: dark_high_contrast,
        }
    }

    /// Re-solves this colour against `backdrop`, quadrant by quadrant,
    /// applying `solve` to each (foreground, backdrop, brightness)
    /// triple.
    ///
    /// Every appearance quadrant is solved against its own quadrant's
    /// backdrop, so a light/dark switch re-solves through ordinary
    /// binding resolution with no extra system. `solve` typically
    /// re-derives the alpha (or colour+alpha) whose linear blend over
    /// the backdrop lands on Flutter's sRGB blend there; see
    /// `bevy_ui_foundation::srgb_exact_color` and
    /// `bevy_ui_foundation::srgb_matched_alpha`.
    #[must_use]
    pub fn solved_against_backdrop(
        &self,
        backdrop: &Self,
        solve: impl Fn(Color, Color, CupertinoBrightness) -> Color,
    ) -> Self {
        use CupertinoBrightness::{Dark, Light};
        use CupertinoUserInterfaceLevel::{Base, Elevated};
        let quadrant = |brightness: CupertinoBrightness,
                        high_contrast: bool,
                        level: CupertinoUserInterfaceLevel| {
            solve(
                self.resolve(brightness, high_contrast, level),
                backdrop.resolve(brightness, high_contrast, level),
                brightness,
            )
        };
        Self {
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

    /// Resolves this color for the given appearance.
    ///
    /// Mirrors Flutter's `CupertinoDynamicColor.resolveFrom` quadrant switch:
    /// brightness selects light/dark, `high_contrast` selects the accessibility
    /// variant, and `level` selects base/elevated.
    #[must_use]
    pub const fn resolve(
        &self,
        brightness: CupertinoBrightness,
        high_contrast: bool,
        level: CupertinoUserInterfaceLevel,
    ) -> Color {
        match (brightness, level, high_contrast) {
            (CupertinoBrightness::Light, CupertinoUserInterfaceLevel::Base, false) => self.color,
            (CupertinoBrightness::Light, CupertinoUserInterfaceLevel::Base, true) => {
                self.high_contrast_color
            }
            (CupertinoBrightness::Light, CupertinoUserInterfaceLevel::Elevated, false) => {
                self.elevated_color
            }
            (CupertinoBrightness::Light, CupertinoUserInterfaceLevel::Elevated, true) => {
                self.high_contrast_elevated_color
            }
            (CupertinoBrightness::Dark, CupertinoUserInterfaceLevel::Base, false) => {
                self.dark_color
            }
            (CupertinoBrightness::Dark, CupertinoUserInterfaceLevel::Base, true) => {
                self.dark_high_contrast_color
            }
            (CupertinoBrightness::Dark, CupertinoUserInterfaceLevel::Elevated, false) => {
                self.dark_elevated_color
            }
            (CupertinoBrightness::Dark, CupertinoUserInterfaceLevel::Elevated, true) => {
                self.dark_high_contrast_elevated_color
            }
        }
    }

    /// Applies `f` to each of the eight appearance variants in turn.
    #[must_use]
    pub fn map_colors(self, f: impl Fn(Color) -> Color) -> Self {
        Self {
            color: f(self.color),
            dark_color: f(self.dark_color),
            high_contrast_color: f(self.high_contrast_color),
            dark_high_contrast_color: f(self.dark_high_contrast_color),
            elevated_color: f(self.elevated_color),
            dark_elevated_color: f(self.dark_elevated_color),
            high_contrast_elevated_color: f(self.high_contrast_elevated_color),
            dark_high_contrast_elevated_color: f(self.dark_high_contrast_elevated_color),
        }
    }

    /// Composites `self` over `background` variant-by-variant in
    /// straight-alpha sRGB (Flutter's `Color.alphaBlend` applied per
    /// appearance quadrant, so a blended binding still resolves
    /// correctly in every quadrant). The canonical single
    /// implementation behind the selection pressed-overlay and
    /// switch thumb blends.
    #[must_use]
    pub fn blend_over(self, background: Self) -> Self {
        Self {
            color: alpha_blend_color(self.color, background.color),
            dark_color: alpha_blend_color(self.dark_color, background.dark_color),
            high_contrast_color: alpha_blend_color(
                self.high_contrast_color,
                background.high_contrast_color,
            ),
            dark_high_contrast_color: alpha_blend_color(
                self.dark_high_contrast_color,
                background.dark_high_contrast_color,
            ),
            elevated_color: alpha_blend_color(self.elevated_color, background.elevated_color),
            dark_elevated_color: alpha_blend_color(
                self.dark_elevated_color,
                background.dark_elevated_color,
            ),
            high_contrast_elevated_color: alpha_blend_color(
                self.high_contrast_elevated_color,
                background.high_contrast_elevated_color,
            ),
            dark_high_contrast_elevated_color: alpha_blend_color(
                self.dark_high_contrast_elevated_color,
                background.dark_high_contrast_elevated_color,
            ),
        }
    }

    /// Returns a copy with every variant's alpha set to `alpha`.
    #[must_use]
    pub fn with_alpha(self, alpha: f32) -> Self {
        self.map_colors(|color| color.with_alpha(alpha))
    }

    /// Returns a copy with every variant's red channel set to `red` in
    /// sRGB, keeping the binding dynamic across all quadrants (Flutter
    /// `Color.withRed` transforms the effective colour,
    /// `cupertino/colors.dart:1225`; use [`Self::resolved_with_red`] for
    /// the static context).
    #[must_use]
    pub fn with_red(self, red: f32) -> Self {
        self.map_colors(|color| color_with_channels(color, None, Some(red), None, None))
    }

    /// Returns a copy with every variant's green channel set to
    /// `green` in sRGB, keeping the binding dynamic (Flutter
    /// `Color.withGreen`; static sibling [`Self::resolved_with_green`]).
    #[must_use]
    pub fn with_green(self, green: f32) -> Self {
        self.map_colors(|color| color_with_channels(color, None, None, Some(green), None))
    }

    /// Returns a copy with every variant's blue channel set to `blue`
    /// in sRGB, keeping the binding dynamic (Flutter `Color.withBlue`;
    /// static sibling [`Self::resolved_with_blue`]).
    #[must_use]
    pub fn with_blue(self, blue: f32) -> Self {
        self.map_colors(|color| color_with_channels(color, None, None, None, Some(blue)))
    }

    /// Returns a copy with the optional channels replaced in every variant.
    ///
    /// Mirrors Flutter's `Color.withValues({alpha, red, green, blue})`
    /// (`cupertino/colors.dart:1243-1249`) while staying a
    /// quadrant-transforming binding transform. `None` leaves a channel
    /// untouched; RGB replacements operate in sRGB and an alpha-only update
    /// preserves the original colour-space variant.
    ///
    /// Static contexts use [`Self::resolved_with_values`].
    #[must_use]
    pub fn with_values(
        self,
        alpha: Option<f32>,
        red: Option<f32>,
        green: Option<f32>,
        blue: Option<f32>,
    ) -> Self {
        self.map_colors(|color| color_with_channels(color, alpha, red, green, blue))
    }

    /// Returns a copy with light variants at `light_alpha` and dark variants
    /// at `dark_alpha` (Flutter's tinted-fill recipe, whose light/dark
    /// appearance fills differ instead of sharing one alpha).
    #[must_use]
    pub fn with_brightness_alpha(self, light_alpha: f32, dark_alpha: f32) -> Self {
        Self {
            color: self.color.with_alpha(light_alpha),
            dark_color: self.dark_color.with_alpha(dark_alpha),
            high_contrast_color: self.high_contrast_color.with_alpha(light_alpha),
            dark_high_contrast_color: self.dark_high_contrast_color.with_alpha(dark_alpha),
            elevated_color: self.elevated_color.with_alpha(light_alpha),
            dark_elevated_color: self.dark_elevated_color.with_alpha(dark_alpha),
            high_contrast_elevated_color: self.high_contrast_elevated_color.with_alpha(light_alpha),
            dark_high_contrast_elevated_color: self
                .dark_high_contrast_elevated_color
                .with_alpha(dark_alpha),
        }
    }

    /// Returns a copy with every variant's alpha multiplied by `scale`
    /// (clamped to `0.0..=1.0`; non-finite scales leave alpha unchanged).
    #[must_use]
    pub fn scaled_alpha(self, scale: f32) -> Self {
        let scale = bevy_ui_foundation::numeric::fraction_or(scale, 1.0);
        self.map_colors(|color| color.with_alpha(color.alpha() * scale))
    }

    /// Linearly interpolates variant-by-variant in `sRGB` towards `other`, so
    /// a lerped binding still resolves correctly in every appearance quadrant.
    #[must_use]
    pub fn lerped(self, other: Self, t: f32) -> Self {
        Self {
            color: bevy_ui_foundation::numeric::lerp_srgba(self.color, other.color, t),
            dark_color: bevy_ui_foundation::numeric::lerp_srgba(
                self.dark_color,
                other.dark_color,
                t,
            ),
            high_contrast_color: bevy_ui_foundation::numeric::lerp_srgba(
                self.high_contrast_color,
                other.high_contrast_color,
                t,
            ),
            dark_high_contrast_color: bevy_ui_foundation::numeric::lerp_srgba(
                self.dark_high_contrast_color,
                other.dark_high_contrast_color,
                t,
            ),
            elevated_color: bevy_ui_foundation::numeric::lerp_srgba(
                self.elevated_color,
                other.elevated_color,
                t,
            ),
            dark_elevated_color: bevy_ui_foundation::numeric::lerp_srgba(
                self.dark_elevated_color,
                other.dark_elevated_color,
                t,
            ),
            high_contrast_elevated_color: bevy_ui_foundation::numeric::lerp_srgba(
                self.high_contrast_elevated_color,
                other.high_contrast_elevated_color,
                t,
            ),
            dark_high_contrast_elevated_color: bevy_ui_foundation::numeric::lerp_srgba(
                self.dark_high_contrast_elevated_color,
                other.dark_high_contrast_elevated_color,
                t,
            ),
        }
    }

    /// Returns `true` when at least one variant differs from [`Self::color`].
    ///
    /// Not `const`: `Color`'s derived `PartialEq` cannot be called from a
    /// `const fn` on stable Rust.
    #[allow(
        clippy::missing_const_for_fn,
        reason = "Color's derived PartialEq cannot be called from a const fn on stable Rust"
    )]
    #[must_use]
    pub fn is_dynamic(&self) -> bool {
        self.color != self.dark_color
            || self.color != self.high_contrast_color
            || self.color != self.dark_high_contrast_color
            || self.color != self.elevated_color
            || self.color != self.dark_elevated_color
            || self.color != self.high_contrast_elevated_color
            || self.color != self.dark_high_contrast_elevated_color
    }

    /// Returns `true` when any light/dark variant pair differs, i.e. the
    /// colour actually changes with brightness.
    ///
    /// Not `const`: `Color`'s derived `PartialEq` cannot be called from a
    /// `const fn` on stable Rust (same reason as [`Self::is_dynamic`]).
    #[allow(
        clippy::missing_const_for_fn,
        reason = "Color's derived PartialEq cannot be called from a const fn on stable Rust"
    )]
    #[must_use]
    pub fn is_brightness_dependent(&self) -> bool {
        self.color != self.dark_color
            || self.high_contrast_color != self.dark_high_contrast_color
            || self.elevated_color != self.dark_elevated_color
            || self.high_contrast_elevated_color != self.dark_high_contrast_elevated_color
    }

    /// Returns `true` when any normal/high-contrast variant pair differs,
    /// i.e. the colour actually changes with accessibility contrast.
    ///
    /// Not `const`: see [`Self::is_brightness_dependent`].
    #[allow(
        clippy::missing_const_for_fn,
        reason = "Color's derived PartialEq cannot be called from a const fn on stable Rust"
    )]
    #[must_use]
    pub fn is_high_contrast_dependent(&self) -> bool {
        self.color != self.high_contrast_color
            || self.dark_color != self.dark_high_contrast_color
            || self.elevated_color != self.high_contrast_elevated_color
            || self.dark_elevated_color != self.dark_high_contrast_elevated_color
    }

    /// Returns `true` when any base/elevated variant pair differs, i.e.
    /// the colour actually changes with interface level.
    ///
    /// Not `const`: see [`Self::is_brightness_dependent`].
    #[allow(
        clippy::missing_const_for_fn,
        reason = "Color's derived PartialEq cannot be called from a const fn on stable Rust"
    )]
    #[must_use]
    pub fn is_interface_elevation_dependent(&self) -> bool {
        self.color != self.elevated_color
            || self.dark_color != self.dark_elevated_color
            || self.high_contrast_color != self.high_contrast_elevated_color
            || self.dark_high_contrast_color != self.dark_high_contrast_elevated_color
    }

    /// Resolves this colour against an optional theme.
    ///
    /// With `Some(theme)` this is the theme's quadrant resolution; with
    /// `None` it falls back to the base variant (light, normal contrast,
    /// base elevation — [`Self::color`]). This is the ambient-resolve
    /// helper for code paths that may run before a theme is installed:
    /// Bevy change tracking replaces Flutter's dependency registration.
    #[must_use]
    pub const fn resolve_with_theme(&self, theme: Option<&CupertinoThemeData>) -> Color {
        match theme {
            Some(theme) => theme.resolved_color(self),
            None => self.color,
        }
    }

    /// Resolves this colour against `theme`, then sets the resolved colour's
    /// alpha to `alpha` (WP-9/C-14).
    ///
    /// This is the static-context counterpart of [`Self::with_alpha`]:
    /// Flutter's `CupertinoDynamicColor.withAlpha` delegates to the colour's
    /// effective (already resolved) value (`_effectiveColor.withAlpha`,
    /// `cupertino/colors.dart:1209`), so the result is a plain [`Color`]
    /// frozen on the theme's current quadrant.
    ///
    /// Runtime colour *bindings* must keep using [`Self::with_alpha`]
    /// instead, which transforms every quadrant and therefore follows later
    /// appearance switches.
    #[must_use]
    pub fn resolved_with_alpha(&self, theme: &CupertinoThemeData, alpha: f32) -> Color {
        theme.resolved_color(self).with_alpha(alpha)
    }

    /// Resolves this colour against `theme`, then sets the resolved
    /// colour's red channel to `red` in sRGB: the static-context
    /// counterpart of [`Self::with_red`] (Flutter's `CupertinoDynamicColor.withRed`
    /// collapses to `_effectiveColor.withRed`, `cupertino/colors.dart:1225`).
    #[must_use]
    pub fn resolved_with_red(&self, theme: &CupertinoThemeData, red: f32) -> Color {
        color_with_channels(theme.resolved_color(self), None, Some(red), None, None)
    }

    /// Resolves this colour against `theme`, then sets the resolved
    /// colour's green channel to `green` in sRGB: the static-context
    /// counterpart of [`Self::with_green`] (Flutter
    /// `_effectiveColor.withGreen`, `cupertino/colors.dart:1215`).
    #[must_use]
    pub fn resolved_with_green(&self, theme: &CupertinoThemeData, green: f32) -> Color {
        color_with_channels(theme.resolved_color(self), None, None, Some(green), None)
    }

    /// Resolves this colour against `theme`, then sets the resolved
    /// colour's blue channel to `blue` in sRGB: the static-context
    /// counterpart of [`Self::with_blue`] (Flutter
    /// `_effectiveColor.withBlue`, `cupertino/colors.dart:1212`).
    #[must_use]
    pub fn resolved_with_blue(&self, theme: &CupertinoThemeData, blue: f32) -> Color {
        color_with_channels(theme.resolved_color(self), None, None, None, Some(blue))
    }

    /// Resolves this colour against `theme`, then applies the optional
    /// channel replacements: the static-context counterpart of
    /// [`Self::with_values`] (Flutter
    /// `_effectiveColor.withValues`, `cupertino/colors.dart:1243-1250`).
    #[must_use]
    pub fn resolved_with_values(
        &self,
        theme: &CupertinoThemeData,
        alpha: Option<f32>,
        red: Option<f32>,
        green: Option<f32>,
        blue: Option<f32>,
    ) -> Color {
        color_with_channels(theme.resolved_color(self), alpha, red, green, blue)
    }

    /// Resolves both colours against `theme`, then linearly
    /// interpolates between the resolved results (WP-9/C-14).
    ///
    /// This is the static-context counterpart of [`Self::lerped`]: Flutter's
    /// `Color.lerp` reads the component getters, which for a dynamic colour
    /// delegate to its effective (already resolved) value
    /// (`cupertino/colors.dart:1228-1237`), so the result is a plain [`Color`]
    /// frozen on the theme's current quadrant.
    ///
    /// The interpolation itself is the foundation's `lerp_srgba` (`t`
    /// clamped to `0.0..=1.0`, as in [`Self::lerped`]).
    ///
    /// Runtime colour *bindings* must keep using [`Self::lerped`] instead,
    /// which interpolates every quadrant pair and therefore follows later
    /// appearance switches.
    #[must_use]
    pub fn resolved_lerped(&self, theme: &CupertinoThemeData, other: Self, t: f32) -> Color {
        bevy_ui_foundation::numeric::lerp_srgba(
            theme.resolved_color(self),
            theme.resolved_color(&other),
            t,
        )
    }
}

/// The Cupertino color palette, mirroring Flutter's `CupertinoColors`.
///
/// Every constant is a [`CupertinoDynamicColor`]; resolve it with
/// [`CupertinoDynamicColor::resolve`] or [`CupertinoColors::resolve`].
pub struct CupertinoColors;

impl CupertinoColors {
    // ── Active colors ────────────────────────────────────────────────────

    /// The default blue used to indicate active elements.
    pub const ACTIVE_BLUE: CupertinoDynamicColor = Self::SYSTEM_BLUE;
    /// The default green used for active accents such as an enabled switch.
    pub const ACTIVE_GREEN: CupertinoDynamicColor = Self::SYSTEM_GREEN;
    /// The default orange accent.
    pub const ACTIVE_ORANGE: CupertinoDynamicColor = Self::SYSTEM_ORANGE;
    /// The default red accent.
    ///
    /// Flutter exposes no `activeRed`; this follows the `active* = system*`
    /// pattern of the other active colors.
    pub const ACTIVE_RED: CupertinoDynamicColor = Self::SYSTEM_RED;

    // ── Basic colors ─────────────────────────────────────────────────────

    /// Opaque white (`SystemWhiteColor`).
    pub const WHITE: CupertinoDynamicColor = CupertinoDynamicColor::new(rgb(0xFF, 0xFF, 0xFF));
    /// Opaque black (`SystemBlackColor`).
    pub const BLACK: CupertinoDynamicColor = CupertinoDynamicColor::new(rgb(0, 0, 0));
    /// Fully transparent (`Color(0x00000000)` in `cupertino/colors.dart`);
    /// resolves to Bevy's [`Color::NONE`] in every appearance.
    pub const TRANSPARENT: CupertinoDynamicColor = CupertinoDynamicColor::new(Color::NONE);
    /// Light background fill used by `iOS` 10 chat bubbles (`SystemLightGrayColor`).
    pub const LIGHT_BACKGROUND_GRAY: CupertinoDynamicColor =
        CupertinoDynamicColor::new(rgb(0xE5, 0xE5, 0xEA));
    /// Very light background fill between table cell groups (`SystemExtraLightGrayColor`).
    pub const EXTRA_LIGHT_BACKGROUND_GRAY: CupertinoDynamicColor =
        CupertinoDynamicColor::new(rgb(0xEF, 0xEF, 0xF4));
    /// Dark background fill between table cell groups.
    pub const DARK_BACKGROUND_GRAY: CupertinoDynamicColor =
        CupertinoDynamicColor::new(rgb(0x17, 0x17, 0x17));
    /// The disabled color used for unselected tab items and de-emphasized text.
    pub const INACTIVE_GRAY: CupertinoDynamicColor =
        CupertinoDynamicColor::with_dark(rgb(0x99, 0x99, 0x99), rgb(0x75, 0x75, 0x75));

    // ── System colors ────────────────────────────────────────────────────

    /// The `iOS` system blue.
    pub const SYSTEM_BLUE: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(0, 122, 255),
            rgb(10, 132, 255),
            rgb(0, 64, 221),
            rgb(64, 156, 255),
        );
    /// The `iOS` system green.
    pub const SYSTEM_GREEN: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(52, 199, 89),
            rgb(48, 209, 88),
            rgb(36, 138, 61),
            rgb(48, 219, 91),
        );
    /// The `iOS` system mint.
    pub const SYSTEM_MINT: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(0, 199, 190),
            rgb(99, 230, 226),
            rgb(12, 129, 123),
            rgb(102, 212, 207),
        );
    /// The `iOS` system indigo.
    pub const SYSTEM_INDIGO: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(88, 86, 214),
            rgb(94, 92, 230),
            rgb(54, 52, 163),
            rgb(125, 122, 255),
        );
    /// The `iOS` system orange.
    pub const SYSTEM_ORANGE: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(255, 149, 0),
            rgb(255, 159, 10),
            rgb(201, 52, 0),
            rgb(255, 179, 64),
        );
    /// The `iOS` system pink.
    pub const SYSTEM_PINK: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(255, 45, 85),
            rgb(255, 55, 95),
            rgb(211, 15, 69),
            rgb(255, 100, 130),
        );
    /// The `iOS` system brown.
    pub const SYSTEM_BROWN: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(162, 132, 94),
            rgb(172, 142, 104),
            rgb(127, 101, 69),
            rgb(181, 148, 105),
        );
    /// The `iOS` system purple.
    pub const SYSTEM_PURPLE: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(175, 82, 222),
            rgb(191, 90, 242),
            rgb(137, 68, 171),
            rgb(218, 143, 255),
        );
    /// The `iOS` system red.
    pub const SYSTEM_RED: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(255, 59, 48),
            rgb(255, 69, 58),
            rgb(215, 0, 21),
            rgb(255, 105, 97),
        );
    /// The `iOS` system teal.
    pub const SYSTEM_TEAL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(90, 200, 250),
            rgb(100, 210, 255),
            rgb(0, 113, 164),
            rgb(112, 215, 255),
        );
    /// The `iOS` system cyan.
    pub const SYSTEM_CYAN: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(50, 173, 230),
            rgb(100, 210, 255),
            rgb(0, 113, 164),
            rgb(112, 215, 255),
        );
    /// The `iOS` system yellow.
    pub const SYSTEM_YELLOW: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(255, 204, 0),
            rgb(255, 214, 10),
            rgb(160, 90, 0),
            rgb(255, 212, 38),
        );
    /// The `iOS` system grey (`systemGray`).
    pub const SYSTEM_GREY: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(142, 142, 147),
            rgb(142, 142, 147),
            rgb(108, 108, 112),
            rgb(174, 174, 178),
        );
    /// The second-level `iOS` system grey (`systemGray2`).
    pub const SYSTEM_GREY2: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(174, 174, 178),
            rgb(99, 99, 102),
            rgb(142, 142, 147),
            rgb(124, 124, 128),
        );
    /// The third-level `iOS` system grey (`systemGray3`).
    pub const SYSTEM_GREY3: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(199, 199, 204),
            rgb(72, 72, 74),
            rgb(174, 174, 178),
            rgb(84, 84, 86),
        );
    /// The fourth-level `iOS` system grey (`systemGray4`).
    pub const SYSTEM_GREY4: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(209, 209, 214),
            rgb(58, 58, 60),
            rgb(188, 188, 192),
            rgb(68, 68, 70),
        );
    /// The fifth-level `iOS` system grey (`systemGray5`).
    pub const SYSTEM_GREY5: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(229, 229, 234),
            rgb(44, 44, 46),
            rgb(216, 216, 220),
            rgb(54, 54, 56),
        );
    /// The sixth-level `iOS` system grey (`systemGray6`).
    pub const SYSTEM_GREY6: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(242, 242, 247),
            rgb(28, 28, 30),
            rgb(235, 235, 240),
            rgb(36, 36, 38),
        );

    // ── Grey aliases ────────────────────────────────────────────────────

    /// Alias of [`Self::SYSTEM_GREY`].
    pub const GREY: CupertinoDynamicColor = Self::SYSTEM_GREY;
    /// Alias of [`Self::SYSTEM_GREY2`].
    pub const GREY2: CupertinoDynamicColor = Self::SYSTEM_GREY2;
    /// Alias of [`Self::SYSTEM_GREY3`].
    pub const GREY3: CupertinoDynamicColor = Self::SYSTEM_GREY3;
    /// Alias of [`Self::SYSTEM_GREY4`].
    pub const GREY4: CupertinoDynamicColor = Self::SYSTEM_GREY4;
    /// Alias of [`Self::SYSTEM_GREY5`].
    pub const GREY5: CupertinoDynamicColor = Self::SYSTEM_GREY5;
    /// Alias of [`Self::SYSTEM_GREY6`].
    pub const GREY6: CupertinoDynamicColor = Self::SYSTEM_GREY6;

    // ── Labels & placeholder text ────────────────────────────────────────

    /// Text labels containing primary content (`UIColor.label`).
    pub const LABEL: CupertinoDynamicColor = CupertinoDynamicColor::with_brightness_and_contrast(
        rgb(0, 0, 0),
        rgb(255, 255, 255),
        rgb(0, 0, 0),
        rgb(255, 255, 255),
    );
    /// Text labels containing secondary content (`UIColor.secondaryLabel`).
    pub const SECONDARY_LABEL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(153, 60, 60, 67),
            argb(153, 235, 235, 245),
            argb(173, 60, 60, 67),
            argb(173, 235, 235, 245),
        );
    /// Text labels containing tertiary content (`UIColor.tertiaryLabel`).
    pub const TERTIARY_LABEL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(76, 60, 60, 67),
            argb(76, 235, 235, 245),
            argb(96, 60, 60, 67),
            argb(96, 235, 235, 245),
        );
    /// Text labels containing quaternary content (`UIColor.quaternaryLabel`).
    pub const QUATERNARY_LABEL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(45, 60, 60, 67),
            argb(40, 235, 235, 245),
            argb(66, 60, 60, 67),
            argb(61, 235, 235, 245),
        );
    /// Placeholder text in controls and text views (`UIColor.placeholderText`).
    pub const PLACEHOLDER_TEXT: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(76, 60, 60, 67),
            argb(76, 235, 235, 245),
            argb(96, 60, 60, 67),
            argb(96, 235, 235, 245),
        );

    // ── Fills ────────────────────────────────────────────────────────────

    /// Overlay fill for thin and small shapes (`UIColor.systemFill`).
    pub const SYSTEM_FILL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(51, 120, 120, 128),
            argb(91, 120, 120, 128),
            argb(71, 120, 120, 128),
            argb(112, 120, 120, 128),
        );
    /// Overlay fill for medium-size shapes (`UIColor.secondarySystemFill`).
    pub const SECONDARY_SYSTEM_FILL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(40, 120, 120, 128),
            argb(81, 120, 120, 128),
            argb(61, 120, 120, 128),
            argb(102, 120, 120, 128),
        );
    /// Overlay fill for large shapes (`UIColor.tertiarySystemFill`).
    pub const TERTIARY_SYSTEM_FILL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(30, 118, 118, 128),
            argb(61, 118, 118, 128),
            argb(51, 118, 118, 128),
            argb(81, 118, 118, 128),
        );
    /// Overlay fill for large areas of complex content (`UIColor.quaternarySystemFill`).
    pub const QUATERNARY_SYSTEM_FILL: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            argb(20, 116, 116, 128),
            argb(45, 118, 118, 128),
            argb(40, 116, 116, 128),
            argb(66, 118, 118, 128),
        );

    // ── Backgrounds ──────────────────────────────────────────────────────

    /// The main interface background (`UIColor.systemBackground`).
    pub const SYSTEM_BACKGROUND: CupertinoDynamicColor = CupertinoDynamicColor {
        color: rgb(255, 255, 255),
        dark_color: rgb(0, 0, 0),
        high_contrast_color: rgb(255, 255, 255),
        dark_high_contrast_color: rgb(0, 0, 0),
        elevated_color: rgb(255, 255, 255),
        dark_elevated_color: rgb(28, 28, 30),
        high_contrast_elevated_color: rgb(255, 255, 255),
        dark_high_contrast_elevated_color: rgb(36, 36, 38),
    };
    /// Content layered on top of the main background
    /// (`UIColor.secondarySystemBackground`).
    pub const SECONDARY_SYSTEM_BACKGROUND: CupertinoDynamicColor = CupertinoDynamicColor {
        color: rgb(242, 242, 247),
        dark_color: rgb(28, 28, 30),
        high_contrast_color: rgb(235, 235, 240),
        dark_high_contrast_color: rgb(36, 36, 38),
        elevated_color: rgb(242, 242, 247),
        dark_elevated_color: rgb(44, 44, 46),
        high_contrast_elevated_color: rgb(235, 235, 240),
        dark_high_contrast_elevated_color: rgb(54, 54, 56),
    };
    /// Content layered on top of secondary backgrounds
    /// (`UIColor.tertiarySystemBackground`).
    pub const TERTIARY_SYSTEM_BACKGROUND: CupertinoDynamicColor = CupertinoDynamicColor {
        color: rgb(255, 255, 255),
        dark_color: rgb(44, 44, 46),
        high_contrast_color: rgb(255, 255, 255),
        dark_high_contrast_color: rgb(54, 54, 56),
        elevated_color: rgb(255, 255, 255),
        dark_elevated_color: rgb(58, 58, 60),
        high_contrast_elevated_color: rgb(255, 255, 255),
        dark_high_contrast_elevated_color: rgb(68, 68, 70),
    };
    /// The main grouped-interface background (`UIColor.systemGroupedBackground`).
    pub const SYSTEM_GROUPED_BACKGROUND: CupertinoDynamicColor = CupertinoDynamicColor {
        color: rgb(242, 242, 247),
        dark_color: rgb(0, 0, 0),
        high_contrast_color: rgb(235, 235, 240),
        dark_high_contrast_color: rgb(0, 0, 0),
        elevated_color: rgb(242, 242, 247),
        dark_elevated_color: rgb(28, 28, 30),
        high_contrast_elevated_color: rgb(235, 235, 240),
        dark_high_contrast_elevated_color: rgb(36, 36, 38),
    };
    /// Content layered on top of the grouped background
    /// (`UIColor.secondarySystemGroupedBackground`).
    pub const SECONDARY_SYSTEM_GROUPED_BACKGROUND: CupertinoDynamicColor = CupertinoDynamicColor {
        color: rgb(255, 255, 255),
        dark_color: rgb(28, 28, 30),
        high_contrast_color: rgb(255, 255, 255),
        dark_high_contrast_color: rgb(36, 36, 38),
        elevated_color: rgb(255, 255, 255),
        dark_elevated_color: rgb(44, 44, 46),
        high_contrast_elevated_color: rgb(255, 255, 255),
        dark_high_contrast_elevated_color: rgb(54, 54, 56),
    };
    /// Content layered on top of the secondary grouped background
    /// (`UIColor.tertiarySystemGroupedBackground`).
    pub const TERTIARY_SYSTEM_GROUPED_BACKGROUND: CupertinoDynamicColor = CupertinoDynamicColor {
        color: rgb(242, 242, 247),
        dark_color: rgb(44, 44, 46),
        high_contrast_color: rgb(235, 235, 240),
        dark_high_contrast_color: rgb(54, 54, 56),
        elevated_color: rgb(242, 242, 247),
        dark_elevated_color: rgb(58, 58, 60),
        high_contrast_elevated_color: rgb(235, 235, 240),
        dark_high_contrast_elevated_color: rgb(68, 68, 70),
    };

    // ── Separators ───────────────────────────────────────────────────────

    /// Thin borders and divider lines that let content show through
    /// (`UIColor.separator`).
    pub const SEPARATOR: CupertinoDynamicColor = CupertinoDynamicColor {
        color: argb(73, 60, 60, 67),
        dark_color: argb(153, 84, 84, 88),
        high_contrast_color: argb(94, 60, 60, 67),
        dark_high_contrast_color: argb(173, 84, 84, 88),
        elevated_color: argb(73, 60, 60, 67),
        dark_elevated_color: argb(153, 210, 210, 210),
        high_contrast_elevated_color: argb(94, 60, 60, 67),
        dark_high_contrast_elevated_color: argb(173, 84, 84, 88),
    };
    /// Borders and divider lines that hide underlying content
    /// (`UIColor.opaqueSeparator`).
    pub const OPAQUE_SEPARATOR: CupertinoDynamicColor =
        CupertinoDynamicColor::with_brightness_and_contrast(
            rgb(198, 198, 200),
            rgb(56, 56, 58),
            rgb(198, 198, 200),
            rgb(56, 56, 58),
        );

    // ── Materials ────────────────────────────────────────────────────────

    /// Light material used by translucent Cupertino bars
    /// (`0xF0F9F9F9`, the navigation-bar default).
    ///
    /// Flutter does not expose this name; the value follows
    /// `theme.dart`'s default bar material.
    pub const SYSTEM_MATERIAL_LIGHT: CupertinoDynamicColor =
        CupertinoDynamicColor::new(argb(0xF0, 0xF9, 0xF9, 0xF9));
    /// Dark material used by translucent Cupertino bars
    /// (`0xF01D1D1D`, the navigation-bar default).
    ///
    /// Flutter does not expose this name; the value follows
    /// `theme.dart`'s default bar material.
    pub const SYSTEM_MATERIAL_DARK: CupertinoDynamicColor =
        CupertinoDynamicColor::new(argb(0xF0, 0x1D, 0x1D, 0x1D));

    // ── Links & destructive ─────────────────────────────────────────────

    /// The color for links (`UIColor.link`).
    pub const LINK: CupertinoDynamicColor = CupertinoDynamicColor::with_brightness_and_contrast(
        rgb(0, 122, 255),
        rgb(9, 132, 255),
        rgb(0, 122, 255),
        rgb(9, 132, 255),
    );
    /// The destructive-action red; alias of [`Self::SYSTEM_RED`].
    pub const DESTRUCTIVE_RED: CupertinoDynamicColor = Self::SYSTEM_RED;

    /// Resolves `color` for the given appearance.
    ///
    /// Thin forwarder to [`CupertinoDynamicColor::resolve`].
    #[must_use]
    pub const fn resolve(
        color: CupertinoDynamicColor,
        brightness: CupertinoBrightness,
        high_contrast: bool,
        level: CupertinoUserInterfaceLevel,
    ) -> Color {
        color.resolve(brightness, high_contrast, level)
    }
}

/// Global interface elevation for the whole app.
///
/// Bidirectionally synced with [`CupertinoThemeData::interface_level`]
/// by the theme plugin's per-frame interface-level sync (see the module
/// docs): setting this resource sets the theme field on the next frame,
/// and setting the theme field updates this resource.
///
/// Only unequal values are written, so the pair converges with no write
/// loop.
///
/// Defaults to [`CupertinoUserInterfaceLevel::Base`], like the global
/// `CupertinoUserInterfaceLevel` Flutter's `CupertinoApp` establishes
/// (`cupertino/app.dart:667-668`).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CupertinoInterfaceLevel(pub CupertinoUserInterfaceLevel);

/// Establishes the interface level for a subtree, mirroring Flutter's
/// `CupertinoUserInterfaceLevel` inherited widget
/// (`cupertino/interface_level.dart:41-49`).
///
/// Attach it to any ancestor (or to the bound entity itself): the runtime
/// colour sync resolves elevation-dependent bindings at or below that
/// entity against the nearest scope found walking the `ChildOf` chain up
/// to `bevy_ui_foundation::MAX_ANCESTOR_WALK` steps.
///
/// Beyond that depth, or when no scope encloses the entity, it falls back
/// to the theme's interface level — Flutter's `maybeOf` fallback
/// (`cupertino/colors.dart:1017-1019`).
///
/// Sheets, dialogs, action sheets, and popup surfaces stamp
/// [`Self::elevated`] on their roots by default (Flutter wraps the same
/// widgets in an elevated level: `cupertino/sheet.dart:744-745`,
/// `cupertino/dialog.dart:434-435,1347-1348`,
/// `cupertino/route.dart:1218-1219`).
///
/// The scope steers only runtime colour *bindings*; spawn-time values
/// a builder authored from the theme it was handed (plain colour
/// components, cloned themes) are documented as untouched.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CupertinoInterfaceLevelScope(pub CupertinoUserInterfaceLevel);

impl CupertinoInterfaceLevelScope {
    /// Creates a scope with the given level.
    #[must_use]
    pub const fn new(level: CupertinoUserInterfaceLevel) -> Self {
        Self(level)
    }

    /// Creates an elevated scope (the modal/sheet/popup level).
    #[must_use]
    pub const fn elevated() -> Self {
        Self(CupertinoUserInterfaceLevel::Elevated)
    }
}

/// Establishes a theme for a subtree (WP-7 Phase 7b, decision F-02).
///
/// Mirrors Flutter's `CupertinoTheme` inherited widget
/// (`cupertino/theme.dart`) as an opt-in ECS ancestor component —
/// "nur eine opt-in Ancestor-Theme-Komponente für
/// Laufzeit-Farbbindungen … und keine Spawn-Zeit-Semantik".
///
/// Attach it to any ancestor (or to the bound entity itself): the runtime
/// colour sync resolves the bindings at or below that entity against the
/// nearest scope found walking the `ChildOf` chain up to
/// `bevy_ui_foundation::MAX_ANCESTOR_WALK` steps.
///
/// Beyond that depth, or when no scope encloses the entity, it falls back
/// to the global `CupertinoThemeData` resource.
///
/// The payload is a full theme *snapshot* (typically the global theme
/// cloned and tweaked through its `with_*` builders, e.g.
/// `.with_brightness(CupertinoBrightness::Dark)`): later edits to the
/// global resource do not propagate into the scope.
///
/// Mutate this component to update the subtree; removing it reverts its
/// former descendants to the global theme on the next frame.
///
/// The colour sync reads the colour axes (`brightness`, `high_contrast`,
/// and — when no [`CupertinoInterfaceLevelScope`] is in reach — the
/// snapshot's `interface_level`).
///
/// Since WP-24-7 (CUP-F02) the runtime font/icon/direction/locale syncs
/// resolve their `text_theme`, `icon_theme`, `direction`, and `locale`
/// through the same nearest-scope walk (`foundations::scope`), so those
/// snapshot fields govern live descendants too.
///
/// The scope is still not a substitute for handing a theme to a
/// *spawn-time builder*: values a builder already baked from the theme it
/// was handed are only rewritten by the runtime syncs that own those
/// components.
///
/// One live exception (CUP-T01): a snapshot whose `brightness` is `None`
/// carries no pinned appearance, so its bindings fall back to the global
/// theme's live platform-brightness cache at resolution time instead of
/// freezing the snapshot's own cache copy.
///
/// This matches Flutter's `brightnessOf` (`cupertino/theme.dart:90-94`,
/// `inheritedTheme?.theme.data.brightness ??
/// MediaQuery.platformBrightnessOf(context)`); a pinned `Some(..)` still
/// wins.
///
/// The other exception is text scaling (WP-2, CUP-T01): the shared
/// subtree-resolution helper reads the snapshot's
/// `effective_text_scale()` as the inherited factor a driven foundation
/// media-query `TextScaler` resolves against.
///
/// That `TextScaler` is Flutter's `MediaQueryData.textScaler`, which a
/// nested `CupertinoTheme` never replaces — it carries no text-scale
/// field (`cupertino/theme.dart:179-197`).
///
/// The nearest subtree `TextScaler` then resolves against that factor, so
/// a scoped `text_scale` steers runtime font syncs (WP-3) without touching
/// spawn-time sizes.
///
/// The two scope axes compose independently, like Flutter's separate
/// inherited lookups: a nearer [`CupertinoInterfaceLevelScope`] still wins
/// the elevation quadrant over the snapshot's level while
/// brightness/contrast come from the scope.
///
/// The scope steers runtime colour *bindings* plus the runtime
/// font/icon/direction/locale syncs (WP-24-7, CUP-F02).
///
/// Spawn-time values a builder authored from the theme it was handed
/// (plain `BackgroundColor`/`TextColor`/`BorderColor` components, cloned
/// themes, geometries) are documented as untouched unless a runtime sync
/// owns them — ECS has no `BuildContext`, so there is no spawn-time
/// inheritance (decision F-02).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoThemeScope(pub CupertinoThemeData);

impl CupertinoThemeScope {
    /// Creates a scope holding the theme `snapshot` for its subtree.
    #[must_use]
    pub const fn new(theme: CupertinoThemeData) -> Self {
        Self(theme)
    }
}

#[cfg(test)]
mod tests {
    use super::CupertinoBrightness::{Dark, Light};
    use super::CupertinoUserInterfaceLevel::{Base, Elevated};
    use super::*;

    /// A sample whose eight quadrants are all distinct.
    fn sample() -> CupertinoDynamicColor {
        CupertinoDynamicColor {
            color: Color::srgb_u8(0x10, 0, 0),
            dark_color: Color::srgb_u8(0x20, 0, 0),
            high_contrast_color: Color::srgb_u8(0x30, 0, 0),
            dark_high_contrast_color: Color::srgb_u8(0x40, 0, 0),
            elevated_color: Color::srgb_u8(0x50, 0, 0),
            dark_elevated_color: Color::srgb_u8(0x60, 0, 0),
            high_contrast_elevated_color: Color::srgb_u8(0x70, 0, 0),
            dark_high_contrast_elevated_color: Color::srgb_u8(0x80, 0, 0),
        }
    }

    #[test]
    fn resolve_selects_every_quadrant() {
        let color = sample();

        assert_eq!(color.resolve(Light, false, Base), color.color);
        assert_eq!(color.resolve(Light, true, Base), color.high_contrast_color);
        assert_eq!(color.resolve(Light, false, Elevated), color.elevated_color);
        assert_eq!(
            color.resolve(Light, true, Elevated),
            color.high_contrast_elevated_color
        );
        assert_eq!(color.resolve(Dark, false, Base), color.dark_color);
        assert_eq!(
            color.resolve(Dark, true, Base),
            color.dark_high_contrast_color
        );
        assert_eq!(
            color.resolve(Dark, false, Elevated),
            color.dark_elevated_color
        );
        assert_eq!(
            color.resolve(Dark, true, Elevated),
            color.dark_high_contrast_elevated_color
        );
        // The forwarder matches the method.
        assert_eq!(
            CupertinoColors::resolve(color, Dark, true, Elevated),
            color.dark_high_contrast_elevated_color
        );
    }

    #[test]
    fn with_dark_mirrors_elevated_quadrants() {
        let light = Color::srgb_u8(0xAA, 0xBB, 0xCC);
        let dark = Color::srgb_u8(0x11, 0x22, 0x33);
        let color = CupertinoDynamicColor::with_dark(light, dark);

        assert_eq!(color.color, light);
        assert_eq!(color.dark_color, dark);
        assert_eq!(color.high_contrast_color, light);
        assert_eq!(color.dark_high_contrast_color, dark);
        assert_eq!(color.elevated_color, light);
        assert_eq!(color.dark_elevated_color, dark);
        assert_eq!(color.high_contrast_elevated_color, light);
        assert_eq!(color.dark_high_contrast_elevated_color, dark);

        // A fully constant color resolves to itself in every quadrant.
        let constant = CupertinoDynamicColor::new(light);
        assert_eq!(constant.resolve(Dark, true, Elevated), light);
    }

    #[test]
    fn is_dynamic_detects_divergent_quadrants() {
        let constant = CupertinoDynamicColor::new(Color::srgb_u8(0x12, 0x34, 0x56));
        assert!(!constant.is_dynamic());
        assert!(CupertinoDynamicColor::with_dark(Color::BLACK, Color::WHITE).is_dynamic());

        let mut elevated_only = constant;
        elevated_only.elevated_color = Color::srgb_u8(0xFF, 0, 0);
        assert!(elevated_only.is_dynamic());
    }

    #[test]
    fn axis_predicates_report_each_appearance_axis() {
        // Constant colour: dependent on nothing.
        let constant = CupertinoDynamicColor::new(Color::BLACK);
        assert!(!constant.is_brightness_dependent());
        assert!(!constant.is_high_contrast_dependent());
        assert!(!constant.is_interface_elevation_dependent());
        assert!(!constant.is_dynamic());

        // Brightness-only variation.
        let brightness_only = CupertinoDynamicColor::with_dark(Color::BLACK, Color::WHITE);
        assert!(brightness_only.is_brightness_dependent());
        assert!(!brightness_only.is_high_contrast_dependent());
        assert!(!brightness_only.is_interface_elevation_dependent());

        // Contrast-only variation.
        let contrast_only = CupertinoDynamicColor::with_brightness_and_contrast(
            Color::BLACK,
            Color::BLACK,
            Color::WHITE,
            Color::WHITE,
        );
        assert!(!contrast_only.is_brightness_dependent());
        assert!(contrast_only.is_high_contrast_dependent());
        assert!(!contrast_only.is_interface_elevation_dependent());

        // Elevation-only variation: only the elevated quadrants differ,
        // identically in light and dark, so no other axis reads true.
        let mut elevation_only = constant;
        elevation_only.elevated_color = Color::WHITE;
        elevation_only.dark_elevated_color = Color::WHITE;
        elevation_only.high_contrast_elevated_color = Color::WHITE;
        elevation_only.dark_high_contrast_elevated_color = Color::WHITE;
        assert!(!elevation_only.is_brightness_dependent());
        assert!(!elevation_only.is_high_contrast_dependent());
        assert!(elevation_only.is_interface_elevation_dependent());

        // The eight-quadrant probe varies along every axis.
        let probe = sample();
        assert!(probe.is_brightness_dependent());
        assert!(probe.is_high_contrast_dependent());
        assert!(probe.is_interface_elevation_dependent());
    }

    #[test]
    fn palette_matches_flutter_argb() {
        assert_eq!(
            CupertinoColors::SYSTEM_BLUE.resolve(Light, false, Base),
            Color::srgb_u8(0, 122, 255)
        );
        assert_eq!(
            CupertinoColors::SYSTEM_BLUE.resolve(Dark, true, Base),
            Color::srgb_u8(64, 156, 255)
        );
        assert_eq!(
            CupertinoColors::SECONDARY_LABEL.resolve(Light, false, Base),
            Color::srgba_u8(60, 60, 67, 153)
        );
        assert_eq!(
            CupertinoColors::SYSTEM_BACKGROUND.resolve(Dark, false, Elevated),
            Color::srgb_u8(28, 28, 30)
        );
        assert_eq!(
            CupertinoColors::SEPARATOR.resolve(Dark, false, Elevated),
            Color::srgba_u8(210, 210, 210, 153)
        );
        assert_eq!(
            CupertinoColors::GREY6.resolve(Light, false, Base),
            Color::srgb_u8(242, 242, 247)
        );
        // `with_brightness_and_contrast` mirrors the base quadrants when elevated.
        assert_eq!(
            CupertinoColors::SYSTEM_BLUE.resolve(Light, true, Elevated),
            CupertinoColors::SYSTEM_BLUE.resolve(Light, true, Base)
        );
    }

    #[test]
    fn map_and_alpha_helpers_transform_every_variant() {
        let color = sample().with_alpha(0.5);
        for variant in [
            color.color,
            color.dark_color,
            color.high_contrast_color,
            color.dark_high_contrast_color,
            color.elevated_color,
            color.dark_elevated_color,
            color.high_contrast_elevated_color,
            color.dark_high_contrast_elevated_color,
        ] {
            assert_eq!(variant.alpha(), 0.5);
        }

        let scaled = CupertinoDynamicColor::new(Color::WHITE).scaled_alpha(0.5);
        assert_eq!(scaled.resolve(Light, false, Base).alpha(), 0.5);
        let bright = CupertinoDynamicColor::new(Color::WHITE).with_brightness_alpha(0.25, 0.75);
        assert_eq!(bright.resolve(Light, true, Elevated).alpha(), 0.25);
        assert_eq!(bright.resolve(Dark, true, Elevated).alpha(), 0.75);

        let mid = CupertinoDynamicColor::new(Color::BLACK)
            .lerped(CupertinoDynamicColor::new(Color::WHITE), 0.5);
        let mid_srgba = mid.color.to_srgba();
        assert!((mid_srgba.red - 0.5).abs() < 1.0e-6, "{mid_srgba:?}");
        assert!((mid_srgba.green - 0.5).abs() < 1.0e-6, "{mid_srgba:?}");
        assert!((mid_srgba.blue - 0.5).abs() < 1.0e-6, "{mid_srgba:?}");
        assert_eq!(mid_srgba.alpha, 1.0);
        assert_eq!(mid.dark_high_contrast_elevated_color, mid.color);
    }

    #[test]
    fn transparent_is_transparent_in_every_quadrant() {
        // Flutter `cupertino/colors.dart:90`: `transparent = Color(0x00000000)`.
        assert_eq!(
            CupertinoColors::TRANSPARENT,
            CupertinoDynamicColor::new(Color::NONE)
        );
        assert_eq!(
            CupertinoColors::TRANSPARENT.resolve(Light, false, Base),
            Color::NONE
        );
        assert_eq!(
            CupertinoColors::TRANSPARENT.resolve(Dark, true, Elevated),
            Color::NONE
        );
        assert_eq!(
            CupertinoColors::TRANSPARENT
                .resolve(Dark, false, Elevated)
                .alpha(),
            0.0
        );
        assert!(!CupertinoColors::TRANSPARENT.is_dynamic());
    }

    #[test]
    fn resolved_with_alpha_freezes_on_theme_quadrant() {
        // WP-9/C-14: Flutter's `CupertinoDynamicColor.withAlpha`
        // delegates to `_effectiveColor.withAlpha`
        // (`cupertino/colors.dart:1209`), i.e. it collapses to the
        // current appearance first. `resolved_with_alpha` mirrors that
        // against an explicit theme, while `with_alpha` (the binding
        // transform) keeps every quadrant dynamic.
        let color = sample();
        let light = CupertinoThemeData::default();
        assert_eq!(
            color.resolved_with_alpha(&light, 0.5),
            color.color.with_alpha(0.5)
        );

        let dark_elevated_high_contrast = CupertinoThemeData::default()
            .with_brightness(Dark)
            .with_high_contrast(true)
            .with_interface_level(Elevated);
        let resolved = color.resolved_with_alpha(&dark_elevated_high_contrast, 0.25);
        assert_eq!(
            resolved,
            color.dark_high_contrast_elevated_color.with_alpha(0.25)
        );
        assert_eq!(resolved.to_srgba().alpha, 0.25);
        // Frozen on the dark/high-contrast/elevated quadrant: not the
        // light quadrant the quadrant-transforming `with_alpha` keeps
        // available for runtime bindings.
        assert_ne!(resolved, color.color.with_alpha(0.25));
        let dynamic = color.with_alpha(0.25);
        assert_eq!(
            dynamic.resolve(Dark, true, Elevated),
            color.dark_high_contrast_elevated_color.with_alpha(0.25)
        );
        assert_eq!(
            dynamic.resolve(Light, false, Base),
            color.color.with_alpha(0.25)
        );
    }

    #[test]
    fn resolved_lerped_freezes_on_theme_quadrant_while_lerped_stays_dynamic() {
        // WP-9/C-14: Flutter's `Color.lerp` reads the component getters,
        // which delegate to the resolved effective colour
        // (`cupertino/colors.dart:1228-1237`). `resolved_lerped`
        // mirrors that collapse against an explicit theme; `lerped`
        // (the binding transform) interpolates every quadrant pair.
        let from = CupertinoDynamicColor::with_dark(Color::BLACK, Color::WHITE);
        let to = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let dynamic = from.lerped(to, 0.25);
        let light_quarter = dynamic.resolve(Light, false, Base).to_srgba();
        let dark_quarter = dynamic.resolve(Dark, false, Base).to_srgba();
        assert!(
            (light_quarter.red - 0.25).abs() < 1.0e-6,
            "{light_quarter:?}"
        );
        assert!((dark_quarter.red - 0.75).abs() < 1.0e-6, "{dark_quarter:?}");

        let dark = CupertinoThemeData::default().with_brightness(Dark);
        let resolved = from.resolved_lerped(&dark, to, 0.25);
        // Frozen on the dark quadrant pair — exactly the dark quadrant
        // of the quadrant-transforming `lerped`, and not the light one.
        assert_eq!(resolved, dynamic.resolve(Dark, false, Base));
        assert_ne!(resolved, dynamic.resolve(Light, false, Base));

        // `t` clamping is inherited from the foundation `lerp_srgba`
        // the binding transform also uses: out-of-range fractions pin
        // to the resolved endpoints.
        assert_eq!(
            from.resolved_lerped(&dark, to, 2.0).to_srgba(),
            Color::BLACK.to_srgba()
        );
        assert_eq!(
            from.resolved_lerped(&dark, to, -1.0).to_srgba(),
            Color::WHITE.to_srgba()
        );
    }

    #[test]
    fn per_channel_and_with_values_transform_every_quadrant() {
        // CUP-F03: binding-safe channel transforms mirror Flutter's
        // `withRed`/`withGreen`/`withBlue`/`withValues` while keeping
        // all eight appearance quadrants alive.
        let base = CupertinoDynamicColor::with_dark(
            Color::srgba_u8(10, 20, 30, 200),
            Color::srgba_u8(40, 50, 60, 100),
        );
        let quadrants = |color: CupertinoDynamicColor| {
            [
                color.color,
                color.dark_color,
                color.high_contrast_color,
                color.dark_high_contrast_color,
                color.elevated_color,
                color.dark_elevated_color,
                color.high_contrast_elevated_color,
                color.dark_high_contrast_elevated_color,
            ]
        };

        let red = base.with_red(0.75);
        let green = base.with_green(0.25);
        let blue = base.with_blue(0.125);
        for (index, variant) in quadrants(base).into_iter().enumerate() {
            let original = variant.to_srgba();
            let red_srgb = quadrants(red)[index].to_srgba();
            assert_eq!(red_srgb.red, 0.75);
            assert_eq!(red_srgb.green, original.green);
            assert_eq!(red_srgb.blue, original.blue);
            assert_eq!(red_srgb.alpha, original.alpha);
            let green_srgb = quadrants(green)[index].to_srgba();
            assert_eq!(green_srgb.green, 0.25);
            assert_eq!(green_srgb.red, original.red);
            let blue_srgb = quadrants(blue)[index].to_srgba();
            assert_eq!(blue_srgb.blue, 0.125);
            assert_eq!(blue_srgb.green, original.green);
        }

        let values = base.with_values(Some(0.5), Some(0.2), Some(0.3), Some(0.4));
        for variant in quadrants(values) {
            let srgb = variant.to_srgba();
            assert_eq!(srgb.alpha, 0.5);
            assert_eq!(srgb.red, 0.2);
            assert_eq!(srgb.green, 0.3);
            assert_eq!(srgb.blue, 0.4);
        }
        // Partial updates leave omitted channels untouched; an
        // alpha-only update preserves the original variant.
        let partial = base.with_values(None, Some(0.9), None, None);
        for (index, variant) in quadrants(base).into_iter().enumerate() {
            let original = variant.to_srgba();
            let updated = quadrants(partial)[index].to_srgba();
            assert_eq!(updated.red, 0.9);
            assert_eq!(updated.green, original.green);
            assert_eq!(updated.blue, original.blue);
            assert_eq!(updated.alpha, original.alpha);
        }
        assert_eq!(base.with_values(None, None, None, None), base);
        let alpha_only = base.with_values(Some(0.25), None, None, None);
        for (index, variant) in quadrants(base).into_iter().enumerate() {
            let updated = quadrants(alpha_only)[index];
            assert_eq!(updated.to_srgba().alpha, 0.25);
            assert_eq!(
                std::mem::discriminant(&updated),
                std::mem::discriminant(&variant)
            );
        }
    }

    #[test]
    fn resolved_with_channel_helpers_freeze_on_theme_quadrant() {
        // CUP-F03: `resolved_with_red`/`green`/`blue`/`values` are the
        // static-context counterparts of the quadrant transforms
        // (Flutter delegates them to `_effectiveColor`, freezing on
        // the current appearance).
        let color = CupertinoDynamicColor::with_dark(
            Color::srgba_u8(10, 20, 30, 255),
            Color::srgba_u8(40, 50, 60, 200),
        );
        let light = CupertinoThemeData::default();
        let dark_high = CupertinoThemeData::default()
            .with_brightness(Dark)
            .with_high_contrast(true)
            .with_interface_level(Elevated);

        let resolved_red = color.resolved_with_red(&dark_high, 0.5);
        let expected_red = Color::Srgba(color.dark_color.to_srgba().with_red(0.5));
        assert_eq!(resolved_red, expected_red);
        assert_ne!(
            resolved_red,
            color.resolved_with_red(&light, 0.5),
            "the frozen quadrant differs from the light one"
        );
        assert_eq!(
            color.resolved_with_green(&light, 0.25),
            Color::Srgba(color.color.to_srgba().with_green(0.25))
        );
        assert_eq!(
            color.resolved_with_blue(&dark_high, 0.75),
            Color::Srgba(color.dark_color.to_srgba().with_blue(0.75))
        );
        assert_eq!(
            color.resolved_with_values(&dark_high, Some(0.5), Some(0.2), Some(0.3), Some(0.4)),
            Color::Srgba(bevy::color::Srgba::new(0.2, 0.3, 0.4, 0.5))
        );
        assert_eq!(
            color.resolved_with_values(&light, None, None, None, None),
            color.color
        );
        // The quadrant-transforming methods stay dynamic beside them.
        let dynamic_red = color.with_red(0.5);
        assert_eq!(dynamic_red.resolve(Dark, true, Elevated), expected_red);
        assert_ne!(dynamic_red.resolve(Light, false, Base), expected_red);
    }

    #[test]
    fn defaults_are_light_and_base() {
        assert_eq!(CupertinoBrightness::default(), Light);
        assert_eq!(CupertinoUserInterfaceLevel::default(), Base);
        assert_eq!(CupertinoInterfaceLevel::default().0, Base);
    }
}
