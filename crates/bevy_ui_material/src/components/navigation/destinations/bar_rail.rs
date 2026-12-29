//! Navigation bar and navigation rail builders.

use super::animation::Md3NavigationSurfaceTransition;
use super::model::{
    Md3NavigationBarMarker, Md3NavigationBarStyle, Md3NavigationDestination,
    Md3NavigationLabelBehavior, Md3NavigationRailGroup, Md3NavigationRailLabelType,
    Md3NavigationRailMarker, Md3NavigationRailMode, Md3NavigationRailStyle, Md3NavigationState,
    NAVIGATION_BAR_HEIGHT_DP, NAVIGATION_BAR_MAX_DESTINATIONS, NAVIGATION_BAR_MIN_DESTINATIONS,
    NAVIGATION_ITEM_HEIGHT_DP, NAVIGATION_RAIL_COLLAPSED_WIDTH_DP,
    NAVIGATION_RAIL_EXPANDED_WIDTH_DP, NAVIGATION_RAIL_MAX_DESTINATIONS,
    NAVIGATION_RAIL_MIN_DESTINATIONS, NAVIGATION_RAIL_TOP_SPACER_DP,
};
use super::nav_theme::{
    RailThemeExplicitness, apply_navigation_bar_theme, apply_navigation_rail_theme,
    navigation_bar_safe_area_policy, resolve_bar_label_behavior, resolve_navigation_bar_style,
};
use super::spawn::{
    Md3DestinationLayout, Md3DestinationOptions, clamp_index, install_modal_trap_commands,
    mirror_host_inner_radius, spawn_destination_item, spawn_scrim,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::layout::Md3ScrollViewport;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3NavigationBarThemeData;
use crate::foundations::component_themes_more::Md3NavigationRailThemeData;
use crate::foundations::component_themes_rest::Md3BottomNavigationBarThemeData;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::safe_area_sync::{Md3SafeAreaPolicy, sanitize_safe_area_inset};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::math::Vec2;
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, FlexDirection, JustifyContent, Node, Overflow,
    RelativeCursorPosition, ScrollPosition, UiRect, Val, ZIndex,
};
use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

/// Fluent builder for a Material Design 3 navigation bar.
///
/// The bar is intended for three to five destinations at the compact
/// breakpoint. Every destination grows evenly and the active item shows a pill
/// indicator in [`SemanticToken::SecondaryContainer`].
pub struct Md3NavigationBar<A: Bundle = ()> {
    destinations: Vec<Md3NavigationDestination>,
    selected_index: usize,
    label_behavior: Md3NavigationLabelBehavior,
    style: Md3NavigationBarStyle,
    // Explicit widget parameters (WP-20-1/F03): the concrete `style`
    // defaults cannot distinguish "host set" from "M3 default", so the
    // setters record their values here for the spawn-time
    // widget > theme > default resolution.
    background_override: Option<SemanticToken>,
    indicator_override: Option<SemanticToken>,
    height_override: Option<f32>,
    label_style_override: Option<TypeScaleToken>,
    theme_data: Option<Md3NavigationBarThemeData>,
    bottom_navigation_bar_theme: Option<Md3BottomNavigationBarThemeData>,
    labels_explicit: bool,
    maintain_bottom: bool,
    maintain_bottom_view_padding: bool,
    bottom_inset_dp: Option<f32>,
    action: A,
}

impl Md3NavigationBar<()> {
    /// Creates a navigation bar for `destinations`.
    #[must_use]
    pub const fn new(destinations: Vec<Md3NavigationDestination>) -> Self {
        Self {
            destinations,
            selected_index: 0,
            label_behavior: Md3NavigationLabelBehavior::AlwaysShow,
            style: Md3NavigationBarStyle {
                background: SemanticToken::SurfaceContainer,
                indicator: SemanticToken::SecondaryContainer,
                height_dp: NAVIGATION_BAR_HEIGHT_DP,
                label_style: TypeScaleToken::LabelMedium,
                indicator_shape: None,
                elevation_dp: None,
                shadow_color: None,
                surface_tint_color: None,
                overlay_color: None,
                label_padding_dp: None,
                selected_icon_color: None,
                unselected_icon_color: None,
                selected_label_color: None,
                unselected_label_color: None,
            },
            background_override: None,
            indicator_override: None,
            height_override: None,
            label_style_override: None,
            theme_data: None,
            bottom_navigation_bar_theme: None,
            labels_explicit: false,
            maintain_bottom: true,
            maintain_bottom_view_padding: false,
            bottom_inset_dp: None,
            action: (),
        }
    }

    /// Returns `true` when `count` lies in the supported `3..=5` range.
    #[must_use]
    pub const fn supports_count(count: usize) -> bool {
        matches!(
            count,
            NAVIGATION_BAR_MIN_DESTINATIONS..=NAVIGATION_BAR_MAX_DESTINATIONS
        )
    }
}

