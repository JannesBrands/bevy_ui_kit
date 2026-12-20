//! Component theme-data resources (WP-20-1 / re-audit-3 F03).
//!
//! Flutter carries one `*ThemeData` per component in `ThemeData` fields
//! (`theme_data.dart:576-579`, e.g. `sliderTheme`, `tabBarTheme`) and the
//! matching `material/*_theme.dart` file, and every widget resolves its
//! properties as `widget > theme > M3 defaults`
//! (`checkbox_theme.dart`, `card_theme.dart`, …). This module is the
//! Bevy-idiomatic equivalent for the components the re-audit lists
//! (`AppBar`, Card, Dialog, Chip, `TabBar`, `NavigationBar`, FAB, Menu,
//! plus Divider from WP-21-1/D4): each type is a plain [`Resource`] whose
//! fields are `None` by default, and
//! the component builders accept it through a fluent `theme_data(…)`
//! method and resolve it under the widget's own parameters via
//! `resolve_state_property` (colour slots) or the plain
//! `widget.or(theme).unwrap_or(default)` chain (shape/elevation/style
//! slots).
//!
//! Spawns have no `World` access (see `toggles/checkbox.rs`), so
//! hosts carry the theme either as a clone on the builder
//! (`theme_data(…)`, WP-20-1) or — since WP-24-5 — as a field of
//! [`Md3Theme`](super::theme::Md3Theme) (`ThemeData.cardTheme` et
//! al.), which every builder receives at spawn and reads under its
//! own `theme_data` clone: `widget > builder theme > Md3Theme field >
//! M3 default`, with per-state fallthrough between the widget
//! property and the effective theme property. Inserting the
//! standalone resource alone stays inert (no `World` access at
//! spawn); it remains the value type both carriers use. Runtime
//! repaint keeps working because the resolved tokens land on the
//! existing `Theme*Color` / `ThemeShape` / `ThemeElevation`
//! bindings. Only Bevy-portable Flutter fields are modelled; fields
//! Bevy cannot carry (e.g. `shadowColor` on surfaces without a
//! shadow channel) are deliberately absent instead of silently
//! stored. The additional component
//! types live in [`super::component_themes_more`]; the per-type
//! `ThemeData.lerp` counterparts live in
//! [`super::component_theme_lerp`].

use super::color::SemanticToken;
use super::elevation::ElevationLevel;
use super::shape::ShapeSpec;
use super::state_property::Md3StateProperty;
use super::typography::TypeScaleToken;
use crate::components::containment::{Md3CardClipBehavior, Md3DialogClipBehavior};
use crate::components::navigation::destinations::{
    Md3NavigationLabelBehavior, Md3TabAlignment, Md3TabIndicatorAnimation, Md3TabIndicatorSize,
};
use crate::core::layout::Md3EdgeInsets;
use bevy::color::Color;
use bevy::ecs::resource::Resource;
use bevy::ui::UiRect;
use bevy_ui_foundation::MouseCursor;

/// Optional app-bar theme overrides (`AppBarThemeData`,
/// `app_bar_theme.dart:419-449` simplified to the Bevy-portable fields).
///
/// Absent resource (the default) leaves the M3 defaults untouched:
/// surface fill, `onSurface` title, `titleLarge` title style.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3AppBarThemeData {
    /// Container colour (`AppBarThemeData.backgroundColor`); an explicit
    /// bar background then wins over the scrolled-under fill in every
    /// state.
    pub background_color: Option<Md3StateProperty<SemanticToken>>,
    /// Foreground colour (`AppBarThemeData.foregroundColor`) applied to
    /// the title text.
    pub foreground_color: Option<Md3StateProperty<SemanticToken>>,
    /// Title type scale (`AppBarThemeData.titleTextStyle`); only the
    /// scale token is portable, colour stays in `foreground_color`.
    pub title_text_style: Option<TypeScaleToken>,
    /// Leading icon role (`AppBarThemeData.iconTheme` colour).
    pub icon_theme: Option<SemanticToken>,
    /// Trailing actions icon role (`AppBarThemeData.actionsIconTheme`
    /// colour).
    pub actions_icon_theme: Option<SemanticToken>,
    /// Toolbar height in dp (`AppBarThemeData.toolbarHeight`).
    pub toolbar_height_dp: Option<f32>,
    /// Resting elevation (`AppBarThemeData.elevation`,
    /// `app_bar_theme.dart:424-425`, md-nav WP-26-6/NAV-02); resolved
    /// onto the bar root's `ThemeElevation` under the widget elevation.
    pub elevation: Option<ElevationLevel>,
    /// Resting elevation as a continuous height in dp (Flutter's
    /// `elevation` double); wins over [`Self::elevation`] when set.
    pub elevation_dp: Option<f32>,
    /// Elevation while content is scrolled under
    /// (`AppBarThemeData.scrolledUnderElevation`); unset falls back to
    /// the resting elevation (the crate keeps its tonal
    /// `surface` → `surfaceContainer` swap as the default instead of
    /// Flutter's implicit 3 dp scrolled-under rung).
    pub scrolled_under_elevation: Option<ElevationLevel>,
    /// Scrolled-under elevation as a continuous height in dp; wins
    /// over [`Self::scrolled_under_elevation`] when set.
    pub scrolled_under_elevation_dp: Option<f32>,
    /// Shadow colour (`AppBarThemeData.shadowColor`); routed through
    /// the `ThemeShadowColor` elevation channel on the bar root.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`AppBarThemeData.surfaceTintColor`),
    /// composited over the fill at the effective elevation opacity.
    pub surface_tint_color: Option<Color>,
}

