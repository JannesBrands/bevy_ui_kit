//! Cupertino theme data, semantic colour bindings, and the keyboard-only focus
//! halo.
//!
//! [`CupertinoThemeData`] is the single source of truth for the Cupertino
//! appearance: brightness, contrast, interface level, the dynamic colour roles,
//! the Apple HIG text theme, the icon theme, Reduced Motion, text scale, and
//! writing direction.
//!
//! [`sync_cupertino_theme_colors_system`] re-resolves every entity that opted
//! into a [`CupertinoBgColor`], [`CupertinoTextColor`], [`CupertinoBorderColor`],
//! or [`CupertinoIconColor`] binding whenever the theme changes, so a runtime
//! light/dark or contrast switch never leaves a baked stale colour behind.
//!
//! Colour resolution is scoped:
//!
//! - Elevation-dependent bindings take their level from the nearest
//!   [`super::colors::CupertinoInterfaceLevelScope`] ancestor-or-self when one
//!   is in reach (bounded walk, theme field as fallback).
//! - A subtree may instead carry a [`super::colors::CupertinoThemeScope`].
//!   Runtime bindings then resolve brightness/contrast against the nearest
//!   such scope's theme snapshot (same bounded walk, global theme as
//!   fallback), while the level axis keeps resolving independently.
//! - The runtime font/icon/direction/locale syncs resolve their snapshot
//!   fields through the same walk (`super::scope`, WP-24-7/CUP-F02).
//! - A snapshot whose `brightness` is `None` resolves against the live
//!   platform-brightness cache instead of its frozen snapshot cache (Flutter's
//!   `brightnessOf` fallback, `cupertino/theme.dart:90-94`, CUP-T01).
//!
//! The [`super::colors::CupertinoInterfaceLevel`] resource and the theme's
//! `interface_level` field are kept bidirectionally in sync per frame.
//!
//! Brightness follows the platform by default:
//! [`CupertinoThemeData::brightness`] is an optional override (Flutter's
//! nullable `brightness`, `cupertino/theme.dart:22-35`).
//!
//! The sync in [`super::theme_sync`] materialises the primary window's
//! appearance into a cached platform value (Flutter's `brightnessOf`,
//! `cupertino/theme.dart:90-94`) that `resolved_brightness()` falls back to.
//! The same module converges a direct `primary_color` mutation onto the
//! derived action styles.
//!
//! [`CupertinoFocusHalo`] follows Flutter's
//! `FocusHighlightMode.traditional`: the halo is painted only for focus that
//! was acquired through keyboard traversal, never for a pointer press. The
//! policy and paint live in [`super::focus_halo`] (a `bevy_ui` `Outline`), so
//! the whole module runs headless under `MinimalPlugins` without a renderer,
//! window, or asset server.

use bevy::app::{App, Plugin, Update};
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Changed, Or, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderColor};
use bevy::window::WindowThemeChanged;

use crate::foundations::colors::{
    CupertinoBrightness, CupertinoColors, CupertinoDynamicColor, CupertinoInterfaceLevel,
    CupertinoInterfaceLevelScope, CupertinoThemeScope, CupertinoUserInterfaceLevel,
};

/// Writing direction of the active locale.
///
/// Alias of the foundation [`TextDirection`](crate::foundation::layout::TextDirection):
/// there is one direction type in the workspace, and Cupertino widgets
/// read/mutate it through `CupertinoThemeData::direction`.
pub use crate::foundation::layout::TextDirection as CupertinoTextDirection;

pub use super::icon_theme::CupertinoIconThemeData;
pub use super::text_theme::{
    CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, CUPERTINO_SYSTEM_TEXT_FONT_FAMILY,
    CupertinoTextDecoration, CupertinoTextDecorationStyle, CupertinoTextShadow, CupertinoTextStyle,
    CupertinoTextThemeData,
};

/// Legacy builder enum for text scaling, re-exported from
/// [`super::text_scaler`] so the historical
/// `foundations::theme::CupertinoTextScaler` path keeps resolving to
/// the same type (additive `From` conversion onto the foundation
/// subtree scaler lives there too).
pub use super::text_scaler::CupertinoTextScaler;

use super::text_scaler::sanitize_text_scale;

/// Target platform for runtime platform-split behaviour, mirroring
/// Flutter's `TargetPlatform` (`foundation/platform.dart`).
///
/// Flutter resolves platform-split behaviour (the checkbox tap target,
/// `checkbox.dart:440-449`; the button tap-move slop, `button.dart:301-308`)
/// from the runtime `defaultTargetPlatform`, which a host can simulate
/// (Flutter tests pin it per test). The kit has no global platform
/// value, so hosts pin it on the theme instead
/// ([`CupertinoThemeData::platform`]); `None` uses the compile target
/// ([`Self::current`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CupertinoTargetPlatform {
    /// Android.
    Android,
    /// Fuchsia.
    Fuchsia,
    /// iOS.
    #[default]
    Ios,
    /// Linux.
    Linux,
    /// macOS.
    MacOs,
    /// Windows.
    Windows,
}

impl CupertinoTargetPlatform {
    /// Every platform in stable declaration order.
    pub const ALL: [Self; 6] = [
        Self::Android,
        Self::Fuchsia,
        Self::Ios,
        Self::Linux,
        Self::MacOs,
        Self::Windows,
    ];

    /// The platform this binary was compiled for, mirroring Flutter's
    /// `defaultTargetPlatform` for the common Bevy targets.
    ///
    /// An unknown target (including `wasm32`, where the browser OS is
    /// not visible at compile time) falls back to iOS, the platform
    /// Cupertino widgets primarily describe; web hosts pin the real
    /// browser platform through [`CupertinoThemeData::platform`].
    #[must_use]
    pub const fn current() -> Self {
        cfg_select! {
            target_os = "ios" => Self::Ios,
            target_os = "android" => Self::Android,
            target_os = "macos" => Self::MacOs,
            target_os = "windows" => Self::Windows,
            target_os = "linux" => Self::Linux,
            target_os = "fuchsia" => Self::Fuchsia,
            _ => Self::Ios,
        }
    }

    /// Whether this is a mobile platform in Flutter's interactive-size
    /// splits: iOS, Android, or Fuchsia (`checkbox.dart:444-448`,
    /// `button.dart:303-306`).
    #[must_use]
    pub const fn is_mobile(self) -> bool {
        matches!(self, Self::Ios | Self::Android | Self::Fuchsia)
    }
}

/// Runtime Cupertino theme configuration.
///
/// Every field is public so hosts can wire OS appearance, accessibility
/// contrast, modal interface level, locale direction, and text scale directly.
/// Mutating the resource is detected by change tracking and re-resolves every
/// semantic colour binding in the next frame.
///
/// Sealed (`#[non_exhaustive]`): build by customising
/// [`CupertinoThemeData::default()`] through the `with_*` builders instead of
/// a struct literal, so fields can be added without breaking hosts. The
/// fields stay public for reading and in-place adjustment of an existing
/// instance (for example a `ResMut<CupertinoThemeData>` resource).
#[derive(Resource, Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CupertinoThemeData {
    /// Optional light/dark appearance override.
    ///
    /// `None` (the default) follows the platform appearance, mirroring
    /// Flutter's nullable `CupertinoThemeData.brightness`
    /// (`cupertino/theme.dart:22-35,441,455`). Colour resolution uses
    /// [`Self::resolved_brightness`], which falls back to the cached platform
    /// brightness the appearance sync materialises from the primary window
    /// (Flutter's `brightnessOf` → `MediaQuery.platformBrightnessOf`,
    /// `cupertino/theme.dart:90-94`, `cupertino/app.dart:659`).
    ///
    /// Headless hosts without a window keep the light cache, so a default
    /// theme resolves light until a window (or a host-fed
    /// [`bevy_ui_foundation::MediaQueryData`] brightness) says otherwise. Pin
    /// an appearance with
    /// [`Self::with_brightness`]/[`Self::with_brightness_override`]; return to
    /// platform-following with [`Self::follow_platform_brightness`].
    ///
    /// Migration from the former non-nullable field: `theme.brightness = X`
    /// becomes `theme.brightness = Some(X)` or `.with_brightness(X)`, and the
    /// former fixed-light default becomes an explicit `Some(Light)`.
    pub brightness: Option<CupertinoBrightness>,
    /// Optional target-platform override (the kit's stand-in for
    /// Flutter's runtime `defaultTargetPlatform`; stock
    /// `CupertinoThemeData` has no platform field,
    /// `cupertino/theme.dart`).
    ///
    /// Platform-split behaviour (the checkbox tap target, the button
    /// tap-move slop) resolves through
    /// [`Self::effective_target_platform`] so a host running on a
    /// desktop compile target can still present the mobile sizes
    /// Flutter presents on iOS. `None` (the default) uses the compile
    /// target ([`CupertinoTargetPlatform::current`]).
    pub platform: Option<CupertinoTargetPlatform>,
    /// Cached platform brightness materialised by the appearance sync.
    ///
    /// Set in [`super::theme_sync`] from the initial primary-window value,
    /// then `WindowThemeChanged` messages; a host-fed
    /// [`bevy_ui_foundation::MediaQueryData`] brightness seeds it until a
    /// window source has spoken. Crate-private: hosts observe it only through
    /// [`Self::resolved_brightness`] and steer it by leaving
    /// [`Self::brightness`] at `None`. Defaults to
    /// [`CupertinoBrightness::Light`] so headless resolution is light, exactly
    /// like Flutter's `MediaQueryData` default (`widgets/media_query.dart:223`).
    pub(crate) platform_brightness: CupertinoBrightness,
    /// Whether the high-contrast quadrant of dynamic colours is active.
    pub high_contrast: bool,
    /// Interface level; modals, sheets, and popovers resolve the elevated
    /// quadrant.
    ///
    /// This is the global fallback for colour resolution, kept bidirectionally
    /// in sync with the [`CupertinoInterfaceLevel`] resource by
    /// [`sync_cupertino_interface_level_system`]: whichever side a host changes
    /// wins on the next frame, and only unequal values are written, so the pair
    /// converges without a write loop.
    ///
    /// Subtrees override this level per entity with a
    /// [`CupertinoInterfaceLevelScope`] component on an ancestor (the nearest
    /// scope wins). The scope affects only runtime colour bindings, never
    /// values a builder already authored at spawn from a cloned theme. A
    /// subtree under a [`CupertinoThemeScope`] likewise takes its level from
    /// that snapshot's field when no interface-level scope is in reach.
    pub interface_level: CupertinoUserInterfaceLevel,
    /// Primary accent colour (default `CupertinoColors::ACTIVE_BLUE`).
    pub primary_color: CupertinoDynamicColor,
    /// Colour placed on top of [`Self::primary_color`] (default white).
    pub primary_contrasting_color: CupertinoDynamicColor,
    /// Translucent navigation/toolbar background.
    pub bar_background_color: CupertinoDynamicColor,
    /// Main page background.
    pub scaffold_background_color: CupertinoDynamicColor,
    /// Background of grouped table views and platters.
    pub grouped_background_color: CupertinoDynamicColor,
    /// Colour of the draggable text-selection handles (default
    /// `CupertinoColors::SYSTEM_BLUE`, mirroring Flutter's
    /// `selectionHandleColor` default in `cupertino/theme.dart:22-35`).
    ///
    /// Stored on the theme so text-input hosts resolve one colour for
    /// every handle; the text-field selection handles paint it
    /// (WP-19-1/CUP-18, `text_field_handles`).
    pub selection_handle_color: CupertinoDynamicColor,
    /// Whether widgets whose Flutter design takes its accent from the
    /// theme apply [`Self::primary_color`] instead of their own default
    /// accent (Flutter's `applyThemeToAll`, `cupertino/theme.dart:187`).
    ///
    /// Default `false` preserves the historical behaviour exactly (for
    /// example the switch track stays `systemGreen`); `true` opts the
    /// themed widgets into the primary colour.
    pub apply_theme_to_all: bool,
    /// Apple HIG text theme.
    pub text_theme: CupertinoTextThemeData,
    /// Icon theme (glyph size/colour/opacity/variable-font axes/text
    /// scaling), mirroring Flutter's implied `IconTheme`
    /// (`cupertino/theme.dart:124-130`) and
    /// `CupertinoIconThemeData` (`cupertino/icon_theme_data.dart:12-31`).
    ///
    /// The default is empty (every field inherited from the spawn
    /// caller), so existing spawns are unchanged; the shared icon
    /// spawns apply set fields at spawn and keep them live through
    /// their [`super::icons::CupertinoIconThemeBinding`] — see
    /// [`super::icon_theme`] for the precedence.
    pub icon_theme: CupertinoIconThemeData,
    /// When `true`, spatial and spring motion collapses to instant fades.
    pub reduced_motion: bool,
    /// Runtime text scaling factor.
    ///
    /// Prefer [`Self::with_text_scale`] / [`Self::with_text_scaler`] over
    /// pushing directly: those sanitise the value by the central
    /// foundation rule (non-finite or negative becomes `1.0`; finite
    /// non-negative values — including `0.0` — pass through with no
    /// range clamp, matching Flutter). A value assigned directly to
    /// this field is repaired on every effective read
    /// ([`Self::effective_text_scale`], [`Self::scaled_font_size`],
    /// [`Self::scaled_style_size`]).
    pub text_scale: f32,
    /// Writing direction of the active locale.
    pub direction: CupertinoTextDirection,
    /// Active locale for localized date and month formatting (default `en`).
    pub locale: bevy_ui_foundation::date::Locale,
}

