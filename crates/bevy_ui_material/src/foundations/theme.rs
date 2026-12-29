//! Runtime theme configuration, context-aware token resolution, and the
//! colour-sync system that keeps themed entities in step with the active
//! [`Md3Theme`].
//!
//! [`Md3Theme`] is the single source of truth for appearance, contrast,
//! scheme variant, seed colour, text scale, layout direction, locale, and the
//! Reduced Motion preference. Mutating it re-resolves every themed entity in
//! the next frame without despawning or respawning widgets:
//!
//! * [`Md3Theme::color_scheme`] resolves the full 43-role
//!   [`Md3ColorScheme`]: Flutter's fixed baseline constants while no
//!   generation input is set, otherwise generated from the seed.
//! * [`ThemeContext`] is inherited through the [`ChildOf`] hierarchy and
//!   raises the base surface role so cards, dialogs, sheets, menus, and HUDs
//!   read as visually raised without per-widget recolouring, while explicit
//!   container tiers selected by the Material defaults stay untouched.
//! * [`sync_theme_colors_system`] writes [`BackgroundColor`], [`BorderColor`],
//!   and [`TextColor`] only when the expected value actually differs, which
//!   makes it idempotent and cheap on idle frames.

use std::collections::HashSet;

use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Changed, Has, Or, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderColor};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub use super::action_icon_theme::{Md3ActionIconKind, Md3ActionIconThemeData};
use crate::effects::ripple::Md3SplashFactory;
use crate::foundations::color::{
    ContrastLevel, Md3ColorScheme, SchemeVariant, SemanticToken, apply_color_overrides,
    sanitize_contrast_value, upsert_color_override,
};
use crate::foundations::component_themes::{
    Md3AppBarThemeData, Md3CardThemeData, Md3ChipThemeData, Md3DialogThemeData,
    Md3DividerThemeData, Md3FloatingActionButtonThemeData, Md3MenuThemeData,
    Md3NavigationBarThemeData, Md3TabBarThemeData,
};
use crate::foundations::component_themes_buttons::{
    Md3ElevatedButtonThemeData, Md3FilledButtonThemeData, Md3IconButtonThemeData,
    Md3OutlinedButtonThemeData, Md3SegmentedButtonThemeData, Md3TextButtonThemeData,
    Md3ToggleButtonsThemeData,
};
use crate::foundations::component_themes_more::{
    Md3BadgeThemeData, Md3BannerThemeData, Md3BottomSheetThemeData, Md3CarouselThemeData,
    Md3DataTableThemeData, Md3DatePickerThemeData, Md3ExpansionTileThemeData, Md3IconThemeData,
    Md3ListTileThemeData, Md3NavigationDrawerThemeData, Md3NavigationRailThemeData,
    Md3ProgressIndicatorThemeData, Md3SearchBarThemeData, Md3SearchViewThemeData,
    Md3SnackBarThemeData, Md3TimePickerThemeData, Md3TooltipThemeData,
};
use crate::foundations::component_themes_rest::{
    Md3BottomAppBarThemeData, Md3BottomNavigationBarThemeData, Md3ButtonThemeData,
    Md3DrawerThemeData, Md3DropdownMenuThemeData, Md3MenuAnchorThemeData, Md3MenuBarThemeData,
    Md3MenuButtonThemeData, Md3ScrollbarThemeData, Md3TextSelectionThemeData,
};
use crate::foundations::input_decoration_theme::Md3InputDecorationThemeData;
use crate::foundations::state_property::{
    Md3CheckboxThemeData, Md3InputBorderThemeData, Md3RadioThemeData, Md3SliderThemeData,
    Md3SwitchThemeData,
};
pub use crate::foundations::theme_ink::Md3InkColors;
use crate::foundations::theme_scope::{ThemeScope, effective_scheme_for_entity};
use crate::foundations::theme_transition::{
    Md3TransitionalScheme, Md3TransitionalTheme, resolve_scheme_with_transitional,
};
use crate::foundations::typography_aggregate::Md3TargetPlatform;
#[allow(
    deprecated,
    reason = "re-export of the deprecated preset enum at its historical theme path (WP-3/WP-24-5)"
)]
pub use crate::foundations::visual_density::{
    Md3MaterialTapTargetSize, Md3ThemeDensity, Md3VisualDensity,
};
use bevy_ui_foundation::DimmedColors;
use bevy_ui_foundation::date::Locale;
use bevy_ui_foundation::numeric::fraction_or;

/// The brand seed used by [`Md3Theme::with_default_seed`] and by
/// `Md3ColorScheme::brand_light` / `brand_dark`.
///
/// Material green `#388E3C` keeps its identity in both light and dark
/// appearance and matches the host application's existing identity.
///
/// This is *not* the seed behind the defaults: with no seed, variant, or
/// contrast set, `Md3Theme::default()` and
/// `Md3ColorScheme::default_light/dark` return Flutter's fixed baseline
/// constants (`_colorSchemeLightM3`/`_colorSchemeDarkM3`,
/// `theme_data.dart:444,3380-3486`, primary `0xFF6750A4`) verbatim rather
/// than a scheme generated from the baseline purple. Setting any of the
/// generation inputs — including an explicit [`BASELINE_SEED`] — switches
/// to seed generation.
///
/// `Md3Theme::default().color_scheme()` equals
/// `Md3ColorScheme::default_light()`, and `with_default_seed()` (and the
/// `brand_*` schemes) remain the migration path that repaints the default
/// from the brand green.
pub const DEFAULT_SEED: Color = Color::srgb_u8(0x38, 0x8E, 0x3C);

/// Material Design 3 baseline purple seed (`#6750A4`).
pub const BASELINE_SEED: Color = Color::srgb_u8(0x67, 0x50, 0xA4);

/// Smallest supported text scale factor (default lower bound).
pub const MIN_TEXT_SCALE: f32 = 0.5;
/// Largest supported text scale factor (default upper bound).
pub const MAX_TEXT_SCALE: f32 = 3.0;

/// Returns the sanitised `(min, max)` text scale range for a pair of bounds.
///
/// This is the sanitisation rule for *per-subtree* clamps
/// (`ThemeTextScaleClamp` in `foundations/typography.rs`): Flutter
/// clamps the ambient `TextScaler` per subtree (`media_query.dart`
/// `textScaler.clamp`, `text_scaler.dart:62-134`).
///
/// A clamp's bounds, like the global factor, are a host decision rather
/// than a hard-coded `[0.5, 3.0]` window: a finite pair with
/// `0.0 <= min <= max` and `max > 0.0` is kept as-is.
///
/// Everything else (non-finite bounds, a negative minimum, or an
/// inverted range) falls back to the
/// [`MIN_TEXT_SCALE`]..=[`MAX_TEXT_SCALE`] default pair. Direct field
/// writes are repaired by the same rule on every effective read.
///
/// (The theme's former global `text_scale_range` field was removed in
/// WP-10 — the global factor is unbounded.)
pub(crate) const fn sanitize_text_scale_range(min: f32, max: f32) -> (f32, f32) {
    if min.is_finite() && max.is_finite() && min >= 0.0 && max >= min && max > 0.0 {
        (min, max)
    } else {
        (MIN_TEXT_SCALE, MAX_TEXT_SCALE)
    }
}

/// Collapses a non-finite or negative global text scale to `1.0`.
///
/// The global factor is *not* range-clamped: Flutter's platform
/// `TextScaler` (`media_query.dart`) is unbounded, and fixed-size
/// surfaces protect themselves with subtree clamps (navigation labels
/// at `1.3`, app-bar titles at `1.34`) instead of a global ceiling
/// silently shrinking accessibility text everywhere.
pub(crate) const fn sanitize_text_scale_value(scale: f32) -> f32 {
    if scale.is_finite() && scale >= 0.0 {
        scale
    } else {
        1.0
    }
}

/// Maximum number of ancestors [`nearest_theme_context`] walks before it
/// falls back to [`ThemeContext::Shell`].
///
/// `256` keeps deep game-UI hierarchies (nested panels inside sheets
/// inside dialogs) resolving their real context instead of silently
/// collapsing to `Shell`; the walk stays cycle-safe because it is
/// bounded by this count, not by visited tracking.
pub const MAX_THEME_CONTEXT_DEPTH: usize = 256;

/// The user-facing appearance preference.
///
/// [`Self::System`] follows the host operating system, which is reported
/// through [`Md3Theme::system_is_dark`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[non_exhaustive]
pub enum ThemeMode {
    /// Bright appearance.
    Light,
    /// Low-glare dark appearance.
    Dark,
    /// Follow the host system appearance.
    #[default]
    System,
}

impl ThemeMode {
    /// Every mode in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    /// Returns the canonical persisted string (`"light"`, `"dark"`, or `"system"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    /// Parses a persisted mode string.
    ///
    /// Unknown or empty values fall back to [`Self::System`] so a corrupt
    /// setting can never leave the application without an appearance.
    #[must_use]
    pub fn from_db_str(value: &str) -> Self {
        match value.trim() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    /// Resolves this preference against the host system appearance.
    #[must_use]
    pub const fn resolve(self, system_is_dark: bool) -> ResolvedTheme {
        match self {
            Self::Light => ResolvedTheme::Light,
            Self::Dark => ResolvedTheme::Dark,
            Self::System => {
                if system_is_dark {
                    ResolvedTheme::Dark
                } else {
                    ResolvedTheme::Light
                }
            }
        }
    }
}

/// The concrete appearance after [`ThemeMode::System`] has been resolved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[non_exhaustive]
pub enum ResolvedTheme {
    /// Bright appearance.
    #[default]
    Light,
    /// Dark appearance.
    Dark,
}

impl ResolvedTheme {
    /// Every resolved appearance in stable order.
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    /// Returns `true` for the dark appearance.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    /// Returns the canonical persisted string (`"light"` or `"dark"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// The writing direction of the active locale.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[non_exhaustive]
pub enum LayoutDirection {
    /// Left-to-right languages such as English.
    #[default]
    Ltr,
    /// Right-to-left languages such as Arabic and Hebrew.
    Rtl,
}

impl LayoutDirection {
    /// Every direction in stable order.
    pub const ALL: [Self; 2] = [Self::Ltr, Self::Rtl];

    /// Resolves a layout direction into the canonical horizontal direction.
    ///
    /// Identity today: `LayoutDirection` is the single direction type
    /// across the crate (the former `Md3HorizontalDirection` alias in
    /// `core::a11y` was removed in favour of this type).
    #[must_use]
    pub const fn from_layout(direction: Self) -> Self {
        direction
    }

