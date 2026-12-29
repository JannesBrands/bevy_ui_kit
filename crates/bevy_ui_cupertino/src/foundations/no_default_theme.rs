//! The unspecified-fields theme specification (`NoDefault`, CUP-F04).
//!
//! Mirrors Flutter's `NoDefaultCupertinoThemeData`
//! (`cupertino/theme.dart:424-437`): every field is nullable, so
//! "unspecified" stays distinguishable from "explicitly the
//! default" — the distinction the materialised
//! [`CupertinoThemeData`] cannot keep for its scalar fields.
//! [`NoDefaultCupertinoThemeData::materialize`] fills each
//! unspecified field from the Cupertino defaults, deriving the
//! text theme from the effective primary colour when no text theme
//! was specified (`cupertino/theme.dart:255-259`); an explicitly
//! specified text theme is kept verbatim (its own derived action
//! colours included), exactly like Flutter's `textTheme` getter.
//!
//! [`CupertinoThemeData::no_default`] is the inverse reading: it
//! collapses every field that still equals its default to `None`
//! (the brightness override, already optional, is carried as-is).
//! A field explicitly set *to* its default therefore round-trips
//! through `None` and materialises back to that same default —
//! value-equal, specification-equal only when the field differed.
//! `grouped_background_color` is a Bevy-side extension with no
//! Flutter `NoDefault` counterpart; it round-trips the same way.

use super::colors::{CupertinoBrightness, CupertinoColors, CupertinoDynamicColor};
use super::text_theme::CupertinoTextThemeData;
use super::theme::{CupertinoTargetPlatform, CupertinoThemeData};

/// Theme specification with every field optional (Flutter's
/// `NoDefaultCupertinoThemeData`, `cupertino/theme.dart:424-437`).
///
/// Build by customising [`Self::default()`] (all `None`) through
/// the `with_*` builders, then [`Self::materialize`] it into the
/// runtime [`CupertinoThemeData`]. Fields stay public for reading.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NoDefaultCupertinoThemeData {
    /// Brightness override; `None` follows the platform appearance
    /// (Flutter `brightness`, `cupertino/theme.dart:441`).
    pub brightness: Option<CupertinoBrightness>,
    /// Target-platform override; `None` uses the compile target
    /// (the kit's stand-in for Flutter's `defaultTargetPlatform`).
    pub platform: Option<CupertinoTargetPlatform>,
    /// Primary accent colour; `None` defaults to
    /// `CupertinoColors::ACTIVE_BLUE` and derives the action text
    /// styles when no text theme is specified either.
    pub primary_color: Option<CupertinoDynamicColor>,
    /// Colour on top of the primary; `None` defaults to white.
    pub primary_contrasting_color: Option<CupertinoDynamicColor>,
    /// Text theme; `None` derives every style from the effective
    /// primary (Flutter `textTheme`, `cupertino/theme.dart:490-491`).
    pub text_theme: Option<CupertinoTextThemeData>,
    /// Translucent bar background; `None` defaults like
    /// [`CupertinoThemeData::default`].
    pub bar_background_color: Option<CupertinoDynamicColor>,
    /// Scaffold background; `None` defaults to `systemBackground`.
    pub scaffold_background_color: Option<CupertinoDynamicColor>,
    /// Grouped background (Bevy extension, no Flutter counterpart);
    /// `None` defaults to `systemGroupedBackground`.
    pub grouped_background_color: Option<CupertinoDynamicColor>,
    /// Selection-handle colour; `None` defaults to `systemBlue`.
    pub selection_handle_color: Option<CupertinoDynamicColor>,
    /// Whether themed widgets take the primary colour; `None`
    /// defaults to `false`.
    pub apply_theme_to_all: Option<bool>,
}

impl NoDefaultCupertinoThemeData {
    /// Returns the specification with [`Self::brightness`] replaced.
    #[must_use]
    pub const fn with_brightness(mut self, brightness: Option<CupertinoBrightness>) -> Self {
        self.brightness = brightness;
        self
    }

    /// Returns the specification with [`Self::platform`] replaced.
    #[must_use]
    pub const fn with_platform(mut self, platform: Option<CupertinoTargetPlatform>) -> Self {
        self.platform = platform;
        self
    }

    /// Returns the specification with [`Self::primary_color`] replaced.
    #[must_use]
    pub const fn with_primary_color(mut self, primary_color: CupertinoDynamicColor) -> Self {
        self.primary_color = Some(primary_color);
        self
    }