impl<A: Bundle> Md3NavigationBar<A> {
    /// Selects the initially active destination.
    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = index;
        self
    }

    /// Shows or hides destination labels.
    ///
    /// This is the two-state convenience form of
    /// [`Self::label_behavior`]: `false` maps to
    /// [`Md3NavigationLabelBehavior::AlwaysHide`].
    #[must_use]
    pub const fn labels(mut self, show_labels: bool) -> Self {
        self.label_behavior = if show_labels {
            Md3NavigationLabelBehavior::AlwaysShow
        } else {
            Md3NavigationLabelBehavior::AlwaysHide
        };
        self.labels_explicit = true;
        self
    }

    /// Selects Flutter's three-state `NavigationDestinationLabelBehavior`.
    #[must_use]
    pub const fn label_behavior(mut self, label_behavior: Md3NavigationLabelBehavior) -> Self {
        self.label_behavior = label_behavior;
        self.labels_explicit = true;
        self
    }

    /// Overrides the container role (`NavigationBar.backgroundColor`).
    #[must_use]
    pub const fn background(mut self, token: SemanticToken) -> Self {
        self.style.background = token;
        self.background_override = Some(token);
        self
    }

    /// Overrides the active-indicator fill (`NavigationBar.indicatorColor`).
    #[must_use]
    pub const fn indicator(mut self, token: SemanticToken) -> Self {
        self.style.indicator = token;
        self.indicator_override = Some(token);
        self
    }

    /// Overrides the bar height in density-independent pixels
    /// (`NavigationBar.height`).
    #[must_use]
    pub const fn height_dp(mut self, height_dp: f32) -> Self {
        self.style.height_dp = height_dp;
        self.height_override = Some(height_dp);
        self
    }

    /// Overrides the destination label type scale
    /// (`NavigationBar.labelTextStyle`).
    #[must_use]
    pub const fn label_style(mut self, style: TypeScaleToken) -> Self {
        self.style.label_style = style;
        self.label_style_override = Some(style);
        self
    }

    /// Sets the component-theme overrides (`NavigationBarThemeData`,
    /// `navigation_bar_theme.dart:58-98` simplified) resolved under
    /// every explicit builder parameter (`widget > theme > M3
    /// defaults`, WP-20-1/F03).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3NavigationBarThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the legacy bottom-navigation-bar theme overrides
    /// (`BottomNavigationBarThemeData`, WP-26-11/MAT-01) resolved
    /// below [`Self::theme_data`] and `Md3Theme::navigation_bar_theme`.
    #[must_use]
    pub const fn bottom_navigation_bar_theme_data(
        mut self,
        theme_data: Md3BottomNavigationBarThemeData,
    ) -> Self {
        self.bottom_navigation_bar_theme = Some(theme_data);
        self
    }

    /// Sets whether the bar avoids the bottom system inset
    /// (Flutter's `SafeArea` around the bar's fixed-height box,
    /// `material/navigation_bar.dart:291-292`; default `true` here).
    ///
    /// The maintained inset grows the bar height above
    /// [`Md3NavigationBarStyle::height_dp`] and becomes bottom
    /// padding, so the destination row keeps its height; the
    /// configured style height is the base, never a hard-coded
    /// 80 dp. Calling [`Self::bottom_inset_dp`] afterwards
    /// re-enables it with the pinned value.
    #[must_use]
    pub const fn maintain_bottom(mut self, maintain: bool) -> Self {
        self.maintain_bottom = maintain;
        self
    }

    /// Sets whether the maintained bottom inset reads the full
    /// `viewPadding` basis, keeping the bar height stable while the
    /// keyboard is up (Flutter's `NavigationBar.maintainBottomViewPadding`,
    /// default `false`, `material/navigation_bar.dart:121,266-292`,
    /// forwarded to its `SafeArea` at `:291-292`).
    ///
    /// Only substitutes the bottom source of the safe-area policy:
    /// it takes effect together with [`Self::maintain_bottom`], and
    /// a pinned [`Self::bottom_inset_dp`] still wins.
    #[must_use]
    pub const fn maintain_bottom_view_padding(mut self, maintain: bool) -> Self {
        self.maintain_bottom_view_padding = maintain;
        self
    }

    /// Pins a hard bottom inset in `dp` instead of reading the
    /// viewport.
    ///
    /// The value wins over `Md3ViewportContext.safe_area.bottom`
    /// and also applies when no viewport context exists; negative
    /// or non-finite values sanitise to `0.0`. Setting it
    /// re-enables [`Self::maintain_bottom`].
    #[must_use]
    pub const fn bottom_inset_dp(mut self, inset_dp: f32) -> Self {
        self.maintain_bottom = true;
        self.bottom_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Replaces the action bundle attached to the bar root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3NavigationBar<B> {
        let Self {
            destinations,
            selected_index,
            label_behavior,
            style,
            background_override,
            indicator_override,
            height_override,
            label_style_override,
            theme_data,
            bottom_navigation_bar_theme,
            labels_explicit,
            maintain_bottom,
            maintain_bottom_view_padding,
            bottom_inset_dp,
            ..
        } = self;
        Md3NavigationBar {
            destinations,
            selected_index,
            label_behavior,
            style,
            background_override,
            indicator_override,
            height_override,
            label_style_override,
            theme_data,
            bottom_navigation_bar_theme,
            labels_explicit,
            maintain_bottom,
            maintain_bottom_view_padding,
            bottom_inset_dp,
            action,
        }
    }

    /// Spawns the navigation bar as a child of `parent`.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the bar subtree and its destinations (WP-26-11 bottom-navigation fallback wiring)"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            destinations,
            selected_index,
            label_behavior,
            mut style,
            background_override,
            indicator_override,
            height_override,
            label_style_override,
            theme_data,
            bottom_navigation_bar_theme,
            labels_explicit,
            maintain_bottom,
            maintain_bottom_view_padding,
            bottom_inset_dp,
            action,
        } = self;
        // WP-20-1/F03 + WP-24-5 + WP-26-11/MAT-01: widget > builder
        // theme > `Md3Theme.navigation_bar_theme` > legacy
        // bottom-navigation-bar theme (builder clone over
        // `Md3Theme.bottom_navigation_bar_theme`) > M3 defaults.
        let bottom_theme = bottom_navigation_bar_theme
            .unwrap_or_default()
            .filled_from_opt(theme.bottom_navigation_bar_theme.as_ref());
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.navigation_bar_theme.as_ref());
        resolve_navigation_bar_style(
            &mut style,
            background_override,
            indicator_override,
            height_override,
            label_style_override,
            &theme_data,
            bottom_theme.background_color,
            bottom_theme.selected_label_style,
        );
        apply_navigation_bar_theme(&mut style, &theme_data);
        let label_behavior = resolve_bar_label_behavior(
            label_behavior,
            labels_explicit,
            theme_data.label_behavior,
            bottom_theme.show_selected_labels,
            bottom_theme.show_unselected_labels,
        );
        // WP-4 (N-11): Flutter asserts destination count/index validity in
        // debug builds (`navigation_bar.dart:122-123`); the release path
        // keeps the documented clamp fallback below.
        debug_assert!(
            Md3NavigationBar::<()>::supports_count(destinations.len()),
            "Md3NavigationBar supports {}..={} destinations, got {}",
            NAVIGATION_BAR_MIN_DESTINATIONS,
            NAVIGATION_BAR_MAX_DESTINATIONS,
            destinations.len()
        );
        debug_assert!(
            style.height_dp > 0.0,
            "Md3NavigationBar height_dp must be positive, got {}",
            style.height_dp
        );
        debug_assert!(
            destinations.is_empty() || selected_index < destinations.len(),
            "Md3NavigationBar selected_index {selected_index} out of range for {} destinations",
            destinations.len()
        );
        let scheme = theme.color_scheme();
        let selected_index = clamp_index(selected_index, destinations.len());

        let mut root = parent.spawn((
            Md3NavigationBarMarker,
            Md3NavigationState::new(selected_index).with_count(destinations.len()),
            label_behavior,
            style,
            // WP-2 (N-27): the bar is a `tabBar` container for its tab
            // destinations (`navigation_bar.dart:293-306`).
            Md3A11yMeta::new(Md3A11yRole::TabList).with_label(md3_builtin_label(
                &theme.locale,
                Md3BuiltInLabel::NavigationBar,
            )),
            Node {
                width: Val::Percent(100.0),
                // Fixed height plus an equal minimum: the safe-area
                // policy below extends both by the bottom inset, so an
                // inset-bound bar grows past `height_dp` instead of
                // squeezing its destinations (Flutter's
                // `SafeArea`-around-fixed-box preferred-size contract).
                height: Val::Px(style.height_dp),
                min_height: Val::Px(style.height_dp),
                // WP-3 (N-09): destinations run right-to-left in RTL.
                flex_direction: if theme.direction.is_rtl() {
                    FlexDirection::RowReverse
                } else {
                    FlexDirection::Row
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceEvenly,
                ..Default::default()
            },
            // WP-31/NAV-01: a themed surface tint composites over the
            // fill at spawn (snapshot semantics, like the drawer) and
            // drops the token binding below so the colour sync does
            // not repaint it exact.
            BackgroundColor(apply_surface_tint(
                scheme.color(style.background),
                style.surface_tint_color,
                style.elevation_dp.unwrap_or(0.0),
            )),
            ThemeBackgroundColor::new(style.background),
            // M3 NavigationBar uses `elevation: 3` only for the tonal
            // `surfaceContainer` role and sets `shadowColor: transparent`
            // (`navigation_bar_defaults_m3.g.dart:14-29`). Attaching a
            // `ThemeElevation` here would paint a bevy `BoxShadow`, so the bar
            // deliberately stays shadow-free.
            action,
        ));
        let owner = root.id();
        if style.surface_tint_color.is_some() {
            root.remove::<ThemeBackgroundColor>();
        }
        // WP-31/NAV-01: `NavigationBarThemeData.elevation` (continuous
        // dp) opts the shadow-free bar into a real shadow; the legacy
        // WP-26-11/MAT-01 bottom-navigation elevation below it remains
        // as the fallback, and a themed shadow colour routes through
        // the elevation channel.
        if let Some(dp) = style.elevation_dp {
            root.insert(ThemeElevation::at_dp(dp));
        } else if let Some(dp) = bottom_theme.elevation_dp.filter(|dp| dp.is_finite()) {
            root.insert(ThemeElevation::at_dp(dp));
        }
        if let Some(shadow_color) = style.shadow_color {
            root.insert(ThemeShadowColor::new(shadow_color));
        }
        // Bottom safe area (see `navigation_bar_safe_area_policy`).
        if let Some(policy) = navigation_bar_safe_area_policy(
            maintain_bottom,
            maintain_bottom_view_padding,
            bottom_inset_dp,
        ) {
            root.insert(policy);
        }
        root.with_children(|bar| {
            for (index, destination) in destinations.iter().enumerate() {
                let selected = index == selected_index;
                spawn_destination_item(
                    bar,
                    index,
                    destination,
                    selected,
                    Md3DestinationLayout::Bar,
                    Md3DestinationOptions::bar(
                        label_behavior,
                        style.indicator,
                        Some(style.label_style),
                        destinations.len(),
                    )
                    .with_item_colors(
                        bottom_theme
                            .selected_icon_theme
                            .and_then(|icon_theme| icon_theme.color)
                            .or(bottom_theme.selected_item_color),
                        bottom_theme
                            .unselected_icon_theme
                            .and_then(|icon_theme| icon_theme.color)
                            .or(bottom_theme.unselected_item_color),
                    )
                    // WP-31/NAV-01: specific themed icon/label colours,
                    // indicator shape, and label padding outrank the
                    // legacy combined item colour above.
                    .with_icon_colors(style.selected_icon_color, style.unselected_icon_color)
                    .with_label_colors(style.selected_label_color, style.unselected_label_color)
                    .with_indicator_shape(style.indicator_shape)
                    .with_label_padding(style.label_padding_dp)
                    .with_overlay_color(style.overlay_color),
                    theme,
                );
            }
        });
        owner
    }
}

