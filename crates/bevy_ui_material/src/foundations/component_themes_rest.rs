//! Remaining component-theme resources (WP-26-11 / MAT-01-Rest).
//!
//! Completes the [`Md3Theme`](super::theme::Md3Theme) field list to
//! Flutter's full `*ThemeData` set (`theme_data.dart:1005-1457`).
//!
//! Modelled here are the nine fields the re-audit still counted absent
//! (`bottomAppBarTheme`, `bottomNavigationBarTheme`, `buttonTheme`,
//! `drawerTheme`, `dropdownMenuTheme`, `menuBarTheme`, `menuButtonTheme`,
//! `menuTheme`, `textSelectionTheme`) plus `scrollbarTheme`
//! (`theme_data.dart:1049`).
//!
//! The WP-24-5 set lives in [`super::component_themes`] /
//! [`super::component_themes_more`] /
//! [`super::component_themes_buttons`].
//!
//! The popup-menu theme keeps its established home there
//! (`Md3MenuThemeData`, carried by `Md3Theme.menu_theme` as Flutter's
//! `popupMenuTheme`). This module's opened-menu theme for
//! `MenuAnchor`/`SubmenuButton` panels is [`Md3MenuAnchorThemeData`]
//! (Flutter `MenuThemeData`, `menu_theme.dart:38`, carried by
//! `Md3Theme.menu_anchor_theme`).
//!
//! Modelling rules (same as WP-24-5): only Bevy-portable fields with
//! a builder/runtime resolution slot are modelled. Deliberately
//! absent, with the reason each time:
//!
//! * `BottomNavigationBarThemeData.type` / `landscapeLayout`
//!   (`bottom_navigation_bar_theme.dart:35-...`): M2 layout enums;
//!   this crate has no M2 `BottomNavigationBar` builder (the M3
//!   successor is `NavigationBar`), so the portable colour/label
//!   slots feed the `NavigationBar` builder below
//!   `navigationBarTheme` instead.
//! * `ButtonThemeData`'s M2-only layout behaviour
//!   (`layoutBehavior`, `button_theme.dart:174`): the M3 button
//!   builders own their padding behaviour; the portable size, shape,
//!   colour, and tap-target slots feed `CommonButton` below the
//!   variant themes.
//! * `DrawerThemeData.clipBehavior`: clipping is the drawer scroll
//!   viewport's `Node.overflow` slot (builder-owned), not a theme
//!   paint slot.
//! * `MenuStyle.mouseCursor` / `visualDensity` / `alignment`
//!   (`menu_style.dart`): cursor derives from the foundation marker
//!   derivation, density is the menu builder's `Md3MenuDensity`, and
//!   alignment is the anchor builder's — none is a theme paint slot.
//! * `ScrollbarThemeData.trackBorderColor` / `interactive`: the
//!   foundation `ScrollbarVisibility` paint has no track-border
//!   channel (the track is a flat rect), and interactivity is the
//!   presence of the foundation drag components, not paint.
//! * `TextSelectionThemeData.selectionHandleColor` *is* modelled
//!   (the text-field handles paint it); the iOS-only inaccessibility
//!   note in Flutter has no Bevy analogue.

use bevy::color::Color;
use bevy::ecs::resource::Resource;
use bevy::ui::UiRect;

use super::button_style::Md3ButtonStyle;
use super::color::SemanticToken;
use super::component_themes_more::Md3IconThemeData;
use super::elevation::ElevationLevel;
use super::shape::ShapeSpec;
use super::state_property::Md3StateProperty;
use super::typography::TypeScaleToken;
use super::visual_density::Md3MaterialTapTargetSize;
use crate::core::layout::Md3EdgeInsets;