/// Optional card theme overrides (`CardThemeData`, `card_theme.dart:247-265`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3CardThemeData {
    /// Card fill (`CardThemeData.color`).
    pub color: Option<Md3StateProperty<SemanticToken>>,
    /// Resting elevation (`CardThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Resting elevation as a continuous height in dp (Flutter's
    /// `elevation` double, `card.dart:185`); wins over
    /// [`Self::elevation`] when set (WP-27-2/F30).
    pub elevation_dp: Option<f32>,
    /// Corner geometry (`CardThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Outer margin (`CardThemeData.margin`).
    pub margin: Option<Md3EdgeInsets>,
    /// Shadow colour (`CardThemeData.shadowColor`); routed through the
    /// existing `ThemeShadowColor` elevation channel.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`CardThemeData.surfaceTintColor`,
    /// `card_theme.dart:255-256`), composited over the fill at the
    /// card's elevation opacity; unset keeps the transparent default.
    pub surface_tint_color: Option<Color>,
    /// Clip behaviour (`CardThemeData.clipBehavior`,
    /// `card_theme.dart:246-247`); unset keeps `Clip.none`.
    pub clip_behavior: Option<Md3CardClipBehavior>,
}

/// Optional dialog theme overrides (`DialogThemeData`,
/// `dialog_theme.dart:355-398` simplified).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3DialogThemeData {
    /// Surface fill (`DialogThemeData.backgroundColor`).
    pub background_color: Option<Md3StateProperty<SemanticToken>>,
    /// Elevation (`DialogThemeData.elevation`); full-screen dialogs keep
    /// their pinned level 0 unless a widget/theme value says otherwise.
    pub elevation: Option<ElevationLevel>,
    /// Elevation as a continuous height in dp (Flutter's `elevation`
    /// double); wins over [`Self::elevation`] when set (WP-27-2/F30).
    pub elevation_dp: Option<f32>,
    /// Corner geometry (`DialogThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Barrier (scrim) colour (`DialogThemeData.barrierColor`).
    pub barrier_color: Option<Color>,
    /// Shadow colour (`DialogThemeData.shadowColor`).
    pub shadow_color: Option<Color>,
    /// Viewport inset padding (`DialogThemeData.insetPadding`).
    pub inset_padding: Option<Md3EdgeInsets>,
    /// Surface tint colour (`DialogThemeData.surfaceTintColor`,
    /// `dialog_theme.dart:364`), composited over the fill at the
    /// dialog's elevation opacity; unset keeps the transparent default.
    pub surface_tint_color: Option<Color>,
    /// Clip behaviour (`DialogThemeData.clipBehavior`,
    /// `dialog_theme.dart:393`); unset keeps `Clip.none`.
    pub clip_behavior: Option<Md3DialogClipBehavior>,
    /// Actions-row padding (`DialogThemeData.actionsPadding`,
    /// `dialog_theme.dart:381`); unset keeps the M3 L/R/B-24 default.
    pub actions_padding: Option<Md3EdgeInsets>,
    /// Minimum width in dp (`DialogThemeData.constraints.minWidth`,
    /// `dialog_theme.dart:398`); unset keeps the 280 dp default.
    pub min_width_dp: Option<f32>,
    /// Minimum height in dp (`DialogThemeData.constraints.minHeight`);
    /// unset imposes no minimum.
    pub min_height_dp: Option<f32>,
    /// Maximum height in dp (`DialogThemeData.constraints.maxHeight`);
    /// unset imposes no user cap (the internal scrim cap applies).
    pub max_height_dp: Option<f32>,
}

