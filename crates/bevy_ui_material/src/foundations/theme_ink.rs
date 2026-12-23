//! Theme-wide ink colours (`hoverColor`, `focusColor`, `highlightColor`,
//! `splashColor`, `disabledColor`) and their Flutter defaults.
//!
//! Flutter's `ThemeData` carries these colours as concrete fields
//! (`theme_data.dart:1206-1269`); widgets without their own ink colours
//! resolve them from the theme (`ink_well.dart:1037-1039` for highlights,
//! `:1095-1096` for the splash).
//!
//! [`Md3Theme`] stores them as `Option<Color>` fields (`None` = "derive the
//! Flutter default"), and [`Md3InkColors`] is the fully resolved value:
//! [`Md3Theme::ink_colors`] substitutes the per-brightness defaults from
//! `theme_data.dart:467-468` (hover/focus) and `:500-502`
//! (disabled/highlight/splash).
//!
//! Consumption note: M3 buttons and the FAB resolve their overlay through
//! `ButtonStyle.overlayColor` (`elevated_button.dart:548-560`), which takes
//! precedence over the theme ink colours (`ink_well.dart:1363-1367`).
//!
//! So the ripple runtime only reads the theme hover/focus colours for
//! plain `InkWell` surfaces (see `Md3StateLayerFade` in
//! `effects::state_layer`).
//!
//! The pressed-highlight grey and splash grey are consumed by the stacked
//! plain-`InkWell` highlights (WP-6); their resolved values already live
//! here so that work reads the theme instead of constants.
//!
//! [`Md3Theme`]: crate::foundations::theme::Md3Theme
//! [`Md3Theme::ink_colors`]: crate::foundations::theme::Md3Theme::ink_colors

use bevy::color::Color;

use crate::foundations::theme::Md3Theme;

/// Fully resolved theme-wide ink colours.
///
/// Every field is a concrete [`Color`] (alpha included), exactly as
/// Flutter's non-null `ThemeData` fields present them
/// (`theme_data.dart:1206-1269`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Md3InkColors {
    /// Hover highlight colour (Flutter `ThemeData.hoverColor`).
    pub hover: Color,
    /// Focus highlight colour (Flutter `ThemeData.focusColor`).
    pub focus: Color,
    /// Pressed highlight colour (Flutter `ThemeData.highlightColor`).
    pub highlight: Color,
    /// Splash colour (Flutter `ThemeData.splashColor`).
    pub splash: Color,
    /// Disabled colour (Flutter `ThemeData.disabledColor`).
    pub disabled: Color,
}

impl Md3InkColors {
    /// Flutter's light-brightness ink defaults
    /// (`theme_data.dart:467-468,500-502`).
    ///
    /// Hover/focus are black at `0.04`/`0.12` opacity (`withOpacity` rounds
    /// to alpha bytes `10`/`31`), highlight `0x66BCBCBC`, splash
    /// `0x66C8C8C8`, disabled `black38` (`0x61000000`).
    pub const LIGHT: Self = Self {
        hover: Color::srgba_u8(0x00, 0x00, 0x00, 0x0A),
        focus: Color::srgba_u8(0x00, 0x00, 0x00, 0x1F),
        highlight: Color::srgba_u8(0xBC, 0xBC, 0xBC, 0x66),
        splash: Color::srgba_u8(0xC8, 0xC8, 0xC8, 0x66),
        disabled: Color::srgba_u8(0x00, 0x00, 0x00, 0x61),
    };

    /// Flutter's dark-brightness ink defaults
    /// (`theme_data.dart:467-468,500-502`).
    ///
    /// Hover/focus are white at `0.04`/`0.12` opacity, highlight and splash
    /// are both `0x40CCCCCC`, disabled is `white38` (`0x61FFFFFF`).
    pub const DARK: Self = Self {
        hover: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x0A),
        focus: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x1F),
        highlight: Color::srgba_u8(0xCC, 0xCC, 0xCC, 0x40),
        splash: Color::srgba_u8(0xCC, 0xCC, 0xCC, 0x40),
        disabled: Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x61),
    };

    /// Returns the Flutter defaults for the given brightness
    /// (`theme_data.dart:467-502`).
    #[must_use]
    pub const fn defaults(is_dark: bool) -> Self {
        if is_dark { Self::DARK } else { Self::LIGHT }
    }

    /// Resolves the five optional theme fields against the brightness
    /// defaults.
    ///
    /// A `Some` field wins verbatim, `None` derives the Flutter default for
    /// `is_dark` (`theme_data.dart:467-502`).
    #[must_use]
    pub const fn resolve(
        is_dark: bool,
        hover: Option<Color>,
        focus: Option<Color>,
        highlight: Option<Color>,
        splash: Option<Color>,
        disabled: Option<Color>,
    ) -> Self {
        let defaults = Self::defaults(is_dark);
        Self {
            hover: match hover {
                Some(color) => color,
                None => defaults.hover,
            },
            focus: match focus {
                Some(color) => color,
                None => defaults.focus,
            },
            highlight: match highlight {
                Some(color) => color,
                None => defaults.highlight,
            },
            splash: match splash {
                Some(color) => color,
                None => defaults.splash,
            },
            disabled: match disabled {
                Some(color) => color,
                None => defaults.disabled,
            },
        }
    }
}