    /// Returns `true` for right-to-left layout.
    #[must_use]
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }

    /// Returns `1.0` for left-to-right and `-1.0` for right-to-left.
    ///
    /// Backends multiply horizontal transforms, icon offsets, and drag
    /// distances with this factor to mirror a scene without branching.
    #[must_use]
    pub const fn mirror_factor(self) -> f32 {
        if self.is_rtl() { -1.0 } else { 1.0 }
    }

    /// Mirrors a horizontal coordinate around the leading edge.
    #[must_use]
    pub const fn mirror_x(self, x: f32) -> f32 {
        if self.is_rtl() { -x } else { x }
    }

    /// Returns the canonical persisted string (`"ltr"` or `"rtl"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
        }
    }
}

/// Central runtime theme configuration and the Material Design 3 resource.
///
/// Every field is public so host applications can wire settings, OS
/// appearance, locale, and accessibility preferences directly. Mutating the
/// resource is detected by change tracking and re-resolves the whole theme in
/// the next frame; no widget entities are recreated.
///
/// The struct is `#[non_exhaustive]`: new theme fields can be added without
/// breaking downstream exhaustive literals. Construct it through
/// [`Self::default`] (or [`Self::with_default_seed`]) and then assign fields
/// directly or through the `set_*` methods.
///
/// [`Self::text_scale`] is the deprecated legacy global text-scale
/// override: change it through [`Self::set_text_scale`] (or read it
/// through [`Self::effective_text_scale`]).
///
/// The media-query projection sync mirrors its effective value into the
/// foundation `MediaQueryData.text_scaler` while no host media value is
/// driven there (WP-7), and hosts should prefer driving the media query
/// directly.
///
/// The global factor is unbounded — Flutter's platform scaler knows no
/// global ceiling, and fixed-size surfaces clamp per subtree instead
/// (WP-10 removed the never-applied `text_scale_range` field).
#[derive(Resource, Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Md3Theme {
    /// Appearance preference.
    pub mode: ThemeMode,
    /// Host operating-system dark-mode hint used by [`ThemeMode::System`].
    ///
    /// Bevy/winit exposes no reliable platform-brightness source, so the
    /// host owns this flag: with [`ThemeMode::System`] and the default
    /// `false`, the theme explicitly starts in light appearance until
    /// the host reports otherwise — there is no automatic OS sync.
    pub system_is_dark: bool,
    /// Host pointer-profile hint for tooltips, used when a tooltip does not
    /// set its own profile explicitly.
    ///
    /// Flutter selects its plain-tooltip defaults from `TargetPlatform`:
    /// desktop platforms paint `24 dp` minimum height / `8 dp` horizontal
    /// padding / `12 sp` text, mobile platforms (Android/iOS/Fuchsia) paint
    /// `32 dp` / `16 dp` / `14 sp` (`material/tooltip.dart:426-448`).
    ///
    /// Bevy exposes no pointer-kind source, so — like
    /// [`Self::system_is_dark`] — the host owns this hint: `Some(true)` asks
    /// for the touch profile, `Some(false)` for the desktop profile. The
    /// default `None` defers to the effective target platform
    /// ([`Self::effective_target_platform`]), mirroring Flutter's
    /// `ThemeData.platform` switch in the tooltip defaults; hosts that pin
    /// a platform (or compile for Android/iOS) therefore get the mobile
    /// profile without setting this hint.
    ///
    /// An explicit per-tooltip `touch_profile` always wins over this hint.
    pub preferred_touch_profile: Option<bool>,
    /// Optional target-platform override (Flutter `ThemeData.platform`,
    /// `theme_data.dart:1309-1310`).
    ///
    /// Platform-split behaviour (secondary-tap word selection, tap-outside
    /// unfocus, typography defaults) resolves through
    /// [`Self::effective_target_platform`] so a host can run another
    /// platform's interaction model. `None` (the default) uses the compile
    /// target ([`Md3TargetPlatform::current`]).
    ///
    /// On `wasm32` the compile target cannot inspect the browser OS and
    /// falls back to Android (Flutter maps `navigator`'s OS in
    /// `foundation/_platform_web.dart:45-59`), so web hosts should set this
    /// override from the browser OS.
    pub platform: Option<Md3TargetPlatform>,
    /// Colour contrast level used for scheme generation.
    ///
    /// `None` (the default) leaves the contrast unset: together with an
    /// unset [`Self::seed_color`], unset [`Self::variant`], and unset
    /// [`Self::contrast_value`] it selects Flutter's fixed baseline
    /// scheme (see [`Self::uses_baseline_scheme`]). `Some` — through this
    /// field, [`Self::set_contrast`], or [`Self::with_contrast`] — asks
    /// for a seed-generated scheme at that contrast, even for
    /// [`ContrastLevel::Standard`]. Read the effective preset through
    /// [`Self::effective_contrast`].
    pub contrast: Option<ContrastLevel>,
    /// Continuous contrast override (Flutter's `contrastLevel`,
    /// `color_scheme.dart:249-252`) taking precedence over
    /// [`Self::contrast`] whenever it is `Some`.
    ///
    /// `None` (the default) resolves through the preset enum; `Some`
    /// values are sanitised onto `-1.0..=1.0` at resolution time
    /// (`NaN` counts as standard `0.0`).
    ///
    /// Prefer [`Self::set_contrast_value`] / [`Self::with_contrast_value`]
    /// over direct writes, and note that [`Self::set_contrast`] clears this
    /// field so the enum setter stays the single writer path back to preset
    /// behaviour.
    pub contrast_value: Option<f32>,
    /// Scheme variant used to spread the seed across the palettes.
    ///
    /// `None` (the default) leaves the variant unset and selects the
    /// baseline scheme (see [`Self::uses_baseline_scheme`]); `Some`
    /// selects seed generation with that variant, even for the former
    /// default [`SchemeVariant::TonalSpot`]. Read the effective variant
    /// through [`Self::effective_variant`].
    pub variant: Option<SchemeVariant>,
    /// Seed colour for dynamic colour generation.
    ///
    /// `None` (the default) leaves the seed unset and selects Flutter's
    /// fixed baseline scheme — the same colours as an unseeded Flutter
    /// `ThemeData`, *not* the scheme generated from that seed. `Some`
    /// selects seed generation, including an explicit
    /// [`BASELINE_SEED`] (`#6750A4`), whose generated primary is
    /// `#65558F`. Read the effective seed (the baseline purple when
    /// unset) through [`Self::effective_seed_color`].
    pub seed_color: Option<Color>,
    /// Per-role colour overrides applied on top of the seed-generated
    /// scheme by [`Self::color_scheme`] (Flutter's `ColorScheme.fromSeed`
    /// named parameters, `color_scheme.dart:268-334`).
    ///
    /// One entry per role, in insertion order; re-adding a role replaces
    /// its colour. Overrides survive appearance, contrast, variant, and
    /// seed changes because they are applied *after* generation on every
    /// [`Self::color_scheme`] call, and they take part in the scheme cache
    /// key so changing one regenerates the cached scheme.
    ///
    /// Prefer [`Self::with_color_override`] /
    /// [`Self::clear_color_overrides`] over pushing directly.
    ///
    /// The optional surface tint has no [`SemanticToken`], so it cannot go
    /// through this list; it is overridden theme-wide through
    /// [`Self::surface_tint`] instead (WP-28-1/MAT-07) and follows an
    /// overridden `primary` through its fallback while unset.
    pub color_overrides: Vec<(SemanticToken, Color)>,
    /// Theme-wide surface-tint override (Flutter's
    /// `ColorScheme.fromSeed(surfaceTint:)` named parameter,
    /// `color_scheme.dart:318`, WP-28-1/MAT-07).
    ///
    /// `Some` is applied by [`Self::color_scheme`] *after* the
    /// per-role overrides, so it wins over the `primary` fallback —
    /// and survives seed/appearance/contrast changes and takes part
    /// in the scheme cache key exactly like an override.
    ///
    /// `None` (the default) leaves the generated scheme's tint unset, so
    /// [`Md3ColorScheme::surface_tint`] resolves to the (possibly
    /// overridden) `primary` (`color_scheme.dart:1133`). Prefer
    /// [`Self::with_surface_tint`] / [`Self::set_surface_tint`].
    pub surface_tint: Option<Color>,
    /// When `true`, animations play at 5% of their duration instead of
    /// snapping (Md3-local Flutter-`Normal` behavior; see
    /// `MotionTokens::effective_secs`). The foundation-wide `Preserve`
    /// alternative lives in `bevy_ui_foundation`'s motion config.
    pub reduced_motion: bool,
    /// Global text scale factor, sanitised (never range-clamped) when
    /// read effectively; see [`Self::effective_text_scale`]. The
    /// typography sync reads the foundation media query's scaler
    /// (WP-7); this factor reaches it through the projection sync
    /// while no host media value is driven there.
    ///
    /// Deprecated since WP-10: drive
    /// `bevy_ui_foundation::MediaQueryData::text_scaler` (or the
    /// legacy-sync fallback through [`Self::set_text_scale`]) instead.
    ///
    /// The field is removed in a follow-up release once the WP-6
    /// media-query migration is complete for all hosts; per-subtree
    /// clamps (`ThemeTextScaleClamp`, `TextScaler::clamped_max`)
    /// remain the supported way to cap scaling on fixed-size
    /// surfaces.
    #[deprecated(
        note = "drive MediaQueryData.text_scaler instead; the theme text_scale field is removed in a follow-up release (WP-10)"
    )]
    pub text_scale: f32,
    /// Writing direction of the active locale.
    pub direction: LayoutDirection,
    /// Free visual density lowering minimum sizes, vertical padding, and
    /// the padded tap target (Flutter `VisualDensity`,
    /// `theme_data.dart:3183-3236`).
    ///
    /// [`Md3Theme::default`] takes the platform-adaptive value
    /// ([`Md3VisualDensity::ADAPTIVE_PLATFORM_DENSITY`]: compact on
    /// desktop, standard elsewhere, like Flutter's `ThemeData`
    /// constructor). Direct-`Node` builders stamp an
    /// `Md3ThemeGeometryBinding` at spawn, so a later density edit
    /// re-derives their minima/padding/footprint at runtime (WP-27-1).
    pub visual_density: Md3VisualDensity,
    /// Theme-wide minimum tap-target policy (Flutter
    /// `ThemeData.materialTapTargetSize`, `theme_data.dart:403-410`).
    ///
    /// [`Md3MaterialTapTargetSize::Padded`] enforces the density-adjusted
    /// 48 dp minimum, [`Md3MaterialTapTargetSize::ShrinkWrap`] imposes no
    /// minimum. [`Md3Theme::default`] takes the platform default
    /// (shrink-wrap on desktop, padded elsewhere). Per-widget builder
    /// tap-target sizes remain the per-surface override.
    pub material_tap_target_size: Md3MaterialTapTargetSize,
    /// Theme-wide hover ink colour (Flutter `ThemeData.hoverColor`,
    /// `theme_data.dart:467-468`); `None` derives the brightness default
    /// (black/white at `0.04`) through [`Self::ink_colors`].
    pub hover_color: Option<Color>,
    /// Theme-wide focus ink colour (Flutter `ThemeData.focusColor`,
    /// `theme_data.dart:467`); `None` derives black/white at `0.12`.
    pub focus_color: Option<Color>,
    /// Theme-wide pressed-highlight ink colour (Flutter
    /// `ThemeData.highlightColor`, `theme_data.dart:501`); `None` derives
    /// `0x66BCBCBC` (light) / `0x40CCCCCC` (dark).
    pub highlight_color: Option<Color>,
    /// Theme-wide splash ink colour (Flutter `ThemeData.splashColor`,
    /// `theme_data.dart:502`); `None` derives `0x66C8C8C8` (light) /
    /// `0x40CCCCCC` (dark).
    pub splash_color: Option<Color>,
    /// Theme-wide disabled ink colour (Flutter `ThemeData.disabledColor`,
    /// `theme_data.dart:500`); `None` derives `black38` (light) /
    /// `white38` (dark).
    pub disabled_color: Option<Color>,
    /// Theme-wide splash factory (Flutter `ThemeData.splashFactory`,
    /// `theme_data.dart:416-420,1061`, WP-28-1/MAT-09).
    ///
    /// `Some` is the app-wide default every ripple surface resolves
    /// through (per-entity [`Md3SplashFactory`] component >
    /// nearest scope > transitional theme > this field >
    /// [`Md3SplashFactory::DEFAULT`], mirroring
    /// `widget.splashFactory ?? Theme.splashFactory`,
    /// `ink_well.dart:598,1115`).
    ///
    /// `None` (the default) keeps the platform default. Blends discretely
    /// in [`Md3Theme::lerp`] (`theme_data.dart:1960`). Prefer
    /// [`Self::with_splash_factory`] / [`Self::set_splash_factory`]
    /// or read the resolution through
    /// [`Self::effective_splash_factory`].
    pub splash_factory: Option<Md3SplashFactory>,
    /// Theme-wide text theme (`ThemeData.textTheme`, WP-7/F08).
    ///
    /// Per-slot host patches are merged field-wise over Flutter's default
    /// localized theme by the typography sync (so unset slots keep the
    /// default family / `black`/`white` slot colours and token metrics).
    /// `None` (the default) means no host patches.
    pub text_theme: Option<crate::foundations::text_theme::Md3TextTheme>,
    /// Primary text theme (`ThemeData.primaryTextTheme`, WP-7/F08).
    ///
    /// A separate theme navigation surfaces (`AppBar`) read through
    /// [`Self::effective_primary_text_theme`]; the typography sync never
    /// falls back to it (WP-28-1/MAT-04) — Flutter always merges a default
    /// under both text themes separately (`theme_data.dart:508-525`),
    /// selected there by the primary colour's estimated brightness
    /// (WP-29-1/MAT-04).
    pub primary_text_theme: Option<crate::foundations::text_theme::Md3TextTheme>,
    /// Typography aggregate (`ThemeData.typography`,
    /// `theme_data.dart:505-507`, WP-28-1/MAT-04 + WP-29-1/MAT-04).
    ///
    /// When set, the typography sync resolves tokens through the
    /// *localized* aggregate — geometry theme for the locale's script
    /// category below the brightness colour theme below
    /// [`Self::text_theme`] (Flutter `Theme.of` + `ThemeData.localize`,
    /// `theme.dart:152`).
    ///
    /// `None` (the default) synthesizes Flutter's default aggregate
    /// `Typography.material2021(platform: current, colorScheme:
    /// effective scheme)` at resolution time (so it tracks the effective
    /// appearance, seed, and colour overrides) and merges it below the
    /// host [`Self::text_theme`] / [`Self::primary_text_theme`] layers.
    ///
    /// Prefer [`Self::with_typography`] / [`Self::set_typography`], e.g.
    /// `Md3Typography::material_2021_for(platform, Some(&scheme))`.
    pub typography: Option<crate::foundations::text_theme::Md3Typography>,
    /// Theme-wide primary font family name (`ThemeData.fontFamily`,
    /// `theme_data.dart:510-517`, WP-7/F09), resolved by name through
    /// the font registry after any slot/patch family. `None` (the
    /// default) defers to per-style names and the role families.
    pub font_family: Option<String>,
    /// Theme-wide fallback family chain
    /// (`ThemeData.fontFamilyFallback`), consulted in order after
    /// the primary family; missing names are skipped (WP-7/F09).
    pub font_family_fallback: Vec<String>,
    /// Locale used for date formatting and calendar week start, such as
    /// `"en-US"` or `"de-DE"`.
    ///
    /// Date pickers re-read it per frame and rewrite their picker state
    /// when it changes (the frame sync in `date_visuals`), and the
    /// text-field semantics counter resolves against it in the visual sync
    /// — no respawn needed (WP-27-1).
    pub locale: Locale,
    // Component themes (WP-24-5/MAT-01, Flutter `ThemeData` fields
    // `theme_data.dart:1005-1457`): each builder reads its field at
    // spawn under its own widget parameters and `theme_data(…)`
    // clone (`widget > builder theme > theme field > M3 default`),
    // and [`Md3Theme::lerp`] folds every field through its
    // per-component blend. Colour/shape/elevation fields repaint at
    // runtime through their token/binding syncs (card shape +
    // scrollbar since WP-26-11, geometry bindings since WP-27-1);
    // the remaining fields are spawn-resolved by their builders.
    // `None` (the default) leaves the M3 defaults untouched.
    /// `AppBar` theme (`ThemeData.appBarTheme`).
    pub app_bar_theme: Option<Md3AppBarThemeData>,
    /// Badge theme (`ThemeData.badgeTheme`).
    pub badge_theme: Option<Md3BadgeThemeData>,
    /// Banner theme (`ThemeData.bannerTheme`).
    pub banner_theme: Option<Md3BannerThemeData>,
    /// Bottom-sheet theme (`ThemeData.bottomSheetTheme`).
    pub bottom_sheet_theme: Option<Md3BottomSheetThemeData>,
    /// Card theme (`ThemeData.cardTheme`).
    pub card_theme: Option<Md3CardThemeData>,
    /// Carousel theme (`ThemeData.carouselTheme`).
    pub carousel_theme: Option<Md3CarouselThemeData>,
    /// Checkbox theme (`ThemeData.checkboxTheme`).
    pub checkbox_theme: Option<Md3CheckboxThemeData>,
    /// Chip theme (`ThemeData.chipTheme`).
    pub chip_theme: Option<Md3ChipThemeData>,
    /// Data-table theme (`ThemeData.dataTableTheme`).
    pub data_table_theme: Option<Md3DataTableThemeData>,
    /// Date-picker theme (`ThemeData.datePickerTheme`).
    pub date_picker_theme: Option<Md3DatePickerThemeData>,
    /// Dialog theme (`ThemeData.dialogTheme`).
    pub dialog_theme: Option<Md3DialogThemeData>,
    /// Divider theme (`ThemeData.dividerTheme`).
    pub divider_theme: Option<Md3DividerThemeData>,
    /// Elevated-button theme (`ThemeData.elevatedButtonTheme`,
    /// WP-24-6/B02).
    pub elevated_button_theme: Option<Md3ElevatedButtonThemeData>,
    /// Expansion-tile theme (`ThemeData.expansionTileTheme`).
    pub expansion_tile_theme: Option<Md3ExpansionTileThemeData>,
    /// Filled-button theme (`ThemeData.filledButtonTheme`,
    /// WP-24-6/B02; filled and filled-tonal variants).
    pub filled_button_theme: Option<Md3FilledButtonThemeData>,
    /// FAB theme (`ThemeData.floatingActionButtonTheme`).
    pub floating_action_button_theme: Option<Md3FloatingActionButtonThemeData>,
    /// Icon-button theme (`ThemeData.iconButtonTheme`, WP-24-6/B02).
    pub icon_button_theme: Option<Md3IconButtonThemeData>,
    /// Ambient icon theme (`ThemeData.iconTheme`).
    pub icon_theme: Option<Md3IconThemeData>,
    /// Input-decoration theme (`ThemeData.inputDecorationTheme`,
    /// complete since WP-27-1; see
    /// [`Md3InputDecorationThemeData`]).
    ///
    /// The canonical field: where both this and
    /// [`Self::input_border_theme`] are set, this field wins per field
    /// (see [`Self::effective_input_decoration_theme`]).
    pub input_decoration_theme: Option<Md3InputDecorationThemeData>,
    /// Legacy WP-24-5 subset slot (`ThemeData.inputDecorationTheme`
    /// border/fill/shape subset), merged *under*
    /// [`Self::input_decoration_theme`]; kept so existing hosts keep
    /// compiling. New code should set the canonical field.
    pub input_border_theme: Option<Md3InputBorderThemeData>,
    /// List-tile theme (`ThemeData.listTileTheme`).
    pub list_tile_theme: Option<Md3ListTileThemeData>,
    /// Popup-menu theme (`ThemeData.popupMenuTheme`).
    pub menu_theme: Option<Md3MenuThemeData>,
    /// Navigation-bar theme (`ThemeData.navigationBarTheme`).
    pub navigation_bar_theme: Option<Md3NavigationBarThemeData>,
    /// Navigation-drawer theme (`ThemeData.navigationDrawerTheme`).
    pub navigation_drawer_theme: Option<Md3NavigationDrawerThemeData>,
    /// Navigation-rail theme (`ThemeData.navigationRailTheme`).
    pub navigation_rail_theme: Option<Md3NavigationRailThemeData>,
    /// Outlined-button theme (`ThemeData.outlinedButtonTheme`,
    /// WP-24-6/B02).
    pub outlined_button_theme: Option<Md3OutlinedButtonThemeData>,
    /// Primary icon theme (`ThemeData.primaryIconTheme`); wins over
    /// [`Self::icon_theme`] where both apply (`AppBar` icons).
    pub primary_icon_theme: Option<Md3IconThemeData>,
    /// Progress-indicator theme (`ThemeData.progressIndicatorTheme`).
    pub progress_indicator_theme: Option<Md3ProgressIndicatorThemeData>,
    /// Radio theme (`ThemeData.radioTheme`).
    pub radio_theme: Option<Md3RadioThemeData>,
    /// Search-bar theme (`ThemeData.searchBarTheme`).
    pub search_bar_theme: Option<Md3SearchBarThemeData>,
    /// Segmented-button theme (`ThemeData.segmentedButtonTheme`,
    /// WP-24-6/B02).
    pub segmented_button_theme: Option<Md3SegmentedButtonThemeData>,
    /// Search-view theme (`ThemeData.searchViewTheme`).
    pub search_view_theme: Option<Md3SearchViewThemeData>,
    /// Slider theme (`ThemeData.sliderTheme`).
    pub slider_theme: Option<Md3SliderThemeData>,
    /// Snack-bar theme (`ThemeData.snackBarTheme`).
    pub snack_bar_theme: Option<Md3SnackBarThemeData>,
    /// Switch theme (`ThemeData.switchTheme`).
    pub switch_theme: Option<Md3SwitchThemeData>,
    /// Tab-bar theme (`ThemeData.tabBarTheme`).
    pub tab_bar_theme: Option<Md3TabBarThemeData>,
    /// Text-button theme (`ThemeData.textButtonTheme`, WP-24-6/B02).
    pub text_button_theme: Option<Md3TextButtonThemeData>,
    /// Toggle-buttons theme (`ThemeData.toggleButtonsTheme`,
    /// WP-24-6/B02).
    pub toggle_buttons_theme: Option<Md3ToggleButtonsThemeData>,
    /// Time-picker theme (`ThemeData.timePickerTheme`).
    pub time_picker_theme: Option<Md3TimePickerThemeData>,
    /// Tooltip theme (`ThemeData.tooltipTheme`).
    pub tooltip_theme: Option<Md3TooltipThemeData>,
    // WP-26-11/MAT-01-Rest: the remaining Flutter `ThemeData`
    // component fields (`theme_data.dart:1005-1457`), completing the
    // 45-field set plus `scrollbarTheme`. Each builder/runtime
    // resolves its field at spawn (or per frame for the scrollbar)
    // under its widget parameters, exactly like the WP-24-5 fields
    // above; see `component_themes_rest` for the deliberate omissions.
    /// Bottom-app-bar theme (`ThemeData.bottomAppBarTheme`).
    pub bottom_app_bar_theme: Option<Md3BottomAppBarThemeData>,
    /// Bottom-navigation-bar theme (`ThemeData.bottomNavigationBarTheme`).
    pub bottom_navigation_bar_theme: Option<Md3BottomNavigationBarThemeData>,
    /// Generic button theme (`ThemeData.buttonTheme`, M2 slot feeding
    /// the common-button builder below the variant themes).
    pub button_theme: Option<Md3ButtonThemeData>,
    /// Drawer theme (`ThemeData.drawerTheme`).
    pub drawer_theme: Option<Md3DrawerThemeData>,
    /// Dropdown-menu theme (`ThemeData.dropdownMenuTheme`).
    pub dropdown_menu_theme: Option<Md3DropdownMenuThemeData>,
    /// Menu-bar theme (`ThemeData.menuBarTheme`).
    pub menu_bar_theme: Option<Md3MenuBarThemeData>,
    /// Opened-menu theme (`ThemeData.menuTheme`); distinct from
    /// [`Self::menu_theme`], which carries the popup-menu theme
    /// (`ThemeData.popupMenuTheme`) as before.
    pub menu_anchor_theme: Option<Md3MenuAnchorThemeData>,
    /// Menu-button theme (`ThemeData.menuButtonTheme`).
    pub menu_button_theme: Option<Md3MenuButtonThemeData>,
    /// Text-selection theme (`ThemeData.textSelectionTheme`).
    pub text_selection_theme: Option<Md3TextSelectionThemeData>,
    /// Scrollbar theme (`ThemeData.scrollbarTheme`).
    pub scrollbar_theme: Option<Md3ScrollbarThemeData>,
    /// Implicit action-icon theme (`ThemeData.actionIconTheme`,
    /// WP-31/THEME-01): per-kind glyph overrides for the
    /// back/close/drawer/end-drawer buttons, consulted at spawn
    /// through [`Self::action_icon`]. `None` (the default) keeps the
    /// stock glyphs.
    pub action_icon_theme: Option<Md3ActionIconThemeData>,
}