/// Optional chip theme overrides (`ChipThemeData`, `chip_theme.dart:288-457`
/// simplified to the slots the chip builder resolves).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3ChipThemeData {
    /// Container colour (`ChipThemeData.backgroundColor`, resolved
    /// against the selected state; disabled chips keep the M3 disabled
    /// tint unless [`Self::disabled_color`] or [`Self::selected_color`]
    /// overrides it).
    pub background_color: Option<Md3StateProperty<SemanticToken>>,
    /// Checkmark colour (`ChipThemeData.checkmarkColor`).
    pub checkmark_color: Option<Md3StateProperty<SemanticToken>>,
    /// Label type scale (`ChipThemeData.labelStyle`); only the scale
    /// token is portable.
    pub label_style: Option<TypeScaleToken>,
    /// Corner geometry (`ChipThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Resting elevation (`ChipThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Disabled container colour (`ChipThemeData.disabledColor`): a
    /// concrete colour that overrides the framework disabled 12 % tint
    /// while disabled (a disabled selected chip prefers
    /// [`Self::selected_color`] when set, matching Flutter's
    /// `_IndividualOverrides` resolution).
    pub disabled_color: Option<Color>,
    /// Selected container colour (`ChipThemeData.selectedColor`): a
    /// concrete colour that overrides the framework selected fill while
    /// selected (`_IndividualOverrides`).
    pub selected_color: Option<Color>,
    /// Elevation while pressed (`ChipThemeData.pressElevation`), mapped
    /// onto the pressed slot of the chip's `Md3BaseElevation` binding.
    /// Unset keeps the tappable chip kinds' `1 dp` default.
    pub press_elevation: Option<ElevationLevel>,
}

/// Four optional dp bounds mirroring a Flutter `BoxConstraints` slot on
/// a FAB theme (`FloatingActionButtonThemeData.sizeConstraints` and its
/// per-type siblings, `floating_action_button_theme.dart:151-165`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3FabSizeConstraints {
    /// Minimum width in dp.
    pub min_width_dp: Option<f32>,
    /// Maximum width in dp.
    pub max_width_dp: Option<f32>,
    /// Minimum height in dp.
    pub min_height_dp: Option<f32>,
    /// Maximum height in dp.
    pub max_height_dp: Option<f32>,
}

impl Md3FabSizeConstraints {
    /// Creates empty constraints (no bounds).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            min_width_dp: None,
            max_width_dp: None,
            min_height_dp: None,
            max_height_dp: None,
        }
    }

    /// Creates tight constraints pinning both axes to the given extents
    /// (Flutter's `BoxConstraints.tightFor(width: …, height: …)`).
    #[must_use]
    pub const fn tight(width_dp: f32, height_dp: f32) -> Self {
        Self {
            min_width_dp: Some(width_dp),
            max_width_dp: Some(width_dp),
            min_height_dp: Some(height_dp),
            max_height_dp: Some(height_dp),
        }
    }

    /// Returns a repaired copy: negative/non-finite bounds drop to
    /// `None`, and an inverted min/max pair repairs to the min bound
    /// (the same rule as `Md3InputDecorationConstraints::sanitised`).
    #[must_use]
    pub const fn sanitised(self) -> Self {
        const fn bound(value: Option<f32>) -> Option<f32> {
            match value {
                Some(value) if value.is_finite() && value >= 0.0 => Some(value),
                _ => None,
            }
        }
        let mut sanitised = Self {
            min_width_dp: bound(self.min_width_dp),
            max_width_dp: bound(self.max_width_dp),
            min_height_dp: bound(self.min_height_dp),
            max_height_dp: bound(self.max_height_dp),
        };
        if let (Some(min), Some(max)) = (sanitised.min_width_dp, sanitised.max_width_dp)
            && max < min
        {
            sanitised.max_width_dp = Some(min);
        }
        if let (Some(min), Some(max)) = (sanitised.min_height_dp, sanitised.max_height_dp)
            && max < min
        {
            sanitised.max_height_dp = Some(min);
        }
        sanitised
    }
}