/// Fluent builder for a Material Design 3 navigation rail.
///
/// Collapsed rails are 80 dp wide and show icons only; expanded rails are
/// 256 dp wide and reveal labels. A rail can host an optional FAB, and modal
/// expansion places a dismissible scrim behind the rail.
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder flags mirror independent Flutter NavigationRail properties"
)]
pub struct Md3NavigationRail<A: Bundle = ()> {
    destinations: Vec<Md3NavigationDestination>,
    selected_index: usize,
    expanded: bool,
    mode: Md3NavigationRailMode,
    fab: Option<Entity>,
    trailing: Option<Entity>,
    leading_at_top: bool,
    trailing_at_bottom: bool,
    group_alignment: f32,
    scrollable: bool,
    style: Md3NavigationRailStyle,
    background_override: Option<SemanticToken>,
    indicator_override: Option<SemanticToken>,
    elevation_override: Option<ElevationLevel>,
    // WP-31/NAV-01: explicitness tracking for the setters whose
    // style slots the rail theme now also carries (widget > theme).
    min_width_explicit: bool,
    min_extended_width_explicit: bool,
    label_type_explicit: bool,
    use_indicator_explicit: bool,
    group_alignment_explicit: bool,
    theme_data: Option<Md3NavigationRailThemeData>,
    maintain_start: bool,
    start_inset_dp: Option<f32>,
    action: A,
}