#[allow(
    deprecated,
    reason = "initialises the deprecated legacy text_scale field once; hosts migrate to MediaQueryData.text_scaler (WP-10)"
)]
impl Default for Md3Theme {
    fn default() -> Self {
        Self {
            mode: ThemeMode::System,
            system_is_dark: false,
            preferred_touch_profile: None,
            platform: None,
            contrast: None,
            contrast_value: None,
            variant: None,
            seed_color: None,
            color_overrides: Vec::new(),
            surface_tint: None,
            reduced_motion: false,
            text_scale: 1.0,
            direction: LayoutDirection::Ltr,
            visual_density: Md3VisualDensity::ADAPTIVE_PLATFORM_DENSITY,
            material_tap_target_size: Md3MaterialTapTargetSize::PLATFORM_DEFAULT,
            hover_color: None,
            focus_color: None,
            highlight_color: None,
            splash_color: None,
            disabled_color: None,
            splash_factory: None,
            text_theme: None,
            primary_text_theme: None,
            typography: None,
            font_family: None,
            font_family_fallback: Vec::new(),
            locale: Locale::default(),
            app_bar_theme: None,
            badge_theme: None,
            banner_theme: None,
            bottom_sheet_theme: None,
            card_theme: None,
            carousel_theme: None,
            checkbox_theme: None,
            chip_theme: None,
            data_table_theme: None,
            date_picker_theme: None,
            dialog_theme: None,
            divider_theme: None,
            elevated_button_theme: None,
            expansion_tile_theme: None,
            filled_button_theme: None,
            floating_action_button_theme: None,
            icon_button_theme: None,
            icon_theme: None,
            input_decoration_theme: None,
            input_border_theme: None,
            list_tile_theme: None,
            menu_theme: None,
            navigation_bar_theme: None,
            navigation_drawer_theme: None,
            navigation_rail_theme: None,
            outlined_button_theme: None,
            primary_icon_theme: None,
            progress_indicator_theme: None,
            radio_theme: None,
            search_bar_theme: None,
            search_view_theme: None,
            segmented_button_theme: None,
            slider_theme: None,
            snack_bar_theme: None,
            switch_theme: None,
            tab_bar_theme: None,
            text_button_theme: None,
            time_picker_theme: None,
            toggle_buttons_theme: None,
            tooltip_theme: None,
            bottom_app_bar_theme: None,
            bottom_navigation_bar_theme: None,
            button_theme: None,
            drawer_theme: None,
            dropdown_menu_theme: None,
            menu_bar_theme: None,
            menu_anchor_theme: None,
            menu_button_theme: None,
            text_selection_theme: None,
            scrollbar_theme: None,
            action_icon_theme: None,
        }
    }
}

