//! Material Design 3 navigation components.
//!
//! The navigation category contains the app bar and toolbar in [`bars`] plus
//! the navigation bar, navigation rail, navigation drawer, and tabs in
//! [`destinations`].
//!
//! Every builder spawns a themed entity tree, emits
//! [`crate::core::events::Md3SelectionChanged`] from the owning surface, and
//! shares its destination model with the other navigation widgets.
//!
//! # Spawn contracts
//!
//! Navigation builders all use the child-spawner contract: configure the
//! builder, then call `spawn(parent: &mut ChildSpawnerCommands, theme:
//! &Md3Theme)` — the builder owns its subtree, observers, and theming
//! snapshot, and returns the root entity.
//!
//! (The crate's second contract, `spawn(commands: &mut Commands, parent:
//! Entity, theme)` for banners, tooltips, and indicators, lives in the
//! communication category; see the containment module docs for both
//! contracts spelled out.)
//!
//! Runtime changes after spawn go through the state components
//! (`Md3NavigationState`, `Md3TabsState`, …) the spawn installs; the surface
//! sync systems mirror them into layout, scrims, and accessibility selection
//! (`Md3Selected` plus `Md3A11yMeta::selected`).

use bevy::app::{App, Plugin, Update};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;

use crate::foundations::safe_area_sync::sync_md3_safe_area_system;
use crate::foundations::theme::sync_theme_colors_system;

pub mod bars;
pub mod buttons;
pub mod destinations;
pub mod scaffold;
pub mod scaffold_fab;
pub mod scaffold_messenger;
pub mod scaffold_slots;

