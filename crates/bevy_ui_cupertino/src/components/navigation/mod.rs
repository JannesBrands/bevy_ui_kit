//! Cupertino navigation components.
//!
//! Mirrors Flutter's `cupertino/nav_bar.dart`, `bottom_tab_bar.dart`,
//! `tab_scaffold.dart`, `tab_view.dart`, and `page_scaffold.dart`:
//!
//! * [`CupertinoNavigationBar`] - 44 dp translucent top bar with a leading back
//!   button, a centred middle title, trailing actions, and a bottom hairline.
//! * [`CupertinoSliverNavigationBar`] - the large-title header variant.
//! * [`CupertinoTabBar`] - 50 dp translucent bottom tab bar emitting
//!   [`CupertinoTabChanged`].
//! * [`CupertinoTabScaffold`] / [`CupertinoTabView`] - tab bar plus the active
//!   tab's content area.
//! * [`CupertinoPageScaffold`] - navigation bar plus page content on the
//!   scaffold background.
//! * [`CupertinoNavigator`] - the route stack (WP-21-2/CUP-16): page,
//!   dialog, and modal-popup routes ([`CupertinoPageRoute`],
//!   [`CupertinoDialogRoute`], [`CupertinoModalPopupRoute`]) with named
//!   routing, per-tab stacks inside [`CupertinoTabView`], restoration
//!   snapshots, and hero-tag pairing, over the page-transition driver.
//!
//! ## Sliver protocol limitation
//!
//! Flutter's `CupertinoSliverNavigationBar` is a `SliverPersistentHeader` that
//! participates in a `CustomScrollView`'s sliver protocol: it shrinks, pins, and
//! drives the large-title transfer animation from the scroll offset. `bevy_ui`
//! has no sliver protocol, so [`CupertinoSliverNavigationBar`] is implemented
//! as a static header section: the standard 44 dp navigation row with the
//! 52 dp large-title section below it. The visual contract (translucent fill,
//! hairline, large-title typography, leading/trailing slots) is preserved; the
//! collapse animation is not.
//!
//! The tab bar's selection behaviour runs on Bevy's `TabList`/`Tab` widgets
//! under Cupertino visuals: the root carries `TabList` (horizontal, manual
//! activation) plus `SelectedTab`, each item carries `Tab`, and the Bevy
//! `TabPlugin` owns primary-click and focused-keyboard selection requests.
//!
//! Arrows move focus with wrap-around, `Home`/`End` jump to the ends, and
//! `Enter`/`Space` select the focused tab, while Cupertino owns the state
//! write-back, the single [`CupertinoTabChanged`] emission, and the repaint.
//!
//! Selection is reconciled bidirectionally with [`CupertinoTabBarState`]
//! (see `tab_bar.rs`). Cupertino never mirrored tab arrows for RTL (there was
//! no arrow handling to mirror and the item order is not direction laid out),
//! so no RTL gate exists here: Bevy's left-to-right arrows match the visual
//! order in both writing directions.
//!
//! All widgets are headless-safe: they spawn plain `bevy_ui` entities and
//! observers, never requiring a renderer, window, or asset server.
//!
//! Translucency is preserved as an alpha fill on the bar background.
//!
//! The Flutter backdrop blur (sigma 10, `nav_bar.dart:252-255`,
//! `bottom_tab_bar.dart:198-203`) is stamped onto each bar root as a
//! foundation `UiBackdropFilter` spec (CUP-20).
//!
//! `bevy_ui` has no backdrop pass to paint it, so a host backdrop pass
//! consumes the spec and the alpha fill remains the fallback until then.

use bevy::app::{App, Plugin, Update};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Changed, Has, Or, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, ParamSet, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::text::{FontSize, Justify, TextColor, TextFont, TextLayout};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, Display, FlexDirection, InteractionDisabled, JustifyContent, Node,
    PositionType, UiRect, Val,
};
use bevy::ui_widgets::{
    Activate, Button as UiButton, ButtonPlugin, SelectedTab, Tab, TabList, TabPlugin, ValueChange,
};

use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::icons::{CupertinoIcon, CupertinoIconGlyph, CupertinoIconSpec};
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoIconColor, CupertinoTextColor, CupertinoTextDirection,
    CupertinoTextStyle, CupertinoThemeData,
};

mod helpers;
mod nav_bar;
mod nav_bar_leading;
mod nav_bar_middle;
mod nav_bar_scroll;
mod nav_bar_sliver;
mod navigator;
mod page_scaffold;
mod page_transition;
mod route;
mod shared;
mod tab_bar;
mod tab_scaffold;