impl Md3NavigationRail<()> {
    /// Creates a collapsed, non-modal navigation rail.
    #[must_use]
    pub const fn new(destinations: Vec<Md3NavigationDestination>) -> Self {
        Self {
            destinations,
            selected_index: 0,
            expanded: false,
            mode: Md3NavigationRailMode::NonModal,
            fab: None,
            trailing: None,
            // WP-4 (N-13): Flutter defaults — leading at top, trailing in
            // the destination group (`navigation_rail.dart:112-113`),
            // group aligned to the start, non-scrollable.
            leading_at_top: true,
            trailing_at_bottom: false,
            group_alignment: -1.0,
            scrollable: false,
            style: Md3NavigationRailStyle {
                min_width_dp: NAVIGATION_RAIL_COLLAPSED_WIDTH_DP,
                min_extended_width_dp: NAVIGATION_RAIL_EXPANDED_WIDTH_DP,
                label_type: Md3NavigationRailLabelType::None,
                use_indicator: true,
                indicator: SemanticToken::SecondaryContainer,
                background: SemanticToken::Surface,
                elevation: ElevationLevel::Level0,
                indicator_shape: None,
                elevation_dp: None,
                selected_label_style: None,
                unselected_label_style: None,
                selected_icon_color: None,
                unselected_icon_color: None,
            },
            background_override: None,
            indicator_override: None,
            elevation_override: None,
            min_width_explicit: false,
            min_extended_width_explicit: false,
            label_type_explicit: false,
            use_indicator_explicit: false,
            group_alignment_explicit: false,
            theme_data: None,
            maintain_start: true,
            start_inset_dp: None,
            action: (),
        }
    }

    /// Returns `true` when `count` lies in the supported `3..=7` range.
    #[must_use]
    pub const fn supports_count(count: usize) -> bool {
        matches!(
            count,
            NAVIGATION_RAIL_MIN_DESTINATIONS..=NAVIGATION_RAIL_MAX_DESTINATIONS
        )
    }

    /// Returns the rail width for the requested expansion state.
    #[must_use]
    pub const fn width_dp(expanded: bool) -> f32 {
        if expanded {
            NAVIGATION_RAIL_EXPANDED_WIDTH_DP
        } else {
            NAVIGATION_RAIL_COLLAPSED_WIDTH_DP
        }
    }
}