impl Default for Md3InkColors {
    /// The light-brightness defaults ([`Self::LIGHT`]).
    fn default() -> Self {
        Self::LIGHT
    }
}

impl Md3Theme {
    /// Resolves the theme-wide ink colours for the current appearance.
    ///
    /// Each `Option<Color>` field that is `Some` wins verbatim, `None`
    /// derives the Flutter default for the resolved brightness
    /// (`theme_data.dart:467-502`).
    #[must_use]
    pub const fn ink_colors(&self) -> Md3InkColors {
        Md3InkColors::resolve(
            self.is_dark(),
            self.hover_color,
            self.focus_color,
            self.highlight_color,
            self.splash_color,
            self.disabled_color,
        )
    }

    /// Sets the theme-wide hover ink colour (`ThemeData.hoverColor`,
    /// `theme_data.dart:467-468`); `None` restores the brightness default.
    pub const fn set_hover_color(&mut self, hover_color: Option<Color>) {
        self.hover_color = hover_color;
    }

    /// Returns this theme with the hover ink colour set (fluent
    /// counterpart of [`Self::set_hover_color`]).
    #[must_use]
    pub const fn with_hover_color(mut self, hover_color: Option<Color>) -> Self {
        self.hover_color = hover_color;
        self
    }

    /// Sets the theme-wide focus ink colour (`ThemeData.focusColor`,
    /// `theme_data.dart:467`); `None` restores the brightness default.
    pub const fn set_focus_color(&mut self, focus_color: Option<Color>) {
        self.focus_color = focus_color;
    }

    /// Returns this theme with the focus ink colour set (fluent
    /// counterpart of [`Self::set_focus_color`]).
    #[must_use]
    pub const fn with_focus_color(mut self, focus_color: Option<Color>) -> Self {
        self.focus_color = focus_color;
        self
    }

    /// Sets the theme-wide pressed-highlight ink colour
    /// (`ThemeData.highlightColor`, `theme_data.dart:501`); `None`
    /// restores the brightness default.
    pub const fn set_highlight_color(&mut self, highlight_color: Option<Color>) {
        self.highlight_color = highlight_color;
    }

    /// Returns this theme with the highlight ink colour set (fluent
    /// counterpart of [`Self::set_highlight_color`]).
    #[must_use]
    pub const fn with_highlight_color(mut self, highlight_color: Option<Color>) -> Self {
        self.highlight_color = highlight_color;
        self
    }

    /// Sets the theme-wide splash ink colour (`ThemeData.splashColor`,
    /// `theme_data.dart:502`); `None` restores the brightness default.
    pub const fn set_splash_color(&mut self, splash_color: Option<Color>) {
        self.splash_color = splash_color;
    }

    /// Returns this theme with the splash ink colour set (fluent
    /// counterpart of [`Self::set_splash_color`]).
    #[must_use]
    pub const fn with_splash_color(mut self, splash_color: Option<Color>) -> Self {
        self.splash_color = splash_color;
        self
    }

    /// Sets the theme-wide disabled ink colour (`ThemeData.disabledColor`,
    /// `theme_data.dart:500`); `None` restores the brightness default
    /// (`black38`/`white38`).
    pub const fn set_disabled_color(&mut self, disabled_color: Option<Color>) {
        self.disabled_color = disabled_color;
    }

    /// Returns this theme with the disabled ink colour set (fluent
    /// counterpart of [`Self::set_disabled_color`]).
    #[must_use]
    pub const fn with_disabled_color(mut self, disabled_color: Option<Color>) -> Self {
        self.disabled_color = disabled_color;
        self
    }
}

