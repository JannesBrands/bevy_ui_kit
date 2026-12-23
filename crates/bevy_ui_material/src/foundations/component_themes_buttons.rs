//! Button-family component-theme resources (WP-24-6 / B01+B02).
//!
//! Flutter carries one `*ThemeData` per button family in `ThemeData`
//! (`theme_data.dart:1363-1454`). `ElevatedButtonThemeData`,
//! `FilledButtonThemeData`, `OutlinedButtonThemeData`, `TextButtonThemeData`
//! and `IconButtonThemeData` each wrap a single [`Md3ButtonStyle`] (Flutter's
//! `ButtonStyle? style` field, `elevated_button_theme.dart:51` et al.).
//! `SegmentedButtonThemeData` adds a `selectedIcon` widget
//! (`segmented_button_theme.dart:51-61`), and `ToggleButtonsThemeData` carries
//! its own colour/geometry fields (`toggle_buttons_theme.dart:34-120`).
//!
//! Modelling rules (same as WP-24-5): only Bevy-portable fields with a working
//! builder resolution slot are modelled. Every type is carried as an
//! [`Md3Theme`](super::theme::Md3Theme) field and by the matching builder's
//! `theme_data(…)` clone. At spawn it is resolved
//! `widget > builder theme > Md3Theme field > M3 default` through
//! [`Md3ButtonStyle::filled_from_opt`] (per-field, and per-slot inside state
//! properties).
//!
//! Inserting the standalone resource alone stays inert (spawns have no
//! `World` access); it remains the value type both carriers use. The FAB
//! family stays in [`super::component_themes`]
//! (`Md3FloatingActionButtonThemeData`, completed in WP-24-6).
//!
//! Deliberately not modelled here: `ButtonThemeData` (the M2 `MaterialButton`
//! theme — no M3 builder consumes it), and `MenuButtonThemeData` (its builder
//! is the menu-anchor family in `md-inputs`/menus, whose panels already carry
//! the popup-menu theme). `ToggleButtons.renderBorder` (a widget parameter in
//! Flutter, `toggle_buttons.dart:233`) rides the toggle theme data and the
//! builder so the frame and cell dividers can be hidden
//! (`toggle_buttons.dart:590-662`).

use bevy::color::Color;
use bevy::ecs::resource::Resource;

use crate::core::assets::Md3IconId;

use super::button_style::Md3ButtonStyle;
use super::typography::TypeScaleToken;

/// Optional elevated-button theme overrides
/// (`ElevatedButtonThemeData`, `elevated_button_theme.dart:38-51`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3ElevatedButtonThemeData {
    /// Button style (`ElevatedButtonThemeData.style`), resolved
    /// under the widget's own `Md3ButtonStyle` and its spec fields.
    pub style: Option<Md3ButtonStyle>,
}

impl Md3ElevatedButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback
            && self.style.is_none()
        {
            self.style = fallback.style;
        }
        self
    }
}

/// Optional filled-button theme overrides (`FilledButtonThemeData`).
///
/// Applies to both the filled and filled-tonal variants (Flutter
/// `FilledButton.tonal` reads the same theme,
/// `filled_button.dart:467-471`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3FilledButtonThemeData {
    /// Button style (`FilledButtonThemeData.style`).
    pub style: Option<Md3ButtonStyle>,
}

impl Md3FilledButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback
            && self.style.is_none()
        {
            self.style = fallback.style;
        }
        self
    }
}

/// Optional outlined-button theme overrides
/// (`OutlinedButtonThemeData`, `outlined_button_theme.dart:38-51`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3OutlinedButtonThemeData {
    /// Button style (`OutlinedButtonThemeData.style`).
    pub style: Option<Md3ButtonStyle>,
}

impl Md3OutlinedButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback
            && self.style.is_none()
        {
            self.style = fallback.style;
        }
        self
    }
}

/// Optional text-button theme overrides (`TextButtonThemeData`,
/// `text_button_theme.dart:38-51`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3TextButtonThemeData {
    /// Button style (`TextButtonThemeData.style`).
    pub style: Option<Md3ButtonStyle>,
}

impl Md3TextButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback
            && self.style.is_none()
        {
            self.style = fallback.style;
        }
        self
    }
}

/// Optional icon-button theme overrides (`IconButtonThemeData`,
/// `icon_button_theme.dart:38-51`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3IconButtonThemeData {
    /// Button style (`IconButtonThemeData.style`), resolved under
    /// the widget's own style and its direct `color` field.
    pub style: Option<Md3ButtonStyle>,
}