impl Default for CupertinoThemeData {
    fn default() -> Self {
        Self {
            brightness: None,
            platform: None,
            platform_brightness: CupertinoBrightness::Light,
            high_contrast: false,
            interface_level: CupertinoUserInterfaceLevel::Base,
            primary_color: CupertinoColors::ACTIVE_BLUE,
            primary_contrasting_color: CupertinoDynamicColor::new(Color::WHITE),
            // Calibrated translucent bar fill extracted from the iOS navigation bar.
            bar_background_color: CupertinoDynamicColor::with_dark(
                Color::srgba_u8(0xF9, 0xF9, 0xF9, 0xF0),
                Color::srgba_u8(0x1D, 0x1D, 0x1D, 0xF0),
            ),
            // Flutter's defaults (`cupertino/theme.dart:31`): the scaffold
            // is `systemBackground`, so dark-elevated resolves to
            // 28, 28, 30 instead of black; the grouped background follows
            // `systemGroupedBackground` (`cupertino/colors.dart:558-568`).
            scaffold_background_color: CupertinoColors::SYSTEM_BACKGROUND,
            grouped_background_color: CupertinoColors::SYSTEM_GROUPED_BACKGROUND,
            selection_handle_color: CupertinoColors::SYSTEM_BLUE,
            apply_theme_to_all: false,
            text_theme: CupertinoTextThemeData::default_with_primary(CupertinoColors::ACTIVE_BLUE),
            icon_theme: CupertinoIconThemeData::default(),
            reduced_motion: false,
            text_scale: 1.0,
            direction: CupertinoTextDirection::Ltr,
            locale: bevy_ui_foundation::date::Locale::default(),
        }
    }
}

impl CupertinoThemeData {
    /// Legacy lower bound of the former global text-scale window.
    ///
    /// Kept (deprecated) only so existing references keep compiling:
    /// the window is no longer applied anywhere — sanitising delegates
    /// to [`bevy_ui_foundation::sanitize_text_scale_factor`], and
    /// Flutter has no global window, only per-subtree clamps
    /// (`painting/text_scaler.dart:62-75`).
    #[deprecated(
        note = "the global 0.5..=3.0 text-scale clamp was removed; sanitising now follows the foundation rule (finite and >= 0.0, else 1.0)"
    )]
    pub const MIN_TEXT_SCALE: f32 = 0.5;

    /// Legacy upper bound of the former global text-scale window.
    ///
    /// Kept (deprecated) only so existing references keep compiling;
    /// see [`Self::MIN_TEXT_SCALE`].
    #[deprecated(
        note = "the global 0.5..=3.0 text-scale clamp was removed; sanitising now follows the foundation rule (finite and >= 0.0, else 1.0)"
    )]
    pub const MAX_TEXT_SCALE: f32 = 3.0;

    /// Returns the theme with [`Self::brightness`] pinned to `brightness`.
    ///
    /// The pinned value is an explicit override: the platform
    /// appearance sync never changes resolution while it is set
    /// (Flutter uses the theme brightness only as an override over
    /// `platformBrightness`, `cupertino/theme.dart:90-94`).
    #[must_use]
    pub const fn with_brightness(mut self, brightness: CupertinoBrightness) -> Self {
        self.brightness = Some(brightness);
        self
    }

    /// Returns the theme with [`Self::brightness`] replaced by `override_brightness`.
    ///
    /// `Some(brightness)` pins the appearance like
    /// [`Self::with_brightness`]; `None` clears the pin so resolution
    /// follows the cached platform brightness again (see
    /// [`Self::follow_platform_brightness`]).
    #[must_use]
    pub const fn with_brightness_override(
        mut self,
        override_brightness: Option<CupertinoBrightness>,
    ) -> Self {
        self.brightness = override_brightness;
        self
    }

    /// Returns the theme cleared to follow the platform brightness.
    ///
    /// Fluent spelling of `with_brightness_override(None)`: the
    /// default Flutter behaviour (`brightnessOf` →
    /// `platformBrightnessOf`, `cupertino/theme.dart:90-94`).
    #[must_use]
    pub const fn follow_platform_brightness(mut self) -> Self {
        self.brightness = None;
        self
    }

    /// Returns the pinned appearance override, if any.
    ///
    /// `None` means the theme follows the platform brightness (the
    /// default); the effective appearance is
    /// [`Self::resolved_brightness`].
    #[must_use]
    pub const fn brightness_override(&self) -> Option<CupertinoBrightness> {
        self.brightness
    }

    /// Sets the target-platform override; `None` restores the
    /// compile-target default ([`CupertinoTargetPlatform::current`]).
    pub const fn set_platform(&mut self, platform: Option<CupertinoTargetPlatform>) {
        self.platform = platform;
    }

    /// Returns this theme with the target-platform override set
    /// (fluent counterpart of [`Self::set_platform`]).
    #[must_use]
    pub const fn with_platform(mut self, platform: CupertinoTargetPlatform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Returns the effective target platform: the theme override when
    /// set, else the compile target
    /// ([`CupertinoTargetPlatform::current`]).
    #[must_use]
    pub const fn effective_target_platform(&self) -> CupertinoTargetPlatform {
        match self.platform {
            Some(platform) => platform,
            None => CupertinoTargetPlatform::current(),
        }
    }

    /// Returns the theme with [`Self::high_contrast`] replaced.
    #[must_use]
    pub const fn with_high_contrast(mut self, high_contrast: bool) -> Self {
        self.high_contrast = high_contrast;
        self
    }

    /// Returns the theme with [`Self::interface_level`] replaced.
    #[must_use]
    pub const fn with_interface_level(
        mut self,
        interface_level: CupertinoUserInterfaceLevel,
    ) -> Self {
        self.interface_level = interface_level;
        self
    }

    /// Returns the theme with [`Self::primary_color`] replaced.
    ///
    /// The `action`, `action_small`, and `nav_action` text styles follow the
    /// new primary colour only where their colour is *derived* from it,
    /// mirroring Flutter's derivation of those styles from `primaryColor`
    /// (`cupertino/theme.dart:255-259`, `cupertino/text_theme.dart:196-228`;
    /// WP-28-1, CUP-F04):
    ///
    /// - A style installed as explicit (through the text-theme
    ///   `with_action*`/`with_*_color` builders) keeps its colour verbatim,
    ///   even when it coincidentally equals the previous primary.
    /// - A colourless derived style is filled from the new primary.
    ///
    /// Provenance travels with [`Self::with_text_theme`]; a colour assigned
    /// directly to a style field bypasses the builders and is recognised as
    /// explicit by the runtime cascade
    /// ([`super::theme_sync::sync_cupertino_primary_cascade_system`]) on its
    /// next pass.
    #[must_use]
    pub const fn with_primary_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.primary_color = color;
        self.text_theme.cascade_primary_color(color);
        self
    }

    /// Returns the theme with [`Self::primary_contrasting_color`] replaced.
    #[must_use]
    pub const fn with_primary_contrasting_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.primary_contrasting_color = color;
        self
    }

    /// Returns the theme with [`Self::bar_background_color`] replaced.
    #[must_use]
    pub const fn with_bar_background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.bar_background_color = color;
        self
    }

    /// Returns the theme with [`Self::scaffold_background_color`] replaced.
    #[must_use]
    pub const fn with_scaffold_background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.scaffold_background_color = color;
        self
    }

    /// Returns the theme with [`Self::grouped_background_color`] replaced.
    #[must_use]
    pub const fn with_grouped_background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.grouped_background_color = color;
        self
    }

    /// Returns the theme with [`Self::selection_handle_color`] replaced.
    #[must_use]
    pub const fn with_selection_handle_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.selection_handle_color = color;
        self
    }

    /// Returns the theme with [`Self::apply_theme_to_all`] replaced.
    #[must_use]
    pub const fn with_apply_theme_to_all(mut self, apply: bool) -> Self {
        self.apply_theme_to_all = apply;
        self
    }

    /// Returns the theme with [`Self::text_theme`] replaced.
    #[must_use]
    pub fn with_text_theme(mut self, text_theme: CupertinoTextThemeData) -> Self {
        self.text_theme = text_theme;
        self
    }

    /// Returns the theme with [`Self::icon_theme`] replaced.
    ///
    /// The icon theme applies at icon spawn time through the shared
    /// spawns (see [`super::icon_theme`]); the default empty theme
    /// leaves every spawn byte-identical to the pre-theme behaviour.
    #[must_use]
    pub const fn with_icon_theme(mut self, icon_theme: CupertinoIconThemeData) -> Self {
        self.icon_theme = icon_theme;
        self
    }

    /// Returns the theme with [`Self::reduced_motion`] replaced.
    #[must_use]
    pub const fn with_reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }

    /// Returns the theme with [`Self::text_scale`] replaced.
    ///
    /// The value is sanitised by the central foundation rule:
    /// non-finite (`NaN`, ±∞) and negative values become `1.0`
    /// (unscaled); finite non-negative values pass through unchanged
    /// — including `0.0`, which Flutter allows
    /// (`painting/text_scaler.dart:23-24,79,127-130`) and which scales
    /// text to zero — with no global range clamp.
    #[must_use]
    pub const fn with_text_scale(mut self, text_scale: f32) -> Self {
        self.text_scale = sanitize_text_scale(text_scale);
        self
    }

    /// Returns the theme with [`Self::text_scale`] replaced by `scaler`
    /// resolved against the theme's current scale.
    ///
    /// Fluent counterpart of setting [`Self::text_scale`] through a
    /// [`CupertinoTextScaler`]: [`CupertinoTextScaler::Linear`] and
    /// [`CupertinoTextScaler::NoScaling`] ignore the current scale while
    /// [`CupertinoTextScaler::Clamped`] narrows it.
    ///
    /// A font-size [`CupertinoTextScaler::Custom`] is evaluated at unit size
    /// for this plain-factor field (attach the converted foundation
    /// [`TextScaler`](bevy_ui_foundation::TextScaler) component for non-linear
    /// per-size scaling).
    ///
    /// The stored value is always sanitised, exactly like
    /// [`Self::with_text_scale`].
    #[must_use]
    pub fn with_text_scaler(mut self, scaler: CupertinoTextScaler) -> Self {
        self.text_scale = scaler.resolve(self.text_scale);
        self
    }

    /// Returns the effective text scale factor.
    ///
    /// This re-sanitises [`Self::text_scale`] with the foundation
    /// rule, so a value assigned directly to the field (bypassing
    /// [`Self::with_text_scale`]) is repaired on read: non-finite or
    /// negative becomes `1.0`; finite non-negative values (including
    /// `0.0`) pass through unclamped.
    #[must_use]
    pub const fn effective_text_scale(&self) -> f32 {
        sanitize_text_scale(self.text_scale)
    }

    /// Applies the effective text scale to an authored `font_size`.
    ///
    /// This is the central scaling helper every Cupertino component
    /// sizes its text through: the scale is the sanitised
    /// [`Self::effective_text_scale`], a non-finite `font_size`
    /// resolves to `0.0`, and a negative product clamps to `0.0`, so no
    /// unchecked `text_scale` can spawn negative- or `NaN`-point text.
    #[must_use]
    pub const fn scaled_font_size(&self, font_size: f32) -> f32 {
        if font_size.is_finite() {
            (font_size * self.effective_text_scale()).max(0.0)
        } else {
            0.0
        }
    }

    /// Applies the effective text scale to a [`CupertinoTextStyle`]'s size.
    ///
    /// Style-sized counterpart of [`Self::scaled_font_size`]: passing
    /// `&theme.text_theme.action` yields the button label size at the
    /// theme's current scale.
    #[must_use]
    pub const fn scaled_style_size(&self, style: &CupertinoTextStyle) -> f32 {
        self.scaled_font_size(style.font_size)
    }

    /// Returns the theme with [`Self::direction`] replaced.
    #[must_use]
    pub const fn with_direction(mut self, direction: CupertinoTextDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Returns the theme with [`Self::locale`] replaced.
    #[must_use]
    pub fn with_locale(mut self, locale: bevy_ui_foundation::date::Locale) -> Self {
        self.locale = locale;
        self
    }

    /// Returns the brightness every colour resolution currently uses.
    ///
    /// The pinned [`Self::brightness_override`] when set, otherwise
    /// the cached platform brightness (Flutter's `brightnessOf`:
    /// theme override first, `MediaQuery.platformBrightness` as the
    /// fallback, `cupertino/theme.dart:90-94`).
    #[must_use]
    pub const fn resolved_brightness(&self) -> CupertinoBrightness {
        self.resolved_brightness_or_platform(self.platform_brightness)
    }

    /// Resolves brightness against an explicit `platform` fallback.
    ///
    /// The scoped-resolution spelling of [`Self::resolved_brightness`]: a
    /// pinned [`Self::brightness_override`] wins, otherwise `platform` stands
    /// in for the live `MediaQuery.platformBrightnessOf` lookup (Flutter
    /// `cupertino/theme.dart:90-94`: the nearest enclosing theme's
    /// `brightness ?? MediaQuery.platformBrightnessOf(context)`).
    ///
    /// The colour sync passes the global theme's materialised platform cache
    /// here so a [`CupertinoThemeScope`] snapshot with `brightness: None`
    /// follows live platform changes instead of its own frozen cache (CUP-T01).
    #[must_use]
    pub(crate) const fn resolved_brightness_or_platform(
        &self,
        platform: CupertinoBrightness,
    ) -> CupertinoBrightness {
        match self.brightness {
            Some(brightness) => brightness,
            None => platform,
        }
    }

    /// Resolves a dynamic colour for the current brightness, contrast, and
    /// interface level.
    #[must_use]
    pub const fn resolved_color(&self, color: &CupertinoDynamicColor) -> Color {
        self.resolved_color_at_level(color, self.interface_level)
    }

    /// Resolves a dynamic colour against an explicit interface `level`.
    ///
    /// Brightness and contrast still come from this theme; only the
    /// elevation quadrant is overridden. The colour sync uses this for
    /// bindings under a [`CupertinoInterfaceLevelScope`]: Flutter
    /// resolves the level from the nearest enclosing
    /// `CupertinoUserInterfaceLevel` instead of the theme
    /// (`cupertino/colors.dart:1017-1019`).
    #[must_use]
    pub const fn resolved_color_at_level(
        &self,
        color: &CupertinoDynamicColor,
        level: CupertinoUserInterfaceLevel,
    ) -> Color {
        color.resolve(self.resolved_brightness(), self.high_contrast, level)
    }

    /// Resolves [`Self::primary_color`].
    #[must_use]
    pub const fn resolved_primary_color(&self) -> Color {
        self.resolved_color(&self.primary_color)
    }

    /// Resolves [`Self::primary_contrasting_color`].
    #[must_use]
    pub const fn resolved_primary_contrasting_color(&self) -> Color {
        self.resolved_color(&self.primary_contrasting_color)
    }

    /// Resolves [`Self::bar_background_color`].
    #[must_use]
    pub const fn resolved_bar_background_color(&self) -> Color {
        self.resolved_color(&self.bar_background_color)
    }

    /// Resolves [`Self::scaffold_background_color`].
    #[must_use]
    pub const fn resolved_scaffold_background_color(&self) -> Color {
        self.resolved_color(&self.scaffold_background_color)
    }

    /// Resolves [`Self::grouped_background_color`].
    #[must_use]
    pub const fn resolved_grouped_background_color(&self) -> Color {
        self.resolved_color(&self.grouped_background_color)
    }

    /// Resolves [`Self::selection_handle_color`].
    #[must_use]
    pub const fn resolved_selection_handle_color(&self) -> Color {
        self.resolved_color(&self.selection_handle_color)
    }
}

