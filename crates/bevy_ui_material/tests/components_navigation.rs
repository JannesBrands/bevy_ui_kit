//! Headless integration tests for the Material Design 3 navigation category.
//!
//! The suite exercises the six navigation components (app bar, toolbar,
//! navigation bar, navigation rail, navigation drawer, and tabs) on
//! `MinimalPlugins` without a renderer, window, or asset server. Selection and
//! dismissal are verified through the semantic entity events rather than
//! through pixels.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::assert_is_empty, clippy::expect_used)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::shared::selected_indicators;
use common::{
    children_of, destinations, navigation_items, scrims, settle, spawn_ui, tab_items, test_app,
    tick_n,
};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::ui::{BackgroundColor, BoxShadow, Display, Node, Overflow, OverflowAxis, Val};
use bevy::ui_widgets::Activate;

use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarSearchField, Md3AppBarState, Md3AppBarVariant, Md3NavigationBar,
    Md3NavigationDrawer, Md3NavigationDrawerVariant, Md3NavigationRail, Md3NavigationRailMode,
    Md3NavigationState, Md3Tabs, Md3TabsState, Md3TabsVariant, Md3Toolbar, Md3ToolbarOrientation,
    Md3ToolbarSpec, Md3ToolbarStyle, Md3ToolbarVariant,
};
use bevy_ui_material::core::events::{DismissReason, Md3Dismissed, Md3SelectionChanged};
use bevy_ui_material::{
    ElevationLevel, Md3ScrollViewport, Md3Theme, SemanticToken, ThemeBackgroundColor,
    ThemeElevation,
};

/// Semantic events observed by the tests.
#[derive(Resource, Default)]
struct NavigationEvents {
    selections: Vec<(Entity, usize)>,
    dismissals: Vec<(Entity, DismissReason)>,
}

/// Registers observers that record selection and dismissal events.
fn track_navigation_events(app: &mut App) {
    app.init_resource::<NavigationEvents>();
    app.add_observer(
        |event: On<Md3SelectionChanged>, mut events: ResMut<NavigationEvents>| {
            events.selections.push((event.entity, event.index));
        },
    );
    app.add_observer(
        |event: On<Md3Dismissed>, mut events: ResMut<NavigationEvents>| {
            events.dismissals.push((event.entity, event.reason));
        },
    );
}

#[test]
fn app_bar_scroll_fill_switches_container_without_shadow() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Planning").spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3AppBarState>()
        .expect("app bar state");
    assert_eq!(state.variant, Md3AppBarVariant::Small);
    assert!(!state.scrolled);
    assert_eq!(state.fill_token(), SemanticToken::Surface);
    assert_eq!(state.height_dp(), 56.0);
    assert!(
        app.world().entity(bar).get::<BoxShadow>().is_none(),
        "app bars never use a drop shadow"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .expect("fill token")
            .0,
        SemanticToken::Surface
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .expect("background")
            .0,
        scheme.surface
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("elevation")
            .level,
        ElevationLevel::Level0
    );

    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(true));
    settle(&mut app);

    // Flutter's scrolled state: `surfaceContainer` at the 3 dp rung
    // with the scheme surface tint composited over it and the
    // transparent default shadow (`app_bar.dart:950-955,1231-1240`).
    let entity = app.world().entity(bar);
    assert!(entity.get::<ThemeBackgroundColor>().is_none());
    assert_eq!(
        entity
            .get::<BackgroundColor>()
            .expect("scrolled background")
            .0,
        bevy_ui_material::foundations::elevation::apply_surface_tint(
            scheme.surface_container,
            Some(scheme.surface_tint()),
            3.0
        )
    );
    assert_eq!(
        entity
            .get::<ThemeElevation>()
            .expect("scrolled elevation")
            .level,
        ElevationLevel::Level2
    );
    assert_eq!(
        entity
            .get::<bevy_ui_material::foundations::elevation::ThemeShadowColor>()
            .map(|shadow| shadow.0),
        Some(bevy::color::Color::NONE)
    );

    // Every variant reports the documented Material height.
    assert_eq!(Md3AppBarVariant::MediumFlexible.height_dp(), 112.0);
    assert_eq!(Md3AppBarVariant::LargeFlexible.height_dp(), 152.0);
    assert_eq!(Md3AppBarVariant::SearchAppBar.height_dp(), 56.0);
    assert!(Md3AppBarVariant::LargeFlexible.is_flexible());
    assert!(Md3AppBarVariant::SearchAppBar.has_search_field());

    let search = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Search")
            .variant(Md3AppBarVariant::SearchAppBar)
            .subtitle("Projects, tasks, devices")
            .spawn(parent, theme)
    });
    app.update();
    let search_fields = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3AppBarSearchField>>();
        query.iter(world).count()
    };
    assert_eq!(search_fields, 1);
    // B-22-01: the spawned search bar reserves the stacked 128 dp
    // total (title/subtitle column + 56 dp field), not the 56 dp
    // field height `Md3AppBarVariant::height_dp()` still reports.
    assert_eq!(
        app.world()
            .entity(search)
            .get::<Node>()
            .expect("search node")
            .min_height,
        Val::Px(128.0)
    );
}