/// Optional tab-bar theme overrides (`TabBarThemeData`, WP-31/NAV-01).
///
/// Flutter field list (`tab_bar_theme.dart:340-429`) simplified to the
/// Bevy-portable slots; the custom `indicator` decoration and
/// `splashFactory` have no portable equivalent and stay unmodelled.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3TabBarThemeData {
    /// Selected label colour (`TabBarThemeData.labelColor`), resolved
    /// against the selected interaction state.
    pub label_color: Option<Md3StateProperty<SemanticToken>>,
    /// Unselected label colour (`TabBarThemeData.unselectedLabelColor`),
    /// resolved against the resting interaction state.
    pub unselected_label_color: Option<Md3StateProperty<SemanticToken>>,
    /// Divider colour (`TabBarThemeData.dividerColor`).
    pub divider_color: Option<Md3StateProperty<SemanticToken>>,
    /// Active-indicator fill (`TabBarThemeData.indicatorColor`),
    /// resolved against the selected interaction state and carried on
    /// the strip's `Md3TabsStyle`.
    pub indicator_color: Option<Md3StateProperty<SemanticToken>>,
    /// Indicator trim (`TabBarThemeData.indicatorSize`).
    pub indicator_size: Option<Md3TabIndicatorSize>,
    /// Indicator animation (`TabBarThemeData.indicatorAnimation`).
    pub indicator_animation: Option<Md3TabIndicatorAnimation>,
    /// Divider thickness in dp (`TabBarThemeData.dividerHeight`);
    /// `0.0` removes the divider.
    pub divider_height_dp: Option<f32>,
    /// Horizontal label padding in dp (`TabBarThemeData.labelPadding`
    /// horizontal component; default 16 dp).
    pub label_padding_dp: Option<f32>,
    /// Selected label type scale (`TabBarThemeData.labelStyle`); only
    /// the scale token is portable.
    pub label_style: Option<TypeScaleToken>,
    /// Unselected label type scale
    /// (`TabBarThemeData.unselectedLabelStyle`).
    pub unselected_label_style: Option<TypeScaleToken>,
    /// State overlay colour (`TabBarThemeData.overlayColor`, concrete
    /// colour form), carried on the strip's `Md3TabsStyle` for the
    /// state-layer sync.
    pub overlay_color: Option<Color>,
    /// Tab mouse cursor (`TabBarThemeData.mouseCursor`), resolved
    /// onto every tab slot's `Md3MouseCursor` under the clickable
    /// default.
    pub mouse_cursor: Option<Md3StateProperty<MouseCursor>>,
    /// Strip alignment (`TabBarThemeData.tabAlignment`).
    pub tab_alignment: Option<Md3TabAlignment>,
    /// Strip-local text scale (`TabBarThemeData.textScaler` portable
    /// scalar form).
    pub text_scale: Option<f32>,
    /// Splash clipping radius in dp
    /// (`TabBarThemeData.splashBorderRadius` uniform component),
    /// applied to every tab slot's corner radius.
    pub splash_border_radius_dp: Option<f32>,
}

/// Optional navigation-bar theme overrides (`NavigationBarThemeData`,
/// `navigation_bar_theme.dart:42-98` simplified to the Bevy-portable
/// slots; WP-31/NAV-01 completes the Flutter field list).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3NavigationBarThemeData {
    /// Container colour (`NavigationBarThemeData.backgroundColor`).
    pub background_color: Option<Md3StateProperty<SemanticToken>>,
    /// Active-indicator fill (`NavigationBarThemeData.indicatorColor`).
    pub indicator_color: Option<Md3StateProperty<SemanticToken>>,
    /// Bar height in dp (`NavigationBarThemeData.height`).
    pub height_dp: Option<f32>,
    /// Destination label type scale
    /// (`NavigationBarThemeData.labelTextStyle`); only the scale token
    /// is portable.
    pub label_text_style: Option<TypeScaleToken>,
    /// Bar elevation as a continuous height in dp
    /// (`NavigationBarThemeData.elevation` double); opts the
    /// shadow-free M3 bar into a real shadow, under any explicit
    /// widget elevation and over the legacy bottom-bar theme.
    pub elevation_dp: Option<f32>,
    /// Shadow colour (`NavigationBarThemeData.shadowColor`), routed
    /// through the `ThemeShadowColor` elevation channel.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`NavigationBarThemeData.surfaceTintColor`),
    /// composited over the fill at the bar elevation's opacity.
    pub surface_tint_color: Option<Color>,
    /// Active-indicator corner geometry
    /// (`NavigationBarThemeData.indicatorShape`); the uniform radius
    /// is the portable component.
    pub indicator_shape: Option<ShapeSpec>,
    /// Destination icon colour property
    /// (`NavigationBarThemeData.iconTheme` colour part), resolved
    /// against the selected/resting states.
    pub icon_theme_color: Option<Md3StateProperty<SemanticToken>>,
    /// Destination label colour property (state-resolved form of the
    /// label ink), resolved against the selected/resting states.
    pub label_color: Option<Md3StateProperty<SemanticToken>>,
    /// Destination state overlay colour
    /// (`NavigationBarThemeData.overlayColor`), carried on the bar
    /// style for the state-layer sync.
    pub overlay_color: Option<Md3StateProperty<Color>>,
    /// Destination label visibility (`NavigationBarThemeData.labelBehavior`).
    pub label_behavior: Option<Md3NavigationLabelBehavior>,
    /// Destination label top padding in dp
    /// (`NavigationBarThemeData.labelPadding` top component; Flutter's
    /// M3 default is 4 dp).
    pub label_padding_dp: Option<f32>,
}