/// Background colour binding that follows a dynamic Cupertino colour.
#[derive(Component, Debug, Clone, Copy)]
pub struct CupertinoBgColor(pub CupertinoDynamicColor);

/// Text colour binding that follows a dynamic Cupertino colour.
#[derive(Component, Debug, Clone, Copy)]
pub struct CupertinoTextColor(pub CupertinoDynamicColor);

/// Border colour binding that follows a dynamic Cupertino colour.
#[derive(Component, Debug, Clone, Copy)]
pub struct CupertinoBorderColor(pub CupertinoDynamicColor);

/// Icon tint binding that follows a dynamic Cupertino colour.
///
/// Cupertino icons are text glyphs in `bevy_ui`, so the resolved colour is
/// written to [`TextColor`] on the same entity. When an entity carries both
/// this binding and a [`CupertinoTextColor`], the icon binding owns the
/// [`TextColor`] and the text binding is ignored.
#[derive(Component, Debug, Clone, Copy)]
pub struct CupertinoIconColor(pub CupertinoDynamicColor);

/// Converges the theme field and the resource onto one interface level.
///
/// Pure core of [`sync_cupertino_interface_level_system`], mirroring the
/// foundation's `sync_reduced_motion` pattern: `previous` is the
/// `(theme, resource)` pair after the last call (always converged), so
/// whichever side diverged from it since is the host's change and wins; when
/// both diverged, the theme wins, exactly as the reduced-motion bridge
/// documents.
fn converged_interface_level(
    theme_level: CupertinoUserInterfaceLevel,
    resource_level: CupertinoUserInterfaceLevel,
    previous: (CupertinoUserInterfaceLevel, CupertinoUserInterfaceLevel),
) -> CupertinoUserInterfaceLevel {
    if theme_level != previous.0 {
        theme_level
    } else if resource_level != previous.1 {
        resource_level
    } else {
        theme_level
    }
}

/// Keeps [`CupertinoInterfaceLevel`] and
/// [`CupertinoThemeData::interface_level`] bidirectionally in sync.
///
/// Whichever side changed since the previous frame wins and is propagated to
/// the other, so hosts may drive the global level from either entry point
/// (including toggling back to `Base`).
///
/// Only unequal values are ever written and the previous pair is updated to
/// the converged value, so the system's own writes are never mistaken for host
/// changes on the next frame — no ping-pong write loop.
///
/// If both sides change in the same frame to conflicting values, the theme
/// field wins, the reduced-motion bridge's documented tie-break. Registered
/// (chained before [`sync_cupertino_theme_colors_system`]) by
/// [`CupertinoThemePlugin`], so a resource change applies to colour bindings
/// on the next frame's update.
pub fn sync_cupertino_interface_level_system(
    mut theme: ResMut<CupertinoThemeData>,
    mut level: ResMut<CupertinoInterfaceLevel>,
    mut previous: Local<(CupertinoUserInterfaceLevel, CupertinoUserInterfaceLevel)>,
) {
    let converged = converged_interface_level(theme.interface_level, level.0, *previous);
    if theme.interface_level != converged {
        theme.interface_level = converged;
    }
    if level.0 != converged {
        level.0 = converged;
    }
    *previous = (converged, converged);
}

/// Nearest scoped axes at or above `entity`, if within reach.
///
/// One bounded walk of the `ChildOf` chain (self first, so a scoped root's own
/// bindings resolve under its scope, like a `CupertinoSheet` body) collecting
/// the nearest [`CupertinoInterfaceLevelScope`] level and the nearest
/// [`CupertinoThemeScope`] entity — whichever axes the caller asked for
/// (`want_level`/`want_theme`) — for at most
/// `bevy_ui_foundation::MAX_ANCESTOR_WALK` steps.
///
/// A corrupted hierarchy cycle therefore stops at the bound and falls back to
/// the global theme instead of looping.
///
/// The axes resolve independently, mirroring Flutter's separate
/// nearest-enclosing lookups for the level
/// (`cupertino/interface_level.dart:41-49`) and the theme
/// (`cupertino/theme.dart`); the returned theme entity lets the caller borrow
/// the snapshot without cloning it.
#[allow(
    clippy::too_many_arguments,
    reason = "one bounded ancestor walk: the hierarchy query plus both scope queries and the two axis requests share the walk"
)]
fn nearest_scopes_at(
    entity: Entity,
    parents: &Query<&ChildOf>,
    level_scopes: &Query<Ref<CupertinoInterfaceLevelScope>>,
    theme_scopes: &Query<Ref<CupertinoThemeScope>>,
    want_level: bool,
    want_theme: bool,
) -> (Option<CupertinoUserInterfaceLevel>, Option<Entity>) {
    let mut level = None;
    let mut theme_entity = None;
    for current in bevy_ui_foundation::self_and_ancestors(entity, parents) {
        if want_level
            && level.is_none()
            && let Ok(scope) = level_scopes.get(current)
        {
            level = Some(scope.0);
        }
        if want_theme && theme_entity.is_none() && theme_scopes.get(current).is_ok() {
            theme_entity = Some(current);
        }
        if (!want_level || level.is_some()) && (!want_theme || theme_entity.is_some()) {
            break;
        }
    }
    (level, theme_entity)
}

/// Resolves one binding against the global theme and any scopes in reach.
///
/// Only bindings whose quadrant actually varies along an axis a scope can
/// steer pay for the ancestor walk; a constant colour resolves identically
/// under every theme and level. The effective theme is the nearest theme
/// scope's snapshot when one is in reach, else the global theme; the level is
/// the nearest level scope's, else the effective theme's field.
///
/// A snapshot with `brightness: None` takes its brightness from the global
/// theme's live platform cache rather than the snapshot's frozen cache
/// (Flutter's `brightnessOf`, `cupertino/theme.dart:90-94`), so scoped subtrees
/// follow platform changes like unscoped ones (CUP-T01).
#[allow(
    clippy::too_many_arguments,
    reason = "one scoped resolution: the global theme plus both scope queries and the hierarchy share the bounded walk"
)]
fn resolve_binding_color(
    theme: &CupertinoThemeData,
    color: &CupertinoDynamicColor,
    entity: Entity,
    parents: &Query<&ChildOf>,
    level_scopes: &Query<Ref<CupertinoInterfaceLevelScope>>,
    theme_scopes: &Query<Ref<CupertinoThemeScope>>,
    has_level_scopes: bool,
    has_theme_scopes: bool,
) -> Color {
    let want_level = has_level_scopes && color.is_interface_elevation_dependent();
    let want_theme = has_theme_scopes && color.is_dynamic();
    if !want_level && !want_theme {
        return theme.resolved_color(color);
    }
    let (level, theme_entity) = nearest_scopes_at(
        entity,
        parents,
        level_scopes,
        theme_scopes,
        want_level,
        want_theme,
    );
    let scoped_theme = theme_entity.and_then(|scope_entity| theme_scopes.get(scope_entity).ok());
    let effective = scoped_theme.as_ref().map_or(theme, |scope| &scope.0);
    // Flutter `brightnessOf` (`cupertino/theme.dart:90-94`): the
    // nearest theme's pinned brightness wins; a `None` snapshot falls
    // back to the live platform brightness — here the global theme's
    // materialised cache, never the snapshot's frozen copy (CUP-T01).
    let brightness = scoped_theme.as_ref().map_or_else(
        || theme.resolved_brightness(),
        |scope| {
            scope
                .0
                .resolved_brightness_or_platform(theme.platform_brightness)
        },
    );
    color.resolve(
        brightness,
        effective.high_contrast,
        level.unwrap_or(effective.interface_level),
    )
}

