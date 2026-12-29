//! The `Typography` aggregate's platform variants and theme-wide
//! localization (WP-28-1/MAT-04).
//!
//! Flutter's `Typography.material2021(platform:, colorScheme:)`
//! (`material/typography.dart:175-228`) picks one of five black/white
//! colour-theme pairs by `TargetPlatform`:
//!
//! - `MountainView` (Android/Fuchsia, Roboto),
//! - `Redmond` (Windows, Segoe UI),
//! - `Helsinki` (Linux, Roboto),
//! - `Cupertino` (iOS, CupertinoSystemDisplay/Text),
//! - `RedwoodCity` (macOS, `.AppleSystemUIFont`).
//!
//! It then applies the colour scheme's colours uniformly: the black theme
//! takes `displayColor`/`bodyColor` = `onSurface` (light) or `surface`
//! (dark), the white theme the opposite pair (`typography.dart:197-206`).
//!
//! Bevy has no `TargetPlatform` source, so [`Md3TargetPlatform`] is a plain
//! host-chosen value (with a `cfg`-based [`Md3TargetPlatform::current`]
//! mirroring the splash-factory platform default). The constructors live
//! here as inherent impls beside the aggregate they complete in
//! `text_theme`.
//!
//! `Theme.of` localization (`material/theme.dart:136-153`) feeds the
//! geometry theme for the locale's script category under the theme's text
//! styles (`ThemeData.localize`, `material/theme_data.dart:1743-1766`):
//! `geometry.merge(colour.merge(host))`.
//!
//! [`Md3Typography::localized_text_theme`] is that merge;
//! [`Md3Theme::effective_text_theme`] and
//! [`Md3Theme::effective_primary_text_theme`] are its theme-wide entry
//! points, driven by the theme's `locale` in the typography sync.

use bevy::color::Color;

use crate::foundations::color::Md3ColorScheme;
use crate::foundations::text_theme::{
    Md3ScriptCategory, Md3TextTheme, Md3Typography, PartialTypeStyle,
};
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypeScaleToken;

/// The host platform whose Flutter platform typography variant
/// applies (`foundation/platform.dart:65-83`).
///
/// Bevy exposes no `TargetPlatform` source, so — like
/// [`Md3Theme::preferred_touch_profile`] and the splash-factory
/// platform default — the host owns this choice; it only selects
/// family names and slot-colour opacities for the `black`/`white`
/// themes, never runtime behaviour the host cannot override by
/// replacing the themes wholesale.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TargetPlatform {
    /// Android (`MountainView`: Roboto).
    #[default]
    Android,
    /// Fuchsia (`MountainView`: Roboto).
    Fuchsia,
    /// iOS (Cupertino: CupertinoSystemDisplay/Text).
    Ios,
    /// Linux (Helsinki: Roboto).
    Linux,
    /// macOS (`RedwoodCity`: `.AppleSystemUIFont`).
    MacOs,
    /// Windows (Redmond: Segoe UI).
    Windows,
}

impl Md3TargetPlatform {
    /// Every platform in stable declaration order.
    pub const ALL: [Self; 6] = [
        Self::Android,
        Self::Fuchsia,
        Self::Ios,
        Self::Linux,
        Self::MacOs,
        Self::Windows,
    ];

    /// The platform this binary was compiled for, mirroring
    /// Flutter's `defaultTargetPlatform` for the common Bevy
    /// targets; an unknown target falls back to Android (Flutter's
    /// `material2021` parameter default, `typography.dart:176`).
    ///
    /// On `wasm32` the browser OS is not visible at compile time, so the
    /// fallback is Android; web hosts set [`Md3Theme::platform`] (Flutter's
    /// `ThemeData.platform`) to the browser OS instead (md-inputs WP-30-1/
    /// MAT-34, `foundation/_platform_web.dart:45-59`).
    #[must_use]
    pub const fn current() -> Self {
        cfg_select! {
            target_os = "ios" => Self::Ios,
            target_os = "macos" => Self::MacOs,
            target_os = "windows" => Self::Windows,
            target_os = "linux" => Self::Linux,
            target_os = "fuchsia" => Self::Fuchsia,
            _ => Self::Android,
        }
    }