#[test]
fn toolbar_docked_and_floating_variants_apply_their_tokens() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let docked = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().spawn(parent, theme)
    });
    app.update();

    let spec = *app
        .world()
        .entity(docked)
        .get::<Md3ToolbarSpec>()
        .expect("toolbar spec");
    assert_eq!(spec.variant, Md3ToolbarVariant::Docked);
    assert_eq!(spec.style, Md3ToolbarStyle::Standard);
    assert_eq!(spec.orientation, Md3ToolbarOrientation::Horizontal);
    assert_eq!(spec.background_token(), SemanticToken::SurfaceContainer);
    assert_eq!(spec.foreground_token(), SemanticToken::OnSurface);
    // WP-3 (N-08): docked BottomAppBar is tonal-only (Level0).
    assert_eq!(spec.elevation(), ElevationLevel::Level0);
    assert_eq!(
        app.world()
            .entity(docked)
            .get::<BackgroundColor>()
            .expect("docked background")
            .0,
        scheme.surface_container
    );

    let floating = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .style(Md3ToolbarStyle::Vibrant)
            .orientation(Md3ToolbarOrientation::Vertical)
            .spawn(parent, theme)
    });
    app.update();

    let spec = *app
        .world()
        .entity(floating)
        .get::<Md3ToolbarSpec>()
        .expect("floating spec");
    assert!(spec.is_floating());
    assert_eq!(spec.background_token(), SemanticToken::PrimaryContainer);
    assert_eq!(spec.foreground_token(), SemanticToken::OnPrimaryContainer);
    assert_eq!(spec.elevation(), ElevationLevel::Level2);
    assert_eq!(
        app.world()
            .entity(floating)
            .get::<BackgroundColor>()
            .expect("floating background")
            .0,
        scheme.primary_container
    );
    let node = app
        .world()
        .entity(floating)
        .get::<Node>()
        .expect("floating node");
    assert_eq!(node.width, Val::Px(56.0));
    assert_eq!(node.flex_direction, bevy::ui::FlexDirection::Column);
    assert_eq!(spec.height_dp(), 56.0);
}

#[test]
fn navigation_bar_selects_destinations_and_marks_the_active_pill() {
    let mut app = test_app();
    track_navigation_events(&mut app);
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    assert!(Md3NavigationBar::<()>::supports_count(3));
    assert!(Md3NavigationBar::<()>::supports_count(5));
    assert!(!Md3NavigationBar::<()>::supports_count(2));
    assert!(!Md3NavigationBar::<()>::supports_count(6));

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(4))
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3NavigationState>()
        .expect("navigation state");
    assert_eq!(state.selected_index, 1);
    assert_eq!(children_of(&app, bar).len(), 4);

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 4);
    let selected_pill = selected_indicators(&mut app)
        .first()
        .copied()
        .expect("selected pill indicator");
    assert_eq!(
        app.world()
            .entity(selected_pill)
            .get::<BackgroundColor>()
            .expect("pill background")
            .0,
        scheme.secondary_container
    );
    assert_eq!(
        app.world()
            .entity(selected_pill)
            .get::<ThemeBackgroundColor>()
            .expect("pill token")
            .0,
        SemanticToken::SecondaryContainer
    );

    app.world_mut().trigger(Activate { entity: items[3].0 });
    settle(&mut app);

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3NavigationState>()
        .expect("updated navigation state");
    assert_eq!(state.selected_index, 3);
    let events = app.world().resource::<NavigationEvents>();
    assert_eq!(events.selections, vec![(bar, 3)]);

    // Activating the already selected destination does not re-emit.
    app.world_mut().trigger(Activate { entity: items[3].0 });
    settle(&mut app);
    let events = app.world().resource::<NavigationEvents>();
    assert_eq!(events.selections, vec![(bar, 3)]);
}

#[test]
fn navigation_rail_collapses_expands_and_dismisses_its_modal_scrim() {
    let mut app = test_app();
    track_navigation_events(&mut app);

    assert!(Md3NavigationRail::<()>::supports_count(7));
    assert!(!Md3NavigationRail::<()>::supports_count(8));
    assert_eq!(Md3NavigationRail::<()>::width_dp(false), 80.0);
    assert_eq!(Md3NavigationRail::<()>::width_dp(true), 256.0);

    let fab = app.world_mut().spawn_empty().id();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .fab(fab)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(rail)
        .get::<Md3NavigationState>()
        .expect("collapsed rail state");
    assert!(!state.rail_expanded);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("collapsed rail node")
            .min_width,
        Val::Px(80.0)
    );
    assert_eq!(
        app.world()
            .entity(fab)
            .get::<ChildOf>()
            .expect("fab parent")
            .parent(),
        rail
    );
    assert!(scrims(&mut app).is_empty());

    let expanded = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .mode(Md3NavigationRailMode::Modal)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(expanded)
        .get::<Md3NavigationState>()
        .expect("expanded rail state");
    assert!(state.rail_expanded);
    assert_eq!(
        app.world()
            .entity(expanded)
            .get::<Node>()
            .expect("expanded rail node")
            .min_width,
        Val::Px(256.0)
    );
    let scrims = scrims(&mut app);
    assert_eq!(scrims.len(), 1);

    app.world_mut().trigger(Activate { entity: scrims[0] });
    tick_n(&mut app, Duration::from_millis(100), 6);

    let state = *app
        .world()
        .entity(expanded)
        .get::<Md3NavigationState>()
        .expect("dismissed rail state");
    assert!(!state.rail_expanded);
    assert_eq!(
        app.world()
            .entity(expanded)
            .get::<Node>()
            .expect("hidden rail node")
            .display,
        Display::None
    );
    let events = app.world().resource::<NavigationEvents>();
    assert_eq!(
        events.dismissals,
        vec![(expanded, DismissReason::OutsideClick)]
    );
}