/// Optional floating-action-button theme overrides
/// (`FloatingActionButtonThemeData`,
/// `floating_action_button_theme.dart:71-148`).
///
/// Completed in WP-24-6/B02: the focused elevation and the
/// focus/hover/splash overlay colours (`focusColor`/`hoverColor`/
/// `splashColor`, concrete colours in Flutter) resolve under the
/// FAB spec's own fields of the same names, and `iconSize` /
/// `enableFeedback` fill the matching spec slots. WP-28-1/B02 adds
/// the `sizeConstraints` family (`sizeConstraints`/
/// `smallSizeConstraints`/`largeSizeConstraints`/
/// `extendedSizeConstraints`), `extendedPadding`,
/// `extendedTextStyle`, and `extendedIconLabelSpacing` resolved at
/// spawn under the FAB spec's own fields; `mouseCursor` follows the
/// backend marker derivation.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3FloatingActionButtonThemeData {
    /// Container colour (`FloatingActionButtonThemeData.backgroundColor`).
    pub background_color: Option<Md3StateProperty<SemanticToken>>,
    /// Icon/label colour (`FloatingActionButtonThemeData.foregroundColor`).
    pub foreground_color: Option<Md3StateProperty<SemanticToken>>,
    /// Focused overlay colour (`FloatingActionButtonThemeData.focusColor`).
    pub focus_color: Option<Color>,
    /// Hovered overlay colour (`FloatingActionButtonThemeData.hoverColor`).
    pub hover_color: Option<Color>,
    /// Pressed overlay colour (`FloatingActionButtonThemeData.splashColor`).
    pub splash_color: Option<Color>,
    /// Resting elevation (`FloatingActionButtonThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Focused elevation (`FloatingActionButtonThemeData.focusElevation`).
    pub focused_elevation: Option<ElevationLevel>,
    /// Hover elevation (`FloatingActionButtonThemeData.hoverElevation`).
    pub hover_elevation: Option<ElevationLevel>,
    /// Pressed elevation (`FloatingActionButtonThemeData.highlightElevation`).
    pub pressed_elevation: Option<ElevationLevel>,
    /// Disabled elevation (`FloatingActionButtonThemeData.disabledElevation`).
    pub disabled_elevation: Option<ElevationLevel>,
    /// Corner geometry (`FloatingActionButtonThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Icon glyph edge length in logical pixels
    /// (`FloatingActionButtonThemeData.iconSize`).
    pub icon_size_dp: Option<f32>,
    /// Whether activation emits the foundation feedback request
    /// (`FloatingActionButtonThemeData.enableFeedback`).
    pub enable_feedback: Option<bool>,
    /// Default size constraints (`FloatingActionButtonThemeData.sizeConstraints`)
    /// for standard and medium FABs; unset keeps the tier diameter.
    pub size_constraints: Option<Md3FabSizeConstraints>,
    /// Small-FAB size constraints (`smallSizeConstraints`); unset keeps
    /// the 40 dp tier diameter.
    pub small_size_constraints: Option<Md3FabSizeConstraints>,
    /// Large-FAB size constraints (`largeSizeConstraints`); unset keeps
    /// the 96 dp tier diameter.
    pub large_size_constraints: Option<Md3FabSizeConstraints>,
    /// Extended-FAB size constraints (`extendedSizeConstraints`); unset
    /// keeps the tier height.
    pub extended_size_constraints: Option<Md3FabSizeConstraints>,
    /// Extended-FAB content padding (`extendedPadding`). The left/right
    /// edges are logical start/end and mirror under RTL; unset keeps the
    /// tier's `[start, end]` padding.
    pub extended_padding: Option<Md3EdgeInsets>,
    /// Extended-FAB label type scale (`extendedTextStyle`); only the
    /// scale token is portable. Unset keeps the tier's label token.
    pub extended_text_style: Option<TypeScaleToken>,
    /// Extended-FAB icon-to-label spacing in dp
    /// (`extendedIconLabelSpacing`); unset keeps Flutter's `8 dp`.
    pub extended_icon_label_spacing: Option<f32>,
    /// FAB mouse cursor property
    /// (`FloatingActionButtonThemeData.mouseCursor`,
    /// `floating_action_button_theme.dart:148`); resolved under the
    /// widget's own `mouseCursor` and over the adaptive default.
    pub mouse_cursor: Option<Md3StateProperty<MouseCursor>>,
}