impl Md3Theme {
    /// Creates the default theme with the brand seed.
    ///
    /// Uses [`DEFAULT_SEED`], follows the system appearance, keeps standard
    /// contrast, disables Reduced Motion, and sets the default locale.
    #[must_use]
    pub fn with_default_seed() -> Self {
        Self {
            seed_color: Some(DEFAULT_SEED),
            ..Self::default()
        }
    }

    /// Returns the seed colour scheme generation would use: the
    /// explicit [`Self::seed_color`] when set, otherwise the M3 baseline
    /// purple ([`BASELINE_SEED`], the seed Flutter's generated-from-seed
    /// examples use — and the seed an explicit variant or contrast
    /// generates from when no seed was set).
    #[must_use]
    pub const fn effective_seed_color(&self) -> Color {
        match self.seed_color {
            Some(seed) => seed,
            None => BASELINE_SEED,
        }
    }

    /// Returns the variant scheme generation would use: the explicit
    /// [`Self::variant`] when set, otherwise
    /// [`SchemeVariant::TonalSpot`].
    #[must_use]
    pub const fn effective_variant(&self) -> SchemeVariant {
        match self.variant {
            Some(variant) => variant,
            None => SchemeVariant::TonalSpot,
        }
    }

    /// Returns the preset contrast scheme generation would use from the
    /// enum alone: the explicit [`Self::contrast`] when set, otherwise
    /// [`ContrastLevel::Standard`]. A set [`Self::contrast_value`] still
    /// wins for generation; see [`Self::effective_contrast_value`].
    #[must_use]
    pub const fn effective_contrast(&self) -> ContrastLevel {
        match self.contrast {
            Some(contrast) => contrast,
            None => ContrastLevel::Standard,
        }
    }

    /// Returns `true` when no generation input is set — no seed, no
    /// variant, no preset contrast, and no continuous
    /// [`Self::contrast_value`] — so [`Self::color_scheme`] yields
    /// Flutter's fixed baseline constants for the resolved appearance
    /// instead of a seed-generated scheme.
    ///
    /// This mirrors Flutter: an unseeded `ThemeData` uses
    /// `_colorSchemeLightM3`/`_colorSchemeDarkM3` verbatim
    /// (`theme_data.dart:444,3380-3486`), while `ColorScheme.fromSeed`
    /// (or any explicit seed/variant/contrast here) generates — from
    /// [`BASELINE_SEED`] when only the variant or contrast was set.
    #[must_use]
    pub const fn uses_baseline_scheme(&self) -> bool {
        self.seed_color.is_none()
            && self.variant.is_none()
            && self.contrast.is_none()
            && self.contrast_value.is_none()
    }

    /// Resolves [`Self::mode`] into a concrete appearance.
    #[must_use]
    pub const fn resolved(&self) -> ResolvedTheme {
        self.mode.resolve(self.system_is_dark)
    }

