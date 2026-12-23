//! Per-component `ThemeData.lerp` counterparts (WP-24-5 / MAT-01).
//!
//! Flutter lerps every component theme inside `ThemeData.lerp`
//! (`theme_data.dart:1989-2070`): concrete colours blend
//! channel-wise (`Color.lerp`), doubles (`elevation`, padding,
//! radii, …) blend linearly, shapes blend through
//! `BorderRadius.lerp`, and everything else (text styles' discrete
//! parts, cursors, factories) flips at the midpoint (`t < 0.5` keeps
//! the source). This module is the Bevy-token equivalent for the
//! component themes carried by [`Md3Theme`](super::theme::Md3Theme):
//!
//! * concrete `Color` slots ([`Md3DialogThemeData::barrier_color`],
//!   [`Md3CardThemeData::shadow_color`], …) blend through
//!   `lerp_srgba` when both sides set them;
//! * `f32` dp slots, [`ElevationLevel`]s (nearest level to the
//!   interpolated height), [`ShapeSpec`]s, and [`Md3EdgeInsets`]
//!   blend continuously when both sides set them;
//! * semantic-token slots — including every
//!   [`Md3StateProperty`] colour slot — flip at the midpoint: the
//!   token identity is discrete, and the paint stays continuous
//!   because the resolved token colours themselves lerp with the
//!   colour scheme during a theme transition;
//! * one-sided slots flip at the midpoint (Flutter's
//!   `Color.lerp(null, b, t)` / `lerpDouble` null behaviour), and
//!   the endpoints `t <= 0` / `t >= 1` return the stored optionals
//!   verbatim.
//!
//! [`Md3Theme::lerp`](super::theme::Md3Theme::lerp) folds every
//! component field through [`lerp_component_theme`].

use bevy::color::Color;
use bevy_ui_foundation::numeric::{fraction_or, lerp, lerp_srgba};

use super::button_style::Md3ButtonStyle;
use super::component_themes::{
    Md3AppBarThemeData, Md3CardThemeData, Md3ChipThemeData, Md3DialogThemeData,
    Md3DividerThemeData, Md3FabSizeConstraints, Md3FloatingActionButtonThemeData, Md3MenuThemeData,
    Md3NavigationBarThemeData, Md3TabBarThemeData,
};
use super::component_themes_buttons::{
    Md3ElevatedButtonThemeData, Md3FilledButtonThemeData, Md3IconButtonThemeData,
    Md3OutlinedButtonThemeData, Md3SegmentedButtonThemeData, Md3TextButtonThemeData,
    Md3ToggleButtonsThemeData,
};
use super::component_themes_more::{
    Md3BadgeThemeData, Md3BannerThemeData, Md3BottomSheetThemeData, Md3CarouselThemeData,
    Md3DataTableThemeData, Md3ExpansionTileThemeData, Md3IconThemeData, Md3ListTileThemeData,
    Md3NavigationDrawerThemeData, Md3NavigationRailThemeData, Md3ProgressIndicatorThemeData,
    Md3SearchBarThemeData, Md3SearchViewThemeData, Md3SnackBarThemeData, Md3TooltipThemeData,
};
use super::component_themes_rest::{
    Md3BottomAppBarThemeData, Md3BottomNavigationBarThemeData, Md3ButtonThemeData,
    Md3DrawerThemeData, Md3DropdownMenuThemeData, Md3MenuAnchorThemeData, Md3MenuBarThemeData,
    Md3MenuButtonThemeData, Md3MenuStyleData, Md3ScrollbarThemeData, Md3TextSelectionThemeData,
};
use super::elevation::ElevationLevel;
use super::shape::ShapeSpec;
use super::state_property::{
    Md3CheckboxThemeData, Md3RadioThemeData, Md3StateProperty, Md3SwitchThemeData,
};
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::color::SemanticToken;

/// Midpoint flip for discrete slots (Flutter's `t < 0.5 ? a : b`).
pub(super) fn flip<T>(from: T, to: T, t: f32) -> T {
    if t < 0.5 { from } else { to }
}

/// One-sided optionals flip at the midpoint; both-set optionals
/// delegate to `blend`.
pub(super) fn opt_blend<T: Clone>(
    from: Option<T>,
    to: Option<T>,
    t: f32,
    blend: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    match (from, to) {
        (Some(a), Some(b)) => Some(blend(a, b, t)),
        (a, b) => flip(a, b, t),
    }
}

/// Discrete optional slot (tokens, text-style tokens, whole state
/// properties, `UiRect` padding).
pub(super) fn opt_discrete<T: Clone>(from: Option<T>, to: Option<T>, t: f32) -> Option<T> {
    opt_blend(from, to, t, flip)
}

/// Continuous concrete-colour slot.
pub(super) fn opt_color(from: Option<Color>, to: Option<Color>, t: f32) -> Option<Color> {
    opt_blend(from, to, t, lerp_srgba)
}

/// Continuous dp slot.
pub(super) fn opt_f32(from: Option<f32>, to: Option<f32>, t: f32) -> Option<f32> {
    opt_blend(from, to, t, lerp)
}

/// Continuous elevation slot (nearest level to the blended height).
pub(super) fn opt_elevation(
    from: Option<ElevationLevel>,
    to: Option<ElevationLevel>,
    t: f32,
) -> Option<ElevationLevel> {
    opt_blend(from, to, t, ElevationLevel::lerp)
}