/// Optional popup-menu theme overrides (`PopupMenuThemeData`,
/// `popup_menu_theme.dart:66-112` simplified).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3MenuThemeData {
    /// Panel fill (`PopupMenuThemeData.color`).
    pub background_color: Option<Md3StateProperty<SemanticToken>>,
    /// Panel elevation (`PopupMenuThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Panel elevation as a continuous height in dp (Flutter's
    /// `elevation` double, `popup_menu.dart:1813-1838`); wins over
    /// [`Self::elevation`] when set (WP-27-2/F30).
    pub elevation_dp: Option<f32>,
    /// Panel corner geometry (`PopupMenuThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Panel padding (`PopupMenuThemeData.menuPadding`).
    pub menu_padding: Option<UiRect>,
}

/// Optional divider theme overrides (`DividerThemeData`,
/// `divider_theme.dart:53-74`; WP-21-1/D4 surface rest).
///
/// All fields are plain values (no state properties in Flutter), so the
/// type stays `Copy` and can ride on the `Copy` divider builder. The
/// hairline colour is a semantic role here, mirroring the divider
/// builder's token-based colour path; an explicit widget colour still
/// wins over both.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3DividerThemeData {
    /// Hairline colour role (`DividerThemeData.color`).
    pub color: Option<SemanticToken>,
    /// Reserved extent in dp (`DividerThemeData.space`).
    pub space_dp: Option<f32>,
    /// Line thickness in dp (`DividerThemeData.thickness`); `0.0` keeps
    /// the one-device-pixel hairline contract.
    pub thickness_dp: Option<f32>,
    /// Leading inset in dp (`DividerThemeData.indent`).
    pub indent_dp: Option<f32>,
    /// Trailing inset in dp (`DividerThemeData.endIndent`).
    pub end_indent_dp: Option<f32>,
    /// Hairline corner radius in dp (`DividerThemeData.radius`); only the
    /// uniform radius is portable to `bevy_ui`'s `BorderRadius::all`.
    pub radius_dp: Option<f32>,
}

// Per-field builder-over-theme composition (WP-24-5): a builder's
// `theme_data` clone wins field by field, the `Md3Theme` field fills
// the gaps. State-property fields fall through per state through
// `resolve_state_property` between the widget property and the
// effective theme assembled here.

impl Md3AppBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color.clone_from(&fallback.background_color);
            }
            if self.foreground_color.is_none() {
                self.foreground_color.clone_from(&fallback.foreground_color);
            }
            if self.title_text_style.is_none() {
                self.title_text_style = fallback.title_text_style;
            }
            if self.icon_theme.is_none() {
                self.icon_theme = fallback.icon_theme;
            }
            if self.actions_icon_theme.is_none() {
                self.actions_icon_theme = fallback.actions_icon_theme;
            }
            if self.toolbar_height_dp.is_none() {
                self.toolbar_height_dp = fallback.toolbar_height_dp;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.scrolled_under_elevation.is_none() {
                self.scrolled_under_elevation = fallback.scrolled_under_elevation;
            }
            if self.scrolled_under_elevation_dp.is_none() {
                self.scrolled_under_elevation_dp = fallback.scrolled_under_elevation_dp;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
        }
        self
    }
}

impl Md3CardThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.color.is_none() {
                self.color.clone_from(&fallback.color);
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
            if self.margin.is_none() {
                self.margin = fallback.margin;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.clip_behavior.is_none() {
                self.clip_behavior = fallback.clip_behavior;
            }
        }
        self
    }
}