/// Portable `MenuStyle` slots (`menu_style.dart:20-99` simplified).
///
/// The opened-menu panel paint the menu builders resolve. Widget
/// state-property forms collapse to the resting token/colour here;
/// per-state menu overlays stay with the state-layer runtime.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3MenuStyleData {
    /// Panel fill role (`MenuStyle.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Panel shadow colour (`MenuStyle.shadowColor`); routed through
    /// the `ThemeShadowColor` elevation channel.
    pub shadow_color: Option<Color>,
    /// Panel surface tint (`MenuStyle.surfaceTintColor`), composited
    /// over the fill at the panel elevation's tint opacity.
    pub surface_tint_color: Option<Color>,
    /// Panel elevation level (`MenuStyle.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Panel elevation as a continuous height in dp (Flutter's
    /// `elevation` double); wins over [`Self::elevation`] when set.
    pub elevation_dp: Option<f32>,
    /// Panel padding (`MenuStyle.padding`).
    pub padding: Option<UiRect>,
    /// Panel border side colour (`MenuStyle.side`); the side width
    /// stays panel-owned (Flutter M3 menus paint no side by default).
    pub side_color: Option<Color>,
    /// Panel corner geometry (`MenuStyle.shape`).
    pub shape: Option<ShapeSpec>,
}

impl Md3MenuStyleData {
    /// Projects this style onto the popup-menu theme slots the menu panel
    /// builder resolves.
    ///
    /// The resolved slots are `backgroundColor` as a constant state property,
    /// the continuous `elevation_dp` alongside its nearest level, shape, and
    /// padding. Shadow/tint/side stay on the style itself (the panel spawn
    /// routes them through the elevation/transition channels).
    ///
    /// WP-27-2/F30: the continuous height rides through untouched — the panel
    /// resolution binds `elevation_dp` through `ThemeElevation::at_dp` instead
    /// of quantising it onto the nearest rung here.
    #[must_use]
    pub fn popup_theme_data(&self) -> super::component_themes::Md3MenuThemeData {
        super::component_themes::Md3MenuThemeData {
            background_color: self.background_color.map(Md3StateProperty::constant),
            elevation: self
                .elevation
                .or_else(|| self.elevation_dp.map(ElevationLevel::nearest)),
            elevation_dp: self.elevation_dp,
            shape: self.shape,
            menu_padding: self.padding,
        }
    }

    /// Returns this style with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.padding.is_none() {
                self.padding = fallback.padding;
            }
            if self.side_color.is_none() {
                self.side_color = fallback.side_color;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
        }
        self
    }
}

/// Optional bottom-app-bar theme overrides (`BottomAppBarThemeData`).
///
/// Consumed by the docked toolbar builder (this crate's
/// `BottomAppBar` successor: "The toolbar supersedes the deprecated
/// bottom app bar").
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3BottomAppBarThemeData {
    /// Bar fill role (`BottomAppBarThemeData.color`).
    pub color: Option<SemanticToken>,
    /// Bar elevation (`BottomAppBarThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Bar elevation as a continuous height in dp; wins over
    /// [`Self::elevation`] when set.
    pub elevation_dp: Option<f32>,
    /// Bar corner geometry (`BottomAppBarThemeData.shape`); all four
    /// corner radii map onto the bar node's `border_radius`.
    pub shape: Option<ShapeSpec>,
    /// Bar height in dp (`BottomAppBarThemeData.height`, Flutter M3
    /// default `80`).
    pub height_dp: Option<f32>,
    /// Surface tint colour (`BottomAppBarThemeData.surfaceTintColor`),
    /// composited over the fill at the bar elevation's opacity.
    pub surface_tint_color: Option<Color>,
    /// Shadow colour (`BottomAppBarThemeData.shadowColor`); routed
    /// through the `ThemeShadowColor` channel.
    pub shadow_color: Option<Color>,
    /// Bar content padding (`BottomAppBarThemeData.padding`).
    pub padding: Option<Md3EdgeInsets>,
}

impl Md3BottomAppBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.color.is_none() {
                self.color = fallback.color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.height_dp.is_none() {
                self.height_dp = fallback.height_dp;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.padding.is_none() {
                self.padding = fallback.padding;
            }
        }
        self
    }
}