/// Continuous corner-geometry slot (`BorderRadius.lerp` analogue).
pub(super) fn opt_shape(
    from: Option<ShapeSpec>,
    to: Option<ShapeSpec>,
    t: f32,
) -> Option<ShapeSpec> {
    opt_blend(from, to, t, ShapeSpec::lerp)
}

/// Continuous insets slot (`EdgeInsets.lerp` analogue).
fn opt_insets(
    from: Option<Md3EdgeInsets>,
    to: Option<Md3EdgeInsets>,
    t: f32,
) -> Option<Md3EdgeInsets> {
    opt_blend(from, to, t, Md3EdgeInsets::lerp)
}

/// Discrete semantic-token state-property slot: the property flips
/// at the midpoint while its resolved colours keep blending through
/// the lerped scheme.
pub(super) fn opt_state_token(
    from: Option<Md3StateProperty<SemanticToken>>,
    to: Option<Md3StateProperty<SemanticToken>>,
    t: f32,
) -> Option<Md3StateProperty<SemanticToken>> {
    opt_discrete(from, to, t)
}

/// A component theme with a Flutter-`ThemeData.lerp`-equivalent
/// blend (see the module docs for the continuous/discrete split).
pub trait Md3ComponentThemeLerp: Sized {
    /// Blends this theme towards `other` at `t` (clamped by the
    /// caller; the endpoints are handled by
    /// [`lerp_component_theme`]).
    #[must_use]
    fn lerp_theme(self, other: Self, t: f32) -> Self;
}

/// Lerps an optional component-theme field: endpoints return the
/// stored option verbatim, interior both-set themes blend through
/// [`Md3ComponentThemeLerp::lerp_theme`], one-sided themes flip at
/// the midpoint.
#[must_use]
pub fn lerp_component_theme<T: Md3ComponentThemeLerp>(
    from: Option<T>,
    to: Option<T>,
    t: f32,
) -> Option<T> {
    let t = fraction_or(t, 0.0);
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    match (from, to) {
        (Some(a), Some(b)) => Some(a.lerp_theme(b, t)),
        (a, b) => flip(a, b, t),
    }
}

