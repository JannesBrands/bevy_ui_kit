//! Shared per-destination presentation options (split from `spawn.rs`
//! for the 1,000-line limit, WP-31/NAV-01).

use super::model::{
    Md3NavigationLabelBehavior, Md3NavigationRailLabelType, Md3NavigationRailStyle,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::typography::TypeScaleToken;
use bevy::color::Color;

/// Optional presentation shared by every destination of one surface.
#[derive(Debug, Clone, Copy)]
pub(super) struct Md3DestinationOptions {
    /// Label visibility rule of a navigation bar.
    pub(super) label_behavior: Md3NavigationLabelBehavior,
    /// Active-indicator fill role.
    pub(super) indicator: SemanticToken,
    /// Whether a selected destination paints an indicator pill.
    pub(super) use_indicator: bool,
    /// Label rule of a collapsed rail.
    pub(super) rail_label_type: Md3NavigationRailLabelType,
    /// Optional type-scale override of a navigation-bar label.
    pub(super) label_style: Option<TypeScaleToken>,
    /// Total destination count, for `Tab x of y` descriptions (WP-2).
    pub(super) total: usize,
    /// Selected icon/label colour override (WP-26-11/MAT-01:
    /// `BottomNavigationBarThemeData.selectedItemColor` /
    /// `selectedIconTheme` colour, bar layout only).
    pub(super) selected_item_color: Option<SemanticToken>,
    /// Unselected icon/label colour override (bar layout only).
    pub(super) unselected_item_color: Option<SemanticToken>,
    /// Selected icon colour override (`iconTheme` theme slots,
    /// WP-31/NAV-01); wins over `selected_item_color` for the icon.
    pub(super) selected_icon_color: Option<SemanticToken>,
    /// Unselected icon colour override (WP-31/NAV-01).
    pub(super) unselected_icon_color: Option<SemanticToken>,
    /// Selected label colour override (WP-31/NAV-01); wins over
    /// `selected_item_color` for the label.
    pub(super) selected_label_color: Option<SemanticToken>,
    /// Unselected label colour override (WP-31/NAV-01).
    pub(super) unselected_label_color: Option<SemanticToken>,
    /// Selected label type scale (rail theme, WP-31/NAV-01).
    pub(super) selected_label_style: Option<TypeScaleToken>,
    /// Unselected label type scale (rail theme, WP-31/NAV-01).
    pub(super) unselected_label_style: Option<TypeScaleToken>,
    /// Indicator corner geometry (WP-31/NAV-01); `None` keeps the pill.
    pub(super) indicator_shape: Option<ShapeSpec>,
    /// Indicator width override in dp (drawer `indicatorSize`).
    pub(super) indicator_width_dp: Option<f32>,
    /// Indicator height override in dp (drawer `indicatorSize`).
    pub(super) indicator_height_dp: Option<f32>,
    /// Drawer destination row height in dp (`tileHeight`,
    /// WP-31/NAV-01).
    pub(super) tile_height_dp: Option<f32>,
    /// Destination label top padding in dp (bar `labelPadding`,
    /// WP-31/NAV-01).
    pub(super) label_padding_dp: Option<f32>,
    /// Destination state overlay (`NavigationBar.overlayColor` /
    /// `NavigationBarThemeData.overlayColor`, bar only): resolved per
    /// interaction state by the state-layer sync ahead of the theme
    /// hover/focus defaults (`ink_well.dart:1422-1432`).
    pub(super) overlay_color: Option<Md3StateProperty<Color>>,
}

impl Md3DestinationOptions {
    /// Options for a navigation bar.
    pub(super) const fn bar(
        label_behavior: Md3NavigationLabelBehavior,
        indicator: SemanticToken,
        label_style: Option<TypeScaleToken>,
        total: usize,
    ) -> Self {
        Self {
            label_behavior,
            indicator,
            use_indicator: true,
            rail_label_type: Md3NavigationRailLabelType::None,
            label_style,
            total,
            selected_item_color: None,
            unselected_item_color: None,
            selected_icon_color: None,
            unselected_icon_color: None,
            selected_label_color: None,
            unselected_label_color: None,
            selected_label_style: None,
            unselected_label_style: None,
            indicator_shape: None,
            indicator_width_dp: None,
            indicator_height_dp: None,
            tile_height_dp: None,
            label_padding_dp: None,
            overlay_color: None,
        }
    }

    /// Sets the selected/unselected item colour overrides
    /// (WP-26-11/MAT-01, bar layout only).
    pub(super) const fn with_item_colors(
        mut self,
        selected: Option<SemanticToken>,
        unselected: Option<SemanticToken>,
    ) -> Self {
        self.selected_item_color = selected;
        self.unselected_item_color = unselected;
        self
    }

    /// Sets the selected/unselected icon colour overrides (WP-31/NAV-01).
    pub(super) const fn with_icon_colors(
        mut self,
        selected: Option<SemanticToken>,
        unselected: Option<SemanticToken>,
    ) -> Self {
        self.selected_icon_color = selected;
        self.unselected_icon_color = unselected;
        self
    }

    /// Sets the selected/unselected label colour overrides (WP-31/NAV-01).
    pub(super) const fn with_label_colors(
        mut self,
        selected: Option<SemanticToken>,
        unselected: Option<SemanticToken>,
    ) -> Self {
        self.selected_label_color = selected;
        self.unselected_label_color = unselected;
        self
    }

    /// Sets the indicator corner geometry (WP-31/NAV-01).
    pub(super) const fn with_indicator_shape(mut self, shape: Option<ShapeSpec>) -> Self {
        self.indicator_shape = shape;
        self
    }

    /// Sets the indicator size overrides in dp (drawer, WP-31/NAV-01).
    pub(super) const fn with_indicator_size(
        mut self,
        width_dp: Option<f32>,
        height_dp: Option<f32>,
    ) -> Self {
        self.indicator_width_dp = width_dp;
        self.indicator_height_dp = height_dp;
        self
    }

    /// Sets the drawer destination row height in dp (WP-31/NAV-01).
    pub(super) const fn with_tile_height(mut self, height_dp: Option<f32>) -> Self {
        self.tile_height_dp = height_dp;
        self
    }

    /// Sets the destination label top padding in dp (WP-31/NAV-01).
    pub(super) const fn with_label_padding(mut self, padding_dp: Option<f32>) -> Self {
        self.label_padding_dp = padding_dp;
        self
    }

    /// Sets the single label type-scale override (drawer, WP-31/NAV-01).
    pub(super) const fn with_label_style(mut self, style: Option<TypeScaleToken>) -> Self {
        self.label_style = style;
        self
    }

    /// Options for a navigation rail.
    pub(super) const fn rail(style: Md3NavigationRailStyle, total: usize) -> Self {
        Self {
            label_behavior: Md3NavigationLabelBehavior::AlwaysShow,
            indicator: style.indicator,
            use_indicator: style.use_indicator,
            rail_label_type: style.label_type,
            label_style: None,
            total,
            selected_item_color: None,
            unselected_item_color: None,
            selected_icon_color: style.selected_icon_color,
            unselected_icon_color: style.unselected_icon_color,
            selected_label_color: None,
            unselected_label_color: None,
            selected_label_style: style.selected_label_style,
            unselected_label_style: style.unselected_label_style,
            indicator_shape: style.indicator_shape,
            indicator_width_dp: None,
            indicator_height_dp: None,
            tile_height_dp: None,
            label_padding_dp: None,
            overlay_color: None,
        }
    }

    /// Options for a navigation drawer.
    pub(super) const fn drawer(indicator: SemanticToken, total: usize) -> Self {
        Self {
            label_behavior: Md3NavigationLabelBehavior::AlwaysShow,
            indicator,
            use_indicator: true,
            rail_label_type: Md3NavigationRailLabelType::None,
            label_style: None,
            total,
            selected_item_color: None,
            unselected_item_color: None,
            selected_icon_color: None,
            unselected_icon_color: None,
            selected_label_color: None,
            unselected_label_color: None,
            selected_label_style: None,
            unselected_label_style: None,
            indicator_shape: None,
            indicator_width_dp: None,
            indicator_height_dp: None,
            tile_height_dp: None,
            label_padding_dp: None,
            overlay_color: None,
        }
    }

    /// Sets the destination state overlay property (bar only,
    /// `NavigationBarThemeData.overlayColor`).
    pub(super) const fn with_overlay_color(
        mut self,
        overlay_color: Option<Md3StateProperty<Color>>,
    ) -> Self {
        self.overlay_color = overlay_color;
        self
    }
}