/// Optional bottom-navigation-bar theme overrides
/// (`BottomNavigationBarThemeData`, `bottom_navigation_bar_theme.dart:35`).
///
/// The M2 bar itself has no builder in this crate; the portable slots feed
/// the M3 `NavigationBar` builder below `navigationBarTheme` (background,
/// elevation, item colours/labels, label visibility).
///
/// `type`/`landscapeLayout`/`mouseCursor` are deliberately absent (see the
/// module docs), as are `unselectedLabelStyle` (the M3 bar paints one label
/// style for both states — the selected style is the fallback slot) and
/// `enableFeedback` (haptic/sound feedback has no destination paint slot in
/// this crate).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3BottomNavigationBarThemeData {
    /// Bar fill role (`BottomNavigationBarThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Bar elevation as a continuous height in dp
    /// (`BottomNavigationBarThemeData.elevation`).
    pub elevation_dp: Option<f32>,
    /// Selected icon theme (`...selectedIconTheme`, colour role).
    pub selected_icon_theme: Option<Md3IconThemeData>,
    /// Unselected icon theme (`...unselectedIconTheme`, colour role).
    pub unselected_icon_theme: Option<Md3IconThemeData>,
    /// Selected item colour role (`...selectedItemColor`).
    pub selected_item_color: Option<SemanticToken>,
    /// Unselected item colour role (`...unselectedItemColor`).
    pub unselected_item_color: Option<SemanticToken>,
    /// Selected label type scale (`...selectedLabelStyle`); only the
    /// scale token is portable. Feeds the bar's single label style
    /// below the widget/`navigationBarTheme` label style.
    pub selected_label_style: Option<TypeScaleToken>,
    /// Whether selected labels show (`...showSelectedLabels`).
    pub show_selected_labels: Option<bool>,
    /// Whether unselected labels show (`...showUnselectedLabels`).
    pub show_unselected_labels: Option<bool>,
}

impl Md3BottomNavigationBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.selected_icon_theme.is_none() {
                self.selected_icon_theme = fallback.selected_icon_theme;
            }
            if self.unselected_icon_theme.is_none() {
                self.unselected_icon_theme = fallback.unselected_icon_theme;
            }
            if self.selected_item_color.is_none() {
                self.selected_item_color = fallback.selected_item_color;
            }
            if self.unselected_item_color.is_none() {
                self.unselected_item_color = fallback.unselected_item_color;
            }
            if self.selected_label_style.is_none() {
                self.selected_label_style = fallback.selected_label_style;
            }
            if self.show_selected_labels.is_none() {
                self.show_selected_labels = fallback.show_selected_labels;
            }
            if self.show_unselected_labels.is_none() {
                self.show_unselected_labels = fallback.show_unselected_labels;
            }
        }
        self
    }
}

/// The M2 button text-theme selector (`ButtonTextTheme`).
///
/// Picks the label colour family and with it the default
/// horizontal padding (`16 dp`, `24 dp` for `primary`) and corner
/// radius (`2 dp`, `4 dp` for `primary`).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Md3ButtonTextTheme {
    /// Default button colours (`normal`).
    #[default]
    Normal,
    /// Accent button colours (`accent`).
    Accent,
    /// Primary (filled) button colours (`primary`).
    Primary,
}

impl Md3ButtonTextTheme {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Normal, Self::Accent, Self::Primary];

    /// Default horizontal label padding in dp (`button_theme.dart`
    /// `padding` getter: 16, or 24 for `primary`).
    #[must_use]
    pub const fn horizontal_padding_dp(self) -> f32 {
        match self {
            Self::Normal | Self::Accent => 16.0,
            Self::Primary => 24.0,
        }
    }

    /// Default corner radius in dp (`button_theme.dart` `shape`
    /// getter: 2, or 4 for `primary`).
    #[must_use]
    pub const fn corner_radius_dp(self) -> f32 {
        match self {
            Self::Normal | Self::Accent => 2.0,
            Self::Primary => 4.0,
        }
    }
}