impl Md3IconButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback
            && self.style.is_none()
        {
            self.style = fallback.style;
        }
        self
    }
}

/// Optional segmented-button theme overrides
/// (`SegmentedButtonThemeData`, `segmented_button_theme.dart:32-61`).
///
/// The style maps onto the flat `Md3SegmentedStyle` slots at spawn
/// (background/foreground per selection state, side colour, padding,
/// icon size, text style — see the segmented spawn), and `selected_icon`
/// fills the builder's selected-icon slot.
///
/// Flutter's `selectedIcon` is an arbitrary widget; the crate's glyph slot is
/// an [`Md3IconId`], so only the glyph form is modelled.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3SegmentedButtonThemeData {
    /// Button style (`SegmentedButtonThemeData.style`).
    pub style: Option<Md3ButtonStyle>,
    /// Glyph shown on selected segments
    /// (`SegmentedButtonThemeData.selectedIcon`).
    pub selected_icon: Option<Md3IconId>,
}

impl Md3SegmentedButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.style.is_none() {
                self.style = fallback.style;
            }
            if self.selected_icon.is_none() {
                self.selected_icon.clone_from(&fallback.selected_icon);
            }
        }
        self
    }
}

/// Optional toggle-buttons theme overrides (`ToggleButtonsThemeData`,
/// `toggle_buttons_theme.dart:34-120`).
///
/// Every field is a plain `Copy` value (Flutter's fields are plain
/// `Color`/`double`/`TextStyle`/`BoxConstraints`, with no state properties
/// except the fill colour's internal resolver), so the type stays `Copy` and
/// rides the toggle builder's resolved spec snapshot.
///
/// Resolution mirrors Flutter (`toggle_buttons.dart`):
///
/// - content: `disabledColor` > `selectedColor` > `color` >
///   `onSurface` 38 %/primary/`onSurface` 87 %;
/// - fill: `fillColor` while selected (else transparent, `primary` 12 %
///   default);
/// - borders: `selectedBorderColor` > `borderColor` > `disabledBorderColor` >
///   `onSurface` 12 %;
/// - overlays: `hoverColor`/`focusColor`/`splashColor` (pressed falls back to
///   `highlightColor` while unselected, exactly like
///   `_ToggleButtonDefaultOverlay`, `toggle_buttons.dart:958-980`);
/// - `borderWidth`/`borderRadius` geometry;
/// - `constraints` smallest size (only the minimum is portable — the crate's
///   cells have no maximum slot).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3ToggleButtonsThemeData {
    /// Label type scale (`ToggleButtonsThemeData.textStyle`); only
    /// the scale token is portable.
    pub text_style: Option<TypeScaleToken>,
    /// Per-cell painted minimum size `[width, height]`
    /// (`ToggleButtonsThemeData.constraints` smallest).
    pub constraints_min_dp: Option<[f32; 2]>,
    /// Unselected content colour (`ToggleButtonsThemeData.color`).
    pub color: Option<Color>,
    /// Selected content colour (`ToggleButtonsThemeData.selectedColor`).
    pub selected_color: Option<Color>,
    /// Disabled content colour (`ToggleButtonsThemeData.disabledColor`).
    pub disabled_color: Option<Color>,
    /// Selected fill colour (`ToggleButtonsThemeData.fillColor`).
    pub fill_color: Option<Color>,
    /// Focused overlay colour (`ToggleButtonsThemeData.focusColor`).
    pub focus_color: Option<Color>,
    /// Pressed overlay colour while unselected
    /// (`ToggleButtonsThemeData.highlightColor`).
    pub highlight_color: Option<Color>,
    /// Pressed overlay colour (`ToggleButtonsThemeData.splashColor`).
    pub splash_color: Option<Color>,
    /// Hovered overlay colour (`ToggleButtonsThemeData.hoverColor`).
    pub hover_color: Option<Color>,
    /// Enabled border colour (`ToggleButtonsThemeData.borderColor`).
    pub border_color: Option<Color>,
    /// Selected border colour
    /// (`ToggleButtonsThemeData.selectedBorderColor`).
    pub selected_border_color: Option<Color>,
    /// Disabled border colour
    /// (`ToggleButtonsThemeData.disabledBorderColor`).
    pub disabled_border_color: Option<Color>,
    /// Border width in logical pixels
    /// (`ToggleButtonsThemeData.borderWidth`).
    pub border_width_dp: Option<f32>,
    /// Uniform cell corner radius in logical pixels
    /// (`ToggleButtonsThemeData.borderRadius`); only the uniform
    /// radius is portable.
    pub border_radius_dp: Option<f32>,
    /// Whether the group frame and cell dividers paint
    /// (`ToggleButtons.renderBorder`, `toggle_buttons.dart:233`); `None`
    /// keeps `true`, `Some(false)` suppresses every border side
    /// (`toggle_buttons.dart:590-662`).
    pub render_border: Option<bool>,
}

