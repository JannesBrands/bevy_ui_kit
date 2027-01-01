//! Material Design 3 navigation destinations, rails, drawers, and tabs.
//!
//! All four widgets share [`Md3NavigationState`] (for bar, rail, and drawer) or
//! [`Md3TabsState`] (for tabs). Destinations are plain data values, so the same
//! list can be rendered in a navigation bar, a rail, and a drawer without
//! duplication.
//!
//! Activating an item updates the owning state and emits
//! `Md3SelectionChanged` from the owner entity; modal surfaces additionally
//! emit `Md3Dismissed` when their scrim is activated.
//!
//! The animation, state, and system types below stay `pub(crate)` at their
//! definition sites, as in the original single file; inside these private
//! submodules that visibility is spelled redundantly, hence the allow.

#![allow(
    clippy::redundant_pub_crate,
    reason = "facade for the private destination submodules: pub(crate) items are re-exported here so sibling modules keep their `destinations::` paths; see the comment above"
)]

mod animation;
mod bar_rail;
mod drawer;
mod drawer_header;
mod drawer_pill;
mod model;
mod nav_theme;
mod options;
mod overlay;
mod scrim;
mod spawn;
mod systems;
mod tab_custom;
mod tab_indicator;
mod tab_layout;
mod tab_view;
mod tabs;
mod tooltip;
mod visuals;

pub use bar_rail::{Md3NavigationBar, Md3NavigationRail, md_navigation_bar, md_navigation_rail};
pub use drawer::Md3NavigationDrawer;
pub use drawer::md_navigation_drawer;
// Md-nav WP-3 (NAV-F6): the foundation drag-start behaviour the drawer
// builder consumes, re-exported so hosts need no extra crate import.
pub use bevy_ui_foundation::DragStartBehavior;
// Md-nav WP-12 (NAV-15): the foundation scroll physics the tab-strip
// builder consumes, re-exported so hosts need no extra crate import.
pub use bevy_ui_foundation::ScrollPhysics;
pub use drawer_header::{
    Md3NavigationDrawerHeader, Md3UserAccountsDrawerHeader, md_navigation_drawer_header,
};
pub use model::{
    MD3_BADGE_MAX_CHARS, Md3DrawerEntry, Md3NavigationBadge, Md3NavigationBarMarker,
    Md3NavigationBarStyle, Md3NavigationDestination, Md3NavigationDrawerBarrier,
    Md3NavigationDrawerDetailsPressed, Md3NavigationDrawerEdgeStrip,
    Md3NavigationDrawerHeaderMarker, Md3NavigationDrawerMarker, Md3NavigationDrawerPlacement,
    Md3NavigationDrawerRevealMode, Md3NavigationDrawerScrimStyle, Md3NavigationDrawerVariant,
    Md3NavigationIcon, Md3NavigationIndicator, Md3NavigationIndicatorStyle, Md3NavigationItem,
    Md3NavigationLabelBehavior, Md3NavigationRailGroup, Md3NavigationRailIndicator,
    Md3NavigationRailLabelType, Md3NavigationRailMarker, Md3NavigationRailMode,
    Md3NavigationRailStyle, Md3NavigationScrim, Md3NavigationState, Md3TabAlignment, Md3TabDivider,
    Md3TabIndicatorAnimation, Md3TabIndicatorSize, Md3TabsIndicatorAnimation, Md3TabsMarker,
    Md3TabsStyle, Md3TabsVariant, NAVIGATION_BAR_HEIGHT_DP, NAVIGATION_BAR_MAX_DESTINATIONS,
    NAVIGATION_BAR_MIN_DESTINATIONS, NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP,
    NAVIGATION_DRAWER_HEADER_BOTTOM_PADDING_DP, NAVIGATION_DRAWER_HEADER_HEIGHT_DP,
    NAVIGATION_DRAWER_HEADER_INLINE_INSET_DP, NAVIGATION_DRAWER_HEADER_MARGIN_DP,
    NAVIGATION_DRAWER_HEADER_OTHER_PICTURE_DP, NAVIGATION_DRAWER_HEADER_PICTURE_DP,
    NAVIGATION_DRAWER_HEADER_TOP_PADDING_DP, NAVIGATION_DRAWER_SCRIM_OPACITY,
    NAVIGATION_DRAWER_SETTLE_SECS, NAVIGATION_DRAWER_TILE_PADDING_DP, NAVIGATION_DRAWER_WIDTH_DP,
    NAVIGATION_ITEM_HEIGHT_DP, NAVIGATION_RAIL_COLLAPSED_LABEL_DESTINATION_HEIGHT_DP,
    NAVIGATION_RAIL_COLLAPSED_WIDTH_DP, NAVIGATION_RAIL_DESTINATION_HEIGHT_DP,
    NAVIGATION_RAIL_EXPANDED_WIDTH_DP, NAVIGATION_RAIL_MAX_DESTINATIONS,
    NAVIGATION_RAIL_MIN_DESTINATIONS, NAVIGATION_RAIL_TOP_SPACER_DP, NAVIGATION_SCRIM_OPACITY,
    TAB_HEIGHT_DP, TAB_ICON_MARGIN_PRIMARY_DP, TAB_ICON_MARGIN_SECONDARY_DP, TAB_ICON_SIZE_DP,
    TAB_LABEL_PADDING_DP, TAB_MIN_WIDTH_DP, TABS_HEIGHT_DP, TABS_ICON_LABEL_HEIGHT_DP,
    TABS_PRIMARY_INDICATOR_HEIGHT_DP, TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP,
    TABS_SECONDARY_INDICATOR_HEIGHT_DP, format_badge_text,
};
pub(crate) use tab_custom::sync_tabs_direction_system;
pub use tab_view::{Md3TabBarView, Md3TabBarViewPage, Md3TabBarViewState, md_tab_bar_view};
pub use tabs::{Md3TabItem, Md3TabSpec, Md3Tabs, Md3TabsState, md_tabs};