pub use bars::{
    APP_BAR_FLEXIBLE_TOOLBAR_HEIGHT_DP, APP_BAR_HORIZONTAL_PADDING_DP, APP_BAR_LARGE_HEIGHT_DP,
    APP_BAR_MEDIUM_HEIGHT_DP, APP_BAR_SEARCH_HEIGHT_DP, APP_BAR_SEARCH_STACKED_HEIGHT_DP,
    APP_BAR_SMALL_HEIGHT_DP, APP_BAR_SMALL_TOTAL_HEIGHT_DP, APP_BAR_TOOLBAR_HEIGHT_DP, Md3AppBar,
    Md3AppBarAutoLeadingButton, Md3AppBarAutoLeadingKind, Md3AppBarBottom, Md3AppBarCollapse,
    Md3AppBarLeading, Md3AppBarLeadingContext, Md3AppBarMarker, Md3AppBarSearchField,
    Md3AppBarSlots, Md3AppBarState, Md3AppBarTitle, Md3AppBarTitleAlignment, Md3AppBarToolbarRow,
    Md3AppBarVariant, Md3SliverLink, Md3SliverLinkOptions, Md3Toolbar, Md3ToolbarMarker,
    Md3ToolbarOrientation, Md3ToolbarSpec, Md3ToolbarStyle, Md3ToolbarVariant,
    TOOLBAR_DOCKED_HEIGHT_DP, TOOLBAR_FLOATING_RADIUS_DP, TOOLBAR_FLOATING_VERTICAL_WIDTH_DP,
    md_app_bar, md_toolbar,
};
pub use bars::{
    BOTTOM_APP_BAR_NOTCH_MARGIN_DP, Md3BottomAppBar, Md3BottomAppBarClipBehavior, md_bottom_app_bar,
};
pub use buttons::{
    Md3BackButton, Md3CloseButton, Md3DrawerButton, Md3EndDrawerButton, back_button_tooltip,
    close_button_tooltip, drawer_button_tooltip, md_back_button, md_close_button, md_drawer_button,
    md_end_drawer_button,
};
pub use destinations::{
    DragStartBehavior, MD3_BADGE_MAX_CHARS, Md3DrawerEntry, Md3NavigationBadge, Md3NavigationBar,
    Md3NavigationBarMarker, Md3NavigationBarStyle, Md3NavigationDestination, Md3NavigationDrawer,
    Md3NavigationDrawerBarrier, Md3NavigationDrawerDetailsPressed, Md3NavigationDrawerEdgeStrip,
    Md3NavigationDrawerHeader, Md3NavigationDrawerHeaderMarker, Md3NavigationDrawerMarker,
    Md3NavigationDrawerPlacement, Md3NavigationDrawerRevealMode, Md3NavigationDrawerScrimStyle,
    Md3NavigationDrawerVariant, Md3NavigationIcon, Md3NavigationIndicator,
    Md3NavigationIndicatorStyle, Md3NavigationItem, Md3NavigationLabelBehavior, Md3NavigationRail,
    Md3NavigationRailGroup, Md3NavigationRailIndicator, Md3NavigationRailLabelType,
    Md3NavigationRailMarker, Md3NavigationRailMode, Md3NavigationRailStyle, Md3NavigationScrim,
    Md3NavigationState, Md3TabAlignment, Md3TabBarView, Md3TabBarViewPage, Md3TabBarViewState,
    Md3TabDivider, Md3TabIndicatorAnimation, Md3TabIndicatorSize, Md3TabItem, Md3Tabs,
    Md3TabsMarker, Md3TabsState, Md3TabsStyle, Md3TabsVariant, Md3UserAccountsDrawerHeader,
    NAVIGATION_BAR_HEIGHT_DP, NAVIGATION_BAR_MAX_DESTINATIONS, NAVIGATION_BAR_MIN_DESTINATIONS,
    NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP, NAVIGATION_DRAWER_HEADER_BOTTOM_PADDING_DP,
    NAVIGATION_DRAWER_HEADER_HEIGHT_DP, NAVIGATION_DRAWER_HEADER_INLINE_INSET_DP,
    NAVIGATION_DRAWER_HEADER_MARGIN_DP, NAVIGATION_DRAWER_HEADER_OTHER_PICTURE_DP,
    NAVIGATION_DRAWER_HEADER_PICTURE_DP, NAVIGATION_DRAWER_HEADER_TOP_PADDING_DP,
    NAVIGATION_DRAWER_SCRIM_OPACITY, NAVIGATION_DRAWER_SETTLE_SECS,
    NAVIGATION_DRAWER_TILE_PADDING_DP, NAVIGATION_DRAWER_WIDTH_DP, NAVIGATION_ITEM_HEIGHT_DP,
    NAVIGATION_RAIL_COLLAPSED_LABEL_DESTINATION_HEIGHT_DP, NAVIGATION_RAIL_COLLAPSED_WIDTH_DP,
    NAVIGATION_RAIL_DESTINATION_HEIGHT_DP, NAVIGATION_RAIL_EXPANDED_WIDTH_DP,
    NAVIGATION_RAIL_MAX_DESTINATIONS, NAVIGATION_RAIL_MIN_DESTINATIONS,
    NAVIGATION_RAIL_TOP_SPACER_DP, NAVIGATION_SCRIM_OPACITY, ScrollPhysics, TAB_HEIGHT_DP,
    TAB_ICON_MARGIN_PRIMARY_DP, TAB_ICON_MARGIN_SECONDARY_DP, TAB_LABEL_PADDING_DP,
    TAB_MIN_WIDTH_DP, TABS_HEIGHT_DP, TABS_PRIMARY_INDICATOR_HEIGHT_DP,
    TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP, TABS_SECONDARY_INDICATOR_HEIGHT_DP, format_badge_text,
    md_navigation_bar, md_navigation_drawer, md_navigation_drawer_header, md_navigation_rail,
    md_tab_bar_view, md_tabs,
};
#[allow(
    deprecated,
    reason = "back-compat re-export of the deprecated geometry resolver"
)]
pub use scaffold::{
    Md3FabLocation, Md3FabPhysicalHorizontal, Md3FabVerticalPlacement, Md3Scaffold,
    Md3ScaffoldGeometry, Md3ScaffoldMarker, Md3ScaffoldNoFabSlot, Md3ScaffoldState,
    SCAFFOLD_FAB_MARGIN_DP, SCAFFOLD_FAB_STANDARD_DIAMETER_DP, resolve_scaffold_geometry,
    sync_md3_scaffold_system,
};
pub use scaffold_fab::{
    Md3FabAnimator, SCAFFOLD_FAB_MOVE_SECS, SCAFFOLD_FAB_SEGUE_SECS, fab_contained_bottom_inset_dp,
    fab_docked_bottom_inset_dp, fab_top_left_dp,
};
pub use scaffold_messenger::{Md3ScaffoldMessenger, sync_md3_scaffold_messenger_system};
pub use scaffold_slots::{
    Md3ScaffoldFooterAlignment, Md3ScaffoldFooterDecoration, SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP,
    effective_drawer_edge_drag_width_dp, resolve_scaffold_geometry_with_slots,
};

/// Marker resource making [`Md3NavigationPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3NavigationRegistered;

/// Registers the navigation destination frame systems plus the scaffold
/// geometry and scaffold-messenger systems.
///
/// The navigation category owns its runtime state (`drawer_open`,
/// `rail_expanded`, tab indicator motion, hover layers), so its frame
/// systems register here rather than inside [`crate::core::a11y::Md3A11yPlugin`]
/// (which previously hosted them as the only always-present headless
/// registration point).
///
/// The systems are inert without navigation entities, so hosts that spawn
/// navigation widgets on a core-only bundle add this plugin alongside
/// [`crate::Md3CorePlugin`]; [`crate::Md3Plugin`] already registers it next
/// to the core bundle.
///
/// Schedule and ordering are unchanged from the former a11y-hosted
/// registration: edge strips, scrim, and tab indicators run in `Update`
/// after the surface sync that advances their transition progress, and the
/// item state-layer sync runs after the theme colour sync.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3NavigationPlugin;