#[test]
fn navigation_drawer_standard_and_modal_variants() {
    let mut app = test_app();
    track_navigation_events(&mut app);

    let standard = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(standard)
        .get::<Md3NavigationState>()
        .expect("standard drawer state");
    assert!(state.drawer_open);
    assert_eq!(
        app.world()
            .entity(standard)
            .get::<Node>()
            .expect("standard drawer node")
            .display,
        Display::Flex
    );
    assert!(scrims(&mut app).is_empty());

    let modal = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();

    let modal_scrims = scrims(&mut app);
    assert_eq!(modal_scrims.len(), 1);
    app.world_mut().trigger(Activate {
        entity: modal_scrims[0],
    });
    tick_n(&mut app, Duration::from_millis(100), 6);

    let state = *app
        .world()
        .entity(modal)
        .get::<Md3NavigationState>()
        .expect("dismissed drawer state");
    assert!(!state.drawer_open);
    assert_eq!(
        app.world()
            .entity(modal)
            .get::<Node>()
            .expect("hidden drawer node")
            .display,
        Display::None
    );
    let events = app.world().resource::<NavigationEvents>();
    assert_eq!(
        events.dismissals,
        vec![(modal, DismissReason::OutsideClick)]
    );

    let closed = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(closed)
            .get::<Node>()
            .expect("closed drawer node")
            .display,
        Display::None
    );
    assert_eq!(scrims(&mut app).len(), 1, "only the dismissed drawer scrim");
}

#[test]
fn tabs_primary_and_secondary_switch_style_and_overflow() {
    let mut app = test_app();
    track_navigation_events(&mut app);
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let primary = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(primary)
        .get::<Md3TabsState>()
        .expect("primary tabs state");
    assert_eq!(state.variant, Md3TabsVariant::Primary);
    assert!(!state.scrollable);
    assert_eq!(state.selected_index, 0);

    let tabs = tab_items(&mut app);
    assert_eq!(tabs.len(), 3);
    let selected_indicator = selected_indicators(&mut app)
        .first()
        .copied()
        .expect("primary indicator");
    assert_eq!(
        app.world()
            .entity(selected_indicator)
            .get::<BackgroundColor>()
            .expect("primary indicator background")
            .0,
        scheme.primary
    );
    // Painted height is Flutter's 3 dp; the node is the pill half
    // (height `weight + radius`, see `tab_custom::spawn_tab`).
    assert_eq!(
        app.world()
            .entity(selected_indicator)
            .get::<Node>()
            .expect("primary indicator node")
            .height,
        Val::Px(6.0)
    );

    app.world_mut().trigger(Activate { entity: tabs[2].0 });
    settle(&mut app);

    let state = *app
        .world()
        .entity(primary)
        .get::<Md3TabsState>()
        .expect("updated tabs state");
    assert_eq!(state.selected_index, 2);
    let events = app.world().resource::<NavigationEvents>();
    assert_eq!(events.selections, vec![(primary, 2)]);

    let primary_active_indicator = selected_indicators(&mut app)
        .first()
        .copied()
        .expect("updated primary indicator");
    assert_ne!(primary_active_indicator, selected_indicator);

    let secondary = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["All", "Active", "Archive"])
            .variant(Md3TabsVariant::Secondary)
            .scrollable(true)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(secondary)
        .get::<Md3TabsState>()
        .expect("secondary tabs state");
    assert_eq!(state.variant, Md3TabsVariant::Secondary);
    assert!(state.scrollable);
    assert_eq!(state.selected_index, 1);
    assert_eq!(
        app.world()
            .entity(secondary)
            .get::<Node>()
            .expect("secondary tabs node")
            .overflow,
        Overflow {
            x: OverflowAxis::Scroll,
            y: OverflowAxis::Clip,
        }
    );
    assert!(
        app.world()
            .entity(secondary)
            .get::<Md3ScrollViewport>()
            .is_some()
    );
    let secondary_indicator = selected_indicators(&mut app)
        .into_iter()
        .find(|entity| *entity != primary_active_indicator)
        .expect("secondary indicator");
    assert_eq!(
        app.world()
            .entity(secondary_indicator)
            .get::<Node>()
            .expect("secondary indicator node")
            .height,
        Val::Px(2.0)
    );
}