impl Md3ComponentThemeLerp for Md3AppBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_state_token(self.background_color, other.background_color, t),
            foreground_color: opt_state_token(self.foreground_color, other.foreground_color, t),
            title_text_style: opt_discrete(self.title_text_style, other.title_text_style, t),
            icon_theme: opt_discrete(self.icon_theme, other.icon_theme, t),
            actions_icon_theme: opt_discrete(self.actions_icon_theme, other.actions_icon_theme, t),
            toolbar_height_dp: opt_f32(self.toolbar_height_dp, other.toolbar_height_dp, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            scrolled_under_elevation: opt_elevation(
                self.scrolled_under_elevation,
                other.scrolled_under_elevation,
                t,
            ),
            scrolled_under_elevation_dp: opt_f32(
                self.scrolled_under_elevation_dp,
                other.scrolled_under_elevation_dp,
                t,
            ),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3CardThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            color: opt_state_token(self.color, other.color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shape: opt_shape(self.shape, other.shape, t),
            margin: opt_insets(self.margin, other.margin, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            clip_behavior: opt_discrete(self.clip_behavior, other.clip_behavior, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3DialogThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_state_token(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shape: opt_shape(self.shape, other.shape, t),
            barrier_color: opt_color(self.barrier_color, other.barrier_color, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            inset_padding: opt_insets(self.inset_padding, other.inset_padding, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            clip_behavior: opt_discrete(self.clip_behavior, other.clip_behavior, t),
            actions_padding: opt_insets(self.actions_padding, other.actions_padding, t),
            min_width_dp: opt_f32(self.min_width_dp, other.min_width_dp, t),
            min_height_dp: opt_f32(self.min_height_dp, other.min_height_dp, t),
            max_height_dp: opt_f32(self.max_height_dp, other.max_height_dp, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ChipThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_state_token(self.background_color, other.background_color, t),
            checkmark_color: opt_state_token(self.checkmark_color, other.checkmark_color, t),
            label_style: opt_discrete(self.label_style, other.label_style, t),
            shape: opt_shape(self.shape, other.shape, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            disabled_color: opt_color(self.disabled_color, other.disabled_color, t),
            selected_color: opt_color(self.selected_color, other.selected_color, t),
            press_elevation: opt_elevation(self.press_elevation, other.press_elevation, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3TabBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            label_color: opt_state_token(self.label_color, other.label_color, t),
            unselected_label_color: opt_state_token(
                self.unselected_label_color,
                other.unselected_label_color,
                t,
            ),
            divider_color: opt_state_token(self.divider_color, other.divider_color, t),
            indicator_color: opt_state_token(self.indicator_color, other.indicator_color, t),
            indicator_size: opt_discrete(self.indicator_size, other.indicator_size, t),
            indicator_animation: opt_discrete(
                self.indicator_animation,
                other.indicator_animation,
                t,
            ),
            divider_height_dp: opt_f32(self.divider_height_dp, other.divider_height_dp, t),
            label_padding_dp: opt_f32(self.label_padding_dp, other.label_padding_dp, t),
            label_style: opt_discrete(self.label_style, other.label_style, t),
            unselected_label_style: opt_discrete(
                self.unselected_label_style,
                other.unselected_label_style,
                t,
            ),
            overlay_color: opt_color(self.overlay_color, other.overlay_color, t),
            mouse_cursor: opt_discrete(self.mouse_cursor, other.mouse_cursor, t),
            tab_alignment: opt_discrete(self.tab_alignment, other.tab_alignment, t),
            text_scale: opt_f32(self.text_scale, other.text_scale, t),
            splash_border_radius_dp: opt_f32(
                self.splash_border_radius_dp,
                other.splash_border_radius_dp,
                t,
            ),
        }
    }
}

impl Md3ComponentThemeLerp for Md3NavigationBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_state_token(self.background_color, other.background_color, t),
            indicator_color: opt_state_token(self.indicator_color, other.indicator_color, t),
            height_dp: opt_f32(self.height_dp, other.height_dp, t),
            label_text_style: opt_discrete(self.label_text_style, other.label_text_style, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            indicator_shape: opt_shape(self.indicator_shape, other.indicator_shape, t),
            icon_theme_color: opt_state_token(self.icon_theme_color, other.icon_theme_color, t),
            label_color: opt_state_token(self.label_color, other.label_color, t),
            overlay_color: opt_discrete(self.overlay_color, other.overlay_color, t),
            label_behavior: opt_discrete(self.label_behavior, other.label_behavior, t),
            label_padding_dp: opt_f32(self.label_padding_dp, other.label_padding_dp, t),
        }
    }
}

/// Blends a FAB `BoxConstraints` slot per bound: both-set bounds blend
/// linearly, one-sided bounds flip at the midpoint (Flutter's
/// `BoxConstraints.lerp` rule for null bounds).
fn opt_fab_constraints(
    from: Option<Md3FabSizeConstraints>,
    to: Option<Md3FabSizeConstraints>,
    t: f32,
) -> Option<Md3FabSizeConstraints> {
    opt_blend(from, to, t, |a, b, t| Md3FabSizeConstraints {
        min_width_dp: opt_blend(a.min_width_dp, b.min_width_dp, t, lerp),
        max_width_dp: opt_blend(a.max_width_dp, b.max_width_dp, t, lerp),
        min_height_dp: opt_blend(a.min_height_dp, b.min_height_dp, t, lerp),
        max_height_dp: opt_blend(a.max_height_dp, b.max_height_dp, t, lerp),
    })
}

impl Md3ComponentThemeLerp for Md3FloatingActionButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_state_token(self.background_color, other.background_color, t),
            foreground_color: opt_state_token(self.foreground_color, other.foreground_color, t),
            focus_color: opt_color(self.focus_color, other.focus_color, t),
            hover_color: opt_color(self.hover_color, other.hover_color, t),
            splash_color: opt_color(self.splash_color, other.splash_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            focused_elevation: opt_elevation(self.focused_elevation, other.focused_elevation, t),
            hover_elevation: opt_elevation(self.hover_elevation, other.hover_elevation, t),
            pressed_elevation: opt_elevation(self.pressed_elevation, other.pressed_elevation, t),
            disabled_elevation: opt_elevation(self.disabled_elevation, other.disabled_elevation, t),
            shape: opt_shape(self.shape, other.shape, t),
            icon_size_dp: opt_f32(self.icon_size_dp, other.icon_size_dp, t),
            enable_feedback: opt_discrete(self.enable_feedback, other.enable_feedback, t),
            size_constraints: opt_fab_constraints(self.size_constraints, other.size_constraints, t),
            small_size_constraints: opt_fab_constraints(
                self.small_size_constraints,
                other.small_size_constraints,
                t,
            ),
            large_size_constraints: opt_fab_constraints(
                self.large_size_constraints,
                other.large_size_constraints,
                t,
            ),
            extended_size_constraints: opt_fab_constraints(
                self.extended_size_constraints,
                other.extended_size_constraints,
                t,
            ),
            extended_padding: opt_insets(self.extended_padding, other.extended_padding, t),
            extended_text_style: opt_discrete(
                self.extended_text_style,
                other.extended_text_style,
                t,
            ),
            mouse_cursor: opt_discrete(self.mouse_cursor, other.mouse_cursor, t),
            extended_icon_label_spacing: opt_f32(
                self.extended_icon_label_spacing,
                other.extended_icon_label_spacing,
                t,
            ),
        }
    }
}

/// Style slot of a button-variant theme: both-set styles blend
/// through [`Md3ButtonStyle::lerp`] (Flutter's `ButtonStyle.lerp`
/// inside each `*ButtonThemeData.lerp`), one-sided styles flip.
#[allow(
    clippy::large_types_passed_by_value,
    reason = "matches the by-value opt_* lerp helpers above; Md3ButtonStyle is the Copy style value the lerp consumes"
)]
fn opt_button_style(
    from: Option<Md3ButtonStyle>,
    to: Option<Md3ButtonStyle>,
    t: f32,
) -> Option<Md3ButtonStyle> {
    opt_blend(from, to, t, Md3ButtonStyle::lerp)
}

impl Md3ComponentThemeLerp for Md3ElevatedButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_button_style(self.style, other.style, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3FilledButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_button_style(self.style, other.style, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3OutlinedButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_button_style(self.style, other.style, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3TextButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_button_style(self.style, other.style, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3IconButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_button_style(self.style, other.style, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3SegmentedButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_button_style(self.style, other.style, t),
            selected_icon: opt_discrete(self.selected_icon, other.selected_icon, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ToggleButtonsThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            text_style: opt_discrete(self.text_style, other.text_style, t),
            constraints_min_dp: opt_blend(
                self.constraints_min_dp,
                other.constraints_min_dp,
                t,
                |a, b, t| [lerp(a[0], b[0], t), lerp(a[1], b[1], t)],
            ),
            color: opt_color(self.color, other.color, t),
            selected_color: opt_color(self.selected_color, other.selected_color, t),
            disabled_color: opt_color(self.disabled_color, other.disabled_color, t),
            fill_color: opt_color(self.fill_color, other.fill_color, t),
            focus_color: opt_color(self.focus_color, other.focus_color, t),
            highlight_color: opt_color(self.highlight_color, other.highlight_color, t),
            splash_color: opt_color(self.splash_color, other.splash_color, t),
            hover_color: opt_color(self.hover_color, other.hover_color, t),
            border_color: opt_color(self.border_color, other.border_color, t),
            selected_border_color: opt_color(
                self.selected_border_color,
                other.selected_border_color,
                t,
            ),
            disabled_border_color: opt_color(
                self.disabled_border_color,
                other.disabled_border_color,
                t,
            ),
            border_width_dp: opt_f32(self.border_width_dp, other.border_width_dp, t),
            border_radius_dp: opt_f32(self.border_radius_dp, other.border_radius_dp, t),
            render_border: opt_discrete(self.render_border, other.render_border, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3MenuThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_state_token(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shape: opt_shape(self.shape, other.shape, t),
            menu_padding: opt_discrete(self.menu_padding, other.menu_padding, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3DividerThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            color: opt_discrete(self.color, other.color, t),
            space_dp: opt_f32(self.space_dp, other.space_dp, t),
            thickness_dp: opt_f32(self.thickness_dp, other.thickness_dp, t),
            indent_dp: opt_f32(self.indent_dp, other.indent_dp, t),
            end_indent_dp: opt_f32(self.end_indent_dp, other.end_indent_dp, t),
            radius_dp: opt_f32(self.radius_dp, other.radius_dp, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3CheckboxThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            fill_color: opt_state_token(self.fill_color, other.fill_color, t),
            border_color: opt_state_token(self.border_color, other.border_color, t),
            check_color: opt_state_token(self.check_color, other.check_color, t),
            overlay_color: opt_state_token(self.overlay_color, other.overlay_color, t),
            shape: opt_shape(self.shape, other.shape, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3RadioThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        // Mirrors `RadioThemeData.lerp` (`radio_theme.dart:155-180`):
        // colours/discrete fields flip at the midpoint, `splashRadius`
        // and the side width blend linearly, `side` colours flip with
        // the side, and `innerRadius` blends as a double property.
        Self {
            fill_color: opt_state_token(self.fill_color, other.fill_color, t),
            overlay_color: opt_state_token(self.overlay_color, other.overlay_color, t),
            splash_radius_dp: opt_f32(self.splash_radius_dp, other.splash_radius_dp, t),
            material_tap_target_size: opt_discrete(
                self.material_tap_target_size,
                other.material_tap_target_size,
                t,
            ),
            visual_density: opt_discrete(self.visual_density, other.visual_density, t),
            background_color: opt_state_token(self.background_color, other.background_color, t),
            side_color: opt_state_token(self.side_color, other.side_color, t),
            side_width_dp: opt_f32(self.side_width_dp, other.side_width_dp, t),
            inner_radius: opt_blend(self.inner_radius, other.inner_radius, t, |a, b, t| {
                Md3StateProperty {
                    default: opt_f32(a.default, b.default, t),
                    pressed: opt_f32(a.pressed, b.pressed, t),
                    dragged: opt_f32(a.dragged, b.dragged, t),
                    hovered: opt_f32(a.hovered, b.hovered, t),
                    focused: opt_f32(a.focused, b.focused, t),
                    disabled: opt_f32(a.disabled, b.disabled, t),
                    selected: opt_f32(a.selected, b.selected, t),
                    error: opt_f32(a.error, b.error, t),
                    scrolled_under: opt_f32(a.scrolled_under, b.scrolled_under, t),
                }
            }),
        }
    }
}

impl Md3ComponentThemeLerp for Md3SwitchThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            track_color: opt_state_token(self.track_color, other.track_color, t),
            thumb_color: opt_state_token(self.thumb_color, other.thumb_color, t),
            track_outline_color: opt_state_token(
                self.track_outline_color,
                other.track_outline_color,
                t,
            ),
            track_outline_width: opt_discrete(
                self.track_outline_width,
                other.track_outline_width,
                t,
            ),
            overlay_color: opt_state_token(self.overlay_color, other.overlay_color, t),
            thumb_shadow_elevation_dp: opt_f32(
                self.thumb_shadow_elevation_dp,
                other.thumb_shadow_elevation_dp,
                t,
            ),
        }
    }
}

// `Md3InputDecorationThemeData` (alias `Md3InputBorderThemeData`)
// lerps in `super::input_decoration_theme` (WP-27-1).

impl Md3ComponentThemeLerp for Md3BadgeThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            text_color: opt_discrete(self.text_color, other.text_color, t),
            padding_dp: opt_f32(self.padding_dp, other.padding_dp, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3BannerThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            divider_color: opt_discrete(self.divider_color, other.divider_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            padding: opt_insets(self.padding, other.padding, t),
            leading_padding: opt_insets(self.leading_padding, other.leading_padding, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3BottomSheetThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            modal_background_color: opt_discrete(
                self.modal_background_color,
                other.modal_background_color,
                t,
            ),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            modal_elevation: opt_elevation(self.modal_elevation, other.modal_elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            modal_elevation_dp: opt_f32(self.modal_elevation_dp, other.modal_elevation_dp, t),
            shape: opt_shape(self.shape, other.shape, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            show_drag_handle: opt_discrete(self.show_drag_handle, other.show_drag_handle, t),
            drag_handle_color: opt_color(self.drag_handle_color, other.drag_handle_color, t),
            drag_handle_size: opt_discrete(self.drag_handle_size, other.drag_handle_size, t),
            // WP-27-3/F33+F34: clip is discrete; the constraint edges
            // lerp like Flutter's `BoxConstraints.lerp`
            // (`bottom_sheet_theme.dart:167`).
            clip_behavior: opt_discrete(self.clip_behavior, other.clip_behavior, t),
            min_width_dp: opt_f32(self.min_width_dp, other.min_width_dp, t),
            min_height_dp: opt_f32(self.min_height_dp, other.min_height_dp, t),
            max_width_dp: opt_f32(self.max_width_dp, other.max_width_dp, t),
            max_height_dp: opt_f32(self.max_height_dp, other.max_height_dp, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3CarouselThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            background_color_value: opt_color(
                self.background_color_value,
                other.background_color_value,
                t,
            ),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shape: opt_shape(self.shape, other.shape, t),
            padding: opt_insets(self.padding, other.padding, t),
            overlay_color: opt_color(self.overlay_color, other.overlay_color, t),
            pressed_overlay_color: opt_color(
                self.pressed_overlay_color,
                other.pressed_overlay_color,
                t,
            ),
            hovered_overlay_color: opt_color(
                self.hovered_overlay_color,
                other.hovered_overlay_color,
                t,
            ),
            focused_overlay_color: opt_color(
                self.focused_overlay_color,
                other.focused_overlay_color,
                t,
            ),
            clip_backdrop_color: opt_color(self.clip_backdrop_color, other.clip_backdrop_color, t),
            item_clip_behavior: opt_discrete(self.item_clip_behavior, other.item_clip_behavior, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3DataTableThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            divider_color: opt_discrete(self.divider_color, other.divider_color, t),
            heading_text_color: opt_discrete(self.heading_text_color, other.heading_text_color, t),
            data_text_color: opt_discrete(self.data_text_color, other.data_text_color, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ExpansionTileThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            icon_color: opt_discrete(self.icon_color, other.icon_color, t),
            collapsed_icon_color: opt_discrete(
                self.collapsed_icon_color,
                other.collapsed_icon_color,
                t,
            ),
            text_color: opt_discrete(self.text_color, other.text_color, t),
            collapsed_text_color: opt_discrete(
                self.collapsed_text_color,
                other.collapsed_text_color,
                t,
            ),
            background_color: opt_discrete(self.background_color, other.background_color, t),
            collapsed_background_color: opt_discrete(
                self.collapsed_background_color,
                other.collapsed_background_color,
                t,
            ),
            shape: opt_shape(self.shape, other.shape, t),
            collapsed_shape: opt_shape(self.collapsed_shape, other.collapsed_shape, t),
            splash_color: opt_color(self.splash_color, other.splash_color, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3IconThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        // `IconThemeData.lerp` (`icon_theme_data.dart:185-200`):
        // doubles blend, the token colour flips with the scheme blend,
        // `applyTextScaling` flips at the midpoint.
        Self {
            color: opt_discrete(self.color, other.color, t),
            size_dp: opt_f32(self.size_dp, other.size_dp, t),
            fill: opt_f32(self.fill, other.fill, t),
            weight: opt_f32(self.weight, other.weight, t),
            grade: opt_f32(self.grade, other.grade, t),
            optical_size_dp: opt_f32(self.optical_size_dp, other.optical_size_dp, t),
            opacity: opt_f32(self.opacity, other.opacity, t),
            apply_text_scaling: opt_discrete(self.apply_text_scaling, other.apply_text_scaling, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ListTileThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            tile_color: opt_discrete(self.tile_color, other.tile_color, t),
            selected_tile_color: opt_discrete(
                self.selected_tile_color,
                other.selected_tile_color,
                t,
            ),
            text_color: opt_discrete(self.text_color, other.text_color, t),
            icon_color: opt_discrete(self.icon_color, other.icon_color, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3NavigationDrawerThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            scrim_color: opt_color(self.scrim_color, other.scrim_color, t),
            tile_height_dp: opt_f32(self.tile_height_dp, other.tile_height_dp, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            indicator_color: opt_discrete(self.indicator_color, other.indicator_color, t),
            indicator_shape: opt_shape(self.indicator_shape, other.indicator_shape, t),
            indicator_width_dp: opt_f32(self.indicator_width_dp, other.indicator_width_dp, t),
            indicator_height_dp: opt_f32(self.indicator_height_dp, other.indicator_height_dp, t),
            label_text_style: opt_discrete(self.label_text_style, other.label_text_style, t),
            icon_theme_color: opt_state_token(self.icon_theme_color, other.icon_theme_color, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3NavigationRailThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            indicator_color: opt_discrete(self.indicator_color, other.indicator_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            indicator_shape: opt_shape(self.indicator_shape, other.indicator_shape, t),
            selected_label_text_style: opt_discrete(
                self.selected_label_text_style,
                other.selected_label_text_style,
                t,
            ),
            unselected_label_text_style: opt_discrete(
                self.unselected_label_text_style,
                other.unselected_label_text_style,
                t,
            ),
            selected_icon_theme_color: opt_discrete(
                self.selected_icon_theme_color,
                other.selected_icon_theme_color,
                t,
            ),
            unselected_icon_theme_color: opt_discrete(
                self.unselected_icon_theme_color,
                other.unselected_icon_theme_color,
                t,
            ),
            group_alignment: opt_f32(self.group_alignment, other.group_alignment, t),
            label_type: opt_discrete(self.label_type, other.label_type, t),
            use_indicator: opt_discrete(self.use_indicator, other.use_indicator, t),
            min_width_dp: opt_f32(self.min_width_dp, other.min_width_dp, t),
            min_extended_width_dp: opt_f32(
                self.min_extended_width_dp,
                other.min_extended_width_dp,
                t,
            ),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ProgressIndicatorThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            color: opt_discrete(self.color, other.color, t),
            track_color: opt_discrete(self.track_color, other.track_color, t),
            stop_color: opt_discrete(self.stop_color, other.stop_color, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3SearchBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shape: opt_shape(self.shape, other.shape, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            overlay_color: opt_color(self.overlay_color, other.overlay_color, t),
            side_color: opt_color(self.side_color, other.side_color, t),
            padding_x_dp: opt_f32(self.padding_x_dp, other.padding_x_dp, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3SearchViewThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            shape: opt_shape(self.shape, other.shape, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3SnackBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            shape_radius_dp: opt_f32(self.shape_radius_dp, other.shape_radius_dp, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3TooltipThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            text_color: opt_discrete(self.text_color, other.text_color, t),
            padding_dp: opt_f32(self.padding_dp, other.padding_dp, t),
        }
    }
}

/// `MenuStyle.lerp` counterpart (`menu_style.dart`): colours and
/// the elevation double blend, the padding and side flip with the
/// discrete slots (this crate's `UiRect` padding has no lerp).
fn opt_menu_style(
    from: Option<Md3MenuStyleData>,
    to: Option<Md3MenuStyleData>,
    t: f32,
) -> Option<Md3MenuStyleData> {
    opt_blend(from, to, t, lerp_menu_style_value)
}

/// Blends two menu styles at `t` (see [`opt_menu_style`]).
fn lerp_menu_style_value(
    from: Md3MenuStyleData,
    other: Md3MenuStyleData,
    t: f32,
) -> Md3MenuStyleData {
    Md3MenuStyleData {
        background_color: opt_discrete(from.background_color, other.background_color, t),
        shadow_color: opt_color(from.shadow_color, other.shadow_color, t),
        surface_tint_color: opt_color(from.surface_tint_color, other.surface_tint_color, t),
        elevation: opt_elevation(from.elevation, other.elevation, t),
        elevation_dp: opt_f32(from.elevation_dp, other.elevation_dp, t),
        padding: opt_discrete(from.padding, other.padding, t),
        side_color: opt_color(from.side_color, other.side_color, t),
        shape: opt_shape(from.shape, other.shape, t),
    }
}

impl Md3ComponentThemeLerp for Md3MenuStyleData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        lerp_menu_style_value(self, other, t)
    }
}

impl Md3ComponentThemeLerp for Md3BottomAppBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            color: opt_discrete(self.color, other.color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            // `bottom_app_bar_theme.dart` lerps the notched shape
            // discretely (`t < 0.5 ? a : b`).
            shape: opt_discrete(self.shape, other.shape, t),
            height_dp: opt_f32(self.height_dp, other.height_dp, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            padding: opt_insets(self.padding, other.padding, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3BottomNavigationBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            selected_icon_theme: opt_blend(
                self.selected_icon_theme,
                other.selected_icon_theme,
                t,
                <Md3IconThemeData as Md3ComponentThemeLerp>::lerp_theme,
            ),
            unselected_icon_theme: opt_blend(
                self.unselected_icon_theme,
                other.unselected_icon_theme,
                t,
                <Md3IconThemeData as Md3ComponentThemeLerp>::lerp_theme,
            ),
            selected_item_color: opt_discrete(
                self.selected_item_color,
                other.selected_item_color,
                t,
            ),
            unselected_item_color: opt_discrete(
                self.unselected_item_color,
                other.unselected_item_color,
                t,
            ),
            selected_label_style: opt_discrete(
                self.selected_label_style,
                other.selected_label_style,
                t,
            ),
            show_selected_labels: opt_discrete(
                self.show_selected_labels,
                other.show_selected_labels,
                t,
            ),
            show_unselected_labels: opt_discrete(
                self.show_unselected_labels,
                other.show_unselected_labels,
                t,
            ),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            min_width_dp: opt_f32(self.min_width_dp, other.min_width_dp, t),
            height_dp: opt_f32(self.height_dp, other.height_dp, t),
            padding: opt_insets(self.padding, other.padding, t),
            shape: opt_shape(self.shape, other.shape, t),
            button_color: opt_color(self.button_color, other.button_color, t),
            disabled_color: opt_color(self.disabled_color, other.disabled_color, t),
            focus_color: opt_color(self.focus_color, other.focus_color, t),
            hover_color: opt_color(self.hover_color, other.hover_color, t),
            highlight_color: opt_color(self.highlight_color, other.highlight_color, t),
            splash_color: opt_color(self.splash_color, other.splash_color, t),
            tap_target_size: opt_discrete(self.tap_target_size, other.tap_target_size, t),
            text_theme: opt_discrete(self.text_theme, other.text_theme, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3DrawerThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            scrim_color: opt_color(self.scrim_color, other.scrim_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            elevation_dp: opt_f32(self.elevation_dp, other.elevation_dp, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            shape: opt_shape(self.shape, other.shape, t),
            end_shape: opt_shape(self.end_shape, other.end_shape, t),
            width_dp: opt_f32(self.width_dp, other.width_dp, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3DropdownMenuThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            menu_style: opt_menu_style(self.menu_style, other.menu_style, t),
            disabled_color: opt_color(self.disabled_color, other.disabled_color, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3MenuBarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_menu_style(self.style, other.style, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3MenuAnchorThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_menu_style(self.style, other.style, t),
            submenu_icon_glyph: opt_discrete(self.submenu_icon_glyph, other.submenu_icon_glyph, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3MenuButtonThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            style: opt_button_style(self.style, other.style, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3TextSelectionThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            cursor_color: opt_color(self.cursor_color, other.cursor_color, t),
            selection_color: opt_color(self.selection_color, other.selection_color, t),
            selection_handle_color: opt_color(
                self.selection_handle_color,
                other.selection_handle_color,
                t,
            ),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ScrollbarThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            thumb_visibility: opt_discrete(self.thumb_visibility, other.thumb_visibility, t),
            thickness_dp: opt_f32(self.thickness_dp, other.thickness_dp, t),
            track_visibility: opt_discrete(self.track_visibility, other.track_visibility, t),
            radius_dp: opt_f32(self.radius_dp, other.radius_dp, t),
            thumb_color: opt_color(self.thumb_color, other.thumb_color, t),
            hover_thumb_color: opt_color(self.hover_thumb_color, other.hover_thumb_color, t),
            drag_thumb_color: opt_color(self.drag_thumb_color, other.drag_thumb_color, t),
            track_color: opt_color(self.track_color, other.track_color, t),
            cross_axis_margin_dp: opt_f32(self.cross_axis_margin_dp, other.cross_axis_margin_dp, t),
            main_axis_margin_dp: opt_f32(self.main_axis_margin_dp, other.main_axis_margin_dp, t),
            min_thumb_length_dp: opt_f32(self.min_thumb_length_dp, other.min_thumb_length_dp, t),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::lerp_component_theme;
    use crate::core::layout::Md3EdgeInsets;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::component_themes::Md3DialogThemeData;
    use crate::foundations::component_themes_more::Md3BadgeThemeData;
    use crate::foundations::elevation::ElevationLevel;
    use crate::foundations::shape::ShapeSpec;
    use bevy::color::Color;
    use bevy_ui_foundation::numeric::lerp_srgba;

    #[test]
    fn endpoints_return_the_stored_theme_verbatim() {
        // Flutter returns the endpoint theme fields unchanged at
        // t = 0/1 (`theme_data.dart` per-theme lerp builders).
        let from = Md3DialogThemeData {
            barrier_color: Some(Color::srgb_u8(0x10, 0x20, 0x30)),
            elevation: Some(ElevationLevel::Level2),
            ..Md3DialogThemeData::default()
        };
        let to = Md3DialogThemeData {
            barrier_color: Some(Color::srgb_u8(0x50, 0x60, 0x70)),
            elevation: Some(ElevationLevel::Level4),
            ..Md3DialogThemeData::default()
        };
        assert_eq!(
            lerp_component_theme(Some(from.clone()), Some(to.clone()), 0.0),
            Some(from.clone())
        );
        assert_eq!(
            lerp_component_theme(Some(from.clone()), Some(to.clone()), 1.0),
            Some(to)
        );
        assert_eq!(
            lerp_component_theme(None::<Md3DialogThemeData>, None, 0.5),
            None
        );
        assert_eq!(lerp_component_theme(Some(from), None, 0.0), {
            let from = Md3DialogThemeData {
                barrier_color: Some(Color::srgb_u8(0x10, 0x20, 0x30)),
                elevation: Some(ElevationLevel::Level2),
                ..Md3DialogThemeData::default()
            };
            Some(from)
        });
    }

    #[test]
    fn continuous_slots_blend_and_discrete_slots_flip_at_the_midpoint() {
        let from = Md3DialogThemeData {
            barrier_color: Some(Color::srgb_u8(0x10, 0x20, 0x30)),
            elevation: Some(ElevationLevel::Level0),
            shape: Some(ShapeSpec::symmetrical(4.0)),
            inset_padding: Some(Md3EdgeInsets::all(8.0)),
            ..Md3DialogThemeData::default()
        };
        let to = Md3DialogThemeData {
            barrier_color: Some(Color::srgb_u8(0x50, 0x60, 0x70)),
            elevation: Some(ElevationLevel::Level4),
            shape: Some(ShapeSpec::symmetrical(28.0)),
            inset_padding: Some(Md3EdgeInsets::all(24.0)),
            ..Md3DialogThemeData::default()
        };
        let mid = lerp_component_theme(Some(from), Some(to), 0.5).unwrap_or_default();
        // barrierColor is Flutter's `Color.lerp` (black54 default
        // `dialog.dart:1824`): exact sRGB mix at the midpoint.
        assert_eq!(
            mid.barrier_color,
            Some(lerp_srgba(
                Color::srgb_u8(0x10, 0x20, 0x30),
                Color::srgb_u8(0x50, 0x60, 0x70),
                0.5
            ))
        );
        // Elevation 0 -> 8 dp at t = 0.5 is 4 dp: nearest level is
        // Level2 (3 dp, distance 1) over Level3 (6 dp, distance 2).
        assert_eq!(mid.elevation, Some(ElevationLevel::Level2));
        // BorderRadius.lerp analogue: 4 -> 28 dp blends to 16 dp.
        assert_eq!(mid.shape, Some(ShapeSpec::symmetrical(16.0)));
        assert_eq!(mid.inset_padding, Some(Md3EdgeInsets::all(16.0)));

        // One-sided slots flip at the midpoint, both ways.
        let only_from = Md3BadgeThemeData {
            background_color: Some(SemanticToken::Error),
            padding_dp: Some(4.0),
            ..Md3BadgeThemeData::default()
        };
        let early = lerp_component_theme(Some(only_from.clone()), None, 0.25).unwrap_or_default();
        assert_eq!(early.background_color, Some(SemanticToken::Error));
        assert_eq!(early.padding_dp, Some(4.0));
        let late = lerp_component_theme(Some(only_from), None, 0.75).unwrap_or_default();
        assert_eq!(late.background_color, None);
        let late_in = lerp_component_theme(
            None,
            Some(Md3BadgeThemeData {
                background_color: Some(SemanticToken::Primary),
                padding_dp: Some(12.0),
                ..Md3BadgeThemeData::default()
            }),
            0.5,
        )
        .unwrap_or_default();
        assert_eq!(late_in.background_color, Some(SemanticToken::Primary));
        assert_eq!(late_in.padding_dp, Some(12.0));
    }

    #[test]
    fn elevation_lerp_picks_the_nearest_level_with_ties_up() {
        // Flutter elevations are continuous doubles (Level2 = 3 dp,
        // Level4 = 8 dp, `shadows.dart`): 0 -> 3 dp at t = 0.5 is
        // 1.5 dp, exactly between Level1 (1 dp) and Level2 (3 dp)
        // by height distance 0.5 vs 1.5 — Level1 wins.
        assert_eq!(
            ElevationLevel::Level0.lerp(ElevationLevel::Level2, 0.5),
            ElevationLevel::Level1
        );
        // 3 -> 12 dp at t = 0.5 is 7.5 dp: nearer Level4 (8 dp).
        assert_eq!(
            ElevationLevel::Level2.lerp(ElevationLevel::Level5, 0.5),
            ElevationLevel::Level4
        );
        assert_eq!(
            ElevationLevel::Level1.lerp(ElevationLevel::Level3, 0.0),
            ElevationLevel::Level1
        );
        assert_eq!(
            ElevationLevel::Level1.lerp(ElevationLevel::Level3, 1.0),
            ElevationLevel::Level3
        );
    }

    #[test]
    fn rest_component_themes_blend_per_flutter_rules() {
        use crate::foundations::component_themes_rest::{
            Md3BottomAppBarThemeData, Md3ButtonThemeData, Md3DrawerThemeData, Md3ScrollbarThemeData,
        };
        // BottomAppBar: `height`/`elevation` doubles blend, the
        // notched shape flips at the midpoint
        // (`bottom_app_bar_theme.dart` lerp).
        let mid = lerp_component_theme(
            Some(Md3BottomAppBarThemeData {
                height_dp: Some(64.0),
                shape: Some(ShapeSpec::symmetrical(4.0)),
                ..Md3BottomAppBarThemeData::default()
            }),
            Some(Md3BottomAppBarThemeData {
                height_dp: Some(96.0),
                shape: Some(ShapeSpec::symmetrical(28.0)),
                ..Md3BottomAppBarThemeData::default()
            }),
            0.5,
        )
        .unwrap_or_default();
        assert_eq!(mid.height_dp, Some(80.0));
        assert_eq!(mid.shape, Some(ShapeSpec::symmetrical(28.0)));

        // Drawer: `width` blends (Flutter default 304 dp side).
        let mid = lerp_component_theme(
            Some(Md3DrawerThemeData {
                width_dp: Some(256.0),
                ..Md3DrawerThemeData::default()
            }),
            Some(Md3DrawerThemeData {
                width_dp: Some(352.0),
                ..Md3DrawerThemeData::default()
            }),
            0.5,
        )
        .unwrap_or_default();
        assert_eq!(mid.width_dp, Some(304.0));

        // ButtonTheme: `minWidth`/`height` blend (88/36 defaults
        // midpoint of 80/32 and 96/40 is 88/36).
        let mid = lerp_component_theme(
            Some(Md3ButtonThemeData {
                min_width_dp: Some(80.0),
                height_dp: Some(32.0),
                ..Md3ButtonThemeData::default()
            }),
            Some(Md3ButtonThemeData {
                min_width_dp: Some(96.0),
                height_dp: Some(40.0),
                ..Md3ButtonThemeData::default()
            }),
            0.5,
        )
        .unwrap_or_default();
        assert_eq!(mid.min_width_dp, Some(88.0));
        assert_eq!(mid.height_dp, Some(36.0));

        // Scrollbar: `thickness` blends linearly (8 -> 12 = 10).
        let mid = lerp_component_theme(
            Some(Md3ScrollbarThemeData {
                thickness_dp: Some(8.0),
                thumb_color: Some(Color::srgb_u8(0x10, 0x20, 0x30)),
                ..Md3ScrollbarThemeData::default()
            }),
            Some(Md3ScrollbarThemeData {
                thickness_dp: Some(12.0),
                thumb_color: Some(Color::srgb_u8(0x50, 0x60, 0x70)),
                ..Md3ScrollbarThemeData::default()
            }),
            0.5,
        )
        .unwrap_or_default();
        assert_eq!(mid.thickness_dp, Some(10.0));
        assert_eq!(
            mid.thumb_color,
            Some(lerp_srgba(
                Color::srgb_u8(0x10, 0x20, 0x30),
                Color::srgb_u8(0x50, 0x60, 0x70),
                0.5
            ))
        );
    }
}