    /// Returns `true` when Flutter's platform-keyed tooltip defaults
    /// select the mobile (touch) profile on this platform: `32 dp`
    /// minimum height, `16 dp` horizontal padding and `14 sp` text on
    /// Android/Fuchsia/iOS, against `24 dp` / `8 dp` / `12 sp` on the
    /// desktop platforms (`material/tooltip.dart` ›
    /// `_getDefaultTooltipHeight` / `_getDefaultPadding` /
    /// `_getDefaultFontSize` switch on `TargetPlatform`).
    #[must_use]
    pub const fn uses_touch_profile(self) -> bool {
        matches!(self, Self::Android | Self::Fuchsia | Self::Ios)
    }

    /// Returns the canonical persisted string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Fuchsia => "fuchsia",
            Self::Ios => "ios",
            Self::Linux => "linux",
            Self::MacOs => "macos",
            Self::Windows => "windows",
        }
    }

    /// Parses a persisted platform string; unknown values fall back
    /// to [`Self::Android`] (the `material2021` default).
    #[must_use]
    pub fn from_db_str(value: &str) -> Self {
        match value.trim() {
            "fuchsia" => Self::Fuchsia,
            "ios" => Self::Ios,
            "linux" => Self::Linux,
            "macos" => Self::MacOs,
            "windows" => Self::Windows,
            _ => Self::Android,
        }
    }
}

/// Builds one platform colour theme: family + slot colour per
/// slot, geometry unset (Flutter's `black*`/`white*` themes carry
/// colour and family only, `typography.dart:376-1383`).
fn platform_color_theme(platform: Md3TargetPlatform, dark_glyphs: bool) -> Md3TextTheme {
    // Family selection per platform (`_withPlatform`,
    // `typography.dart:209-228`): Cupertino splits display slots
    // (display*, headline*, titleLarge) from text slots.
    let (display_family, text_family): (&'static str, &'static str) = match platform {
        Md3TargetPlatform::Ios => ("CupertinoSystemDisplay", "CupertinoSystemText"),
        Md3TargetPlatform::Windows => ("Segoe UI", "Segoe UI"),
        Md3TargetPlatform::MacOs => (".AppleSystemUIFont", ".AppleSystemUIFont"),
        Md3TargetPlatform::Android | Md3TargetPlatform::Fuchsia | Md3TargetPlatform::Linux => {
            ("Roboto", "Roboto")
        }
    };
    // Slot colours (`blackMountainView`/`whiteMountainView` and
    // their platform twins share the pattern): the display group
    // (display*, headlineLarge/Medium, bodySmall) is `black54` /
    // `white70`; titleSmall/labelMedium/labelSmall are opaque
    // black/white; the remaining body slots are `black87` / white.
    // Exact Flutter ARGB alphas: 0x8A (black54), 0xDD (black87,
    // `colors.dart:310`), 0xB3 (white70).
    let (display_color, body_color, pure_color) = if dark_glyphs {
        (
            Color::srgba_u8(0, 0, 0, 0x8A),
            Color::srgba_u8(0, 0, 0, 0xDD),
            Color::BLACK,
        )
    } else {
        (
            Color::srgba_u8(255, 255, 255, 0xB3),
            Color::WHITE,
            Color::WHITE,
        )
    };
    let slot = |token: TypeScaleToken, family: &str, color: Color| {
        (
            token,
            PartialTypeStyle::new()
                .with_font_family(family)
                .with_color(color),
        )
    };
    let slots: [(TypeScaleToken, PartialTypeStyle); 15] = [
        slot(TypeScaleToken::DisplayLarge, display_family, display_color),
        slot(TypeScaleToken::DisplayMedium, display_family, display_color),
        slot(TypeScaleToken::DisplaySmall, display_family, display_color),
        slot(TypeScaleToken::HeadlineLarge, display_family, display_color),
        slot(
            TypeScaleToken::HeadlineMedium,
            display_family,
            display_color,
        ),
        slot(TypeScaleToken::HeadlineSmall, display_family, body_color),
        slot(TypeScaleToken::TitleLarge, display_family, body_color),
        slot(TypeScaleToken::TitleMedium, text_family, body_color),
        slot(TypeScaleToken::TitleSmall, text_family, pure_color),
        slot(TypeScaleToken::BodyLarge, text_family, body_color),
        slot(TypeScaleToken::BodyMedium, text_family, body_color),
        slot(TypeScaleToken::BodySmall, text_family, display_color),
        slot(TypeScaleToken::LabelLarge, text_family, body_color),
        slot(TypeScaleToken::LabelMedium, text_family, pure_color),
        slot(TypeScaleToken::LabelSmall, text_family, pure_color),
    ];
    let mut theme = Md3TextTheme::new();
    for (token, patch) in slots {
        theme = theme.with_slot(token, patch);
    }
    theme
}