/// Re-resolves every Cupertino colour binding.
///
/// The system runs whenever [`CupertinoThemeData`] changed and, in addition,
/// touches bindings that were just added or mutated. Existing target
/// components are rewritten in place only when the colour actually differs;
/// missing targets are inserted through `Commands::try_insert`, so an entity
/// may be spawned with just its binding and receive the `bevy_ui` colour on the
/// next frame. Idle frames stay write-free.
///
/// Resolution is scoped:
///
/// - Elevation-dependent bindings resolve their level against the nearest
///   [`CupertinoInterfaceLevelScope`] ancestor-or-self (bounded walk, theme
///   field as fallback, like Flutter's `maybeOf` in
///   `cupertino/colors.dart:1017-1019`).
/// - Dynamic bindings under a [`CupertinoThemeScope`] resolve
///   brightness/contrast against the nearest such scope's theme snapshot
///   instead of the global theme (same bounded walk; the snapshot's level is
///   the fallback when no interface-level scope is in reach). A snapshot with
///   `brightness: None` follows the global theme's live platform cache
///   (CUP-T01).
///
/// A scope of either kind added, mutated, removed, or reparented-over since the
/// previous frame makes the bindings it can affect due again the same way a
/// theme change does.
///
/// The ancestor walk runs only for bindings that are actually due *and* could
/// change under a scope (elevation-dependent for the level axis, dynamic for
/// the theme axis) *and* while at least one relevant scope exists.
///
/// Every other binding resolves directly from the theme, so deep hierarchies
/// with many inactive bindings cost no walks on idle frames, and with no scope
/// anywhere the walk never runs at all. Spawn-time values without a binding
/// component are never rewritten: the scope steers only these runtime bindings
/// (decision F-02).
#[allow(
    clippy::too_many_arguments,
    reason = "one gated pass: the binding queries plus the scope/hierarchy dirty-signal queries share the resolved-colour gating"
)]
pub fn sync_cupertino_theme_colors_system(
    theme: Res<CupertinoThemeData>,
    mut commands: Commands,
    mut backgrounds: Query<(Entity, Ref<CupertinoBgColor>, Option<&mut BackgroundColor>)>,
    mut borders: Query<(Entity, Ref<CupertinoBorderColor>, Option<&mut BorderColor>)>,
    mut texts: Query<
        (Entity, Ref<CupertinoTextColor>, Option<&mut TextColor>),
        Without<CupertinoIconColor>,
    >,
    mut icons: Query<
        (Entity, Ref<CupertinoIconColor>, Option<&mut TextColor>),
        With<CupertinoIconColor>,
    >,
    parents: Query<&ChildOf>,
    scopes: Query<Ref<CupertinoInterfaceLevelScope>>,
    mut removed_scopes: RemovedComponents<CupertinoInterfaceLevelScope>,
    theme_scopes: Query<Ref<CupertinoThemeScope>>,
    mut removed_theme_scopes: RemovedComponents<CupertinoThemeScope>,
    reparented: Query<(), Or<(Added<ChildOf>, Changed<ChildOf>)>>,
) {
    let theme_changed = theme.is_changed();
    let has_scopes = !scopes.is_empty();
    let has_theme_scopes = !theme_scopes.is_empty();
    // Removed scopes are drained unconditionally (and count even when
    // the removed scope was the last one, so its former descendants
    // fall back to the theme field instead of keeping a stale level —
    // or, for a theme scope, to the global theme resource).
    let level_scoped_dirty = removed_scopes.read().count() > 0
        || (has_scopes
            && (scopes.iter().any(|scope| scope.is_changed())
                || reparented.iter().next().is_some()));
    let theme_scoped_dirty = removed_theme_scopes.read().count() > 0
        || (has_theme_scopes
            && (theme_scopes.iter().any(|scope| scope.is_changed())
                || reparented.iter().next().is_some()));
    let resolve = |entity: Entity, color: &CupertinoDynamicColor| -> Color {
        resolve_binding_color(
            &theme,
            color,
            entity,
            &parents,
            &scopes,
            &theme_scopes,
            has_scopes,
            has_theme_scopes,
        )
    };
    // One gated loop for all four binding kinds (background, border,
    // text, icon): due = theme/scope dirty or the binding itself
    // changed; writes land only on divergence, missing targets are
    // inserted. The per-kind difference is only how the resolved
    // colour is compared/applied and constructed.
    macro_rules! sync_binding_loop {
        ($query:ident, $target:ty, $make:expr) => {{
            let make: fn(Color) -> $target = $make;
            for (entity, binding, target) in &mut $query {
                let binding_due = theme_changed
                    || binding.is_changed()
                    || (level_scoped_dirty && binding.0.is_interface_elevation_dependent())
                    || (theme_scoped_dirty && binding.0.is_dynamic());
                if !binding_due && target.is_some() {
                    continue;
                }
                let expected = resolve(entity, &binding.0);
                if let Some(mut target) = target {
                    // A `&mut target` borrow would already mark the
                    // component as changed.
                    target.set_if_neq(make(expected));
                } else {
                    commands.entity(entity).try_insert(make(expected));
                }
            }
        }};
    }
    sync_binding_loop!(backgrounds, BackgroundColor, BackgroundColor);
    sync_binding_loop!(borders, BorderColor, BorderColor::all);
    sync_binding_loop!(texts, TextColor, TextColor);
    sync_binding_loop!(icons, TextColor, TextColor);
}

pub use super::focus_halo::{
    CupertinoFocusHalo, CupertinoFocusHaloColor, CupertinoFocusHaloExactColor,
    CupertinoFocusHaloGeometry, CupertinoFocusHaloPolicy, CupertinoFocusPlugin,
    clear_cupertino_pointer_focus_system, cupertino_focus_halo_color,
    sync_cupertino_focus_halo_system,
};

/// Marker resource making [`CupertinoThemePlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoThemeRegistered;

/// Registers the Cupertino theme resource, semantic colour sync, and focus
/// halo.
///
/// The plugin is idempotent: adding it twice (for example through a gallery
/// and a test harness) does not duplicate systems. It also installs
/// [`CupertinoFocusPlugin`], which is idempotent for the same reason.
///
/// [`CupertinoInterfaceLevel`] is initialised (unless the host already
/// inserted one) and kept bidirectionally in sync with
/// [`CupertinoThemeData::interface_level`] by
/// [`sync_cupertino_interface_level_system`], chained ahead of the colour sync
/// so a change on either side applies to bindings on the next frame.
///
/// The chain also carries the primary-colour cascade and the
/// platform-brightness cache sync from [`super::theme_sync`] ahead of the
/// colour sync (interface level → primary cascade → platform cache → colour
/// sync), so a default theme follows the OS appearance (Flutter's
/// `brightnessOf`, `cupertino/theme.dart:90-94`) with no opt-in plugin.
///
/// The foundation's
/// [`OpacityPropagationSet`](bevy_ui_foundation::OpacityPropagationSet) is
/// also ordered after the colour sync, so opacity base capture observes
/// theme-resolved colours rather than spawn-time seeds.
#[derive(Default)]
pub struct CupertinoThemePlugin;

impl Plugin for CupertinoThemePlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<CupertinoThemeRegistered>() {
            return;
        }
        app.init_resource::<CupertinoThemeData>();
        if !app.world().contains_resource::<CupertinoInterfaceLevel>() {
            app.insert_resource(CupertinoInterfaceLevel(CupertinoUserInterfaceLevel::Base));
        }
        app.add_message::<WindowThemeChanged>()
            .add_systems(
                Update,
                (
                    sync_cupertino_interface_level_system,
                    sync_cupertino_primary_cascade_system,
                    sync_cupertino_brightness_from_window_system,
                    sync_cupertino_theme_colors_system,
                )
                    .chain(),
            )
        // Opacity propagation captures authored colours into its `Base*`
        // components on the first pass: ordering the foundation's
        // `OpacityPropagationSet` after the theme-colour sync makes that
        // capture (and every later re-dimming after a theme rewrite)
        // observe theme-resolved colours instead of spawn-time seeds, so
        // widgets may carry `UiOpacity` at rest (see `CupertinoButton`).
        .configure_sets(
            Update,
            bevy_ui_foundation::OpacityPropagationSet
                .after(sync_cupertino_theme_colors_system),
        )
        .add_plugins(CupertinoFocusPlugin)
        .init_resource::<CupertinoThemeRegistered>();
    }
}

/// Platform-appearance sync, primary-colour cascade, and the legacy
/// [`CupertinoAppearanceSyncPlugin`] shim live in [`super::theme_sync`];
/// they are re-exported here so the historical
/// `foundations::theme::…` paths keep resolving.
pub use super::theme_sync::{
    CupertinoAppearanceSyncPlugin, sync_cupertino_brightness_from_window_system,
    sync_cupertino_primary_cascade_system,
};

#[cfg(test)]
mod tests {
    use bevy::app::{App, Last};
    use bevy::color::Color;
    use bevy::ecs::change_detection::DetectChanges;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::query::Changed;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::{Query, Res, ResMut};
    use bevy::text::TextColor;
    use bevy::ui::{BackgroundColor, BorderColor};
    use bevy::window::{PrimaryWindow, Window, WindowTheme, WindowThemeChanged};

    use super::{
        CupertinoBgColor, CupertinoBorderColor, CupertinoIconColor, CupertinoIconThemeData,
        CupertinoTargetPlatform, CupertinoTextColor, CupertinoTextDirection, CupertinoTextScaler,
        CupertinoTextStyle, CupertinoTextThemeData, CupertinoThemeData, CupertinoThemePlugin,
    };
    use crate::foundations::colors::{
        CupertinoBrightness, CupertinoColors, CupertinoDynamicColor, CupertinoInterfaceLevel,
        CupertinoInterfaceLevelScope, CupertinoThemeScope, CupertinoUserInterfaceLevel,
    };

    /// Builds a dynamic colour whose eight quadrants are all distinguishable.
    fn quadrant_probe() -> CupertinoDynamicColor {
        let mut probe = CupertinoDynamicColor::new(Color::srgb_u8(0x01, 0x01, 0x01));
        probe.dark_color = Color::srgb_u8(0x02, 0x02, 0x02);
        probe.high_contrast_color = Color::srgb_u8(0x03, 0x03, 0x03);
        probe.dark_high_contrast_color = Color::srgb_u8(0x04, 0x04, 0x04);
        probe.elevated_color = Color::srgb_u8(0x05, 0x05, 0x05);
        probe.dark_elevated_color = Color::srgb_u8(0x06, 0x06, 0x06);
        probe.high_contrast_elevated_color = Color::srgb_u8(0x07, 0x07, 0x07);
        probe.dark_high_contrast_elevated_color = Color::srgb_u8(0x08, 0x08, 0x08);
        probe
    }

    fn background_of(app: &App, entity: Entity) -> Option<Color> {
        app.world()
            .entity(entity)
            .get::<BackgroundColor>()
            .map(|background| background.0)
    }

    /// Per-frame change counts recorded by [`count_changes_probe`].
    #[derive(Resource, Default)]
    struct ChangeCounts {
        frames: Vec<(bool, bool, usize, usize, usize)>,
    }

    /// Records, once per frame in `Last`, whether the theme/media
    /// resources changed and how many bound colour components changed.
    fn count_changes_probe(
        theme: Res<CupertinoThemeData>,
        media: Option<Res<bevy_ui_foundation::MediaQueryData>>,
        backgrounds: Query<(), Changed<BackgroundColor>>,
        texts: Query<(), Changed<TextColor>>,
        borders: Query<(), Changed<BorderColor>>,
        mut counts: ResMut<ChangeCounts>,
    ) {
        counts.frames.push((
            theme.is_changed(),
            media.as_ref().is_some_and(DetectChanges::is_changed),
            backgrounds.iter().count(),
            texts.iter().count(),
            borders.iter().count(),
        ));
    }

    fn install_change_probe(app: &mut App) {
        app.init_resource::<ChangeCounts>()
            .add_systems(Last, count_changes_probe);
    }

    fn clear_change_counts(app: &mut App) {
        app.world_mut()
            .resource_mut::<ChangeCounts>()
            .frames
            .clear();
    }

    fn change_frames(app: &App) -> Vec<(bool, bool, usize, usize, usize)> {
        app.world().resource::<ChangeCounts>().frames.clone()
    }

    #[test]
    fn default_theme_matches_the_apple_light_appearance() {
        let theme = CupertinoThemeData::default();
        // Flutter's nullable brightness defaults to `null` (follow the
        // platform); the headless platform cache is light.
        assert_eq!(theme.brightness_override(), None);
        assert_eq!(theme.resolved_brightness(), CupertinoBrightness::Light);
        assert!(!theme.high_contrast);
        assert!(matches!(
            theme.interface_level,
            CupertinoUserInterfaceLevel::Base
        ));
        assert!(!theme.reduced_motion);
        assert_eq!(theme.text_scale, 1.0);
        assert!(matches!(theme.direction, CupertinoTextDirection::Ltr));
        assert_eq!(theme.locale.as_str(), "en");

        assert_eq!(
            theme.resolved_scaffold_background_color(),
            Color::srgb_u8(0xFF, 0xFF, 0xFF)
        );
        assert_eq!(
            theme.resolved_bar_background_color(),
            Color::srgba_u8(0xF9, 0xF9, 0xF9, 0xF0)
        );
        assert_eq!(
            theme.resolved_grouped_background_color(),
            Color::srgb_u8(0xF2, 0xF2, 0xF7)
        );
    }