use self::helpers::{
    bottom_safe_area_node, large_title_font_size, nav_scaled_font_size, scaled_font_size,
    spawn_content, sync_cupertino_scaffold_bottom_inset_system, top_safe_area_node,
};
use self::nav_bar::sync_cupertino_nav_bar_fonts_system;
pub use self::nav_bar::{
    CupertinoNavBarBackButton, CupertinoNavBarBackLabel, CupertinoNavBarBackdropBlur,
    CupertinoNavBarCancelButton, CupertinoNavBarHairline, CupertinoNavBarIconBox,
    CupertinoNavBarLargeTitle, CupertinoNavBarLargeTitleText, CupertinoNavBarLeading,
    CupertinoNavBarLeadingButtonKind, CupertinoNavBarMiddle, CupertinoNavBarRow,
    CupertinoNavBarSearchCancel, CupertinoNavBarSearchSection, CupertinoNavBarTitle,
    CupertinoNavBarTrailing, CupertinoNavigationBar, CupertinoNavigationBarMarker,
    CupertinoSliverNavigationBarMarker,
};
pub use self::nav_bar_leading::nav_back_label;
pub use self::nav_bar_scroll::{
    CupertinoNavBarScrollLink, CupertinoNavBarSearchState, NAV_BAR_SCROLL_UNDER_EXTENT_DP,
    step_cupertino_nav_bar_search_system, sync_cupertino_nav_bar_scroll_system,
};
pub use self::nav_bar_sliver::CupertinoSliverNavigationBar;
use self::navigator::register_cupertino_navigator_observers;
pub use self::navigator::{
    CupertinoNavigator, CupertinoNavigatorMarker, CupertinoNavigatorRoutes,
    CupertinoNavigatorState, CupertinoRoutePopped, CupertinoRoutePushed, CupertinoRouteReplaced,
    CupertinoRouteRestoration, cleanup_popped_cupertino_routes_system, maybe_pop_cupertino_route,
    pop_cupertino_route, pop_until_named_cupertino_route, push_cupertino_dialog_route,
    push_cupertino_modal_popup_route, push_cupertino_page_route, push_named_cupertino_route,
    push_replacement_cupertino_page_route, remove_cupertino_route, restore_cupertino_routes,
};
pub use self::page_scaffold::{
    CupertinoPageScaffold, CupertinoPageScaffoldContent, CupertinoPageScaffoldMarker,
    CupertinoPageScaffoldOverlay, sync_cupertino_page_scaffold_overlay_system,
};
pub use self::page_transition::{
    CupertinoBackSwipe, CupertinoBackSwipeDecision, CupertinoPageEdgeShadow,
    CupertinoPageTransition, CupertinoPageTransitionMode, PAGE_BACK_GESTURE_EDGE_DP,
    PAGE_BACK_MIN_FLING_VELOCITY_PER_SEC, PAGE_BACK_SWIPE_SETTLE_DURATION_MS,
    PAGE_BACK_SWIPE_STAY_PROGRESS, PAGE_TRANSITION_DURATION_MS, observe_cupertino_page_transition,
    spawn_cupertino_page_edge_shadow, step_cupertino_page_transitions_system,
};
pub use self::route::{
    CUPERTINO_DEFAULT_ROUTE_NAME, CupertinoDialogRoute, CupertinoModalPopupRoute,
    CupertinoPageRoute, CupertinoRoute, CupertinoRouteEntry, CupertinoRouteFactory,
    CupertinoRouteKind, CupertinoRouteSettings, DIALOG_ROUTE_TRANSITION_DURATION_MS,
    MODAL_BARRIER_DISMISS_LABEL, MODAL_POPUP_ROUTE_TRANSITION_DURATION_MS,
};
pub use self::shared::{
    CupertinoBackRequested, CupertinoContent, CupertinoContentText, CupertinoNavBarBottomMode,
    CupertinoNavBarLeadingKind, CupertinoNavBarSearchToggled, CupertinoStatusBarTap,
    CupertinoTabChanged, CupertinoTabTapped, HAIRLINE_DP, NAV_BAR_BACK_BUTTON_WIDTH_DP,
    NAV_BAR_BACK_ICON_SIZE_DP, NAV_BAR_BOTTOM_PADDING_DP, NAV_BAR_EDGE_PADDING_DP,
    NAV_BAR_HEIGHT_DP, NAV_BAR_ICON_BOX_DP, NAV_BAR_LARGE_TITLE_DAMPING_RATIO,
    NAV_BAR_LARGE_TITLE_HEIGHT_DP, NAV_BAR_MAX_SCALE_FACTOR, NAV_BAR_MIDDLE_SPACING_DP,
    NAV_BAR_MIN_SCALE_FACTOR, NAV_BAR_SEARCH_CANCEL_WIDTH_DP, NAV_BAR_SEARCH_DURATION_MS,
    NAV_BAR_SEARCH_FIELD_HEIGHT_DP, NAV_BAR_SHOW_LARGE_TITLE_THRESHOLD_DP,
    NAV_BAR_TITLE_FADE_DURATION_MS, STATUS_BAR_TAP_DURATION_MS, TAB_BAR_HEIGHT_DP,
    TAB_BAR_ICON_SIZE_DP,
};
use self::shared::{
    NAV_BAR_BACK_BUTTON_LEADING_INSET_DP, NAV_BAR_BORDER_COLOR, TAB_BAR_BORDER_COLOR,
};
pub use self::tab_bar::{
    CupertinoTabBar, CupertinoTabBarHairline, CupertinoTabBarMarker, CupertinoTabBarState,
    CupertinoTabBarTint, CupertinoTabItem, CupertinoTabItemEntityIcon, CupertinoTabItemIcon,
    CupertinoTabItemLabel, CupertinoTabItemMarker,
};
use self::tab_bar::{
    sync_cupertino_tab_bar_bevy_system, sync_cupertino_tab_bar_fonts_system,
    sync_cupertino_tab_bar_localizations_system, sync_cupertino_tab_bar_visuals_system,
};
pub use self::tab_scaffold::{
    CupertinoTabContentArea, CupertinoTabContentMarker, CupertinoTabScaffold,
    CupertinoTabScaffoldMarker, CupertinoTabScaffoldPendingTabs, CupertinoTabScaffoldState,
    CupertinoTabView, CupertinoTabViewMarker,
};