impl Md3TextTheme {
    /// The dark-glyph colour theme for `platform` (Flutter's
    /// `blackMountainView`/`blackRedmond`/`blackHelsinki`/
    /// `blackCupertino`/`blackRedwoodCity` selection,
    /// `typography.dart:218-226`).
    #[must_use]
    pub fn black_for_platform(platform: Md3TargetPlatform) -> Self {
        platform_color_theme(platform, true)
    }

    /// The light-glyph colour theme for `platform` (the `white*`
    /// twins of [`Self::black_for_platform`]).
    #[must_use]
    pub fn white_for_platform(platform: Md3TargetPlatform) -> Self {
        platform_color_theme(platform, false)
    }

    /// Applies `ThemeData.fontFamily` / `fontFamilyFallback` to every
    /// present slot (`TextTheme.apply(fontFamily:, fontFamilyFallback:)` in
    /// `theme_data.dart:510-517`, MAT-23).
    ///
    /// The default colour themes carry platform families (Roboto/Segoe
    /// UI/…), and the host's theme-wide family must override those
    /// **before** the host `textTheme`/`primaryTextTheme` merge.
    ///
    /// Only the family fields change; metrics (including `line_height_sp`)
    /// stay untouched, so this is unlike [`Self::apply`]'s height
    /// recomputation.
    #[must_use]
    pub(crate) fn apply_font_family_overrides(
        mut self,
        family: Option<&str>,
        fallbacks: &[String],
    ) -> Self {
        let family = family.map(str::trim).filter(|name| !name.is_empty());
        let fallbacks: Vec<String> = fallbacks
            .iter()
            .map(|name| name.trim())
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        if family.is_none() && fallbacks.is_empty() {
            return self;
        }
        for token in TypeScaleToken::baseline_tokens() {
            let Some(mut patch) = self.slot(token).cloned() else {
                continue;
            };
            if let Some(family) = family {
                patch.font_family = Some(family.to_owned());
            }
            if !fallbacks.is_empty() {
                patch.font_family_fallback.clone_from(&fallbacks);
            }
            self = self.with_slot(token, patch);
        }
        self
    }

    /// Android/Fuchsia dark glyphs (`Typography.blackMountainView`,
    /// `typography.dart:376-471`).
    #[must_use]
    pub fn black_mountain_view() -> Self {
        Self::black_for_platform(Md3TargetPlatform::Android)
    }

    /// Android/Fuchsia light glyphs (`whiteMountainView`,
    /// `typography.dart:472-567`).
    #[must_use]
    pub fn white_mountain_view() -> Self {
        Self::white_for_platform(Md3TargetPlatform::Android)
    }

    /// Windows dark glyphs (`blackRedmond`, `typography.dart:568`).
    #[must_use]
    pub fn black_redmond() -> Self {
        Self::black_for_platform(Md3TargetPlatform::Windows)
    }

    /// Windows light glyphs (`whiteRedmond`, `typography.dart:664`).
    #[must_use]
    pub fn white_redmond() -> Self {
        Self::white_for_platform(Md3TargetPlatform::Windows)
    }

    /// Linux dark glyphs (`blackHelsinki`, `typography.dart:771`).
    #[must_use]
    pub fn black_helsinki() -> Self {
        Self::black_for_platform(Md3TargetPlatform::Linux)
    }

    /// Linux light glyphs (`whiteHelsinki`, `typography.dart:882`).
    #[must_use]
    pub fn white_helsinki() -> Self {
        Self::white_for_platform(Md3TargetPlatform::Linux)
    }

    /// iOS dark glyphs (`blackCupertino`, `typography.dart:995`).
    #[must_use]
    pub fn black_cupertino() -> Self {
        Self::black_for_platform(Md3TargetPlatform::Ios)
    }

    /// iOS light glyphs (`whiteCupertino`, `typography.dart:1093`).
    #[must_use]
    pub fn white_cupertino() -> Self {
        Self::white_for_platform(Md3TargetPlatform::Ios)
    }

    /// macOS dark glyphs (`blackRedwoodCity`, `typography.dart:1191`).
    #[must_use]
    pub fn black_redwood_city() -> Self {
        Self::black_for_platform(Md3TargetPlatform::MacOs)
    }