/// Optional M2 button theme overrides (`ButtonThemeData`,
/// `button_theme.dart:174-...`).
///
/// Flutter's constructor carries concrete defaults (`minWidth 88`,
/// `height 36`, `ButtonTextTheme.normal`); this crate models every slot as
/// `Option` so `None` keeps today's behaviour, with
/// [`Md3ButtonTextTheme::horizontal_padding_dp`] /
/// [`Md3ButtonTextTheme::corner_radius_dp`] and the constants below carrying
/// the Flutter defaults for hosts that construct the theme wholesale.
///
/// Consumed by the common-button builder below the variant themes: sizes fill
/// unset spec minima, colours map onto the button style's per-state
/// fill/overlay slots (Flutter's `getFillColor` precedence highlight > hover >
/// focus > button).
///
/// `alignedDropdown` is deliberately absent: it sizes an M2 `DropdownButton`
/// panel, while this crate's M3 dropdown panel is anchor-tight by
/// construction (no width slot to flip).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3ButtonThemeData {
    /// Minimum width in dp (`ButtonThemeData.minWidth`, default 88).
    pub min_width_dp: Option<f32>,
    /// Minimum height in dp (`ButtonThemeData.height`, default 36).
    pub height_dp: Option<f32>,
    /// Label padding (`ButtonThemeData.padding`); unset falls back
    /// to the `text_theme` horizontal padding.
    pub padding: Option<Md3EdgeInsets>,
    /// Material corner geometry (`ButtonThemeData.shape`); only the
    /// top-left radius is portable to the button corner radius.
    pub shape: Option<ShapeSpec>,
    /// Base fill colour (`ButtonThemeData.buttonColor`).
    pub button_color: Option<Color>,
    /// Disabled fill colour (`ButtonThemeData.disabledColor`).
    pub disabled_color: Option<Color>,
    /// Focused fill colour (`ButtonThemeData.focusColor`).
    pub focus_color: Option<Color>,
    /// Hovered fill colour (`ButtonThemeData.hoverColor`).
    pub hover_color: Option<Color>,
    /// Highlighted (pressed) fill colour
    /// (`ButtonThemeData.highlightColor`).
    pub highlight_color: Option<Color>,
    /// Splash tint colour (`ButtonThemeData.splashColor`); feeds the
    /// button style's overlay colour slot.
    pub splash_color: Option<Color>,
    /// Tap-target policy (`ButtonThemeData.materialTapTargetSize`).
    pub tap_target_size: Option<Md3MaterialTapTargetSize>,
    /// Colour-family selector (`ButtonThemeData.textTheme`).
    pub text_theme: Option<Md3ButtonTextTheme>,
}

/// Flutter's `ButtonThemeData` concrete constructor defaults
/// (`button_theme.dart:174-...`): `minWidth 88 dp`, `height 36 dp`.
pub const BUTTON_THEME_DEFAULT_MIN_WIDTH_DP: f32 = 88.0;
/// Flutter's `ButtonThemeData` concrete constructor default height.
pub const BUTTON_THEME_DEFAULT_HEIGHT_DP: f32 = 36.0;

impl Md3ButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.min_width_dp.is_none() {
                self.min_width_dp = fallback.min_width_dp;
            }
            if self.height_dp.is_none() {
                self.height_dp = fallback.height_dp;
            }
            if self.padding.is_none() {
                self.padding = fallback.padding;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.button_color.is_none() {
                self.button_color = fallback.button_color;
            }
            if self.disabled_color.is_none() {
                self.disabled_color = fallback.disabled_color;
            }
            if self.focus_color.is_none() {
                self.focus_color = fallback.focus_color;
            }
            if self.hover_color.is_none() {
                self.hover_color = fallback.hover_color;
            }
            if self.highlight_color.is_none() {
                self.highlight_color = fallback.highlight_color;
            }
            if self.splash_color.is_none() {
                self.splash_color = fallback.splash_color;
            }
            if self.tap_target_size.is_none() {
                self.tap_target_size = fallback.tap_target_size;
            }
            if self.text_theme.is_none() {
                self.text_theme = fallback.text_theme;
            }
        }
        self
    }

    /// Maps the theme onto a button style filling only unset style slots (the
    /// lowest precedence layer under widget style and the variant themes).
    ///
    /// Per-state fills follow Flutter's `getFillColor` (highlight > hover >
    /// focus > button, each falling back to `buttonColor`), the disabled fill
    /// lands on the disabled-background slot, the splash colour on the overlay
    /// slot, and padding/shape on their style slots.
    #[must_use]
    pub fn filled_style(&self, style: Md3ButtonStyle) -> Md3ButtonStyle {
        let mut fill = Md3StateProperty::<Color>::empty();
        if let Some(color) = self.button_color {
            fill = fill.with_default(color);
        }
        if let Some(color) = self.focus_color {
            fill = fill.with_focused(color);
        }
        if let Some(color) = self.hover_color {
            fill = fill.with_hovered(color);
        }
        if let Some(color) = self.highlight_color {
            fill = fill.with_pressed(color);
        }
        let padding = self.padding.map(|insets| {
            Md3StateProperty::constant([insets.left, insets.top, insets.right, insets.bottom])
        });
        let corner_radius_dp = self.shape.map(|shape| shape.radii()[0]);
        let fallback = Md3ButtonStyle {
            background_color: Some(fill),
            disabled_background_color: self.disabled_color,
            overlay_color: self.splash_color,
            padding_dp: padding,
            corner_radius_dp,
            ..Md3ButtonStyle::empty()
        };
        style.filled_from_opt(Some(&fallback))
    }
}

