//! Navigation bar/rail theme resolution helpers (split from
//! `bar_rail.rs` for the 1,000-line limit, WP-31/NAV-01).

use super::model::{Md3NavigationBarStyle, Md3NavigationLabelBehavior, Md3NavigationRailStyle};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3NavigationBarThemeData;
use crate::foundations::component_themes_more::Md3NavigationRailThemeData;
use crate::foundations::safe_area_sync::Md3SafeAreaPolicy;
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::typography::TypeScaleToken;

/// Resolves the effective navigation-bar style (WP-20-1/F03): explicit
/// widget parameters win over `NavigationBarThemeData` fields, which
/// win over the M3 defaults already carried by `style`
/// (`navigation_bar_theme.dart:58-98`).
pub(super) fn resolve_navigation_bar_style(
    style: &mut Md3NavigationBarStyle,
    background_override: Option<SemanticToken>,
    indicator_override: Option<SemanticToken>,
    height_override: Option<f32>,
    label_style_override: Option<TypeScaleToken>,
    theme_data: &Md3NavigationBarThemeData,
    bottom_background: Option<SemanticToken>,
    bottom_label_style: Option<TypeScaleToken>,
) {
    let resting = Md3InteractionState::new();
    if let Some(token) = background_override
        .or_else(|| {
            resolve_state_property(None, theme_data.background_color.as_ref(), resting).copied()
        })
        .or(bottom_background)
    {
        style.background = token;
    }
    if let Some(token) = indicator_override.or_else(|| {
        resolve_state_property(None, theme_data.indicator_color.as_ref(), resting).copied()
    }) {
        style.indicator = token;
    }
    if let Some(height) = height_override.or_else(|| {
        theme_data
            .height_dp
            .filter(|height| height.is_finite() && *height > 0.0)
    }) {
        style.height_dp = height;
    }
    if let Some(label_style) = label_style_override
        .or(theme_data.label_text_style)
        .or(bottom_label_style)
    {
        style.label_style = label_style;
    }
}

/// Applies the remaining `NavigationBarThemeData` slots (WP-31/NAV-01)
/// to the bar style: indicator shape, elevation/shadow/tint, overlay,
/// label padding, and the per-state icon/label colours resolved
/// against the selected/resting states. No direct widget setters
/// exist for these slots, so the theme writes them unconditionally.
pub(super) fn apply_navigation_bar_theme(
    style: &mut Md3NavigationBarStyle,
    theme_data: &Md3NavigationBarThemeData,
) {
    style.indicator_shape = theme_data.indicator_shape;
    style.elevation_dp = theme_data
        .elevation_dp
        .filter(|dp| dp.is_finite() && *dp >= 0.0);
    style.shadow_color = theme_data.shadow_color;
    style.surface_tint_color = theme_data.surface_tint_color;
    style.overlay_color = theme_data.overlay_color;
    style.label_padding_dp = theme_data
        .label_padding_dp
        .filter(|dp| dp.is_finite() && *dp >= 0.0);
    let selected_state = Md3InteractionState {
        selected: true,
        ..Md3InteractionState::new()
    };
    style.selected_icon_color =
        resolve_state_property(None, theme_data.icon_theme_color.as_ref(), selected_state).copied();
    style.unselected_icon_color = resolve_state_property(
        None,
        theme_data.icon_theme_color.as_ref(),
        Md3InteractionState::new(),
    )
    .copied();
    style.selected_label_color =
        resolve_state_property(None, theme_data.label_color.as_ref(), selected_state).copied();
    style.unselected_label_color = resolve_state_property(
        None,
        theme_data.label_color.as_ref(),
        Md3InteractionState::new(),
    )
    .copied();
}

/// Resolves the effective bar label behaviour (WP-31/NAV-01): an
/// explicit widget behaviour wins, then
/// `NavigationBarThemeData.labelBehavior`, then the legacy
/// bottom-navigation-bar `showSelectedLabels`/`showUnselectedLabels`
/// mapping, then the builder default.
pub(super) const fn resolve_bar_label_behavior(
    explicit: Md3NavigationLabelBehavior,
    labels_explicit: bool,
    theme_behavior: Option<Md3NavigationLabelBehavior>,
    show_selected_labels: Option<bool>,
    show_unselected_labels: Option<bool>,
) -> Md3NavigationLabelBehavior {
    if labels_explicit {
        return explicit;
    }
    if let Some(theme_behavior) = theme_behavior {
        return theme_behavior;
    }
    match (show_selected_labels, show_unselected_labels) {
        (Some(false), Some(false)) => Md3NavigationLabelBehavior::AlwaysHide,
        (Some(true), Some(false)) => Md3NavigationLabelBehavior::OnlyShowSelected,
        _ => explicit,
    }
}