// ── Plugin ─────────────────────────────────────────────────────────────────

/// Marker resource making [`CupertinoNavigationPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoNavigationRegistered;

/// Registers the Cupertino navigation group.
///
/// The plugin is idempotent and headless-safe.
///
/// It initialises [`CupertinoThemeData`] when no foundations plugin is
/// present, adds [`ButtonPlugin`] for pointer/keyboard activation only when
/// the host has not registered it yet, and adds Bevy's [`TabPlugin`] under the
/// same guard for the tab bar's `TabList`/`Tab` behaviour (click and
/// focused-keyboard selection requests, derived `Selected` markers, and roving
/// `TabIndex`).
///
/// It also installs the tab-bar selection sync and visual sync systems.
///
/// Do not add Bevy's `tablist_self_update` observer for Cupertino tab bars:
/// the bar's own `ValueChange` observer performs the write-back (the slider
/// precedent).
#[derive(Default)]
pub struct CupertinoNavigationPlugin;

impl Plugin for CupertinoNavigationPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoNavigationRegistered>()
        {
            return;
        }
        if !app.is_plugin_added::<ButtonPlugin>() {
            app.add_plugins(ButtonPlugin);
        }
        // Bevy tab behaviour. `TabPlugin` is unique: Bevy panics on a
        // duplicate add, so a host-provided registration (for example via
        // `UiWidgetsPlugins`) is kept and guarded exactly like `ButtonPlugin`
        // above.
        if !app.is_plugin_added::<TabPlugin>() {
            app.add_plugins(TabPlugin);
        }
        // Status-bar-tap scroll-to-top (WP-16/C58/F8): the scaffold
        // observers write foundation `ScrollToTop` messages; register
        // the store guarded so hosts that add `UiFoundationPlugin`
        // first (which registers it too) are untouched.
        if !app
            .world()
            .contains_resource::<bevy::ecs::message::Messages<bevy_ui_foundation::ScrollToTop>>()
        {
            app.add_message::<bevy_ui_foundation::ScrollToTop>();
        }
        // Navigator back/barrier-dismiss observers (WP-21-2/CUP-16):
        // global observers that find a route's navigator by walking
        // its ancestors (entity events do not propagate in Bevy).
        // Registered once, behind the marker above.
        register_cupertino_navigator_observers(app);
        app.init_resource::<CupertinoThemeData>()
            .add_systems(
                Update,
                (
                    (
                        sync_cupertino_tab_bar_bevy_system,
                        sync_cupertino_tab_bar_visuals_system,
                        sync_cupertino_tab_bar_localizations_system,
                        sync_cupertino_tab_bar_fonts_system,
                        sync_cupertino_nav_bar_fonts_system,
                    )
                        .chain()
                        // Colour bindings written here show in the same
                        // frame.
                        .before(crate::foundations::theme::sync_cupertino_theme_colors_system),
                    step_cupertino_nav_bar_search_system,
                    // After the theme colour sync: it repaints
                    // `CupertinoBgColor` bindings on spawn/theme
                    // change and would otherwise overwrite the
                    // scroll fade for one frame.
                    sync_cupertino_nav_bar_scroll_system
                        .after(crate::foundations::theme::sync_cupertino_theme_colors_system),
                    sync_cupertino_page_scaffold_overlay_system,
                    sync_cupertino_scaffold_bottom_inset_system,
                    step_cupertino_page_transitions_system,
                    // Route-pop cleanup (WP-21-2/CUP-16): despawns
                    // popped routes once their transition settles,
                    // after the step that settles them.
                    cleanup_popped_cupertino_routes_system
                        .after(step_cupertino_page_transitions_system),
                ),
            )
            .init_resource::<CupertinoNavigationRegistered>();
    }
}