impl Md3DialogThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color.clone_from(&fallback.background_color);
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
            if self.barrier_color.is_none() {
                self.barrier_color = fallback.barrier_color;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.inset_padding.is_none() {
                self.inset_padding = fallback.inset_padding;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.clip_behavior.is_none() {
                self.clip_behavior = fallback.clip_behavior;
            }
            if self.actions_padding.is_none() {
                self.actions_padding = fallback.actions_padding;
            }
            if self.min_width_dp.is_none() {
                self.min_width_dp = fallback.min_width_dp;
            }
            if self.min_height_dp.is_none() {
                self.min_height_dp = fallback.min_height_dp;
            }
            if self.max_height_dp.is_none() {
                self.max_height_dp = fallback.max_height_dp;
            }
        }
        self
    }
}

impl Md3ChipThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color.clone_from(&fallback.background_color);
            }
            if self.checkmark_color.is_none() {
                self.checkmark_color.clone_from(&fallback.checkmark_color);
            }
            if self.label_style.is_none() {
                self.label_style = fallback.label_style;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.disabled_color.is_none() {
                self.disabled_color = fallback.disabled_color;
            }
            if self.selected_color.is_none() {
                self.selected_color = fallback.selected_color;
            }
            if self.press_elevation.is_none() {
                self.press_elevation = fallback.press_elevation;
            }
        }
        self
    }
}

impl Md3TabBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.label_color.is_none() {
                self.label_color.clone_from(&fallback.label_color);
            }
            if self.unselected_label_color.is_none() {
                self.unselected_label_color
                    .clone_from(&fallback.unselected_label_color);
            }
            if self.divider_color.is_none() {
                self.divider_color.clone_from(&fallback.divider_color);
            }
            if self.indicator_color.is_none() {
                self.indicator_color.clone_from(&fallback.indicator_color);
            }
            if self.indicator_size.is_none() {
                self.indicator_size = fallback.indicator_size;
            }
            if self.indicator_animation.is_none() {
                self.indicator_animation = fallback.indicator_animation;
            }
            if self.divider_height_dp.is_none() {
                self.divider_height_dp = fallback.divider_height_dp;
            }
            if self.label_padding_dp.is_none() {
                self.label_padding_dp = fallback.label_padding_dp;
            }
            if self.label_style.is_none() {
                self.label_style = fallback.label_style;
            }
            if self.unselected_label_style.is_none() {
                self.unselected_label_style = fallback.unselected_label_style;
            }
            if self.overlay_color.is_none() {
                self.overlay_color = fallback.overlay_color;
            }
            if self.mouse_cursor.is_none() {
                self.mouse_cursor.clone_from(&fallback.mouse_cursor);
            }
            if self.tab_alignment.is_none() {
                self.tab_alignment = fallback.tab_alignment;
            }
            if self.text_scale.is_none() {
                self.text_scale = fallback.text_scale;
            }
            if self.splash_border_radius_dp.is_none() {
                self.splash_border_radius_dp = fallback.splash_border_radius_dp;
            }
        }
        self
    }
}

impl Md3NavigationBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color.clone_from(&fallback.background_color);
            }
            if self.indicator_color.is_none() {
                self.indicator_color.clone_from(&fallback.indicator_color);
            }
            if self.height_dp.is_none() {
                self.height_dp = fallback.height_dp;
            }
            if self.label_text_style.is_none() {
                self.label_text_style = fallback.label_text_style;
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
            if self.indicator_shape.is_none() {
                self.indicator_shape = fallback.indicator_shape;
            }
            if self.icon_theme_color.is_none() {
                self.icon_theme_color.clone_from(&fallback.icon_theme_color);
            }
            if self.label_color.is_none() {
                self.label_color.clone_from(&fallback.label_color);
            }
            if self.overlay_color.is_none() {
                self.overlay_color.clone_from(&fallback.overlay_color);
            }
            if self.label_behavior.is_none() {
                self.label_behavior = fallback.label_behavior;
            }
            if self.label_padding_dp.is_none() {
                self.label_padding_dp = fallback.label_padding_dp;
            }
        }
        self
    }
}