    #[test]
    fn platform_override_defaults_to_compile_target_and_round_trips() {
        let theme = CupertinoThemeData::default();
        assert_eq!(theme.platform, None);
        assert_eq!(
            theme.effective_target_platform(),
            CupertinoTargetPlatform::current()
        );
        let ios = theme.with_platform(CupertinoTargetPlatform::Ios);
        assert_eq!(ios.platform, Some(CupertinoTargetPlatform::Ios));
        assert_eq!(
            ios.effective_target_platform(),
            CupertinoTargetPlatform::Ios
        );
        let mut cleared = ios;
        cleared.set_platform(None);
        assert_eq!(cleared.platform, None);
        assert_eq!(
            cleared.effective_target_platform(),
            CupertinoTargetPlatform::current()
        );
        let spec = CupertinoThemeData::default()
            .with_platform(CupertinoTargetPlatform::MacOs)
            .no_default();
        assert_eq!(spec.platform, Some(CupertinoTargetPlatform::MacOs));
        assert_eq!(
            spec.materialize().platform,
            Some(CupertinoTargetPlatform::MacOs)
        );
    }

    #[test]
    fn builders_customise_a_sealed_theme_from_default() {
        // The sealed construction path the gallery migration uses:
        // `Default` plus `with_*` builders, no struct literal.
        let theme = CupertinoThemeData::default()
            .with_brightness(CupertinoBrightness::Dark)
            .with_high_contrast(true)
            .with_reduced_motion(true)
            .with_text_scale(1.5)
            .with_direction(CupertinoTextDirection::Rtl)
            .with_text_theme(
                CupertinoTextThemeData::default()
                    .with_tab_label(CupertinoTextStyle::new(11.0, 500, -0.24)),
            );
        assert_eq!(theme.brightness_override(), Some(CupertinoBrightness::Dark));
        assert_eq!(theme.resolved_brightness(), CupertinoBrightness::Dark);
        assert!(theme.high_contrast);
        assert!(theme.reduced_motion);
        assert_eq!(theme.text_scale, 1.5);
        assert!(matches!(theme.direction, CupertinoTextDirection::Rtl));
        assert_eq!(theme.text_theme.tab_label.font_size, 11.0);
        // Untouched fields keep their defaults.
        assert_eq!(theme.locale.as_str(), "en");
        assert_eq!(theme.text_theme.nav_title.font_size, 17.0);
    }

    #[test]
    fn with_icon_theme_replaces_the_carried_icon_theme() {
        // WP-5/C-07: the icon theme rides the theme resource like
        // `text_theme` (Flutter's implied `IconTheme`,
        // `cupertino/theme.dart:124-130`); the default carries the
        // empty theme so existing spawns are unchanged.
        assert_eq!(
            CupertinoThemeData::default().icon_theme,
            CupertinoIconThemeData::default()
        );
        let theme = CupertinoThemeData::default().with_icon_theme(
            CupertinoIconThemeData::default()
                .with_size(30.0)
                .with_apply_text_scaling(true),
        );
        assert_eq!(theme.icon_theme.size, Some(30.0));
        assert_eq!(theme.icon_theme.apply_text_scaling, Some(true));
        // Direct field assignment (the `ResMut` host pattern) reads
        // through the same carrier.
        let mut theme = theme;
        theme.icon_theme = CupertinoIconThemeData::default().with_opacity(0.5);
        assert_eq!(
            theme.icon_theme.resolved_opacity().to_bits(),
            0.5_f32.to_bits()
        );
    }