    /// Returns `true` when the resolved appearance is dark.
    #[must_use]
    pub const fn is_dark(&self) -> bool {
        self.resolved().is_dark()
    }

    /// Returns the effective input-decoration theme (WP-27-1).
    ///
    /// The canonical [`Self::input_decoration_theme`] filled per field
    /// from the legacy [`Self::input_border_theme`] subset slot, or
    /// whichever slot is set alone. `None` when neither is set (the M3
    /// input defaults then govern).
    #[must_use]
    pub fn effective_input_decoration_theme(&self) -> Option<Md3InputDecorationThemeData> {
        match (&self.input_decoration_theme, &self.input_border_theme) {
            (Some(canonical), Some(legacy)) => {
                Some(canonical.clone().filled_from_opt(Some(legacy)))
            }
            (Some(canonical), None) => Some(canonical.clone()),
            (None, legacy) => legacy.clone(),
        }
    }

    /// Returns this theme with one role's colour overridden.
    ///
    /// The fluent builder behind [`Self::color_overrides`]: adding a role
    /// that is already overridden replaces its colour (last value wins),
    /// other roles keep their order.
    #[must_use]
    pub fn with_color_override(mut self, token: SemanticToken, color: Color) -> Self {
        upsert_color_override(&mut self.color_overrides, token, color);
        self
    }

    /// Drops every per-role colour override, restoring the scheme for
    /// the current configuration (baseline constants or seed-generated).
    pub fn clear_color_overrides(&mut self) {
        self.color_overrides.clear();
    }

    /// Sets the theme-wide surface-tint override
    /// (`ColorScheme.fromSeed(surfaceTint:)`, `color_scheme.dart:318`,
    /// WP-28-1/MAT-07). `None` restores the `primary` fallback.
    pub const fn set_surface_tint(&mut self, tint: Option<Color>) {
        self.surface_tint = tint;
    }

    /// Returns this theme with the surface-tint override set
    /// (fluent counterpart of [`Self::set_surface_tint`]).
    #[must_use]
    pub const fn with_surface_tint(mut self, tint: Option<Color>) -> Self {
        self.surface_tint = tint;
        self
    }

    /// Returns the resolved surface tint: the theme override when
    /// set, otherwise the generated scheme's `primary` (Flutter's
    /// `surfaceTint ?? primary` getter, `color_scheme.dart:1133`).
    #[must_use]
    pub fn effective_surface_tint(&self) -> Color {
        self.surface_tint
            .unwrap_or_else(|| self.color_scheme().primary)
    }

    /// Generates the full 43-role colour scheme for the current configuration.
    ///
    /// With no generation input set ([`Self::uses_baseline_scheme`]) the
    /// scheme is Flutter's fixed `_colorSchemeLightM3` /
    /// `_colorSchemeDarkM3` constants for the resolved appearance —
    /// exactly what an unseeded Flutter `ThemeData` paints. As soon as a
    /// seed, variant, preset contrast, or continuous
    /// [`Self::contrast_value`] is set, the scheme is generated from the
    /// effective inputs instead (an explicit [`BASELINE_SEED`] included;
    /// its generated primary is `#65558F`, not the baseline `#6750A4`).
    ///
    /// [`Self::color_overrides`] are applied after the scheme is chosen,
    /// so they survive appearance, contrast, variant, and seed changes —
    /// including clearing every generation input back to the baseline —
    /// and an overridden primary also moves the surface-tint fallback
    /// (`Md3ColorScheme::surface_tint`).
    ///
    /// [`Self::surface_tint`] applies after the overrides (WP-28-1/MAT-07):
    /// when set it wins over the fallback; when `None` the tint follows the
    /// (possibly overridden) primary, exactly like Flutter's
    /// `surfaceTint ?? primary` getter (`color_scheme.dart:1133`).
    ///
    /// The result is a plain value type. Callers that reuse it across frames
    /// should cache it keyed by [`Self::seed_color`], [`Self::contrast`],
    /// [`Self::variant`], the resolved appearance, the overrides, and
    /// [`Self::surface_tint`].
    #[must_use]
    pub fn color_scheme(&self) -> Md3ColorScheme {
        let scheme = if self.uses_baseline_scheme() {
            if self.is_dark() {
                Md3ColorScheme::default_dark()
            } else {
                Md3ColorScheme::default_light()
            }
        } else {
            Md3ColorScheme::from_seed_with_contrast(
                self.effective_seed_color(),
                self.is_dark(),
                self.effective_contrast_value(),
                self.effective_variant(),
            )
        };
        apply_color_overrides(scheme, &self.color_overrides).with_surface_tint(self.surface_tint)
    }

    /// Returns the continuous contrast level actually used for
    /// scheme generation: the sanitised [`Self::contrast_value`]
    /// when set, otherwise the preset [`Self::contrast`] value.
    #[must_use]
    pub const fn effective_contrast_value(&self) -> f32 {
        match self.contrast_value {
            Some(value) => sanitize_contrast_value(value),
            None => self.effective_contrast().value(),
        }
    }

    /// Sets the theme-wide splash factory
    /// (`ThemeData.splashFactory`, `theme_data.dart:1061`,
    /// WP-28-1/MAT-09). `None` restores the platform default.
    pub const fn set_splash_factory(&mut self, factory: Option<Md3SplashFactory>) {
        self.splash_factory = factory;
    }

    /// Returns this theme with the splash factory set (fluent
    /// counterpart of [`Self::set_splash_factory`]).
    #[must_use]
    pub const fn with_splash_factory(mut self, factory: Option<Md3SplashFactory>) -> Self {
        self.splash_factory = factory;
        self
    }

    /// Returns the splash factory this theme resolves to for a
    /// surface without its own factory component: the theme field
    /// when set, else Flutter's default for the target platform:
    /// `InkSparkle` on Android outside of the web, `InkRipple` elsewhere.
    #[must_use]
    pub const fn effective_splash_factory(&self) -> Md3SplashFactory {
        match self.splash_factory {
            Some(factory) => factory,
            None => match self.effective_target_platform() {
                Md3TargetPlatform::Android if !cfg!(target_arch = "wasm32") => {
                    Md3SplashFactory::InkSparkle
                }
                _ => Md3SplashFactory::InkRipple,
            },
        }
    }

    /// Sets the global text scale factor with sanitisation only.
    ///
    /// Non-finite or negative values reset to `1.0`; every finite
    /// non-negative value passes through unclamped — fixed-size
    /// surfaces clamp per subtree instead (navigation labels `1.3`,
    /// app-bar titles `1.34`).
    #[allow(
        deprecated,
        reason = "writes the deprecated legacy field; the setter is its sanctioned migration path until removal (WP-10)"
    )]
    pub const fn set_text_scale(&mut self, scale: f32) {
        self.text_scale = sanitize_text_scale_value(scale);
    }

    /// Sets the appearance preference.
    pub const fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
    }

    /// Sets the host operating-system dark-mode hint.
    pub const fn set_system_is_dark(&mut self, system_is_dark: bool) {
        self.system_is_dark = system_is_dark;
    }

    /// Sets the host pointer-profile hint consulted by tooltips that do not
    /// set their own profile (see [`Self::preferred_touch_profile`]).
    pub const fn set_preferred_touch_profile(&mut self, touch_profile: Option<bool>) {
        self.preferred_touch_profile = touch_profile;
    }

    /// Returns this theme with the host pointer-profile hint set.
    ///
    /// Fluent counterpart of [`Self::set_preferred_touch_profile`].
    #[must_use]
    pub const fn with_preferred_touch_profile(mut self, touch_profile: Option<bool>) -> Self {
        self.preferred_touch_profile = touch_profile;
        self
    }

    /// Sets the target-platform override (Flutter `ThemeData.platform`);
    /// `None` restores the compile-target default.
    pub const fn set_platform(&mut self, platform: Option<Md3TargetPlatform>) {
        self.platform = platform;
    }

    /// Returns this theme with the target-platform override set (fluent
    /// counterpart of [`Self::set_platform`]).
    #[must_use]
    pub const fn with_platform(mut self, platform: Md3TargetPlatform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Returns the effective target platform: the theme override when set,
    /// else the compile target ([`Md3TargetPlatform::current`]).
    #[must_use]
    pub const fn effective_target_platform(&self) -> Md3TargetPlatform {
        match self.platform {
            Some(platform) => platform,
            None => Md3TargetPlatform::current(),
        }
    }

    /// Sets the preset colour contrast level used for scheme
    /// generation, clearing any continuous
    /// [`Self::contrast_value`] override so the enum becomes the
    /// single source again.
    pub const fn set_contrast(&mut self, contrast: ContrastLevel) {
        self.contrast = Some(contrast);
        self.contrast_value = None;
    }

    /// Sets the continuous contrast override used for scheme
    /// generation (see [`Self::contrast_value`]). `None` restores
    /// the preset [`Self::contrast`] behaviour.
    pub const fn set_contrast_value(&mut self, contrast_value: Option<f32>) {
        self.contrast_value = contrast_value;
    }

    /// Returns this theme with the continuous contrast override set.
    ///
    /// Fluent counterpart of [`Self::set_contrast_value`].
    #[must_use]
    pub const fn with_contrast_value(mut self, contrast_value: Option<f32>) -> Self {
        self.contrast_value = contrast_value;
        self
    }

    /// Sets the scheme variant used to spread the seed across the palettes.
    ///
    /// Setting a variant selects seed generation (see
    /// [`Self::uses_baseline_scheme`]), even for
    /// [`SchemeVariant::TonalSpot`].
    pub const fn set_variant(&mut self, variant: SchemeVariant) {
        self.variant = Some(variant);
    }

    /// Sets the free visual density (Flutter `VisualDensity`,
    /// `theme_data.dart:3183-3236`); the value is sanitised on every read,
    /// so an out-of-range stored pair can never reach layout.
    pub const fn set_visual_density(&mut self, visual_density: Md3VisualDensity) {
        self.visual_density = visual_density;
    }

    /// Sets the theme-wide material tap-target policy (Flutter
    /// `materialTapTargetSize`, `theme_data.dart:403-410`).
    pub const fn set_material_tap_target_size(
        &mut self,
        material_tap_target_size: Md3MaterialTapTargetSize,
    ) {
        self.material_tap_target_size = material_tap_target_size;
    }

    /// Sets the seed colour for dynamic colour generation.
    ///
    /// Setting a seed selects seed generation (see
    /// [`Self::uses_baseline_scheme`]) — including an explicit
    /// [`BASELINE_SEED`], whose generated scheme differs from the
    /// baseline constants.
    pub const fn set_seed_color(&mut self, seed_color: Color) {
        self.seed_color = Some(seed_color);
    }

    /// Sets whether spatial and spring motion collapses to instant fades.
    pub const fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.reduced_motion = reduced_motion;
    }

    /// Sets the writing direction of the active locale.
    pub const fn set_direction(&mut self, direction: LayoutDirection) {
        self.direction = direction;
    }

    /// Sets the locale used for date formatting and calendar week start.
    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }

    /// Returns the sanitised global text scale factor.
    ///
    /// No range clamp is applied: the global factor is unbounded
    /// (WP-10 removed the never-applied `text_scale_range` field and
    /// its accessors; clamp per subtree instead).
    ///
    /// This also repairs a value assigned directly to the deprecated
    /// [`Self::text_scale`] field.
    #[must_use]
    #[allow(
        deprecated,
        reason = "reads the deprecated legacy field; the getter is its sanctioned migration path until removal (WP-10)"
    )]
    pub const fn effective_text_scale(&self) -> f32 {
        sanitize_text_scale_value(self.text_scale)
    }

    /// Returns the horizontal direction sign for `direction`-aware
    /// geometry (md-inputs WP-13/X3): `+1.0` for LTR, `-1.0` for RTL.
    /// Delegates to [`LayoutDirection::mirror_factor`].
    #[must_use]
    pub const fn direction_sign(&self) -> f32 {
        self.direction.mirror_factor()
    }

    /// Returns the effective text scale additionally capped at `max`
    /// (md-inputs WP-13/X4): per-control Flutter clamps (date 1.3,
    /// time 1.1/1.3 by mode) compose on top of the global text scale.
    ///
    /// A non-finite or non-positive `max` leaves the effective scale
    /// untouched.
    #[must_use]
    pub const fn clamped_text_scale(&self, max: f32) -> f32 {
        let scale = self.effective_text_scale();
        if max.is_finite() && max > 0.0 {
            scale.min(max)
        } else {
            scale
        }
    }

    /// Applies the effective text scale to a size in scale-independent pixels.
    #[must_use]
    pub const fn scaled_sp(&self, size_sp: f32) -> f32 {
        if size_sp.is_finite() {
            size_sp * self.effective_text_scale()
        } else {
            0.0
        }
    }
}