#[cfg(test)]
mod tests {
    use bevy::color::Color;

    use super::Md3InkColors;
    use crate::foundations::theme::{Md3Theme, ThemeMode};

    #[test]
    fn light_defaults_match_flutter_theme_data_bytes() {
        // theme_data.dart:467-468 hover/focus black at 0.04/0.12
        // (withOpacity -> alpha bytes 10/31), :500-502 disabled black38,
        // highlight 0x66BCBCBC, splash 0x66C8C8C8.
        let ink = Md3InkColors::LIGHT;
        assert_eq!(ink.hover, Color::srgba_u8(0, 0, 0, 10));
        assert_eq!(ink.focus, Color::srgba_u8(0, 0, 0, 31));
        assert_eq!(ink.highlight, Color::srgba_u8(0xBC, 0xBC, 0xBC, 0x66));
        assert_eq!(ink.splash, Color::srgba_u8(0xC8, 0xC8, 0xC8, 0x66));
        assert_eq!(ink.disabled, Color::srgba_u8(0, 0, 0, 0x61));
        assert_eq!(Md3InkColors::defaults(false), ink);
        assert_eq!(Md3InkColors::default(), ink);
    }

    #[test]
    fn dark_defaults_match_flutter_theme_data_bytes() {
        // theme_data.dart:467-468 hover/focus white at 0.04/0.12, :500-502
        // disabled white38, highlight/splash both 0x40CCCCCC.
        let ink = Md3InkColors::DARK;
        assert_eq!(ink.hover, Color::srgba_u8(255, 255, 255, 10));
        assert_eq!(ink.focus, Color::srgba_u8(255, 255, 255, 31));
        assert_eq!(ink.highlight, Color::srgba_u8(0xCC, 0xCC, 0xCC, 0x40));
        assert_eq!(ink.splash, Color::srgba_u8(0xCC, 0xCC, 0xCC, 0x40));
        assert_eq!(ink.disabled, Color::srgba_u8(255, 255, 255, 0x61));
        assert_eq!(Md3InkColors::defaults(true), ink);
    }

    #[test]
    fn theme_none_fields_resolve_to_the_resolved_brightness_defaults() {
        let light = Md3Theme::default().with_mode(ThemeMode::Light);
        assert_eq!(light.ink_colors(), Md3InkColors::LIGHT);

        let dark = Md3Theme::default()
            .with_mode(ThemeMode::Dark)
            .with_system_is_dark(false);
        assert_eq!(dark.ink_colors(), Md3InkColors::DARK);

        // System mode follows the host hint (theme.rs resolved()).
        let system_dark = Md3Theme::default()
            .with_mode(ThemeMode::System)
            .with_system_is_dark(true);
        assert_eq!(system_dark.ink_colors(), Md3InkColors::DARK);
    }

    #[test]
    fn theme_some_fields_win_verbatim_and_setters_round_trip() {
        let custom_hover = Color::srgba_u8(0x12, 0x34, 0x56, 0x78);
        let custom_splash = Color::srgba_u8(0xAA, 0xBB, 0xCC, 0xDD);
        let theme = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_hover_color(Some(custom_hover))
            .with_splash_color(Some(custom_splash));
        let ink = theme.ink_colors();
        assert_eq!(ink.hover, custom_hover);
        assert_eq!(ink.splash, custom_splash);
        // Untouched fields keep the light defaults.
        assert_eq!(ink.focus, Md3InkColors::LIGHT.focus);
        assert_eq!(ink.highlight, Md3InkColors::LIGHT.highlight);
        assert_eq!(ink.disabled, Md3InkColors::LIGHT.disabled);

        let mut theme = Md3Theme::default().with_mode(ThemeMode::Dark);
        theme.set_focus_color(Some(custom_hover));
        theme.set_highlight_color(Some(custom_splash));
        theme.set_disabled_color(Some(custom_hover));
        assert_eq!(theme.focus_color, Some(custom_hover));
        assert_eq!(theme.highlight_color, Some(custom_splash));
        assert_eq!(theme.disabled_color, Some(custom_hover));
        assert_eq!(theme.ink_colors().focus, custom_hover);

        // None restores the brightness default through the setter.
        theme.set_focus_color(None);
        assert_eq!(theme.ink_colors().focus, Md3InkColors::DARK.focus);
    }
}