    /// Returns the specification with [`Self::primary_contrasting_color`]
    /// replaced.
    #[must_use]
    pub const fn with_primary_contrasting_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.primary_contrasting_color = Some(color);
        self
    }

    /// Returns the specification with [`Self::text_theme`] replaced:
    /// an explicit text theme is materialised verbatim (its derived
    /// action colours keep the text theme's own stored primary,
    /// `cupertino/text_theme.dart:166`).
    #[must_use]
    pub fn with_text_theme(mut self, text_theme: CupertinoTextThemeData) -> Self {
        self.text_theme = Some(text_theme);
        self
    }

    /// Returns the specification with [`Self::bar_background_color`]
    /// replaced.
    #[must_use]
    pub const fn with_bar_background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.bar_background_color = Some(color);
        self
    }

    /// Returns the specification with [`Self::scaffold_background_color`]
    /// replaced.
    #[must_use]
    pub const fn with_scaffold_background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.scaffold_background_color = Some(color);
        self
    }

    /// Returns the specification with [`Self::grouped_background_color`]
    /// replaced.
    #[must_use]
    pub const fn with_grouped_background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.grouped_background_color = Some(color);
        self
    }

    /// Returns the specification with [`Self::selection_handle_color`]
    /// replaced.
    #[must_use]
    pub const fn with_selection_handle_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.selection_handle_color = Some(color);
        self
    }

    /// Returns the specification with [`Self::apply_theme_to_all`]
    /// replaced.
    #[must_use]
    pub const fn with_apply_theme_to_all(mut self, apply: bool) -> Self {
        self.apply_theme_to_all = Some(apply);
        self
    }

    /// Materialises the specification into a runtime
    /// [`CupertinoThemeData`]: unspecified fields take the
    /// Cupertino defaults, and an unspecified text theme is derived
    /// from the effective primary (Flutter's `textTheme` getter,
    /// `cupertino/theme.dart:256-259`). The derived text theme's
    /// action styles are marked derived, so later primary changes
    /// cascade through them (CUP-F04).
    #[must_use]
    pub fn materialize(self) -> CupertinoThemeData {
        let primary = self.primary_color.unwrap_or(CupertinoColors::ACTIVE_BLUE);
        let mut theme = CupertinoThemeData::default()
            .with_brightness_override(self.brightness)
            .with_primary_color(primary);
        if let Some(text_theme) = self.text_theme {
            theme = theme.with_text_theme(text_theme);
        }
        if let Some(color) = self.primary_contrasting_color {
            theme = theme.with_primary_contrasting_color(color);
        }
        if let Some(color) = self.bar_background_color {
            theme = theme.with_bar_background_color(color);
        }
        if let Some(color) = self.scaffold_background_color {
            theme = theme.with_scaffold_background_color(color);
        }
        if let Some(color) = self.grouped_background_color {
            theme = theme.with_grouped_background_color(color);
        }
        if let Some(color) = self.selection_handle_color {
            theme = theme.with_selection_handle_color(color);
        }
        if let Some(apply) = self.apply_theme_to_all {
            theme = theme.with_apply_theme_to_all(apply);
        }
        if let Some(platform) = self.platform {
            theme = theme.with_platform(platform);
        }
        theme
    }
}