    #[test]
    #[allow(
        deprecated,
        reason = "pins the retained values of the deprecated legacy window constants"
    )]
    fn with_text_scale_sanitises_the_documented_table() {
        // Flutter `TextScaler.linear` asserts a finite, non-negative
        // factor (`painting/text_scaler.dart:23-24,127-130`) and knows
        // no global window: the foundation rule therefore degrades
        // only non-finite/negative input to the unscaled 1.0, passes
        // `0.0` through (zero-size text is legal), and never clamps.
        let cases = [
            (0.0, 0.0),
            (-1.0, 1.0),
            (f32::NAN, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NEG_INFINITY, 1.0),
            (0.1, 0.1),
            (5.0, 5.0),
            (1.5, 1.5),
            (0.5, 0.5),
            (3.0, 3.0),
        ];
        for (input, expected) in cases {
            let theme = CupertinoThemeData::default().with_text_scale(input);
            assert_eq!(
                theme.text_scale, expected,
                "with_text_scale({input}) must store {expected}"
            );
            assert_eq!(theme.effective_text_scale(), expected);
        }
        // The deprecated legacy constants stay readable at their
        // historical values, but nothing sanitises into them anymore.
        assert_eq!(
            CupertinoThemeData::MIN_TEXT_SCALE.to_bits(),
            0.5_f32.to_bits()
        );
        assert_eq!(
            CupertinoThemeData::MAX_TEXT_SCALE.to_bits(),
            3.0_f32.to_bits()
        );
    }

    #[test]
    fn scaled_helpers_repair_a_directly_assigned_scale() {
        // `text_scale` stays a public field for hosts that assign it
        // directly (as the gallery does); the central helpers are the
        // effective read, so they repair a bypassed setter the same way
        // `with_text_scale` would have.
        let mut theme = CupertinoThemeData::default().with_text_scale(2.0);
        assert_eq!(theme.effective_text_scale(), 2.0);
        theme.text_scale = f32::NAN;
        assert_eq!(theme.effective_text_scale(), 1.0);
        assert_eq!(theme.scaled_font_size(17.0), 17.0);
        assert_eq!(theme.scaled_style_size(&theme.text_theme.action), 17.0);

        theme.text_scale = -2.0;
        assert_eq!(theme.scaled_font_size(17.0), 17.0);

        // No global window anymore: oversized and tiny finite scales
        // multiply straight through (Flutter clamps only per subtree).
        theme.text_scale = 5.0;
        assert_eq!(theme.scaled_font_size(17.0), 85.0);

        theme.text_scale = 0.1;
        assert_eq!(theme.scaled_font_size(17.0), 1.7);

        theme.text_scale = 0.0;
        assert_eq!(theme.scaled_font_size(17.0), 0.0);

        // A valid scale multiplies straight through, and a non-finite
        // authored size never reaches a FontSize as NaN.
        let theme = CupertinoThemeData::default().with_text_scale(2.0);
        assert_eq!(theme.scaled_font_size(17.0), 34.0);
        assert_eq!(theme.scaled_font_size(f32::NAN), 0.0);
        assert_eq!(theme.scaled_font_size(-4.0), 0.0);
    }

    #[test]
    fn with_text_scaler_maps_onto_the_text_scale_field() {
        // The enum is a builder convenience over the kept `f32` field:
        // Linear/NoScaling replace it, Clamped narrows the current value.
        let theme = CupertinoThemeData::default()
            .with_text_scale(2.0)
            .with_text_scaler(CupertinoTextScaler::Clamped { min: 0.5, max: 1.5 });
        assert_eq!(theme.text_scale, 1.5);

        let theme = CupertinoThemeData::default()
            .with_text_scale(2.0)
            .with_text_scaler(CupertinoTextScaler::NoScaling);
        assert_eq!(theme.text_scale, 1.0);
        assert_eq!(theme.scaled_font_size(17.0), 17.0);

        let theme =
            CupertinoThemeData::default().with_text_scaler(CupertinoTextScaler::Linear(0.0));
        assert_eq!(theme.text_scale, 0.0);
    }

    #[test]
    fn text_theme_sizes_are_positive_and_follow_hig() {
        let text = CupertinoTextThemeData::default();
        for style in [
            &text.nav_title,
            &text.nav_large_title,
            &text.action,
            &text.action_small,
            &text.nav_action,
            &text.tab_label,
            &text.date_time_picker,
            &text.picker,
            &text.text,
        ] {
            assert!(style.font_size > 0.0);
            assert!(style.font_weight > 0);
        }
        assert!(text.nav_large_title.font_size > text.nav_title.font_size);
        assert!(text.tab_label.font_size < text.text.font_size);
        assert_eq!(text.nav_title.font_size, 17.0);
        assert_eq!(text.nav_title.font_weight, 600);
        assert_eq!(text.nav_large_title.font_size, 34.0);
    }

    #[test]
    fn primary_color_cascade_recolours_derived_action_styles() {
        // Flutter `cupertino/theme.dart:255-259` derives the text theme from
        // `primaryColor`, and `cupertino/text_theme.dart:196-228` +
        // `418-423` derive the action styles from that primary colour.
        let theme = CupertinoThemeData::default().with_primary_color(CupertinoColors::SYSTEM_RED);
        assert_eq!(theme.primary_color, CupertinoColors::SYSTEM_RED);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
        assert_eq!(
            theme.text_theme.nav_action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
        // Non-action styles keep their defaults.
        let default = CupertinoThemeData::default();
        assert_eq!(theme.text_theme.nav_title, default.text_theme.nav_title);
        assert_eq!(theme.text_theme.text, default.text_theme.text);

        // The cascade is repeatable: colours that followed the previous
        // primary follow the next one.
        let theme = theme.with_primary_color(CupertinoColors::SYSTEM_GREEN);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );
        assert_eq!(
            theme.text_theme.nav_action.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );

        // `default_with_primary` derives the same three colours directly.
        let text = CupertinoTextThemeData::default_with_primary(CupertinoColors::SYSTEM_RED);
        assert_eq!(text.action.color, Some(CupertinoColors::SYSTEM_RED));
        assert_eq!(text.action_small.color, Some(CupertinoColors::SYSTEM_RED));
        assert_eq!(text.nav_action.color, Some(CupertinoColors::SYSTEM_RED));
        assert_eq!(
            CupertinoTextThemeData::default(),
            CupertinoTextThemeData::default_with_primary(CupertinoColors::ACTIVE_BLUE)
        );
    }

    #[test]
    fn primary_color_cascade_preserves_customised_action_colours() {
        // WP-28-1/CUP-F04: provenance, not colour equality, decides.
        // An explicit action colour survives `with_primary_color`
        // untouched; a colourless derived style is filled from the
        // primary (Flutter derives only the unspecified styles,
        // `cupertino/text_theme.dart:196-228`).
        let theme = CupertinoThemeData::default()
            .with_text_theme(
                CupertinoTextThemeData::default_with_primary(CupertinoColors::ACTIVE_BLUE)
                    .with_action(
                        CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
                            .with_color(CupertinoColors::SYSTEM_GREEN),
                    )
                    .with_nav_action(CupertinoTextStyle::new(
                        17.0,
                        CupertinoTextStyle::WEIGHT_REGULAR,
                        -0.41,
                    )),
            )
            .with_primary_color(CupertinoColors::SYSTEM_RED);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );
        assert!(!theme.text_theme.action_color_is_derived());
        // Still derived from the old primary: follows the cascade.
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
        // Colourless installed style: derived, filled from the new
        // primary by the cascade (WP-28-1; previously left `None`).
        assert_eq!(
            theme.text_theme.nav_action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
        assert!(theme.text_theme.nav_action_color_is_derived());
        assert_eq!(
            theme.text_theme.stored_primary_color(),
            Some(CupertinoColors::SYSTEM_RED)
        );
    }

    #[test]
    fn primary_cascade_keeps_explicit_colour_equal_to_the_old_primary() {
        // CUP-F04 regression: the former equality heuristic dragged
        // an explicitly installed style whose colour coincided with
        // the old primary along with the cascade. Provenance must
        // keep it — Flutter re-derives only unspecified styles
        // (`cupertino/theme.dart:248-259`).
        let explicit_blue =
            CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
                .with_color(CupertinoColors::ACTIVE_BLUE);
        let theme = CupertinoThemeData::default()
            .with_text_theme(CupertinoTextThemeData::default().with_action(explicit_blue.clone()))
            .with_primary_color(CupertinoColors::SYSTEM_RED);
        assert_eq!(
            theme.text_theme.action, explicit_blue,
            "explicit style equal to the old primary is verbatim"
        );
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_RED),
            "the still-derived style follows"
        );
        assert_eq!(
            theme.text_theme.nav_action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );

        // The explicit-colour builder marks provenance the same way.
        let theme = CupertinoThemeData::default()
            .with_text_theme(
                CupertinoTextThemeData::default()
                    .with_action_small_color(CupertinoColors::ACTIVE_BLUE),
            )
            .with_primary_color(CupertinoColors::SYSTEM_RED);
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::ACTIVE_BLUE)
        );
        assert!(!theme.text_theme.action_small_color_is_derived());
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
    }

    #[test]
    fn colourless_action_style_derives_from_the_stored_primary() {
        // CUP-F04: installing a colourless action style fills its
        // colour from the text theme's stored primary immediately,
        // and later primary changes keep following it.
        let colourless = CupertinoTextStyle::new(19.0, CupertinoTextStyle::WEIGHT_MEDIUM, -0.2);
        let text_theme = CupertinoTextThemeData::default().with_action(colourless);
        assert_eq!(
            text_theme.action.color,
            Some(CupertinoColors::ACTIVE_BLUE),
            "filled from the stored primary at install time"
        );
        assert!(text_theme.action_color_is_derived());

        let theme = CupertinoThemeData::default()
            .with_text_theme(text_theme)
            .with_primary_color(CupertinoColors::SYSTEM_RED);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_RED),
            "the derived fill follows the cascade"
        );
        assert_eq!(theme.text_theme.action.font_size, 19.0);
    }

    #[test]
    fn dark_elevated_scaffold_and_grouped_backgrounds_match_flutter() {
        // Flutter `cupertino/theme.dart:31` defaults the scaffold to
        // `systemBackground`; `cupertino/colors.dart:510-520` resolves its
        // dark-elevated quadrant to 28, 28, 30 (36, 36, 38 high-contrast),
        // and `colors.dart:558-568` gives `systemGroupedBackground` the
        // same elevated values.
        let theme = CupertinoThemeData::default();
        assert_eq!(
            theme.scaffold_background_color,
            CupertinoColors::SYSTEM_BACKGROUND
        );
        assert_eq!(
            theme.grouped_background_color,
            CupertinoColors::SYSTEM_GROUPED_BACKGROUND
        );

        let dark_elevated = theme
            .clone()
            .with_brightness(CupertinoBrightness::Dark)
            .with_interface_level(CupertinoUserInterfaceLevel::Elevated);
        assert_eq!(
            dark_elevated.resolved_scaffold_background_color(),
            Color::srgb_u8(28, 28, 30)
        );
        assert_eq!(
            dark_elevated.resolved_grouped_background_color(),
            Color::srgb_u8(28, 28, 30)
        );

        let dark_hc_elevated = dark_elevated.with_high_contrast(true);
        assert_eq!(
            dark_hc_elevated.resolved_scaffold_background_color(),
            Color::srgb_u8(36, 36, 38)
        );
        assert_eq!(
            dark_hc_elevated.resolved_grouped_background_color(),
            Color::srgb_u8(36, 36, 38)
        );

        // Only the elevated quadrants changed: dark-base still resolves to
        // black for both backgrounds, exactly as before.
        let dark_base = theme.with_brightness(CupertinoBrightness::Dark);
        assert_eq!(
            dark_base.resolved_scaffold_background_color(),
            Color::srgb_u8(0, 0, 0)
        );
        assert_eq!(
            dark_base.resolved_grouped_background_color(),
            Color::srgb_u8(0, 0, 0)
        );
    }

    #[test]
    fn action_small_and_nav_action_defaults_match_flutter() {
        // Flutter `cupertino/text_theme.dart:49-56`: actionSmall is 15 pt
        // with -0.23 tracking in the primary colour. `text_theme.dart:422-423`
        // defines navAction as the action style (17 pt, -0.41 tracking).
        let text = CupertinoTextThemeData::default();
        assert_eq!(text.action_small.font_size, 15.0);
        assert_eq!(
            text.action_small.font_weight,
            CupertinoTextStyle::WEIGHT_REGULAR
        );
        assert_eq!(text.action_small.letter_spacing, -0.23);
        assert_eq!(text.action_small.color, Some(CupertinoColors::ACTIVE_BLUE));

        assert_eq!(text.nav_action.font_size, 17.0);
        assert_eq!(
            text.nav_action.font_weight,
            CupertinoTextStyle::WEIGHT_REGULAR
        );
        assert_eq!(text.nav_action.letter_spacing, -0.41);
        assert_eq!(text.nav_action.color, Some(CupertinoColors::ACTIVE_BLUE));
        assert_eq!(text.nav_action, text.action);

        // The `with_*` builders replace each style wholesale; a
        // colourless action style additionally derives its colour
        // from the stored primary (WP-28-1/CUP-F04).
        let custom_small = CupertinoTextStyle::new(14.0, 500, -0.2);
        let custom_nav = CupertinoTextStyle::new(16.0, 600, -0.3);
        let text = CupertinoTextThemeData::default()
            .with_action_small(custom_small.clone())
            .with_nav_action(custom_nav.clone());
        assert_eq!(
            text.action_small,
            custom_small.with_color(CupertinoColors::ACTIVE_BLUE)
        );
        assert_eq!(
            text.nav_action,
            custom_nav.with_color(CupertinoColors::ACTIVE_BLUE)
        );
    }

    #[test]
    fn text_style_default_and_weight_constants_match_flutter() {
        // Flutter `cupertino/text_theme.dart:19-26`: the default style is
        // 17 pt with -0.41 tracking. Weights follow the `w100`..`w900`
        // scale used throughout `text_theme.dart` (w500/w600/w700).
        let style = CupertinoTextStyle::default();
        assert_eq!(style.font_size, 17.0);
        assert_eq!(style.font_weight, CupertinoTextStyle::WEIGHT_REGULAR);
        assert_eq!(style.letter_spacing, -0.41);
        assert_eq!(style.color, None);

        assert_eq!(CupertinoTextStyle::WEIGHT_THIN, 100);
        assert_eq!(CupertinoTextStyle::WEIGHT_EXTRA_LIGHT, 200);
        assert_eq!(CupertinoTextStyle::WEIGHT_LIGHT, 300);
        assert_eq!(CupertinoTextStyle::WEIGHT_REGULAR, 400);
        assert_eq!(CupertinoTextStyle::WEIGHT_MEDIUM, 500);
        assert_eq!(CupertinoTextStyle::WEIGHT_SEMIBOLD, 600);
        assert_eq!(CupertinoTextStyle::WEIGHT_BOLD, 700);
        assert_eq!(CupertinoTextStyle::WEIGHT_EXTRA_BOLD, 800);
        assert_eq!(CupertinoTextStyle::WEIGHT_BLACK, 900);

        // Boundary weights are accepted by `new` (the debug assertion only
        // rejects weights outside 100..=900).
        assert_eq!(CupertinoTextStyle::new(17.0, 100, 0.0).font_weight, 100);
        assert_eq!(CupertinoTextStyle::new(17.0, 900, 0.0).font_weight, 900);
    }

    #[test]
    fn theme_types_implement_value_equality() {
        // Flutter `CupertinoThemeData`/`CupertinoTextThemeData` implement
        // value equality (`cupertino/theme.dart`, `text_theme.dart`); the
        // fluent `with_*` builders cover `copyWith`, so only `PartialEq`
        // is derived here.
        assert_eq!(CupertinoTextStyle::default(), CupertinoTextStyle::default());
        assert_eq!(
            CupertinoTextThemeData::default(),
            CupertinoTextThemeData::default()
        );
        assert_eq!(CupertinoThemeData::default(), CupertinoThemeData::default());

        assert_ne!(
            CupertinoTextStyle::default(),
            CupertinoTextStyle::new(17.0, 400, 0.0)
        );
        assert_ne!(
            CupertinoTextThemeData::default(),
            CupertinoTextThemeData::default_with_primary(CupertinoColors::SYSTEM_RED)
        );
        assert_ne!(
            CupertinoThemeData::default(),
            CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark)
        );
    }

    #[test]
    fn resolve_follows_the_active_quadrant() {
        let probe = quadrant_probe();
        let mut theme = CupertinoThemeData::default();

        // Light, standard contrast, base level.
        assert_eq!(theme.resolved_color(&probe), probe.color);

        // Light, standard contrast, elevated level.
        theme.interface_level = CupertinoUserInterfaceLevel::Elevated;
        assert_eq!(theme.resolved_color(&probe), probe.elevated_color);

        // Light, high contrast, elevated level.
        theme.high_contrast = true;
        assert_eq!(
            theme.resolved_color(&probe),
            probe.high_contrast_elevated_color
        );

        // Dark, high contrast, elevated level.
        theme = theme.with_brightness(CupertinoBrightness::Dark);
        assert_eq!(
            theme.resolved_color(&probe),
            probe.dark_high_contrast_elevated_color
        );

        // Dark, standard contrast, base level.
        theme.high_contrast = false;
        theme.interface_level = CupertinoUserInterfaceLevel::Base;
        assert_eq!(theme.resolved_color(&probe), probe.dark_color);

        // Dark, standard contrast, elevated level.
        theme.interface_level = CupertinoUserInterfaceLevel::Elevated;
        assert_eq!(theme.resolved_color(&probe), probe.dark_elevated_color);
    }

    #[test]
    fn sync_system_recolors_after_a_theme_change() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);

        let binding = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let entity = app
            .world_mut()
            .spawn((CupertinoBgColor(binding), BackgroundColor(Color::NONE)))
            .id();

        app.update();
        assert_eq!(background_of(&app, entity), Some(Color::WHITE));

        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .brightness = Some(CupertinoBrightness::Dark);
        app.update();
        assert_eq!(background_of(&app, entity), Some(Color::BLACK));
    }

    #[test]
    fn sync_system_inserts_missing_target_components() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);

        let entity = app
            .world_mut()
            .spawn(CupertinoBgColor(CupertinoDynamicColor::new(Color::WHITE)))
            .id();

        app.update();
        assert_eq!(background_of(&app, entity), Some(Color::WHITE));
    }

    #[test]
    fn theme_plugin_is_idempotent() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.add_plugins(CupertinoThemePlugin);
        app.add_plugins(super::CupertinoFocusPlugin);
        app.update();

        assert!(app.world().contains_resource::<CupertinoThemeData>());
        assert!(app.world().contains_resource::<CupertinoInterfaceLevel>());
    }

    #[test]
    fn selection_handle_color_defaults_to_system_blue() {
        // Flutter `cupertino/theme.dart:22-35`: the default theme's
        // `selectionHandleColor` is `CupertinoColors.systemBlue`
        // (field list `theme.dart:186`).
        let theme = CupertinoThemeData::default();
        assert_eq!(theme.selection_handle_color, CupertinoColors::SYSTEM_BLUE);
        assert_eq!(
            theme.resolved_selection_handle_color(),
            Color::srgb_u8(0, 122, 255)
        );
        let dark = theme
            .with_brightness(CupertinoBrightness::Dark)
            .with_selection_handle_color(CupertinoColors::SYSTEM_RED);
        assert_eq!(
            dark.resolved_selection_handle_color(),
            Color::srgb_u8(255, 69, 58)
        );
    }

    #[test]
    fn apply_theme_to_all_defaults_off_and_resolve_with_theme_falls_back() {
        // Flutter `cupertino/theme.dart:187`: `applyThemeToAll` is a
        // theme flag; the default preserves today's widget accents
        // (e.g. the switch track's systemGreen) exactly.
        let theme = CupertinoThemeData::default();
        assert!(!theme.apply_theme_to_all);
        assert!(
            theme
                .clone()
                .with_apply_theme_to_all(true)
                .apply_theme_to_all
        );

        // `resolve_with_theme(None)` falls back to the base (light,
        // normal-contrast, base) quadrant; `Some(theme)` resolves the
        // theme's active quadrant.
        let blue = CupertinoColors::SYSTEM_BLUE;
        assert_eq!(blue.resolve_with_theme(None), Color::srgb_u8(0, 122, 255));
        let dark = CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark);
        assert_eq!(
            blue.resolve_with_theme(Some(&dark)),
            Color::srgb_u8(10, 132, 255)
        );
        assert_eq!(blue.resolve_with_theme(Some(&theme)), blue.color);
    }

    /// Dark-mode app whose global theme stays at base level.
    fn dark_base_theme_app() -> App {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .brightness = Some(CupertinoBrightness::Dark);
        app
    }

    #[test]
    fn elevated_scope_resolves_dark_elevated_background_despite_base_theme() {
        // Flutter wraps sheets/dialogs in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/sheet.dart:744-745`,
        // `cupertino/dialog.dart:434-435`) and `systemBackground`'s
        // dark-elevated quadrant is 28, 28, 30
        // (`cupertino/colors.dart:510-520`) — here the global theme
        // stays at dark *base* (black), so only the scope may lift the
        // binding to 28, 28, 30.
        let mut app = dark_base_theme_app();
        let world = app.world_mut();
        let scope_root = world.spawn(CupertinoInterfaceLevelScope::elevated()).id();
        let middle = world.spawn(ChildOf(scope_root)).id();
        let elevated_binding = world
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(Color::BLACK),
                ChildOf(middle),
            ))
            .id();
        // A scoped root's own binding (the sheet-body shape) also
        // resolves at its level.
        let self_scoped = world
            .spawn((
                CupertinoInterfaceLevelScope::elevated(),
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(Color::BLACK),
            ))
            .id();
        // A nearer base scope inside the elevated one wins.
        let base_scope = world
            .spawn((
                CupertinoInterfaceLevelScope::new(CupertinoUserInterfaceLevel::Base),
                ChildOf(scope_root),
            ))
            .id();
        let base_binding = world
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(Color::WHITE),
                ChildOf(base_scope),
            ))
            .id();
        let outside = world
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(Color::WHITE),
            ))
            .id();

        app.update();

        assert_eq!(
            background_of(&app, elevated_binding),
            Some(Color::srgb_u8(28, 28, 30))
        );
        assert_eq!(
            background_of(&app, self_scoped),
            Some(Color::srgb_u8(28, 28, 30))
        );
        assert_eq!(
            background_of(&app, base_binding),
            Some(Color::srgb_u8(0, 0, 0))
        );
        assert_eq!(background_of(&app, outside), Some(Color::srgb_u8(0, 0, 0)));
    }

    #[test]
    fn scope_added_changed_and_removed_reresolve_descendant_bindings() {
        // Scope edits alone (no theme or binding change) must re-due
        // elevation-dependent descendant bindings.
        let mut app = dark_base_theme_app();
        let parent = app.world_mut().spawn(()).id();
        let binding = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(Color::BLACK),
                ChildOf(parent),
            ))
            .id();
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::srgb_u8(0, 0, 0)));

        app.world_mut()
            .entity_mut(parent)
            .insert(CupertinoInterfaceLevelScope::elevated());
        app.update();
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(28, 28, 30))
        );

        if let Some(mut scope) = app
            .world_mut()
            .get_mut::<CupertinoInterfaceLevelScope>(parent)
        {
            scope.0 = CupertinoUserInterfaceLevel::Base;
        }
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::srgb_u8(0, 0, 0)));

        if let Some(mut scope) = app
            .world_mut()
            .get_mut::<CupertinoInterfaceLevelScope>(parent)
        {
            scope.0 = CupertinoUserInterfaceLevel::Elevated;
        }
        app.update();
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(28, 28, 30))
        );

        app.world_mut()
            .entity_mut(parent)
            .remove::<CupertinoInterfaceLevelScope>();
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::srgb_u8(0, 0, 0)));
    }

    #[test]
    fn interface_level_resource_and_theme_field_sync_bidirectionally() {
        // Both host entry points converge: the resource (previously
        // unread by resolution) and the theme field, whichever changed
        // since the previous frame, apply on the next update.
        let mut app = dark_base_theme_app();
        let binding = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(Color::WHITE),
            ))
            .id();
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::srgb_u8(0, 0, 0)));

        // Resource -> theme field: dark-base black becomes the
        // dark-elevated 28, 28, 30 (`cupertino/colors.dart:510-520`).
        app.world_mut().resource_mut::<CupertinoInterfaceLevel>().0 =
            CupertinoUserInterfaceLevel::Elevated;
        app.update();
        assert_eq!(
            app.world().resource::<CupertinoThemeData>().interface_level,
            CupertinoUserInterfaceLevel::Elevated
        );
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(28, 28, 30))
        );

        // Theme field -> resource.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .interface_level = CupertinoUserInterfaceLevel::Base;
        app.update();
        assert_eq!(
            app.world().resource::<CupertinoInterfaceLevel>().0,
            CupertinoUserInterfaceLevel::Base
        );
        assert_eq!(background_of(&app, binding), Some(Color::srgb_u8(0, 0, 0)));

        // Both sides change to conflicting values in one frame: the
        // theme field wins, mirroring the reduced-motion bridge.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .interface_level = CupertinoUserInterfaceLevel::Elevated;
        app.world_mut().resource_mut::<CupertinoInterfaceLevel>().0 =
            CupertinoUserInterfaceLevel::Base;
        app.update();
        assert_eq!(
            app.world().resource::<CupertinoInterfaceLevel>().0,
            CupertinoUserInterfaceLevel::Elevated
        );
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(28, 28, 30))
        );
    }

    #[test]
    fn interface_level_sync_converges_without_a_write_loop() {
        // After convergence, idle frames must not write either side:
        // both resources keep their last-changed tick across updates.
        use bevy::ecs::change_detection::DetectChanges;

        let mut app = dark_base_theme_app();
        app.world_mut().resource_mut::<CupertinoInterfaceLevel>().0 =
            CupertinoUserInterfaceLevel::Elevated;
        app.update();

        let theme_tick = app
            .world_mut()
            .resource_mut::<CupertinoThemeData>()
            .last_changed();
        let level_tick = app
            .world_mut()
            .resource_mut::<CupertinoInterfaceLevel>()
            .last_changed();
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(
            app.world().resource::<CupertinoThemeData>().interface_level,
            CupertinoUserInterfaceLevel::Elevated
        );
        assert_eq!(
            app.world().resource::<CupertinoInterfaceLevel>().0,
            CupertinoUserInterfaceLevel::Elevated
        );
        assert_eq!(
            theme_tick,
            app.world_mut()
                .resource_mut::<CupertinoThemeData>()
                .last_changed()
        );
        assert_eq!(
            level_tick,
            app.world_mut()
                .resource_mut::<CupertinoInterfaceLevel>()
                .last_changed()
        );
    }

    #[test]
    fn deep_hierarchy_scope_walk_is_bounded_and_inactive_bindings_stay_put() {
        // Performance sanity: a deep chain under one elevated scope
        // resolves its many bindings through the bounded walk; a
        // binding deeper than `MAX_ANCESTOR_WALK` falls back to the
        // theme field; idle frames afterwards leave every binding
        // untouched (no walk on inactive bindings).
        let mut app = dark_base_theme_app();
        let scope_root = app
            .world_mut()
            .spawn(CupertinoInterfaceLevelScope::elevated())
            .id();
        let mut parent = scope_root;
        for _ in 0..96 {
            parent = app.world_mut().spawn(ChildOf(parent)).id();
        }
        let mut deep_bindings = Vec::new();
        for _ in 0..32 {
            deep_bindings.push(
                app.world_mut()
                    .spawn((
                        CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                        BackgroundColor(Color::BLACK),
                        ChildOf(parent),
                    ))
                    .id(),
            );
        }
        // Elevation-invariant colour: resolves straight from the theme
        // (dark system blue, `cupertino/colors.dart`).
        let invariant = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BLUE),
                BackgroundColor(Color::BLACK),
                ChildOf(parent),
            ))
            .id();

        let mut beyond_parent = scope_root;
        for _ in 0..(bevy_ui_foundation::MAX_ANCESTOR_WALK + 16) {
            beyond_parent = app.world_mut().spawn(ChildOf(beyond_parent)).id();
        }
        let beyond_bound = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(Color::WHITE),
                ChildOf(beyond_parent),
            ))
            .id();

        app.update();
        for binding in &deep_bindings {
            assert_eq!(
                background_of(&app, *binding),
                Some(Color::srgb_u8(28, 28, 30))
            );
        }
        assert_eq!(
            background_of(&app, invariant),
            Some(Color::srgb_u8(10, 132, 255))
        );
        assert_eq!(
            background_of(&app, beyond_bound),
            Some(Color::srgb_u8(0, 0, 0))
        );

        // Idle frames: nothing is due, so bindings stay exactly put.
        for _ in 0..3 {
            app.update();
        }
        for binding in &deep_bindings {
            assert_eq!(
                background_of(&app, *binding),
                Some(Color::srgb_u8(28, 28, 30))
            );
        }
        assert_eq!(
            background_of(&app, beyond_bound),
            Some(Color::srgb_u8(0, 0, 0))
        );
    }

    #[test]
    fn theme_scope_resolves_dark_subtree_against_light_global_theme() {
        // WP-7 Phase 7b (decision F-02): a dark `CupertinoThemeScope`
        // subtree inside a light global theme resolves its runtime
        // colour bindings dark, bindings outside keep the global
        // colours, a nearer scope wins over an outer one, and values
        // authored at spawn without a binding stay untouched.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let probe = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let authored = Color::srgb_u8(0x12, 0x34, 0x56);
        let dark = CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark);
        let world = app.world_mut();
        let scope_root = world.spawn(CupertinoThemeScope::new(dark.clone())).id();
        let middle = world.spawn(ChildOf(scope_root)).id();
        let inside = world
            .spawn((
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
                ChildOf(middle),
            ))
            .id();
        // A scoped root's own binding resolves under its own scope.
        let self_scoped = world
            .spawn((
                CupertinoThemeScope::new(dark),
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
            ))
            .id();
        // A nearer light scope inside the dark one wins.
        let nested_scope = world
            .spawn((
                CupertinoThemeScope::new(CupertinoThemeData::default()),
                ChildOf(scope_root),
            ))
            .id();
        let nested = world
            .spawn((
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
                ChildOf(nested_scope),
            ))
            .id();
        let outside = world
            .spawn((CupertinoBgColor(probe), BackgroundColor(sentinel)))
            .id();
        let text_inside = world
            .spawn((
                CupertinoTextColor(probe),
                TextColor(sentinel),
                ChildOf(scope_root),
            ))
            .id();
        // No binding component: authored at spawn, so the scope must
        // leave this value exactly as it was (no spawn-time semantics).
        let spawn_time_authored = world
            .spawn((BackgroundColor(authored), ChildOf(scope_root)))
            .id();

        app.update();

        assert_eq!(background_of(&app, inside), Some(Color::BLACK));
        assert_eq!(background_of(&app, self_scoped), Some(Color::BLACK));
        assert_eq!(background_of(&app, nested), Some(Color::WHITE));
        assert_eq!(background_of(&app, outside), Some(Color::WHITE));
        assert_eq!(
            app.world().get::<TextColor>(text_inside).map(|text| text.0),
            Some(Color::BLACK)
        );
        assert_eq!(background_of(&app, spawn_time_authored), Some(authored));
        // The scope never writes back into the global theme resource.
        let global = app.world().resource::<CupertinoThemeData>();
        assert_eq!(global.brightness_override(), None);
        assert_eq!(global.resolved_brightness(), CupertinoBrightness::Light);
    }

    #[test]
    fn theme_scope_added_changed_and_removed_reresolve_descendant_bindings() {
        // Scope edits alone (no theme or binding change) must re-due
        // dynamic descendant bindings, and removal reverts to the
        // global theme.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let probe = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let parent = app.world_mut().spawn(()).id();
        let binding = app
            .world_mut()
            .spawn((
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
                ChildOf(parent),
            ))
            .id();
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::WHITE));

        app.world_mut()
            .entity_mut(parent)
            .insert(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark),
            ));
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::BLACK));

        if let Some(mut scope) = app.world_mut().get_mut::<CupertinoThemeScope>(parent) {
            scope.0 = CupertinoThemeData::default();
        }
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::WHITE));

        if let Some(mut scope) = app.world_mut().get_mut::<CupertinoThemeScope>(parent) {
            scope.0.brightness = Some(CupertinoBrightness::Dark);
        }
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::BLACK));

        app.world_mut()
            .entity_mut(parent)
            .remove::<CupertinoThemeScope>();
        app.update();
        assert_eq!(background_of(&app, binding), Some(Color::WHITE));
    }

    #[test]
    fn theme_scope_with_none_brightness_follows_the_live_platform_cache() {
        // CUP-T01: Flutter `brightnessOf` returns the nearest theme's
        // `brightness ?? MediaQuery.platformBrightnessOf(context)`
        // (`cupertino/theme.dart:90-94`), so a scope snapshot with
        // `brightness: None` must follow the *live* platform
        // appearance — not the platform cache frozen into the
        // snapshot when it was cloned (a default clone freezes
        // Light forever).
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    window_theme: Some(WindowTheme::Dark),
                    ..Window::default()
                },
                PrimaryWindow,
            ))
            .id();
        let probe = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let world = app.world_mut();
        let none_scope = world
            .spawn(CupertinoThemeScope::new(CupertinoThemeData::default()))
            .id();
        let inside_none = world
            .spawn((
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
                ChildOf(none_scope),
            ))
            .id();
        let pinned_scope = world
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_brightness(CupertinoBrightness::Light),
            ))
            .id();
        let inside_pinned = world
            .spawn((
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
                ChildOf(pinned_scope),
            ))
            .id();
        let outside = world
            .spawn((CupertinoBgColor(probe), BackgroundColor(sentinel)))
            .id();

        app.update();
        assert_eq!(
            background_of(&app, inside_none),
            Some(Color::BLACK),
            "a `None` snapshot follows the live dark platform cache"
        );
        assert_eq!(
            background_of(&app, inside_pinned),
            Some(Color::WHITE),
            "a pinned snapshot ignores the platform appearance"
        );
        assert_eq!(background_of(&app, outside), Some(Color::BLACK));

        // A simulated platform change reaches the `None` scope on
        // the next frame, with no scope or theme edit at all.
        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: WindowTheme::Light,
        });
        app.update();
        assert_eq!(
            background_of(&app, inside_none),
            Some(Color::WHITE),
            "the `None` snapshot follows the platform back to light"
        );
        assert_eq!(background_of(&app, inside_pinned), Some(Color::WHITE));
        assert_eq!(background_of(&app, outside), Some(Color::WHITE));

        // The fallback is the platform cache itself, not the global
        // theme's pin: pinning the global theme Light while the
        // platform is Dark keeps unscoped bindings Light but the
        // `None` scope still resolves Dark (`brightness ??
        // platformBrightnessOf`, `cupertino/theme.dart:90-94`).
        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: WindowTheme::Dark,
        });
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .brightness = Some(CupertinoBrightness::Light);
        app.update();
        assert_eq!(
            background_of(&app, inside_none),
            Some(Color::BLACK),
            "scoped `None` tracks the platform cache, not the global pin"
        );
        assert_eq!(
            background_of(&app, outside),
            Some(Color::WHITE),
            "the global pin still owns unscoped bindings"
        );
        assert_eq!(background_of(&app, inside_pinned), Some(Color::WHITE));
    }

    #[test]
    fn theme_scope_with_none_brightness_follows_the_media_seeded_cache() {
        // CUP-T01, headless source: without a window the platform
        // cache is seeded from the foundation `MediaQueryData`
        // brightness (`widgets/media_query.dart:223` default light;
        // the host feeds the OS value there — see
        // `foundations::theme_sync`), and a `None` scope follows
        // that cache exactly like the window-driven one.
        use bevy_ui_foundation::{MediaQueryData, PlatformBrightness};

        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.insert_resource(
            MediaQueryData::default().with_platform_brightness(PlatformBrightness::Dark),
        );
        let probe = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let world = app.world_mut();
        let none_scope = world
            .spawn(CupertinoThemeScope::new(CupertinoThemeData::default()))
            .id();
        let inside_none = world
            .spawn((
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
                ChildOf(none_scope),
            ))
            .id();

        app.update();
        assert_eq!(
            background_of(&app, inside_none),
            Some(Color::BLACK),
            "the `None` snapshot follows the media-seeded dark cache"
        );

        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .platform_brightness = PlatformBrightness::Light;
        app.update();
        assert_eq!(
            background_of(&app, inside_none),
            Some(Color::WHITE),
            "and follows it back when the seed flips"
        );
    }

    #[test]
    fn theme_scope_composes_with_interface_level_scope() {
        // The axes resolve independently like Flutter's inherited
        // lookups: the theme scope supplies brightness/contrast, a
        // nearer interface-level scope still wins the elevation
        // quadrant, and with no level scope in reach the snapshot's
        // own `interface_level` is the level fallback.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let world = app.world_mut();
        let dark_scope = world
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark),
            ))
            .id();
        let direct = world
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(sentinel),
                ChildOf(dark_scope),
            ))
            .id();
        let elevated_scope = world
            .spawn((
                CupertinoInterfaceLevelScope::elevated(),
                ChildOf(dark_scope),
            ))
            .id();
        let elevated = world
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(sentinel),
                ChildOf(elevated_scope),
            ))
            .id();
        let elevated_theme_scope = world
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default()
                    .with_brightness(CupertinoBrightness::Dark)
                    .with_interface_level(CupertinoUserInterfaceLevel::Elevated),
            ))
            .id();
        let snapshot_elevated = world
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(sentinel),
                ChildOf(elevated_theme_scope),
            ))
            .id();
        let outside = world
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(sentinel),
            ))
            .id();

        app.update();

        // Dark base: `systemBackground`'s dark quadrant is black.
        assert_eq!(background_of(&app, direct), Some(Color::srgb_u8(0, 0, 0)));
        // Dark elevated via the nearer level scope: 28, 28, 30.
        assert_eq!(
            background_of(&app, elevated),
            Some(Color::srgb_u8(28, 28, 30))
        );
        // Dark elevated via the snapshot's own level field.
        assert_eq!(
            background_of(&app, snapshot_elevated),
            Some(Color::srgb_u8(28, 28, 30))
        );
        // Light base outside every scope.
        assert_eq!(
            background_of(&app, outside),
            Some(Color::srgb_u8(0xFF, 0xFF, 0xFF))
        );
    }

    #[test]
    fn theme_scope_walk_is_bounded_and_inactive_bindings_stay_put() {
        // Performance sanity mirroring the 7a level-scope test: a deep
        // chain under one dark theme scope resolves its many bindings
        // through the bounded walk; a binding deeper than
        // `MAX_ANCESTOR_WALK` falls back to the global theme; idle
        // frames afterwards leave every binding untouched (no walk on
        // inactive bindings).
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let probe = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let constant = Color::srgb_u8(0x12, 0x34, 0x56);
        let scope_root = app
            .world_mut()
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark),
            ))
            .id();
        let mut parent = scope_root;
        for _ in 0..96 {
            parent = app.world_mut().spawn(ChildOf(parent)).id();
        }
        let mut deep_bindings = Vec::new();
        for _ in 0..32 {
            deep_bindings.push(
                app.world_mut()
                    .spawn((
                        CupertinoBgColor(probe),
                        BackgroundColor(sentinel),
                        ChildOf(parent),
                    ))
                    .id(),
            );
        }
        // Theme-invariant colour: resolves straight from the theme.
        let invariant = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoDynamicColor::new(constant)),
                BackgroundColor(sentinel),
                ChildOf(parent),
            ))
            .id();

        let mut beyond_parent = scope_root;
        for _ in 0..(bevy_ui_foundation::MAX_ANCESTOR_WALK + 16) {
            beyond_parent = app.world_mut().spawn(ChildOf(beyond_parent)).id();
        }
        let beyond_bound = app
            .world_mut()
            .spawn((
                CupertinoBgColor(probe),
                BackgroundColor(sentinel),
                ChildOf(beyond_parent),
            ))
            .id();

        app.update();
        for binding in &deep_bindings {
            assert_eq!(background_of(&app, *binding), Some(Color::BLACK));
        }
        assert_eq!(background_of(&app, invariant), Some(constant));
        assert_eq!(background_of(&app, beyond_bound), Some(Color::WHITE));

        // Idle frames: nothing is due, so bindings stay exactly put.
        for _ in 0..3 {
            app.update();
        }
        for binding in &deep_bindings {
            assert_eq!(background_of(&app, *binding), Some(Color::BLACK));
        }
        assert_eq!(background_of(&app, beyond_bound), Some(Color::WHITE));
    }

    /// Issue #55: on idle frames after settling, neither the theme
    /// resource nor any bound colour component may be marked changed.
    /// The app mirrors the gallery composition (`CupertinoPlugin`
    /// registers the reduced-motion bridge next to the theme plugin),
    /// so an unconditional mutable borrow in that bridge — or in the
    /// colour sync's apply path — shows up here as a nonzero count.
    #[test]
    fn idle_frames_do_not_mark_theme_or_bound_colours_changed() {
        let mut app = App::new();
        app.add_plugins((CupertinoThemePlugin, crate::CupertinoMotionSyncPlugin));
        app.init_resource::<bevy_ui_foundation::UiMotionConfig>()
            .insert_resource(bevy_ui_foundation::MediaQueryData::default());
        install_change_probe(&mut app);

        let probe = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let constant = Color::srgb_u8(0x12, 0x34, 0x56);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let world = app.world_mut();
        world.spawn((CupertinoBgColor(probe), BackgroundColor(sentinel)));
        world.spawn((
            CupertinoBgColor(CupertinoDynamicColor::new(constant)),
            BackgroundColor(constant),
        ));
        // Binding without a target: inserted on the first pass, then idle.
        world.spawn(CupertinoBgColor(probe));
        world.spawn((CupertinoTextColor(probe), TextColor(sentinel)));
        world.spawn((CupertinoBorderColor(probe), BorderColor::all(sentinel)));
        world.spawn((CupertinoIconColor(probe), TextColor(sentinel)));
        let scope_root = world
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark),
            ))
            .id();
        world.spawn((
            CupertinoBgColor(probe),
            BackgroundColor(sentinel),
            ChildOf(scope_root),
        ));

        // Settle: first-pass resolution/insertion/convergence writes.
        for _ in 0..5 {
            app.update();
        }
        clear_change_counts(&mut app);
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(
            change_frames(&app),
            vec![(false, false, 0, 0, 0); 5],
            "idle frames must not mark the theme, media query, or any \
             bound BackgroundColor/TextColor/BorderColor as changed"
        );
    }

    /// Issue #55, real-change arrival: a theme or binding change marks
    /// only the colours whose resolved value actually differs, in the
    /// same frame — a binding edit that resolves to the same colour
    /// marks nothing, and the following dark switch lands at once.
    #[test]
    fn theme_and_binding_changes_mark_only_actually_changed_colours() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        install_change_probe(&mut app);

        let probe = CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);
        let constant = Color::srgb_u8(0x12, 0x34, 0x56);
        let sentinel = Color::srgb_u8(0xAB, 0xCD, 0xEF);
        let dynamic_bg = app
            .world_mut()
            .spawn((CupertinoBgColor(probe), BackgroundColor(sentinel)))
            .id();
        let constant_bg = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoDynamicColor::new(constant)),
                BackgroundColor(sentinel),
            ))
            .id();
        let dynamic_text = app
            .world_mut()
            .spawn((CupertinoTextColor(probe), TextColor(sentinel)))
            .id();
        let constant_text = app
            .world_mut()
            .spawn((
                CupertinoTextColor(CupertinoDynamicColor::new(constant)),
                TextColor(sentinel),
            ))
            .id();

        for _ in 0..3 {
            app.update();
        }
        assert_eq!(background_of(&app, dynamic_bg), Some(Color::WHITE));
        assert_eq!(background_of(&app, constant_bg), Some(constant));

        // Binding edit that resolves identically under light: no writes.
        let new_dark = Color::srgb_u8(0x01, 0x02, 0x03);
        if let Some(mut binding) = app.world_mut().get_mut::<CupertinoBgColor>(dynamic_bg) {
            binding.0.dark_color = new_dark;
        }
        clear_change_counts(&mut app);
        app.update();
        let frames = change_frames(&app);
        assert_eq!(frames.len(), 1);
        assert_eq!(
            frames[0].2, 0,
            "a binding edit resolving to the same colour must not mark \
             BackgroundColor changed"
        );
        assert_eq!(background_of(&app, dynamic_bg), Some(Color::WHITE));

        // Theme switch to dark: exactly the dynamic colours change,
        // in this same frame; constant colours are untouched.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .brightness = Some(CupertinoBrightness::Dark);
        clear_change_counts(&mut app);
        app.update();
        let frames = change_frames(&app);
        assert_eq!(frames.len(), 1);
        assert_eq!(
            frames[0].2, 1,
            "only the dynamic BackgroundColor may change on the theme switch"
        );
        assert_eq!(
            frames[0].3, 1,
            "only the dynamic TextColor may change on the theme switch"
        );
        assert_eq!(background_of(&app, dynamic_bg), Some(new_dark));
        assert_eq!(background_of(&app, constant_bg), Some(constant));
        assert_eq!(
            app.world()
                .entity(dynamic_text)
                .get::<TextColor>()
                .map(|c| c.0),
            Some(Color::BLACK)
        );
        assert_eq!(
            app.world()
                .entity(constant_text)
                .get::<TextColor>()
                .map(|c| c.0),
            Some(constant)
        );

        // Back to idle: the next frame is write-free again.
        clear_change_counts(&mut app);
        app.update();
        assert_eq!(change_frames(&app), vec![(false, false, 0, 0, 0)]);
    }
}