pub use crate::foundations::scheme_cache::Md3SchemeCache;
pub(crate) use crate::foundations::scheme_cache::{
    SchemeCache, cached_color_scheme, resolve_scheme,
};

/// Surface elevation context inherited through the entity hierarchy.
///
/// Widgets inside a [`Self::Card`], [`Self::Dialog`], [`Self::Sheet`],
/// [`Self::Menu`], or [`Self::Hud`] resolve surface roles to the matching
/// container tier, so a token such as [`SemanticToken::Surface`] reads as
/// raised without per-child configuration.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ThemeContext {
    /// Root shell or bare canvas.
    #[default]
    Shell,
    /// Elevated card container.
    Card,
    /// Modal dialog container.
    Dialog,
    /// Bottom or side sheet.
    Sheet,
    /// Popup menu surface.
    Menu,
    /// In-cab or simulator heads-up display.
    Hud,
}

impl ThemeContext {
    /// Every context in stable declaration order.
    pub const ALL: [Self; 6] = [
        Self::Shell,
        Self::Card,
        Self::Dialog,
        Self::Sheet,
        Self::Menu,
        Self::Hud,
    ];

    /// Resolves `token` for this context against `scheme`.
    ///
    /// The base [`SemanticToken::Surface`] and
    /// [`SemanticToken::SurfaceContainerLowest`] roles escalate to at least the
    /// context's container tier.
    ///
    /// Container roles from [`SemanticToken::SurfaceContainerLow`] upwards
    /// are already deliberate surface choices — the Material defaults
    /// select them per component — so they resolve unchanged instead of
    /// being raised a second time. Every non-surface role also resolves
    /// unchanged.
    #[must_use]
    pub const fn resolve(self, scheme: Md3ColorScheme, token: SemanticToken) -> Color {
        let Some(rank) = surface_tier_rank(token) else {
            return scheme.color(token);
        };
        let target = match self {
            Self::Shell => return scheme.color(token),
            Self::Card => 4,
            Self::Dialog | Self::Sheet => 5,
            Self::Menu | Self::Hud => 3,
        };
        if rank >= 2 || rank >= target {
            scheme.color(token)
        } else {
            scheme.color(surface_tier_token(target))
        }
    }
}

/// Returns the position of a surface-family role in the container ladder.
const fn surface_tier_rank(token: SemanticToken) -> Option<u8> {
    match token {
        SemanticToken::Surface => Some(0),
        SemanticToken::SurfaceContainerLowest => Some(1),
        SemanticToken::SurfaceContainerLow => Some(2),
        SemanticToken::SurfaceContainer => Some(3),
        SemanticToken::SurfaceContainerHigh => Some(4),
        SemanticToken::SurfaceContainerHighest => Some(5),
        _ => None,
    }
}

/// Returns the surface-family role for a container-ladder position.
const fn surface_tier_token(rank: u8) -> SemanticToken {
    match rank {
        0 => SemanticToken::Surface,
        1 => SemanticToken::SurfaceContainerLowest,
        2 => SemanticToken::SurfaceContainerLow,
        3 => SemanticToken::SurfaceContainer,
        4 => SemanticToken::SurfaceContainerHigh,
        _ => SemanticToken::SurfaceContainerHighest,
    }
}

/// Background colour that follows a semantic role.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeBackgroundColor(pub SemanticToken);

impl ThemeBackgroundColor {
    /// Creates the binding from its wrapped value.
    #[must_use]
    pub const fn new(value: SemanticToken) -> Self {
        Self(value)
    }

    /// Binds the colour role exactly, without [`ThemeContext`] escalation.
    ///
    /// Returns the binding plus a [`ThemeColorExact`] marker, which is a
    /// `Bundle`, so it can be inserted directly:
    /// `commands.entity(entity).insert(ThemeBackgroundColor(token).exact())`.
    ///
    /// Component surfaces whose fill is a final Material default must use
    /// this path (WP-21-1/D1): an outlined card's `surface`
    /// (`card.dart:383`, `_OutlinedCardDefaultsM3.color`) and a full-screen
    /// dialog's `surface` (`dialog.dart:1947`,
    /// `_DialogFullscreenDefaultsM3.backgroundColor`) paint that exact role.
    ///
    /// A plain binding on the same entity would be escalated by the
    /// entity's own [`ThemeContext::Card`]/[`ThemeContext::Dialog`] to
    /// `surfaceContainerHigh`/`surfaceContainerHighest`. Generic subtree
    /// bindings keep the escalating [`Self::new`] path.
    #[must_use]
    pub const fn exact(self) -> (Self, ThemeColorExact) {
        (self, ThemeColorExact)
    }
}

/// Marker that opts a [`ThemeBackgroundColor`] binding out of
/// [`ThemeContext`] surface-tier escalation (WP-21-1/D1).
///
/// [`sync_theme_colors_system`] resolves a marked binding to the exact
/// scheme colour of its token (still honouring an optional
/// [`ThemeColorAlpha`]) instead of the context-escalated tier. Construct it
/// through [`ThemeBackgroundColor::exact`].
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeColorExact;

/// Border colour that follows a semantic role.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeBorderColor(pub SemanticToken);

impl ThemeBorderColor {
    /// Creates the binding from its wrapped value.
    #[must_use]
    pub const fn new(value: SemanticToken) -> Self {
        Self(value)
    }
}

/// Marker holding a [`ThemeBorderColor`] binding's top side
/// transparent in [`sync_theme_colors_system`].
///
/// The outlined text field's notch shell uses it: its corner pieces
/// paint the top edge around the label gap, so an opaque container
/// top would repaint a line through the gap and ping-pong writes
/// against the systems holding the top transparent. The other sides
/// follow the token as usual.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeBorderTopTransparent;

/// Text colour that follows a semantic role.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeTextColor(pub SemanticToken);

impl ThemeTextColor {
    /// Creates the binding from its wrapped value.
    #[must_use]
    pub const fn new(value: SemanticToken) -> Self {
        Self(value)
    }
}

/// Icon tint that follows a semantic role.
///
/// The colour sync writes this binding into the entity's [`TextColor`]
/// (the one generic colour component `bevy_ui` text/icon nodes carry)
/// whenever the entity also has a `TextColor` to write; a
/// [`ThemeTextColor`] binding on the same entity takes precedence.
///
/// Icon entities without a `TextColor` stay untouched — their widgets
/// keep resolving this marker themselves (honouring a
/// [`ThemeColorAlpha`] via [`ThemeColorAlpha::apply`] where they bind
/// one).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeIconColor(pub SemanticToken);

impl ThemeIconColor {
    /// Creates the binding from its wrapped value.
    #[must_use]
    pub const fn new(value: SemanticToken) -> Self {
        Self(value)
    }
}

/// Optional alpha multiplier applied on top of a theme colour binding.
///
/// A binding without this component resolves to the opaque scheme colour.
///
/// With it, [`sync_theme_colors_system`] multiplies the resolved colour's
/// alpha by [`Self::0`], so disabled widgets can stay bound to
/// [`SemanticToken::OnSurface`] at Material's `0.12`/`0.38` opacities and
/// survive runtime light/dark, contrast, seed, or variant switches instead
/// of baking a stale colour at spawn time.
///
/// The `ThemeBackgroundColor::with_alpha` (and the matching `with_alpha`
/// builders on the other bindings) construct the pair, which is a `Bundle`:
///
/// ```text
/// commands.spawn((
///     BackgroundColor(Color::NONE),
///     ThemeBackgroundColor(SemanticToken::OnSurface),
///     ThemeColorAlpha(0.12),
/// ));
/// ```
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ThemeColorAlpha(pub f32);

impl Default for ThemeColorAlpha {
    /// The default multiplier is `1.0`, which leaves the scheme colour opaque.
    fn default() -> Self {
        Self(1.0)
    }
}

impl ThemeColorAlpha {
    /// Creates a multiplier clamped to `0.0..=1.0`.
    ///
    /// Non-finite values fall back to the neutral `1.0` multiplier so a
    /// corrupt accessibility or state value can never erase a themed element.
    #[must_use]
    pub const fn new(alpha: f32) -> Self {
        Self(fraction_or(alpha, 1.0))
    }