impl Md3FloatingActionButtonThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color.clone_from(&fallback.background_color);
            }
            if self.foreground_color.is_none() {
                self.foreground_color.clone_from(&fallback.foreground_color);
            }
            if self.focus_color.is_none() {
                self.focus_color = fallback.focus_color;
            }
            if self.hover_color.is_none() {
                self.hover_color = fallback.hover_color;
            }
            if self.splash_color.is_none() {
                self.splash_color = fallback.splash_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.focused_elevation.is_none() {
                self.focused_elevation = fallback.focused_elevation;
            }
            if self.hover_elevation.is_none() {
                self.hover_elevation = fallback.hover_elevation;
            }
            if self.pressed_elevation.is_none() {
                self.pressed_elevation = fallback.pressed_elevation;
            }
            if self.disabled_elevation.is_none() {
                self.disabled_elevation = fallback.disabled_elevation;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.icon_size_dp.is_none() {
                self.icon_size_dp = fallback.icon_size_dp;
            }
            if self.enable_feedback.is_none() {
                self.enable_feedback = fallback.enable_feedback;
            }
            if self.size_constraints.is_none() {
                self.size_constraints = fallback.size_constraints;
            }
            if self.small_size_constraints.is_none() {
                self.small_size_constraints = fallback.small_size_constraints;
            }
            if self.large_size_constraints.is_none() {
                self.large_size_constraints = fallback.large_size_constraints;
            }
            if self.extended_size_constraints.is_none() {
                self.extended_size_constraints = fallback.extended_size_constraints;
            }
            if self.extended_padding.is_none() {
                self.extended_padding = fallback.extended_padding;
            }
            if self.extended_text_style.is_none() {
                self.extended_text_style = fallback.extended_text_style;
            }
            if self.extended_icon_label_spacing.is_none() {
                self.extended_icon_label_spacing = fallback.extended_icon_label_spacing;
            }
            if self.mouse_cursor.is_none() {
                self.mouse_cursor = fallback.mouse_cursor;
            }
        }
        self
    }
}

impl Md3MenuThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color.clone_from(&fallback.background_color);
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
            if self.menu_padding.is_none() {
                self.menu_padding = fallback.menu_padding;
            }
        }
        self
    }
}

impl Md3DividerThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.color.is_none() {
                self.color = fallback.color;
            }
            if self.space_dp.is_none() {
                self.space_dp = fallback.space_dp;
            }
            if self.thickness_dp.is_none() {
                self.thickness_dp = fallback.thickness_dp;
            }
            if self.indent_dp.is_none() {
                self.indent_dp = fallback.indent_dp;
            }
            if self.end_indent_dp.is_none() {
                self.end_indent_dp = fallback.end_indent_dp;
            }
            if self.radius_dp.is_none() {
                self.radius_dp = fallback.radius_dp;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3AppBarThemeData, Md3CardThemeData, Md3ChipThemeData, Md3DialogThemeData,
        Md3DividerThemeData, Md3FloatingActionButtonThemeData, Md3MenuThemeData,
        Md3NavigationBarThemeData, Md3TabBarThemeData,
    };
    use crate::core::interaction::Md3InteractionState;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};

    #[test]
    fn component_theme_defaults_are_empty() {
        // Every field defaults to `None` (= M3 default), matching
        // Flutter's all-nullable `*ThemeData` constructors
        // (`card_theme.dart:247-265` et al.).
        assert_eq!(Md3AppBarThemeData::default().background_color, None);
        assert_eq!(
            Md3AppBarThemeData::default().title_text_style,
            None,
            "app bar title style falls back to titleLarge"
        );
        assert_eq!(Md3CardThemeData::default().shape, None);
        assert_eq!(Md3DialogThemeData::default().barrier_color, None);
        assert_eq!(Md3ChipThemeData::default().elevation, None);
        assert_eq!(Md3TabBarThemeData::default().label_color, None);
        assert_eq!(Md3NavigationBarThemeData::default().height_dp, None);
        assert_eq!(
            Md3FloatingActionButtonThemeData::default().shape,
            None,
            "FAB shape falls back to the size-tier radius"
        );
        assert_eq!(Md3MenuThemeData::default().menu_padding, None);
        assert_eq!(Md3DividerThemeData::default().color, None);
        assert_eq!(Md3DividerThemeData::default().thickness_dp, None);
    }

    #[test]
    fn theme_state_property_resolves_per_state() {
        // Flutter resolves `WidgetStateProperty` slots against the live
        // widget state (`widget_state.dart:168-218`): a selected entry
        // wins only while selected, the default otherwise.
        let theme = Md3TabBarThemeData {
            label_color: Some(
                Md3StateProperty::constant(SemanticToken::Primary)
                    .with_selected(SemanticToken::Tertiary),
            ),
            ..Md3TabBarThemeData::default()
        };
        let selected = Md3InteractionState {
            selected: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            resolve_state_property(None, theme.label_color.as_ref(), selected),
            Some(&SemanticToken::Tertiary)
        );
        assert_eq!(
            resolve_state_property(None, theme.label_color.as_ref(), Md3InteractionState::new()),
            Some(&SemanticToken::Primary)
        );
    }
}