/// Optional drawer theme overrides (`DrawerThemeData`).
///
/// Consumed by the navigation-drawer builder below
/// `navigationDrawerTheme`. `clipBehavior` is deliberately absent
/// (see the module docs).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3DrawerThemeData {
    /// Drawer fill role (`DrawerThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Scrim colour (`DrawerThemeData.scrimColor`).
    pub scrim_color: Option<Color>,
    /// Drawer elevation (`DrawerThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Drawer elevation as a continuous height in dp; wins over
    /// [`Self::elevation`] when set.
    pub elevation_dp: Option<f32>,
    /// Shadow colour (`DrawerThemeData.shadowColor`); routed through
    /// the `ThemeShadowColor` channel.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`DrawerThemeData.surfaceTintColor`),
    /// composited over the fill at the drawer elevation's opacity.
    pub surface_tint_color: Option<Color>,
    /// Start-drawer corner geometry (`DrawerThemeData.shape`); only
    /// the top-left radius is portable to the panel radius.
    pub shape: Option<ShapeSpec>,
    /// End-drawer corner geometry (`DrawerThemeData.endShape`); only
    /// the top-right radius is portable to the panel radius.
    pub end_shape: Option<ShapeSpec>,
    /// Drawer width in dp (`DrawerThemeData.width`, Flutter default
    /// `304`).
    pub width_dp: Option<f32>,
}

impl Md3DrawerThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.scrim_color.is_none() {
                self.scrim_color = fallback.scrim_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.end_shape.is_none() {
                self.end_shape = fallback.end_shape;
            }
            if self.width_dp.is_none() {
                self.width_dp = fallback.width_dp;
            }
        }
        self
    }
}

/// Optional dropdown-menu theme overrides (`DropdownMenuThemeData`,
/// `dropdown_menu_theme.dart:32-...`); consumed by the dropdown
/// builder's attached menu panel and disabled trigger paint.
///
/// Flutter's `textStyle` and `inputDecorationTheme` slots are deliberately
/// absent: the trigger is an `Md3TextField` whose value metrics are fixed by
/// the typography token (no per-field text-style slot) and whose border paint
/// reads the global input-border theme resource /
/// `Md3Theme.input_border_theme`.
///
/// A per-dropdown override would have no paint slot to land on.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3DropdownMenuThemeData {
    /// Attached menu panel style (`DropdownMenuThemeData.menuStyle`).
    pub menu_style: Option<Md3MenuStyleData>,
    /// Disabled trigger colour (`DropdownMenuThemeData.disabledColor`);
    /// paints the disabled caret and supporting text.
    pub disabled_color: Option<Color>,
}

impl Md3DropdownMenuThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.menu_style.is_none() {
                self.menu_style = fallback.menu_style;
            }
            if self.disabled_color.is_none() {
                self.disabled_color = fallback.disabled_color;
            }
        }
        self
    }
}

/// Optional menu-bar theme overrides (`MenuBarThemeData` extends
/// `MenuThemeData`, `menu_bar_theme.dart:44-...`): the bar's own
/// `MenuStyle`. The opened panels keep following
/// [`Md3MenuAnchorThemeData`].
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3MenuBarThemeData {
    /// Bar surface style (`MenuBarThemeData.style`).
    pub style: Option<Md3MenuStyleData>,
}

impl Md3MenuBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback
            && self.style.is_none()
        {
            self.style.clone_from(&fallback.style);
        }
        self
    }
}

/// Optional opened-menu theme overrides (Flutter `MenuThemeData`).
///
/// The style of menus opened by a `SubmenuButton`/`MenuAnchor`,
/// distinct from the popup-menu theme in
/// [`super::component_themes::Md3MenuThemeData`].
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3MenuAnchorThemeData {
    /// Opened panel style (`MenuThemeData.style`).
    pub style: Option<Md3MenuStyleData>,
    /// Submenu arrow glyph (`MenuThemeData.submenuIcon`); Flutter
    /// takes a widget, this crate paints a named material glyph, so
    /// only the glyph name is portable.
    pub submenu_icon_glyph: Option<String>,
}