    /// macOS light glyphs (`whiteRedwoodCity`, `typography.dart:1289`).
    #[must_use]
    pub fn white_redwood_city() -> Self {
        Self::white_for_platform(Md3TargetPlatform::MacOs)
    }
}

impl Md3Typography {
    /// Builds the Material 2021 aggregate for `platform`
    /// (`Typography.material2021(platform:, colorScheme:)`,
    /// `typography.dart:175-207`).
    ///
    /// With `scheme`, the black theme's slot colours become the scheme's
    /// dark glyph colour and the white theme's the light one, uniformly,
    /// through `apply(displayColor:, bodyColor:)` (`typography.dart:203-206`):
    /// light schemes use `onSurface` for black and `surface` for white, dark
    /// schemes swap them.
    ///
    /// Without a scheme the platform slot opacities (`black54` …) survive
    /// verbatim.
    #[must_use]
    pub fn material_2021_for(platform: Md3TargetPlatform, scheme: Option<&Md3ColorScheme>) -> Self {
        let mut aggregate = Self {
            black: Md3TextTheme::black_for_platform(platform),
            white: Md3TextTheme::white_for_platform(platform),
            english_like: Md3TextTheme::english_like_2021(),
            dense: Md3TextTheme::dense(),
            tall: Md3TextTheme::tall(),
        };
        if let Some(scheme) = scheme {
            let (dark_glyph, light_glyph) = if scheme.is_dark {
                (scheme.surface, scheme.on_surface)
            } else {
                (scheme.on_surface, scheme.surface)
            };
            let apply_for = |color: Color| {
                crate::foundations::text_theme::Md3TextThemeApply::new()
                    .with_display_color(color)
                    .with_body_color(color)
            };
            aggregate.black = aggregate.black.clone().apply(&apply_for(dark_glyph));
            aggregate.white = aggregate.white.clone().apply(&apply_for(light_glyph));
        }
        aggregate
    }

    /// Returns the colour theme matching `dark` (`black` for light
    /// appearance, `white` for dark — `theme_data.dart:508`).
    #[must_use]
    pub const fn color_theme_for(&self, dark: bool) -> &Md3TextTheme {
        if dark { &self.white } else { &self.black }
    }

    /// The localized text theme for `category` under `host` overrides
    /// (Flutter `ThemeData.localize`, `theme_data.dart:1760-1763`).
    ///
    /// It is the geometry theme merged below the colour theme selected by
    /// `dark`, merged below `host` when present. Field-wise throughout: host
    /// fields win, colour/family come from the colour theme where the host
    /// leaves them unset, geometry fills the rest.
    #[must_use]
    pub fn localized_text_theme(
        &self,
        category: Md3ScriptCategory,
        dark: bool,
        host: Option<Md3TextTheme>,
    ) -> Md3TextTheme {
        self.localized_text_theme_with_font(category, dark, host, None, &[])
    }

    /// [`Self::localized_text_theme`] with `ThemeData.fontFamily` /
    /// `fontFamilyFallback` applied to the selected colour theme before the
    /// host `textTheme`/`primaryTextTheme` merge (`theme_data.dart:508-525`,
    /// MAT-23).
    ///
    /// Applying the theme-wide family to the platform colour theme first
    /// preserves the Flutter precedence: explicit host slot families > theme
    /// `fontFamily` > platform family.
    #[must_use]
    pub(crate) fn localized_text_theme_with_font(
        &self,
        category: Md3ScriptCategory,
        dark: bool,
        host: Option<Md3TextTheme>,
        font_family: Option<&str>,
        font_family_fallback: &[String],
    ) -> Md3TextTheme {
        let geometry = self.geometry_theme(category).clone();
        let colour = self
            .color_theme_for(dark)
            .clone()
            .apply_font_family_overrides(font_family, font_family_fallback);
        let base = match host {
            Some(host) => colour.merge(host),
            None => colour,
        };
        geometry.merge(base)
    }
}

/// Mirrors `ThemeData.estimateBrightnessForColor`
/// (`theme_data.dart:1773-1788`): a colour estimates as dark unless
/// `(relative_luminance + 0.05)^2 > 0.15`.
fn primary_color_is_dark(color: Color) -> bool {
    let luminance = crate::foundations::hct::relative_luminance(color);
    let shifted = luminance + 0.05;
    shifted * shifted <= 0.15
}

