//! Safe-area wiring tests for the navigation bars (WP-6).
//!
//! Flutter reference values: a 47 dp top inset is the notch-iPhone
//! `viewPadding.top` (`cupertino/dialog.dart:1271`), and the tab bar
//! grows by `viewPadding.bottom` (`cupertino/bottom_tab_bar.dart:148`)
//! — 34 dp on a home-indicator device.

#![allow(clippy::module_name_repetitions)]
#![allow(clippy::expect_used, clippy::float_cmp, clippy::float_cmp_const)]

use bevy::app::App;
use bevy::prelude::MinimalPlugins;
use bevy::ui::{Node, UiRect, Val};

use bevy_ui_cupertino::components::navigation::{
    CupertinoNavigationBar, CupertinoNavigationPlugin, CupertinoSliverNavigationBar,
    CupertinoTabBar, CupertinoTabItem, NAV_BAR_HEIGHT_DP, TAB_BAR_HEIGHT_DP,
};
use bevy_ui_cupertino::foundation::{SafeAreaInsets, SafeAreaNode, UiFoundationPlugin};
use bevy_ui_cupertino::foundations::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;

use super::common::spawn_widget;

/// App with the foundation safe-area sync registered (the bundle
/// `CupertinoPlugin` adds) plus the navigation plugins, carrying
/// notch-style insets: top 47, bottom 34.
fn safe_area_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(UiFoundationPlugin);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoNavigationPlugin);
    app.insert_resource(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0));
    app
}

fn padding_of(app: &App, entity: bevy::ecs::entity::Entity) -> UiRect {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("bar node")
        .padding
}

#[test]
fn navigation_bar_applies_top_safe_area_inset() {
    let mut app = safe_area_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Settings").spawn(commands, parent, theme)
    });
    app.update();

    let world = app.world();
    let safe_area = world
        .entity(bar)
        .get::<SafeAreaNode>()
        .expect("top safe-area node on the bar root");
    assert!(safe_area.edges.top);
    assert!(!safe_area.edges.bottom);
    assert!(!safe_area.edges.left);
    assert!(!safe_area.edges.right);

    let node = world.entity(bar).get::<Node>().expect("bar node");
    // Flutter: height = 44 + padding.top (`nav_bar.dart:1860`); the
    // Bevy root keeps `min_height` 44 and lets the synced top padding
    // grow the total.
    assert_eq!(node.min_height, Val::Px(NAV_BAR_HEIGHT_DP));
    assert_eq!(node.padding.top, Val::Px(47.0));
    assert_eq!(node.padding.bottom, Val::ZERO);
    assert_eq!(node.padding.left, Val::ZERO);
    assert_eq!(node.padding.right, Val::ZERO);

    // The inset is runtime-driven in both directions: clearing the
    // resource returns the padding to zero on the next frame.
    app.world_mut()
        .resource_mut::<SafeAreaInsets>()
        .set(0.0, 0.0, 0.0, 0.0);
    app.update();
    assert_eq!(padding_of(&app, bar).top, Val::ZERO);
}

#[test]
fn navigation_bar_safe_area_opt_out_keeps_padding_unchanged() {
    let mut app = safe_area_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Settings")
            .apply_safe_area(false)
            .spawn(commands, parent, theme)
    });
    app.update();

    assert!(
        app.world().entity(bar).get::<SafeAreaNode>().is_none(),
        "opt-out spawns no safe-area node"
    );
    assert_eq!(padding_of(&app, bar), UiRect::default());
}

#[test]
fn sliver_navigation_bar_forwards_the_safe_area_opt_out() {
    let mut app = safe_area_test_app();
    let opted_out = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverNavigationBar::new("Start")
            .apply_safe_area(false)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert!(
        app.world()
            .entity(opted_out)
            .get::<SafeAreaNode>()
            .is_none()
    );
    assert_eq!(padding_of(&app, opted_out), UiRect::default());

    let mut app = safe_area_test_app();
    let default = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverNavigationBar::new("Start").spawn(commands, parent, theme)
    });
    app.update();
    assert!(app.world().entity(default).get::<SafeAreaNode>().is_some());
    assert_eq!(padding_of(&app, default).top, Val::Px(47.0));
}

#[test]
fn tab_bar_applies_bottom_safe_area_inset() {
    let mut app = safe_area_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    let world = app.world();
    let safe_area = world
        .entity(bar)
        .get::<SafeAreaNode>()
        .expect("bottom safe-area node on the bar root");
    assert!(!safe_area.edges.top);
    assert!(safe_area.edges.bottom);
    assert!(!safe_area.edges.left);
    assert!(!safe_area.edges.right);

    let node = world.entity(bar).get::<Node>().expect("tab bar node");
    // Flutter: height = 50 + bottomPadding with the row padded up by
    // the inset (`bottom_tab_bar.dart:148,175,183`).
    assert_eq!(node.min_height, Val::Px(TAB_BAR_HEIGHT_DP));
    assert_eq!(node.padding.bottom, Val::Px(34.0));
    assert_eq!(node.padding.top, Val::ZERO);
    assert_eq!(node.padding.left, Val::ZERO);
    assert_eq!(node.padding.right, Val::ZERO);
}

#[test]
fn tab_bar_safe_area_opt_out_keeps_padding_unchanged() {
    let mut app = safe_area_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .apply_safe_area(false)
        .spawn(commands, parent, theme)
    });
    app.update();

    assert!(
        app.world().entity(bar).get::<SafeAreaNode>().is_none(),
        "opt-out spawns no safe-area node"
    );
    assert_eq!(padding_of(&app, bar), UiRect::default());
}