// The crate-internal animation/state types below are re-exported so their
// original `destinations::` paths stay reachable; sibling modules import some
// of them through their defining submodule instead.
#[allow(
    unused_imports,
    reason = "re-export keeps the original `destinations::` path reachable for sibling-module imports; see the block comment above"
)]
pub(crate) use animation::{
    Md3DestinationSelectionAnimation, Md3NavigationDrawerTransition,
    Md3NavigationSurfaceTransition, Md3TabIndicatorColorAnimation, Md3TabIndicatorFill,
    Md3TabIndicatorSlide, Md3TabStripScroll, Md3TabTextAnimation, Md3TabsVisualSync,
};
#[allow(
    unused_imports,
    reason = "re-export keeps the original `destinations::` path reachable for sibling-module imports; see the block comment above"
)]
pub(crate) use model::Md3NavigationLabel;
pub(crate) use overlay::sync_navigation_destination_overlay_system;
pub(crate) use scrim::sync_navigation_scrim_state_system;
#[allow(
    unused_imports,
    reason = "re-export keeps the original `destinations::` path reachable for sibling-module imports; see the block comment above"
)]
pub(crate) use spawn::Md3TabVariant;
pub(crate) use systems::{
    sync_navigation_drawer_edge_strips_system, sync_navigation_item_state_layer_system,
    sync_navigation_surface_state_system,
};
#[allow(
    unused_imports,
    reason = "re-export keeps the original `destinations::` path reachable for sibling-module imports; see the block comment above"
)]
pub(crate) use tab_custom::reveal_focused_tab_in_scrollable_strip_system;
pub(crate) use tab_indicator::advance_tab_indicator_animations_system;
pub(crate) use tab_view::sync_tab_bar_view_system;
pub(crate) use tooltip::{Md3NavigationBarTooltip, sync_navigation_bar_tooltips_system};
pub(crate) use visuals::sync_navigation_disabled_system;