impl Md3ToggleButtonsThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.text_style.is_none() {
                self.text_style = fallback.text_style;
            }
            if self.constraints_min_dp.is_none() {
                self.constraints_min_dp = fallback.constraints_min_dp;
            }
            if self.color.is_none() {
                self.color = fallback.color;
            }
            if self.selected_color.is_none() {
                self.selected_color = fallback.selected_color;
            }
            if self.disabled_color.is_none() {
                self.disabled_color = fallback.disabled_color;
            }
            if self.fill_color.is_none() {
                self.fill_color = fallback.fill_color;
            }
            if self.focus_color.is_none() {
                self.focus_color = fallback.focus_color;
            }
            if self.highlight_color.is_none() {
                self.highlight_color = fallback.highlight_color;
            }
            if self.splash_color.is_none() {
                self.splash_color = fallback.splash_color;
            }
            if self.hover_color.is_none() {
                self.hover_color = fallback.hover_color;
            }
            if self.border_color.is_none() {
                self.border_color = fallback.border_color;
            }
            if self.selected_border_color.is_none() {
                self.selected_border_color = fallback.selected_border_color;
            }
            if self.disabled_border_color.is_none() {
                self.disabled_border_color = fallback.disabled_border_color;
            }
            if self.border_width_dp.is_none() {
                self.border_width_dp = fallback.border_width_dp;
            }
            if self.border_radius_dp.is_none() {
                self.border_radius_dp = fallback.border_radius_dp;
            }
            if self.render_border.is_none() {
                self.render_border = fallback.render_border;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3ElevatedButtonThemeData, Md3FilledButtonThemeData, Md3IconButtonThemeData,
        Md3OutlinedButtonThemeData, Md3SegmentedButtonThemeData, Md3TextButtonThemeData,
        Md3ToggleButtonsThemeData,
    };
    use crate::core::assets::Md3IconId;
    use crate::foundations::button_style::Md3ButtonStyle;
    use bevy::color::Color;

    #[test]
    fn button_theme_defaults_are_empty_and_fill_per_field() {
        // Every field defaults to `None` (= M3 default), matching
        // Flutter's all-nullable `*ThemeData` constructors.
        assert_eq!(Md3ElevatedButtonThemeData::default().style, None);
        assert_eq!(Md3FilledButtonThemeData::default().style, None);
        assert_eq!(Md3OutlinedButtonThemeData::default().style, None);
        assert_eq!(Md3TextButtonThemeData::default().style, None);
        assert_eq!(Md3IconButtonThemeData::default().style, None);
        assert_eq!(Md3SegmentedButtonThemeData::default().style, None);
        assert_eq!(
            Md3SegmentedButtonThemeData::default().selected_icon,
            None,
            "the checkmark stays the selected-icon default"
        );
        assert_eq!(Md3ToggleButtonsThemeData::default().color, None);
        assert_eq!(Md3ToggleButtonsThemeData::default().border_width_dp, None);

        // Per-field fill: builder values win, theme values fill gaps.
        let filled = Md3SegmentedButtonThemeData {
            style: Some(Md3ButtonStyle::empty().side_width_dp(2.0)),
            ..Md3SegmentedButtonThemeData::default()
        }
        .filled_from_opt(Some(&Md3SegmentedButtonThemeData {
            style: Some(Md3ButtonStyle::empty().side_width_dp(9.0)),
            selected_icon: Some(Md3IconId::Check),
        }));
        assert_eq!(
            filled.style.map(|style| style.side_width_dp),
            Some(Some(2.0)),
            "the builder style wins whole-field over the theme style"
        );
        assert_eq!(filled.selected_icon, Some(Md3IconId::Check));

        let toggle = Md3ToggleButtonsThemeData {
            color: Some(Color::srgb_u8(0x10, 0x10, 0x10)),
            ..Md3ToggleButtonsThemeData::default()
        }
        .filled_from_opt(Some(&Md3ToggleButtonsThemeData {
            color: Some(Color::srgb_u8(0x20, 0x20, 0x20)),
            border_width_dp: Some(2.0),
            ..Md3ToggleButtonsThemeData::default()
        }));
        assert_eq!(toggle.color, Some(Color::srgb_u8(0x10, 0x10, 0x10)));
        assert_eq!(toggle.border_width_dp, Some(2.0));
    }
}