    /// Returns the clamped multiplier.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// Applies the multiplier to `color`'s alpha channel.
    #[must_use]
    pub fn apply(self, color: Color) -> Color {
        color.with_alpha(color.alpha() * self.0)
    }
}

/// Adds the alpha-aware builder to a theme colour binding.
macro_rules! theme_color_with_alpha {
    ($binding:ty) => {
        impl $binding {
            /// Binds the colour role with an alpha multiplier.
            ///
            /// Returns the binding plus a [`ThemeColorAlpha`], which is a
            /// `Bundle`, so it can be inserted directly:
            /// `commands.entity(entity).insert(ThemeTextColor(token).with_alpha(0.38))`.
            #[must_use]
            pub const fn with_alpha(self, alpha: f32) -> (Self, ThemeColorAlpha) {
                (self, ThemeColorAlpha::new(alpha))
            }
        }
    };
}

theme_color_with_alpha!(ThemeBackgroundColor);
theme_color_with_alpha!(ThemeBorderColor);
theme_color_with_alpha!(ThemeTextColor);
theme_color_with_alpha!(ThemeIconColor);

/// Walks `entity` and its [`ChildOf`] ancestors, calling `visit` on each
/// until it returns `true` or `max_depth` links have been inspected.
///
/// Shared ancestor-walk helper for theme-context resolution
/// ([`MAX_THEME_CONTEXT_DEPTH`]) and typography binding resolution (which
/// previously capped the walk at a silent 4 levels and missed deep hosts).
/// The entity itself is visited first.
pub(crate) fn walk_ancestors(
    entity: Entity,
    parents: &Query<&ChildOf>,
    max_depth: usize,
    mut visit: impl FnMut(Entity) -> bool,
) {
    let mut current = Some(entity);
    for _ in 0..max_depth {
        let Some(node) = current else {
            return;
        };
        if visit(node) {
            return;
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
}

/// Returns the mapped value of the nearest `C` at or above `entity`
/// (the entity itself first), walking at most `max_depth` links via
/// [`walk_ancestors`], or `None` when no ancestor carries `C`.
pub(crate) fn nearest_mapped<C, T>(
    entity: Entity,
    components: &Query<&C>,
    parents: &Query<&ChildOf>,
    max_depth: usize,
    map: impl Fn(&C) -> T,
) -> Option<T>
where
    C: Component,
{
    let mut found = None;
    walk_ancestors(entity, parents, max_depth, |node| {
        components.get(node).is_ok_and(|component| {
            found = Some(map(component));
            true
        })
    });
    found
}

/// Finds the nearest [`ThemeContext`] for `entity`, defaulting to the shell.
///
/// The walk follows [`ChildOf`] upwards for at most
/// [`MAX_THEME_CONTEXT_DEPTH`] links, which protects against malformed
/// hierarchies.
#[must_use]
pub fn nearest_theme_context(
    entity: Entity,
    contexts: &Query<&ThemeContext>,
    parents: &Query<&ChildOf>,
) -> ThemeContext {
    nearest_mapped(
        entity,
        contexts,
        parents,
        MAX_THEME_CONTEXT_DEPTH,
        |context| *context,
    )
    .unwrap_or_default()
}

/// Resolves one binding's expected colour: nearest [`ThemeContext`]
/// resolution plus the optional [`ThemeColorAlpha`] multiplier.
fn expected_theme_color(
    entity: Entity,
    token: SemanticToken,
    alpha: Option<&ThemeColorAlpha>,
    scheme: &Md3ColorScheme,
    contexts: &Query<&ThemeContext>,
    parents: &Query<&ChildOf>,
    exact: bool,
) -> Color {
    // WP-21-1/D1: `exact` opts out of the context escalation
    // (final component surface defaults paint their exact token).
    let resolved = if exact {
        scheme.color(token)
    } else {
        nearest_theme_context(entity, contexts, parents).resolve(*scheme, token)
    };
    alpha.map_or(resolved, |alpha| alpha.apply(resolved))
}

/// Returns `true` when `entity` or one of its ancestors was reparented
/// this frame (its `ChildOf` changed or was removed), so a bound
/// subtree root moving into a different [`ThemeContext`] re-resolves
/// its whole subtree, not just the moved entity itself.
///
/// The ancestor walk only runs while `moved` is non-empty — idle
/// frames never pay for it.
///
/// It stays bounded by [`MAX_THEME_CONTEXT_DEPTH`] like the context
/// walk.
fn subtree_moved(entity: Entity, moved: &HashSet<Entity>, parents: &Query<&ChildOf>) -> bool {
    ancestor_in_entity_set(entity, moved, parents)
}

/// Returns `true` when `entity` itself or any [`ChildOf`] ancestor
/// is in `set` (for example an entity whose [`ThemeScope`] changed
/// or was removed this frame, so its whole subtree re-resolves).
/// The walk only runs while `set` is non-empty — idle frames never
/// pay for it — and stays bounded by [`MAX_THEME_CONTEXT_DEPTH`].
pub(crate) fn ancestor_in_entity_set(
    entity: Entity,
    set: &HashSet<Entity>,
    parents: &Query<&ChildOf>,
) -> bool {
    !set.is_empty()
        && bevy_ui_foundation::self_and_ancestors(entity, parents)
            .take(MAX_THEME_CONTEXT_DEPTH)
            .any(|node| set.contains(&node))
}

/// Returns `true` when `entity` sits at or below a reparented root
/// or a root whose [`ThemeScope`] changed or was removed this frame.
fn hierarchy_dirty(
    entity: Entity,
    moved: &HashSet<Entity>,
    scope_changed: &HashSet<Entity>,
    parents: &Query<&ChildOf>,
) -> bool {
    subtree_moved(entity, moved, parents) || ancestor_in_entity_set(entity, scope_changed, parents)
}

/// Returns `true` while a transitional scheme or theme was just
/// published/cleared or is still running.
fn transitional_dirty(
    transitional: Option<&Res<Md3TransitionalScheme>>,
    transitional_theme: Option<&Res<Md3TransitionalTheme>>,
) -> bool {
    transitional.is_some_and(Res::is_changed)
        || transitional.is_some_and(|scheme| scheme.is_active())
        || transitional_theme.is_some_and(Res::is_changed)
        || transitional_theme.is_some_and(|theme| theme.is_active())
}

/// Collects the entities whose `C` changed or was removed this
/// frame (a hierarchy root whose subtree must re-resolve).
fn changed_or_removed<C: Component>(
    changed: &Query<Entity, Changed<C>>,
    removed: &mut RemovedComponents<C>,
) -> HashSet<Entity> {
    let mut set: HashSet<Entity> = changed.iter().collect();
    set.extend(removed.read());
    set
}

/// Marker for a `TextColor` currently driven by a component text animation.
///
/// List-item selection and tab-indicator label blends use it.
/// [`sync_theme_colors_system`] leaves the rendered colour to the
/// animation's step system while this marker is present, which also keeps
/// disabled `TickerMode` gates write-free during muted updates.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ThemeTextColorAnimated;

/// Re-resolves every themed background, border, and text colour.
///
/// All three binding kinds resolve through the nearest [`ThemeContext`],
/// so surface tokens escalate consistently inside cards, dialogs, sheets,
/// menus, and HUDs regardless of which component carries the binding.
///
/// The one exception is a background binding marked [`ThemeColorExact`],
/// which resolves its token exactly (WP-21-1/D1 final component surfaces).
///
/// The scheme itself resolves per entity (Flutter `Theme.of`): the
/// nearest [`ThemeScope`] wins for its subtree, then a published
/// transitional theme, then the global resource (through a published
/// transitional scheme when present).
///
/// Scope edits and reparenting across a scope re-resolve the affected
/// subtree in the same frame; entities outside every scope are
/// unaffected.
///
/// The system is idempotent and change-gated: a binding is only re-resolved
/// when the theme changed, a theme transition published or cleared a
/// blended scheme, the entity (or an ancestor) was reparented, the binding
/// or its alpha changed, or the painted colour was written externally.
///
/// The palette-transition runtime relies on that last path, and it runs
/// after this system in the core chain.
///
/// A value is written only when it differs from the expected colour, so a
/// runtime light/dark, contrast, or seed switch updates the whole scene in
/// one frame while idle frames stay write-free and never re-walk ancestor
/// chains.
///
/// Reparenting is detected through `Changed<ChildOf>` plus removed
/// `ChildOf` links: moving a bound entity — or any ancestor of one —
/// into a different `ThemeContext` re-resolves the affected subtree in
/// the same frame.
///
/// The ancestor walk runs only for entities under a moved root.
///
/// Text and icon bindings share the `TextColor` write path: an entity
/// with a [`ThemeTextColor`] resolves that token, an entity with only a
/// [`ThemeIconColor`] resolves the icon token into its `TextColor`, and
/// the text binding wins when both are present.
///
/// Icon entities without a `TextColor` are not matched and stay
/// untouched.
///
/// An optional [`ThemeColorAlpha`] on the same entity multiplies the resolved
/// colour's alpha, which keeps disabled `0.12`/`0.38` bindings reactive across
/// theme switches instead of freezing them at spawn time.
///
/// Ordering precondition: run before effect runtimes that paint blended
/// colours over the token colours (the `Md3CorePlugin` chain guarantees
/// this), never after them without re-running those runtimes.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive three-binding sync (backgrounds, borders, texts); splitting would thread the full system-parameter set through helpers"
)]
pub fn sync_theme_colors_system(
    theme: Res<Md3Theme>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    transitional: Option<Res<Md3TransitionalScheme>>,
    transitional_theme: Option<Res<Md3TransitionalTheme>>,
    contexts: Query<&ThemeContext>,
    parents: Query<&ChildOf>,
    scopes: Query<&ThemeScope>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    mut removed_scopes: RemovedComponents<ThemeScope>,
    changed_parents: Query<Entity, Changed<ChildOf>>,
    mut removed_parents: RemovedComponents<ChildOf>,
    mut backgrounds: Query<(
        Entity,
        Ref<ThemeBackgroundColor>,
        &mut BackgroundColor,
        Option<Ref<ThemeColorAlpha>>,
        Option<Ref<ThemeColorExact>>,
        DimmedColors,
    )>,
    mut borders: Query<(
        Entity,
        Ref<ThemeBorderColor>,
        &mut BorderColor,
        Option<Ref<ThemeColorAlpha>>,
        Has<ThemeBorderTopTransparent>,
        DimmedColors,
    )>,
    mut texts: Query<
        (
            Entity,
            Option<Ref<ThemeTextColor>>,
            Option<Ref<ThemeIconColor>>,
            &mut TextColor,
            Option<Ref<ThemeColorAlpha>>,
            Has<ThemeTextColorAnimated>,
            DimmedColors,
        ),
        Or<(With<ThemeTextColor>, With<ThemeIconColor>)>,
    >,
) {
    let global_scheme = resolve_scheme_with_transitional(
        &theme,
        scheme_cache.as_deref_mut(),
        transitional.as_deref(),
    );
    // A published transitional scheme or theme forces re-resolution
    // while it runs; publication *and* clearing (the finished
    // transition's last frame) both mark the resources changed,
    // which forces the final pass against the installed target
    // theme.
    let theme_changed = theme.is_changed()
        || scheme_cache.is_none()
        || transitional_dirty(transitional.as_ref(), transitional_theme.as_ref());
    // Reparented roots and scope roots changed/removed this frame:
    // bound entities at or below any of them re-resolve this pass.
    let moved = changed_or_removed(&changed_parents, &mut removed_parents);
    let scope_changed = changed_or_removed(&changed_scopes, &mut removed_scopes);
    // One-entry cache for scope/transitional schemes (the shared
    // cache above serves the global path); the key check keeps
    // alternating scopes exact. Shared by all three loops below.
    let mut scoped_cache: SchemeCache = None;
    let mut scheme_for = |entity: Entity| {
        effective_scheme_for_entity(
            entity,
            &scopes,
            &parents,
            transitional_theme.as_deref(),
            transitional.as_deref(),
            &global_scheme,
            &mut scoped_cache,
        )
    };

    for (entity, token, mut background, alpha, exact, dimmed) in &mut backgrounds {
        if !theme_changed
            && !token.is_changed()
            && !alpha.as_ref().is_some_and(Ref::is_changed)
            && !exact.as_ref().is_some_and(Ref::is_changed)
            && !background.is_changed()
            && !hierarchy_dirty(entity, &moved, &scope_changed, &parents)
        {
            continue;
        }
        let scheme = scheme_for(entity);
        let expected = expected_theme_color(
            entity,
            token.0,
            alpha.as_deref(),
            &scheme,
            &contexts,
            &parents,
            exact.is_some(),
        );
        if !dimmed.shows_background(&background, expected) {
            background.0 = expected;
        }
    }

    for (entity, token, mut border, alpha, top_transparent, dimmed) in &mut borders {
        if !theme_changed
            && !token.is_changed()
            && !alpha.as_ref().is_some_and(Ref::is_changed)
            && !border.is_changed()
            && !hierarchy_dirty(entity, &moved, &scope_changed, &parents)
        {
            continue;
        }
        let scheme = scheme_for(entity);
        let expected = expected_theme_color(
            entity,
            token.0,
            alpha.as_deref(),
            &scheme,
            &contexts,
            &parents,
            false,
        );
        let top = if top_transparent {
            Color::NONE
        } else {
            expected
        };
        let expected = BorderColor {
            top,
            ..BorderColor::all(expected)
        };
        if !dimmed.shows_border(&border, &expected) {
            *border = expected;
        }
    }

    for (entity, text_token, icon_token, mut color, alpha, animated, dimmed) in &mut texts {
        if animated {
            continue;
        }
        let binding_changed = text_token.as_ref().is_some_and(Ref::is_changed)
            || icon_token.as_ref().is_some_and(Ref::is_changed);
        if !theme_changed
            && !binding_changed
            && !alpha.as_ref().is_some_and(Ref::is_changed)
            && !color.is_changed()
            && !hierarchy_dirty(entity, &moved, &scope_changed, &parents)
        {
            continue;
        }
        let scheme = scheme_for(entity);
        // `ThemeTextColor` wins over `ThemeIconColor` when both are
        // bound; the `Or` filter guarantees at least one is present.
        let token = if let Some(binding) = &text_token {
            binding.0
        } else if let Some(binding) = &icon_token {
            binding.0
        } else {
            continue;
        };
        let expected = expected_theme_color(
            entity,
            token,
            alpha.as_deref(),
            &scheme,
            &contexts,
            &parents,
            false,
        );
        if !dimmed.shows_text(&color, expected) {
            color.0 = expected;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LayoutDirection, Md3Theme, ResolvedTheme, ThemeMode};

    #[test]
    fn theme_mode_round_trips_and_defaults_to_system() {
        for mode in ThemeMode::ALL {
            assert_eq!(ThemeMode::from_db_str(mode.as_str()), mode);
        }
        assert_eq!(ThemeMode::from_db_str("unknown"), ThemeMode::System);
        assert_eq!(ThemeMode::from_db_str("  dark  "), ThemeMode::Dark);
        assert_eq!(ThemeMode::default(), ThemeMode::System);
    }

    #[test]
    fn system_mode_follows_the_host_appearance() {
        assert_eq!(ThemeMode::System.resolve(false), ResolvedTheme::Light);
        assert_eq!(ThemeMode::System.resolve(true), ResolvedTheme::Dark);
        assert_eq!(ThemeMode::Light.resolve(true), ResolvedTheme::Light);
        assert_eq!(ThemeMode::Dark.resolve(false), ResolvedTheme::Dark);
    }

    #[test]
    // Direct field assignment is the point: `effective_text_scale` must
    // repair a value that bypassed `set_text_scale`. The field is
    // deprecated (WP-10), so the bypass check carries its own allow.
    #[allow(
        clippy::field_reassign_with_default,
        deprecated,
        reason = "the test assigns the deprecated `text_scale` field directly to prove the effective-value sanitiser repairs bypassing the setter"
    )]
    fn text_scale_is_sanitised_not_clamped() {
        // Flutter's platform `TextScaler` (`media_query.dart`) is
        // unbounded: finite values pass through, corrupt ones reset.
        let mut theme = Md3Theme::default();
        theme.set_text_scale(0.1);
        assert_eq!(theme.effective_text_scale(), 0.1);
        theme.set_text_scale(9.0);
        assert_eq!(theme.effective_text_scale(), 9.0);
        theme.set_text_scale(f32::NAN);
        assert_eq!(theme.effective_text_scale(), 1.0);
        theme.set_text_scale(-2.0);
        assert_eq!(theme.effective_text_scale(), 1.0);
        theme.set_text_scale(f32::INFINITY);
        assert_eq!(theme.effective_text_scale(), 1.0);

        let mut overscaled = Md3Theme::default();
        overscaled.text_scale = 8.0;
        assert_eq!(overscaled.effective_text_scale(), 8.0);
        assert_eq!(overscaled.scaled_sp(10.0), 80.0);
    }

    #[test]
    // WP-10/A12: the dead global `text_scale_range` API is removed.
    // The global factor stays unbounded (Flutter's platform scaler,
    // `text_scaler.dart:62-75`); capping happens per subtree
    // (`ThemeTextScaleClamp`, `clamped_text_scale`).
    fn global_text_scale_is_unbounded_without_a_range() {
        let mut theme = Md3Theme::default();
        theme.set_text_scale(4.0);
        assert_eq!(theme.effective_text_scale(), 4.0);
        assert_eq!(theme.scaled_sp(14.0), 56.0);
        assert_eq!(theme.clamped_text_scale(1.3), 1.3);
    }

    #[test]
    fn preferred_touch_profile_defaults_to_none_and_round_trips() {
        // Flutter picks the plain-tooltip profile from `TargetPlatform`
        // (`material/tooltip.dart:426-448`); Bevy has no such source, so the
        // host hint defaults to "no hint" (desktop) and round-trips through
        // the setter and the fluent builder alike.
        let theme = Md3Theme::default();
        assert_eq!(theme.preferred_touch_profile, None);

        let mut theme = theme.with_preferred_touch_profile(Some(true));
        assert_eq!(theme.preferred_touch_profile, Some(true));
        theme.set_preferred_touch_profile(Some(false));
        assert_eq!(theme.preferred_touch_profile, Some(false));
        theme.set_preferred_touch_profile(None);
        assert_eq!(theme.preferred_touch_profile, None);
    }

    #[test]
    fn platform_override_defaults_to_none_and_round_trips() {
        // Flutter's `ThemeData.platform` is nullable; `None` resolves the
        // compile-target `defaultTargetPlatform` (md-inputs WP-30-1/MAT-34).
        use crate::foundations::typography_aggregate::Md3TargetPlatform;

        let theme = Md3Theme::default();
        assert_eq!(theme.platform, None);
        assert_eq!(
            theme.effective_target_platform(),
            Md3TargetPlatform::current()
        );

        let mut theme = theme.with_platform(Md3TargetPlatform::MacOs);
        assert_eq!(theme.platform, Some(Md3TargetPlatform::MacOs));
        assert_eq!(theme.effective_target_platform(), Md3TargetPlatform::MacOs);
        theme.set_platform(Some(Md3TargetPlatform::Android));
        assert_eq!(
            theme.effective_target_platform(),
            Md3TargetPlatform::Android
        );
        theme.set_platform(None);
        assert_eq!(theme.platform, None);

        // Discrete ThemeData.lerp field: flips at the midpoint.
        let from = Md3Theme::default().with_platform(Md3TargetPlatform::Linux);
        let to = Md3Theme::default().with_platform(Md3TargetPlatform::Ios);
        assert_eq!(
            from.clone()
                .lerp(to.clone(), 0.49)
                .effective_target_platform(),
            Md3TargetPlatform::Linux
        );
        assert_eq!(
            from.lerp(to, 0.5).effective_target_platform(),
            Md3TargetPlatform::Ios
        );
    }

    #[test]
    fn theme_defaults_to_the_english_locale() {
        let theme = Md3Theme::default();
        assert_eq!(theme.locale, bevy_ui_foundation::date::Locale::default());
        assert_eq!(theme.locale.as_str(), "en");
        assert_eq!(theme.locale.language(), "en");
    }

    #[test]
    fn direction_reports_right_to_left() {
        assert!(!LayoutDirection::Ltr.is_rtl());
        assert!(LayoutDirection::Rtl.is_rtl());
        assert_eq!(LayoutDirection::Rtl.as_str(), "rtl");
    }
}