impl Md3MenuAnchorThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.style.is_none() {
                self.style.clone_from(&fallback.style);
            }
            if self.submenu_icon_glyph.is_none() {
                self.submenu_icon_glyph
                    .clone_from(&fallback.submenu_icon_glyph);
            }
        }
        self
    }
}

/// Optional menu-button theme overrides (`MenuButtonThemeData`,
/// `menu_button_theme.dart:52-...`): the button style override for
/// `SubmenuButton` triggers and `MenuItemButton`s.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3MenuButtonThemeData {
    /// Trigger button style (`MenuButtonThemeData.style`).
    pub style: Option<Md3ButtonStyle>,
}

impl Md3MenuButtonThemeData {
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

/// Optional text-selection theme overrides (`TextSelectionThemeData`,
/// `text_selection_theme.dart:37-...`); consumed by the text-field
/// builder's caret, selection pool, and optional selection handles.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3TextSelectionThemeData {
    /// Caret colour (`TextSelectionThemeData.cursorColor`).
    pub cursor_color: Option<Color>,
    /// Selected-text background colour
    /// (`TextSelectionThemeData.selectionColor`).
    pub selection_color: Option<Color>,
    /// Selection handle colour (`TextSelectionThemeData.selectionHandleColor`).
    pub selection_handle_color: Option<Color>,
}

impl Md3TextSelectionThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.cursor_color.is_none() {
                self.cursor_color = fallback.cursor_color;
            }
            if self.selection_color.is_none() {
                self.selection_color = fallback.selection_color;
            }
            if self.selection_handle_color.is_none() {
                self.selection_handle_color = fallback.selection_handle_color;
            }
        }
        self
    }
}

/// Optional scrollbar theme overrides (`ScrollbarThemeData`).
///
/// Applied onto foundation `ScrollbarVisibility` tracks by the Md3
/// scrollbar sync when the corresponding slot is set (see the
/// module docs for the two deliberately absent fields).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3ScrollbarThemeData {
    /// Whether the thumb is pinned visible (`...thumbVisibility`).
    pub thumb_visibility: Option<bool>,
    /// Resting thickness in dp (`...thickness`; Flutter Material
    /// default `8`, hovered-with-track `12`).
    pub thickness_dp: Option<f32>,
    /// Whether the track paints (`...trackVisibility`).
    pub track_visibility: Option<bool>,
    /// Thumb corner radius in dp (`...radius`).
    pub radius_dp: Option<f32>,
    /// Resting thumb colour (`...thumbColor`).
    pub thumb_color: Option<Color>,
    /// Hovered thumb colour endpoint (`...thumbColor` hovered).
    pub hover_thumb_color: Option<Color>,
    /// Dragged thumb colour endpoint (`...thumbColor` dragged).
    pub drag_thumb_color: Option<Color>,
    /// Track colour (`...trackColor`).
    pub track_color: Option<Color>,
    /// Margin from the cross-axis edge in dp (`...crossAxisMargin`).
    pub cross_axis_margin_dp: Option<f32>,
    /// Margin at both main-axis ends in dp (`...mainAxisMargin`).
    pub main_axis_margin_dp: Option<f32>,
    /// Minimum thumb length in dp (`...minThumbLength`).
    pub min_thumb_length_dp: Option<f32>,
}