impl CupertinoThemeData {
    /// The unspecified-fields view of this theme (Flutter's
    /// `noDefault()`, `cupertino/theme.dart:275-286,530`): fields
    /// still equal to their defaults collapse to `None`, the
    /// brightness override is carried as-is. See the module docs
    /// for the round-trip contract.
    #[must_use]
    pub fn no_default(&self) -> NoDefaultCupertinoThemeData {
        let defaults = Self::default();
        NoDefaultCupertinoThemeData {
            brightness: self.brightness,
            platform: self.platform,
            primary_color: (self.primary_color != defaults.primary_color)
                .then_some(self.primary_color),
            primary_contrasting_color: (self.primary_contrasting_color
                != defaults.primary_contrasting_color)
                .then_some(self.primary_contrasting_color),
            text_theme: (self.text_theme != defaults.text_theme).then_some(self.text_theme.clone()),
            bar_background_color: (self.bar_background_color != defaults.bar_background_color)
                .then_some(self.bar_background_color),
            scaffold_background_color: (self.scaffold_background_color
                != defaults.scaffold_background_color)
                .then_some(self.scaffold_background_color),
            grouped_background_color: (self.grouped_background_color
                != defaults.grouped_background_color)
                .then_some(self.grouped_background_color),
            selection_handle_color: (self.selection_handle_color
                != defaults.selection_handle_color)
                .then_some(self.selection_handle_color),
            apply_theme_to_all: (self.apply_theme_to_all != defaults.apply_theme_to_all)
                .then_some(self.apply_theme_to_all),
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::color::Color;

    use super::NoDefaultCupertinoThemeData;
    use crate::foundations::colors::{CupertinoBrightness, CupertinoColors, CupertinoDynamicColor};
    use crate::foundations::text_theme::{CupertinoTextStyle, CupertinoTextThemeData};
    use crate::foundations::theme::CupertinoThemeData;

    #[test]
    fn empty_spec_materializes_to_the_default_theme() {
        // Flutter `cupertino/theme.dart:248-259`: every getter falls
        // back to the iOS defaults when nothing is specified.
        let theme = NoDefaultCupertinoThemeData::default().materialize();
        assert_eq!(theme, CupertinoThemeData::default());
        assert_eq!(theme.brightness, None);
        assert_eq!(theme.primary_color, CupertinoColors::ACTIVE_BLUE);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::ACTIVE_BLUE)
        );
    }

    #[test]
    fn unspecified_text_theme_derives_from_the_specified_primary() {
        // `cupertino/theme.dart:256-259`: with no text theme
        // specified, the primary cascades into the derived action
        // styles (and keeps cascading afterwards, CUP-F04).
        let theme = NoDefaultCupertinoThemeData::default()
            .with_primary_color(CupertinoColors::SYSTEM_RED)
            .materialize();
        assert_eq!(theme.primary_color, CupertinoColors::SYSTEM_RED);
        for style in [
            &theme.text_theme.action,
            &theme.text_theme.action_small,
            &theme.text_theme.nav_action,
        ] {
            assert_eq!(style.color, Some(CupertinoColors::SYSTEM_RED));
        }
        assert!(theme.text_theme.action_color_is_derived());

        let theme = theme.with_primary_color(CupertinoColors::SYSTEM_GREEN);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );
    }

    #[test]
    fn specified_text_theme_is_kept_verbatim() {
        // An explicit text theme wins whole: its explicit action
        // colour and its own derived colours stay as authored even
        // under a different specified primary (Flutter returns the
        // specified `super.textTheme` untouched,
        // `cupertino/theme.dart:258`).
        let text_theme = CupertinoTextThemeData::default_with_primary(CupertinoColors::ACTIVE_BLUE)
            .with_action(
                CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
                    .with_color(CupertinoColors::SYSTEM_GREEN),
            );
        let theme = NoDefaultCupertinoThemeData::default()
            .with_primary_color(CupertinoColors::SYSTEM_RED)
            .with_text_theme(text_theme.clone())
            .materialize();
        assert_eq!(theme.primary_color, CupertinoColors::SYSTEM_RED);
        assert_eq!(theme.text_theme, text_theme);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::ACTIVE_BLUE),
            "the explicit text theme's own derivation is untouched"
        );
    }

    #[test]
    fn no_default_round_trips_through_materialize() {
        // Default-equal fields collapse to `None`; differing fields
        // are carried and materialise back value-equal (module docs).
        let defaults = CupertinoThemeData::default();
        let spec = defaults.no_default();
        assert_eq!(spec, NoDefaultCupertinoThemeData::default());
        assert_eq!(spec.materialize(), defaults);

        let custom = CupertinoThemeData::default()
            .with_brightness(CupertinoBrightness::Dark)
            .with_primary_color(CupertinoColors::SYSTEM_RED)
            .with_primary_contrasting_color(CupertinoDynamicColor::new(Color::BLACK))
            .with_apply_theme_to_all(true);
        let spec = custom.no_default();
        assert_eq!(spec.brightness, Some(CupertinoBrightness::Dark));
        assert_eq!(spec.primary_color, Some(CupertinoColors::SYSTEM_RED));
        assert_eq!(spec.apply_theme_to_all, Some(true));
        assert_eq!(
            spec.bar_background_color, None,
            "an untouched field stays unspecified"
        );
        assert_eq!(spec.materialize(), custom);
    }
}