impl<A: Bundle> Md3NavigationRail<A> {
    /// Selects the initially active destination.
    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = index;
        self
    }

    /// Chooses between the collapsed and expanded presentation.
    #[must_use]
    pub const fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Chooses between non-modal and modal expansion.
    #[must_use]
    pub const fn mode(mut self, mode: Md3NavigationRailMode) -> Self {
        self.mode = mode;
        self
    }

    /// Attaches a FAB entity above the destinations.
    #[must_use]
    pub const fn fab(mut self, fab: Entity) -> Self {
        self.fab = Some(fab);
        self
    }

    /// Attaches Flutter's `NavigationRail.leading` widget above the
    /// destinations.
    ///
    /// This is the same slot as [`Self::fab`] (`leadingAtTop: true` in
    /// Flutter), named after the Flutter API.
    #[must_use]
    pub const fn leading(self, leading: Entity) -> Self {
        self.fab(leading)
    }

    /// Attaches Flutter's `NavigationRail.trailing` widget below the
    /// destinations.
    ///
    /// Placement follows [`Self::trailing_at_bottom`] (Flutter default
    /// `false`: the widget stays in the destination group).
    #[must_use]
    pub const fn trailing(mut self, trailing: Entity) -> Self {
        self.trailing = Some(trailing);
        self
    }

    /// Places the leading (FAB) widget at the top (`leadingAtTop`,
    /// default `true`); `false` puts it after the destination group.
    #[must_use]
    pub const fn leading_at_top(mut self, at_top: bool) -> Self {
        self.leading_at_top = at_top;
        self
    }

    /// Pins the trailing widget to the bottom edge (`trailingAtBottom`).
    ///
    /// Flutter defaults this to `false` (`navigation_rail.dart:113`), so
    /// trailing stays in the destination group; hosts that relied on the
    /// crate's former always-pinned behaviour pass `true` here.
    #[must_use]
    pub const fn trailing_at_bottom(mut self, at_bottom: bool) -> Self {
        self.trailing_at_bottom = at_bottom;
        self
    }

    /// Aligns the destination group along the rail (`groupAlignment`,
    /// `-1.0` start, `0.0` centre, `1.0` end; clamped to `-1.0..=1.0`,
    /// non-finite values fall back to `-1.0`).
    ///
    /// Md-nav WP-26-6/NAV-01: the value is continuous, like Flutter's
    /// `Alignment(0, groupAlignment)` inside the `Flexible` group slot
    /// (`navigation_rail.dart:566-568`).
    ///
    /// The non-scrollable rail hangs a spacer pair with `flex_grow` ratio
    /// `(a + 1) : (1 - a)` around the group, so `0.25` puts the group at
    /// 62.5 % of the free height instead of bucketing to start/centre/end.
    ///
    /// The leading (FAB) slot at the top and a `trailingAtBottom` widget stay
    /// fixed outside the group (Flutter `:562-569`); a leading or trailing
    /// inside the group (`leadingAtTop: false` / `trailingAtBottom: false`)
    /// moves with it.
    ///
    /// Scrollable rails ignore the value (their group fills the scroll
    /// viewport, Flutter's `SingleChildScrollView` inside the same `Align`).
    #[must_use]
    pub const fn group_alignment(mut self, alignment: f32) -> Self {
        self.group_alignment_explicit = true;
        self.group_alignment = if alignment.is_finite() {
            alignment.clamp(-1.0, 1.0)
        } else {
            -1.0
        };
        self
    }

    /// Makes the destination group scroll vertically (`scrollable`):
    /// the group lives in a scroll wrapper so rails with many
    /// destinations stay usable on short windows. Defaults to `false`.
    #[must_use]
    pub const fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// Overrides the collapsed rail width (`NavigationRail.minWidth`).
    #[must_use]
    pub const fn min_width(mut self, width_dp: f32) -> Self {
        self.style.min_width_dp = width_dp;
        self.min_width_explicit = true;
        self
    }

    /// Overrides the extended rail width (`NavigationRail.minExtendedWidth`).
    #[must_use]
    pub const fn min_extended_width(mut self, width_dp: f32) -> Self {
        self.style.min_extended_width_dp = width_dp;
        self.min_extended_width_explicit = true;
        self
    }

    /// Selects the collapsed label visibility (`NavigationRail.labelType`).
    #[must_use]
    pub const fn label_type(mut self, label_type: Md3NavigationRailLabelType) -> Self {
        self.style.label_type = label_type;
        self.label_type_explicit = true;
        self
    }

    /// Enables or disables the active indicator pill
    /// (`NavigationRail.useIndicator`).
    #[must_use]
    pub const fn use_indicator(mut self, use_indicator: bool) -> Self {
        self.style.use_indicator = use_indicator;
        self.use_indicator_explicit = true;
        self
    }

    /// Overrides the active-indicator fill (`NavigationRail.indicatorColor`).
    #[must_use]
    pub const fn indicator(mut self, token: SemanticToken) -> Self {
        self.style.indicator = token;
        self.indicator_override = Some(token);
        self
    }

    /// Overrides the rail container role (`NavigationRail.backgroundColor`).
    #[must_use]
    pub const fn background(mut self, token: SemanticToken) -> Self {
        self.style.background = token;
        self.background_override = Some(token);
        self
    }

    /// Overrides the rail surface elevation (`NavigationRail.elevation`).
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.style.elevation = elevation;
        self.elevation_override = Some(elevation);
        self
    }

    /// Sets the component-theme overrides (`NavigationRailThemeData`,
    /// WP-24-5) resolved under the widget `background`/`indicator`/
    /// `elevation` parameters and over
    /// `Md3Theme::navigation_rail_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3NavigationRailThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets whether the rail avoids the start-side system inset
    /// (Flutter's start-side `SafeArea`,
    /// `material/navigation_rail.dart:556-558`; default `true` here).
    ///
    /// The maintained inset becomes padding on the start edge
    /// inside the rail width; the collapsed/expanded widths and
    /// the runtime expansion system are untouched. Calling
    /// [`Self::start_inset_dp`] afterwards re-enables it with the
    /// pinned value.
    #[must_use]
    pub const fn maintain_start(mut self, maintain: bool) -> Self {
        self.maintain_start = maintain;
        self
    }

    /// Pins a hard start-edge inset in `dp` instead of reading the
    /// viewport.
    ///
    /// The value wins over the viewport's start-side inset and
    /// also applies when no viewport context exists; negative or
    /// non-finite values sanitise to `0.0`. Setting it re-enables
    /// [`Self::maintain_start`].
    #[must_use]
    pub const fn start_inset_dp(mut self, inset_dp: f32) -> Self {
        self.maintain_start = true;
        self.start_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Replaces the action bundle attached to the rail root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3NavigationRail<B> {
        let Self {
            destinations,
            selected_index,
            expanded,
            mode,
            fab,
            trailing,
            leading_at_top,
            trailing_at_bottom,
            group_alignment,
            scrollable,
            style,
            background_override,
            indicator_override,
            elevation_override,
            min_width_explicit,
            min_extended_width_explicit,
            label_type_explicit,
            use_indicator_explicit,
            group_alignment_explicit,
            theme_data,
            maintain_start,
            start_inset_dp,
            ..
        } = self;
        Md3NavigationRail {
            destinations,
            selected_index,
            expanded,
            mode,
            fab,
            trailing,
            leading_at_top,
            trailing_at_bottom,
            group_alignment,
            scrollable,
            style,
            background_override,
            indicator_override,
            elevation_override,
            min_width_explicit,
            min_extended_width_explicit,
            label_type_explicit,
            use_indicator_explicit,
            group_alignment_explicit,
            theme_data,
            maintain_start,
            start_inset_dp,
            action,
        }
    }

    /// Spawns the navigation rail as a child of `parent`.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the rail subtree, scroll wrapper, and modal scrim"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            destinations,
            selected_index,
            expanded,
            mode,
            fab,
            trailing,
            leading_at_top,
            trailing_at_bottom,
            group_alignment,
            scrollable,
            style,
            background_override,
            indicator_override,
            elevation_override,
            min_width_explicit,
            min_extended_width_explicit,
            label_type_explicit,
            use_indicator_explicit,
            group_alignment_explicit,
            theme_data,
            maintain_start,
            start_inset_dp,
            action,
        } = self;
        // WP-24-5: effective rail theme = builder clone filled from
        // `Md3Theme.navigation_rail_theme`, under the explicit
        // widget parameters (tracked per field above).
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.navigation_rail_theme.as_ref());
        let mut style = style;
        if background_override.is_none()
            && let Some(token) = theme_data.background_color
        {
            style.background = token;
        }
        if indicator_override.is_none()
            && let Some(token) = theme_data.indicator_color
        {
            style.indicator = token;
        }
        if elevation_override.is_none()
            && let Some(level) = theme_data.elevation
        {
            style.elevation = level;
        }
        let group_alignment = apply_navigation_rail_theme(
            &mut style,
            group_alignment,
            &theme_data,
            RailThemeExplicitness {
                min_width: min_width_explicit,
                min_extended_width: min_extended_width_explicit,
                label_type: label_type_explicit,
                use_indicator: use_indicator_explicit,
                group_alignment: group_alignment_explicit,
                elevation: elevation_override.is_some(),
            },
        );
        // WP-4 (N-12): Flutter asserts rail inputs in debug builds
        // (`navigation_rail.dart:116-121`); release keeps the clamp.
        // A scrollable rail exists precisely for long destination lists,
        // so the `3..=7` supported range only asserts when it is fixed.
        debug_assert!(
            if scrollable {
                destinations.len() >= NAVIGATION_RAIL_MIN_DESTINATIONS
            } else {
                Md3NavigationRail::<()>::supports_count(destinations.len())
            },
            "Md3NavigationRail supports {}..={} destinations (or more when scrollable), got {}",
            NAVIGATION_RAIL_MIN_DESTINATIONS,
            NAVIGATION_RAIL_MAX_DESTINATIONS,
            destinations.len()
        );
        debug_assert!(
            style.min_width_dp > 0.0 && style.min_extended_width_dp > 0.0,
            "Md3NavigationRail widths must be positive, got min {} extended {}",
            style.min_width_dp,
            style.min_extended_width_dp
        );
        debug_assert!(
            style.min_extended_width_dp >= style.min_width_dp,
            "Md3NavigationRail min_extended_width ({}) must be >= min_width ({})",
            style.min_extended_width_dp,
            style.min_width_dp
        );
        debug_assert!(
            destinations.is_empty() || selected_index < destinations.len(),
            "Md3NavigationRail selected_index {selected_index} out of range for {} destinations",
            destinations.len()
        );
        let scheme = theme.color_scheme();
        let selected_index = clamp_index(selected_index, destinations.len());
        let state = Md3NavigationState::new(selected_index)
            .with_count(destinations.len())
            .with_rail_expanded(expanded);
        let width_dp = if expanded {
            style.min_extended_width_dp
        } else {
            style.min_width_dp
        };
        // Bevy clips `Overflow::clip()` children to a rectangle, so a rail that
        // fills a rounded host would paint its square `surface` background over
        // the host's rounded border. Flutter instead clips the rail to the
        // ancestor's `Clip.antiAlias` inner radius. Capture the host here so the
        // rail root can mirror that inner radius once the command queue runs.
        let host = parent.target_entity();
        // WP-31/NAV-01: continuous themed elevation overrides the
        // discrete level stamped in the spawn tuple below.
        let rail_elevation_dp = style.elevation_dp;

        let mut root = parent.spawn((
            Md3NavigationRailMarker,
            state,
            mode,
            style,
            Md3NavigationSurfaceTransition::settled(expanded),
            Md3A11yMeta::new(Md3A11yRole::Navigation).with_label(md3_builtin_label(
                &theme.locale,
                Md3BuiltInLabel::NavigationRail,
            )),
            Node {
                // Flutter's rail fills a bounded loose width and centres
                // its 80 dp group in it: the `Flexible` + `Align(0,
                // groupAlignment)` slot expands to the column's cross-axis
                // maximum (`navigation_rail.dart:593-595`), so the rail
                // takes the full loose width in a column parent but only
                // its `minWidth` in a row, where the main-axis constraint
                // is unbounded and the column shrink-wraps. `align_self:
                // Stretch` is the cross-axis form of that expansion: it
                // fills a column parent's width and only stretches the
                // height in a row parent, leaving the width at the
                // content/`min_width` size.
                align_self: AlignSelf::Stretch,
                min_width: Val::Px(width_dp),
                height: Val::Percent(100.0),
                min_height: Val::Px(NAVIGATION_ITEM_HEIGHT_DP),
                // Flutter's rail column starts below its 8 dp
                // `_verticalSpacer` (`navigation_rail.dart:561,1179`) and
                // carries no other root padding: destinations size
                // themselves (`minWidth` wide when collapsed, full width
                // when expanded).
                padding: UiRect::top(Val::Px(NAVIGATION_RAIL_TOP_SPACER_DP)),
                flex_direction: FlexDirection::Column,
                // WP-26-6/NAV-01: the root never distributes the group;
                // the leading slot stays fixed at the top, the
                // `flex_grow` group wrapper below absorbs the free
                // height, and `trailingAtBottom` pins to the bottom
                // edge (Flutter's column at `navigation_rail.dart:556-571`).
                justify_content: JustifyContent::FlexStart,
                // Flutter's rail column centres its children on the
                // cross axis (`navigation_rail.dart:559-571`, `Column`
                // default): the leading slot and a bottom trailing
                // widget sit centred in the rail width (256 dp expanded:
                // a 56 dp leading widget at x100..156), never glued to
                // the start edge. The group wrapper stretches full width
                // either way (`align_self` below).
                align_items: AlignItems::Center,
                // No root gap: Flutter separates leading and group with
                // its 8 dp `_verticalSpacer` (the leading slot's bottom
                // margin below) and puts nothing between the group and
                // a bottom trailing widget.
                row_gap: Val::ZERO,
                ..Default::default()
            },
            BackgroundColor(scheme.color(style.background)),
            ThemeBackgroundColor::new(style.background),
            ThemeElevation::new(style.elevation),
            ZIndex(2),
            action,
        ));
        let owner = root.id();
        if let Some(dp) = rail_elevation_dp {
            root.insert(ThemeElevation::at_dp(dp));
        }
        // Start-side safe area (Flutter `SafeArea(left: !isRTL,
        // right: isRTL, ...)` around the rail column,
        // `material/navigation_rail.dart:556-558`): padding only —
        // the expansion sync owns the rail width and keeps writing
        // it from the style every frame.
        if maintain_start || start_inset_dp.is_some() {
            let mut policy = Md3SafeAreaPolicy::start_edge()
                .maintain_start(maintain_start)
                .start_on_left(!theme.direction.is_rtl());
            if let Some(inset) = start_inset_dp {
                policy = policy.start_inset_dp(inset);
            }
            root.insert(policy);
        }
        // Mirror the host's inner corner radius on the rail background. This is
        // Flutter's rounded `Clip` for a child that fills its ancestor: the
        // 1 dp host border stays visible all the way around instead of being
        // covered by a square rail corner.
        mirror_host_inner_radius(&mut root.commands(), host, owner);
        let (fab_top, fab_after) = if leading_at_top {
            (fab, None)
        } else {
            (None, fab)
        };
        if let Some(fab) = fab_top {
            root.add_child(fab);
            // Flutter `_verticalSpacer` (8 dp) between the leading slot
            // and the destination group (`navigation_rail.dart:562-565`);
            // the root's own 8 dp top padding is the spacer above it.
            root.commands()
                .queue(move |world: &mut bevy::ecs::world::World| {
                    if let Some(mut node) = world.get_mut::<Node>(fab) {
                        node.margin.bottom = Val::Px(NAVIGATION_RAIL_TOP_SPACER_DP);
                    }
                });
        }
        let trailing_in_group = trailing.filter(|_| !trailing_at_bottom);
        let trailing_at_bottom_entity = trailing.filter(|_| trailing_at_bottom);
        if scrollable {
            // WP-4 (N-13): the main group scrolls inside a wrapper so a
            // long destination list stays reachable on short windows.
            // Rail systems resolve items by descendant search, so the
            // extra nesting level is transparent to them.
            root.with_children(|rail_root| {
                // WP-2/A-01 + WP-13/SCROLL-17: foundation scroll bundle
                // (state + Material config + drag observers) instead of
                // the stock `ScrollArea` wheel path (single writer).
                let scroll_config = crate::md3_scroll_config(false);
                let mut scroll_view = ScrollViewState::default();
                scroll_view.axis = ScrollAxis::Vertical;
                scroll_view.auto_measure = false;
                scroll_view.apply_effective_physics(&scroll_config.effective_physics());
                let mut group = rail_root.spawn((
                    Md3ScrollViewport::default(),
                    ScrollPosition(Vec2::ZERO),
                    scroll_view,
                    scroll_config,
                    RelativeCursorPosition::default(),
                    Node {
                        flex_grow: 1.0,
                        align_self: AlignSelf::Stretch,
                        min_height: Val::Px(0.0),
                        overflow: Overflow::scroll_y(),
                        flex_direction: FlexDirection::Column,
                        align_items: if expanded {
                            AlignItems::FlexStart
                        } else {
                            AlignItems::Center
                        },
                        // Destinations stack gap-free; all spacing lives
                        // inside each `_RailDestination`.
                        row_gap: Val::ZERO,
                        ..Default::default()
                    },
                ));
                let group_id = group.id();
                bevy_ui_foundation::register_scroll_drag_observers(group.commands_mut(), group_id);
                group.with_children(|rail| {
                    for (index, destination) in destinations.iter().enumerate() {
                        let layout = if expanded {
                            Md3DestinationLayout::RailExpanded
                        } else {
                            Md3DestinationLayout::RailCollapsed
                        };
                        spawn_destination_item(
                            rail,
                            index,
                            destination,
                            index == selected_index,
                            layout,
                            Md3DestinationOptions::rail(style, destinations.len()),
                            theme,
                        );
                    }
                    if let Some(trailing) = trailing_in_group {
                        rail.commands()
                            .entity(trailing)
                            .insert(bevy::ecs::hierarchy::ChildOf(group_id));
                    }
                });
                // WP-24-9/SCROLL-02: material overscroll glow on the rail
                // group, spawned last like other overlays.
                bevy_ui_foundation::scroll::spawn_overscroll_indicator(
                    group.commands_mut(),
                    group_id,
                    ScrollAxis::Vertical,
                    crate::material_overscroll_indicator(theme),
                );
            });
            if let Some(fab) = fab_after {
                root.add_child(fab);
            }
        } else {
            // WP-26-6/NAV-01: Flutter's `Flexible` + `Align(0,
            // groupAlignment)` (`navigation_rail.dart:566-568`) as a
            // `flex_grow` wrapper. The spacer pair splits the wrapper's
            // free height by `(a + 1) : (1 - a)`, so the group rides
            // at `(a + 1) / 2` of the free height for every `a` in
            // `-1.0..=1.0` (Taffy resolves the grow factors; no bucket).
            // The inner group stacks its destinations gap-free (all
            // spacing lives inside each `_RailDestination`) — spacers
            // sit outside it, gap-free.
            let top_grow = group_alignment + 1.0;
            let bottom_grow = 1.0 - group_alignment;
            root.with_children(|rail| {
                let mut wrapper = rail.spawn((
                    Md3NavigationRailGroup,
                    Node {
                        flex_grow: 1.0,
                        flex_shrink: 0.0,
                        align_self: AlignSelf::Stretch,
                        min_height: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        ..Default::default()
                    },
                ));
                wrapper.with_children(|flex_children| {
                    flex_children.spawn(Node {
                        flex_grow: top_grow,
                        flex_shrink: 0.0,
                        flex_basis: Val::Px(0.0),
                        min_height: Val::Px(0.0),
                        ..Default::default()
                    });
                    let mut group = flex_children.spawn(Node {
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Column,
                        align_items: if expanded {
                            AlignItems::FlexStart
                        } else {
                            AlignItems::Center
                        },
                        row_gap: Val::ZERO,
                        ..Default::default()
                    });
                    let group_id = group.id();
                    if let Some(fab) = fab_after {
                        group.add_child(fab);
                        // In-group leading (Flutter `mainGroup`,
                        // `navigation_rail.dart:504-507`): centred on the
                        // cross axis like every `Column` child there, with
                        // the 8 dp `_verticalSpacer` below it before the
                        // destinations (`:506`).
                        group
                            .commands()
                            .queue(move |world: &mut bevy::ecs::world::World| {
                                if let Some(mut node) = world.get_mut::<Node>(fab) {
                                    node.align_self = AlignSelf::Center;
                                    node.margin.bottom = Val::Px(NAVIGATION_RAIL_TOP_SPACER_DP);
                                }
                            });
                    }
                    group.with_children(|rail| {
                        for (index, destination) in destinations.iter().enumerate() {
                            let layout = if expanded {
                                Md3DestinationLayout::RailExpanded
                            } else {
                                Md3DestinationLayout::RailCollapsed
                            };
                            spawn_destination_item(
                                rail,
                                index,
                                destination,
                                index == selected_index,
                                layout,
                                // Labels are always spawned; the collapsed layout hides
                                // them with `Display::None` so a runtime expand/collapse can
                                // reveal them without rebuilding the rail
                                // (`navigation_rail.dart` › `_extendedController`).
                                Md3DestinationOptions::rail(style, destinations.len()),
                                theme,
                            );
                        }
                        if let Some(trailing) = trailing_in_group {
                            rail.commands()
                                .entity(trailing)
                                .insert(bevy::ecs::hierarchy::ChildOf(group_id));
                            // The in-group trailing is a centred `Column`
                            // child in Flutter's `mainGroup`
                            // (`navigation_rail.dart:539`), also when the
                            // expanded group aligns its destination rows
                            // to the start edge.
                            rail.commands()
                                .queue(move |world: &mut bevy::ecs::world::World| {
                                    if let Some(mut node) = world.get_mut::<Node>(trailing) {
                                        node.align_self = AlignSelf::Center;
                                    }
                                });
                        }
                    });
                    flex_children.spawn(Node {
                        flex_grow: bottom_grow,
                        flex_shrink: 0.0,
                        flex_basis: Val::Px(0.0),
                        min_height: Val::Px(0.0),
                        ..Default::default()
                    });
                });
            });
        }

        if let Some(trailing) = trailing_at_bottom_entity {
            // `NavigationRail.trailingAtBottom` pins the widget to the
            // bottom edge; the automatic top margin is the flex equivalent.
            root.commands()
                .queue(move |world: &mut bevy::ecs::world::World| {
                    if let Some(mut node) = world.get_mut::<Node>(trailing) {
                        node.margin.top = Val::Auto;
                    }
                });
            root.add_child(trailing);
        }

        // The child-spawner borrow ends at its last use above, so the modal
        // scrim can spawn as a sibling of the rail below.

        if mode.is_modal() && expanded {
            // WP-2 (N-28): a modal rail carries the same focus trap as a
            // modal drawer (shared helper in `spawn.rs`); the scrim spawn
            // below installs it again on the commands path, which is
            // idempotent.
            install_modal_trap_commands(&mut parent.commands(), owner);
            let scrim = spawn_scrim(
                parent,
                owner,
                1,
                true,
                false,
                super::model::NAVIGATION_SCRIM_OPACITY,
                bevy::color::Color::BLACK,
                Some(theme),
            );
            // The scrim is a full-stage sibling, so Bevy's rectangular clip
            // would let its dark fill cover the host's rounded border. Round it
            // by the same inner radius so the frame stays continuous.
            mirror_host_inner_radius(&mut parent.commands(), host, scrim);
        }

        owner
    }
}

/// Spawns a navigation bar for `destinations`.
pub fn md_navigation_bar(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    destinations: Vec<Md3NavigationDestination>,
) -> Entity {
    Md3NavigationBar::new(destinations).spawn(parent, theme)
}

/// Spawns a collapsed, non-modal navigation rail for `destinations`.
pub fn md_navigation_rail(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    destinations: Vec<Md3NavigationDestination>,
) -> Entity {
    Md3NavigationRail::new(destinations).spawn(parent, theme)
}