impl Md3ScrollbarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.thumb_visibility.is_none() {
                self.thumb_visibility = fallback.thumb_visibility;
            }
            if self.thickness_dp.is_none() {
                self.thickness_dp = fallback.thickness_dp;
            }
            if self.track_visibility.is_none() {
                self.track_visibility = fallback.track_visibility;
            }
            if self.radius_dp.is_none() {
                self.radius_dp = fallback.radius_dp;
            }
            if self.thumb_color.is_none() {
                self.thumb_color = fallback.thumb_color;
            }
            if self.hover_thumb_color.is_none() {
                self.hover_thumb_color = fallback.hover_thumb_color;
            }
            if self.drag_thumb_color.is_none() {
                self.drag_thumb_color = fallback.drag_thumb_color;
            }
            if self.track_color.is_none() {
                self.track_color = fallback.track_color;
            }
            if self.cross_axis_margin_dp.is_none() {
                self.cross_axis_margin_dp = fallback.cross_axis_margin_dp;
            }
            if self.main_axis_margin_dp.is_none() {
                self.main_axis_margin_dp = fallback.main_axis_margin_dp;
            }
            if self.min_thumb_length_dp.is_none() {
                self.min_thumb_length_dp = fallback.min_thumb_length_dp;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3BottomAppBarThemeData, Md3BottomNavigationBarThemeData, Md3ButtonTextTheme,
        Md3ButtonThemeData, Md3DrawerThemeData, Md3DropdownMenuThemeData, Md3MenuAnchorThemeData,
        Md3MenuBarThemeData, Md3MenuButtonThemeData, Md3ScrollbarThemeData,
        Md3TextSelectionThemeData,
    };
    use crate::foundations::color::SemanticToken;
    use bevy::color::Color;

    #[test]
    fn button_text_theme_defaults_match_flutter_button_theme() {
        // `button_theme.dart`: padding 16 (24 for primary), radius
        // 2 (4 for primary); `minWidth 88`, `height 36`.
        assert_eq!(Md3ButtonTextTheme::Normal.horizontal_padding_dp(), 16.0);
        assert_eq!(Md3ButtonTextTheme::Accent.horizontal_padding_dp(), 16.0);
        assert_eq!(Md3ButtonTextTheme::Primary.horizontal_padding_dp(), 24.0);
        assert_eq!(Md3ButtonTextTheme::Normal.corner_radius_dp(), 2.0);
        assert_eq!(Md3ButtonTextTheme::Primary.corner_radius_dp(), 4.0);
        assert_eq!(Md3ButtonTextTheme::default(), Md3ButtonTextTheme::Normal);
    }

    #[test]
    fn rest_theme_defaults_are_empty_and_fill_per_field() {
        // Flutter's `*ThemeData` constructors are all-nullable except
        // `ButtonThemeData`'s concrete size defaults, which this
        // crate models as `Option` plus named constants.
        assert_eq!(Md3BottomAppBarThemeData::default().height_dp, None);
        assert_eq!(
            Md3BottomNavigationBarThemeData::default().background_color,
            None
        );
        assert_eq!(Md3ButtonThemeData::default().min_width_dp, None);
        assert_eq!(Md3DrawerThemeData::default().width_dp, None);
        assert_eq!(Md3DropdownMenuThemeData::default().menu_style, None);
        assert_eq!(Md3MenuBarThemeData::default().style, None);
        assert_eq!(Md3MenuAnchorThemeData::default().style, None);
        assert_eq!(Md3MenuButtonThemeData::default().style, None);
        assert_eq!(Md3TextSelectionThemeData::default().cursor_color, None);
        assert_eq!(Md3ScrollbarThemeData::default().thickness_dp, None);

        let filled = Md3TextSelectionThemeData {
            cursor_color: Some(Color::srgb_u8(0xB0, 0x00, 0x00)),
            ..Md3TextSelectionThemeData::default()
        }
        .filled_from_opt(Some(&Md3TextSelectionThemeData {
            cursor_color: Some(Color::srgb_u8(0x00, 0x00, 0xB0)),
            selection_color: Some(Color::srgb_u8(0x00, 0x80, 0x40)),
            ..Md3TextSelectionThemeData::default()
        }));
        assert_eq!(filled.cursor_color, Some(Color::srgb_u8(0xB0, 0x00, 0x00)));
        assert_eq!(
            filled.selection_color,
            Some(Color::srgb_u8(0x00, 0x80, 0x40))
        );

        let bar = Md3BottomNavigationBarThemeData {
            background_color: Some(SemanticToken::Surface),
            ..Md3BottomNavigationBarThemeData::default()
        }
        .filled_from_opt(Some(&Md3BottomNavigationBarThemeData {
            background_color: Some(SemanticToken::Error),
            show_selected_labels: Some(true),
            ..Md3BottomNavigationBarThemeData::default()
        }));
        assert_eq!(bar.background_color, Some(SemanticToken::Surface));
        assert_eq!(bar.show_selected_labels, Some(true));
    }
}