/// Builds the bar's bottom safe-area policy (Flutter `SafeArea` around the
/// fixed-height bar, `material/navigation_bar.dart:291-292`).
///
/// The spawn `Node` height already is `style.height_dp`, so folding the inset
/// over it yields `style.height_dp + bottom_inset` without hard-coding 80.
///
/// `maintainBottomViewPadding` forwards to the same `SafeArea`
/// (`navigation_bar.dart:121,292`, WP-25-1/ADAPT-11); `None` when neither the
/// bottom edge nor a pinned inset nor that flag asks for a policy.
pub(super) const fn navigation_bar_safe_area_policy(
    maintain_bottom: bool,
    maintain_bottom_view_padding: bool,
    bottom_inset_dp: Option<f32>,
) -> Option<Md3SafeAreaPolicy> {
    if !maintain_bottom && !maintain_bottom_view_padding && bottom_inset_dp.is_none() {
        return None;
    }
    let mut policy = Md3SafeAreaPolicy::bottom_bar()
        .maintain_bottom(maintain_bottom)
        .maintain_bottom_view_padding(maintain_bottom_view_padding);
    if let Some(inset) = bottom_inset_dp {
        policy = policy.bottom_inset_dp(inset);
    }
    Some(policy)
}

/// Which rail builder setters were called explicitly (WP-31/NAV-01):
/// the rail theme resolves under each of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per independently-set rail builder property (WP-31/NAV-01)"
)]
pub(super) struct RailThemeExplicitness {
    /// `min_width(...)` was called.
    pub(super) min_width: bool,
    /// `min_extended_width(...)` was called.
    pub(super) min_extended_width: bool,
    /// `label_type(...)` was called.
    pub(super) label_type: bool,
    /// `use_indicator(...)` was called.
    pub(super) use_indicator: bool,
    /// `group_alignment(...)` was called.
    pub(super) group_alignment: bool,
    /// `elevation(...)` was called (suppresses the continuous dp slot).
    pub(super) elevation: bool,
}

/// Applies the `NavigationRailThemeData` slots (WP-31/NAV-01) to the
/// rail style under the explicit widget setters, returning the
/// resolved group alignment.
pub(super) fn apply_navigation_rail_theme(
    style: &mut Md3NavigationRailStyle,
    group_alignment: f32,
    theme_data: &Md3NavigationRailThemeData,
    explicit: RailThemeExplicitness,
) -> f32 {
    if !explicit.min_width
        && let Some(width) = theme_data
            .min_width_dp
            .filter(|width| width.is_finite() && *width > 0.0)
    {
        style.min_width_dp = width;
    }
    if !explicit.min_extended_width
        && let Some(width) = theme_data
            .min_extended_width_dp
            .filter(|width| width.is_finite() && *width > 0.0)
    {
        style.min_extended_width_dp = width;
    }
    if !explicit.label_type
        && let Some(label_type) = theme_data.label_type
    {
        style.label_type = label_type;
    }
    if !explicit.use_indicator
        && let Some(use_indicator) = theme_data.use_indicator
    {
        style.use_indicator = use_indicator;
    }
    style.indicator_shape = theme_data.indicator_shape;
    style.elevation_dp = if explicit.elevation {
        None
    } else {
        theme_data
            .elevation_dp
            .filter(|dp| dp.is_finite() && *dp >= 0.0)
    };
    style.selected_label_style = theme_data.selected_label_text_style;
    style.unselected_label_style = theme_data.unselected_label_text_style;
    style.selected_icon_color = theme_data.selected_icon_theme_color;
    style.unselected_icon_color = theme_data.unselected_icon_theme_color;
    if explicit.group_alignment {
        return group_alignment;
    }
    theme_data
        .group_alignment
        .filter(|alignment| alignment.is_finite())
        .map_or(group_alignment, |alignment| alignment.clamp(-1.0, 1.0))
}