impl Plugin for Md3NavigationPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3NavigationRegistered>() {
            return;
        }
        app.add_systems(
            Update,
            (
                // The surface sync paints the indicator pill's fade alpha
                // directly; it must run after the theme colour sync or the
                // token paint (opaque) wins the frame race against the
                // faded paint depending on executor scheduling.
                destinations::sync_navigation_surface_state_system.after(sync_theme_colors_system),
                destinations::sync_navigation_disabled_system
                    .after(destinations::sync_navigation_surface_state_system),
                // Edge strips read the transition progress the surface
                // sync advanced this frame.
                destinations::sync_navigation_drawer_edge_strips_system
                    .after(destinations::sync_navigation_surface_state_system),
                // The scrim alpha/display follows the transition progress
                // the surface sync just advanced this frame.
                destinations::sync_navigation_scrim_state_system
                    .after(destinations::sync_navigation_surface_state_system),
                // The tab-indicator advance paints indicator colours
                // directly; like the surface sync above it must run
                // after the theme colour sync or the token paint wins
                // the frame race against the faded paint depending on
                // executor scheduling (load-dependent flakes).
                destinations::advance_tab_indicator_animations_system
                    .after(sync_theme_colors_system),
                // Focus-reveal for scrollable strips (#350) lands its
                // offset before the selection-centring advance reads
                // the live position this frame.
                destinations::reveal_focused_tab_in_scrollable_strip_system
                    .after(crate::core::a11y::handle_md3_keyboard_traversal_system)
                    .before(destinations::advance_tab_indicator_animations_system),
                // Runtime direction flips land before the reveal and
                // the indicator advance read layout this frame (#368).
                destinations::sync_tabs_direction_system
                    .before(destinations::advance_tab_indicator_animations_system),
                // Keyboard pressed-highlight timers (#372 review):
                // only slots with a live timer are visited.
                destinations::tick_tab_keyboard_press_system
                    .before(destinations::advance_tab_indicator_animations_system),
                // TabBarView ↔ tabs sync (md-nav WP-14): fractional
                // writes land before the indicator advance paints them;
                // the foundation scroll sync may run either side (one
                // frame of measurement lag is the crate's norm).
                destinations::sync_tab_bar_view_system
                    .before(destinations::advance_tab_indicator_animations_system),
                // WP-3: the state layer blends onto the destination pill
                // after the surface sync painted its animated base.
                destinations::sync_navigation_item_state_layer_system
                    .after(sync_theme_colors_system)
                    .after(destinations::sync_navigation_surface_state_system),
                // Bar/rail pill overlays paint on their own overlay
                // nodes, after the item state-layer sync restored the
                // item surfaces.
                destinations::sync_navigation_destination_overlay_system
                    .after(destinations::sync_navigation_item_state_layer_system),
                // AppBar collapse (WP-5): interpolate root height/title
                // token from the host-driven fraction. Runs after the
                // safe-area fold, which re-derives root geometry from
                // its captured base every frame.
                bars::sync_app_bar_collapse_system
                    .after(sync_theme_colors_system)
                    .after(sync_md3_safe_area_system),
                // Sliver link adapter (WP-11): maps the foundation
                // collapse fraction onto `Md3AppBarCollapse` before
                // the collapse sync paints it, and derives the
                // scrolled-under fill from the same scroll entity.
                bars::sync_md3_sliver_link_system
                    .after(bevy_ui_foundation::sync_collapse_links_system)
                    .before(bars::sync_app_bar_collapse_system),
                // MAT-26: mirror `Md3AppBarState.scrolled` into the
                // production `Md3ScrolledUnder` marker / interaction
                // flag after the sliver adapter updates the state.
                bars::sync_md3_app_bar_scrolled_under_system
                    .after(bars::sync_md3_sliver_link_system),
                // Centre-title shift (WP-5, NAV-03): measures the
                // previous frame's slot/title widths and writes the
                // Flutter-clamp margin offset onto centred bodies.
                bars::sync_app_bar_center_title_system
                    .after(sync_theme_colors_system)
                    .after(sync_md3_safe_area_system),
                // AppBar auto-leading (WP-7, NAV-04): imply a
                // drawer/back/close button from the nearest ancestor
                // `Md3AppBarLeadingContext`; inert without one.
                bars::sync_app_bar_auto_leading_system,
            ),
        );
        // Scaffold slot geometry (app-bar/body/bottom heights, FAB and
        // snackbar-host offsets from the viewport) and the scaffold
        // messenger that delivers the snackbar queue front into the
        // registered host. The messenger runs after the geometry sync so
        // a freshly spawned snackbar lands in an already-offset host.
        app.init_resource::<Md3ScaffoldMessenger>().add_systems(
            Update,
            (
                sync_md3_scaffold_system,
                sync_md3_scaffold_messenger_system.after(sync_md3_scaffold_system),
            ),
        );
        app.init_resource::<Md3NavigationRegistered>();
    }
}