impl Md3Theme {
    /// Sets the theme-wide typography aggregate (`ThemeData.typography`,
    /// WP-28-1/MAT-04).
    ///
    /// When set, the typography sync resolves tokens through the localized
    /// aggregate ([`Self::effective_text_theme`]). `None` restores Flutter's
    /// derived default aggregate (`Typography.material2021(platform:
    /// current, colorScheme: effective scheme)`) under the host
    /// `text_theme` / `primary_text_theme` (WP-29-1/MAT-04).
    pub fn set_typography(&mut self, typography: Option<Md3Typography>) {
        self.typography = typography;
    }

    /// Returns this theme with the typography aggregate set (fluent).
    #[must_use]
    pub fn with_typography(mut self, typography: Md3Typography) -> Self {
        self.typography = Some(typography);
        self
    }

    /// Returns the localized primary text theme
    /// (`ThemeData.primaryTextTheme` after `localize`,
    /// `theme_data.dart:509-525,1761`, WP-28-1/MAT-04 + WP-29-1/MAT-04).
    ///
    /// It is the aggregate's geometry theme for this theme's locale merged
    /// below its colour theme, merged below the host primary theme. With
    /// [`Self::typography`] unset, Flutter's derived default aggregate
    /// (`material2021(platform: current, colorScheme: effective scheme)`)
    /// supplies the colour/family layer under the host primary theme.
    /// Navigation surfaces (`AppBar`) read this directly; the general
    /// typography sync never falls back to it.
    ///
    /// Flutter picks the primary colour theme by the *primary surface
    /// colour's* estimated brightness (`theme_data.dart:446-466`): M3 sets
    /// `primarySurfaceColor = isDark ? colorScheme.surface :
    /// colorScheme.primary` and `primaryColor ??= primarySurfaceColor`, then
    /// `primaryIsDark = estimateBrightnessForColor(primaryColor) == dark`,
    /// with the threshold `(L + 0.05)^2 > 0.15` for light
    /// (`theme_data.dart:1773-1788`).
    ///
    /// A dark theme therefore selects `typography.white` (light `onSurface`
    /// glyphs), even when the scheme's `primary` tonal role is light. A
    /// light theme selects by its (possibly overridden) `primary` role:
    /// `white` for a dark primary, `black` for a light one.
    ///
    /// The theme-wide `fontFamily` / `fontFamilyFallback` applies over the
    /// selected default colour theme before the host primary merge
    /// (`theme_data.dart:510-525`).
    #[must_use]
    pub fn effective_primary_text_theme(&self) -> Option<Md3TextTheme> {
        let scheme = self.color_scheme();
        let primary_surface_color = if scheme.is_dark {
            scheme.surface
        } else {
            scheme.primary
        };
        let primary_is_dark = primary_color_is_dark(primary_surface_color);
        let category = Md3ScriptCategory::for_locale(&self.locale);
        let font_family = self.font_family.as_deref();
        let font_family_fallback = self.effective_font_family_fallback();
        Some(self.typography.as_ref().map_or_else(
            || {
                Md3Typography::material_2021_for(self.effective_target_platform(), Some(&scheme))
                    .localized_text_theme_with_font(
                        category,
                        primary_is_dark,
                        self.primary_text_theme.clone(),
                        font_family,
                        &font_family_fallback,
                    )
            },
            |typography| {
                typography.localized_text_theme_with_font(
                    category,
                    primary_is_dark,
                    self.primary_text_theme.clone(),
                    font_family,
                    &font_family_fallback,
                )
            },
        ))
    }

    /// Returns a copy of this theme localized under `geometry`
    /// (Flutter `ThemeData.localize(base, localTextGeometry)`,
    /// `theme_data.dart:1743-1766`): both text themes become
    /// `geometry.merge(existing)` (an absent existing theme becomes the
    /// geometry theme itself).
    ///
    /// The typography sync performs the same merge per entity from
    /// [`Self::typography`]; this value form serves hosts that localize
    /// eagerly.
    #[must_use]
    pub fn localize(&self, geometry: &Md3TextTheme) -> Self {
        let mut localized = self.clone();
        localized.text_theme = Some(self.text_theme.as_ref().map_or_else(
            || geometry.clone(),
            |host| geometry.clone().merge(host.clone()),
        ));
        localized.primary_text_theme = Some(self.primary_text_theme.as_ref().map_or_else(
            || geometry.clone(),
            |host| geometry.clone().merge(host.clone()),
        ));
        localized
    }
}
