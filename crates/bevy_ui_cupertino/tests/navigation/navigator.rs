//! Navigator-layer tests (WP-21-2/CUP-16).
//!
//! Flutter references: page route 500 ms / `maintainState` /
//! `fullscreenDialog` (`cupertino/route.dart:299-331`), dialog route
//! 250 ms (`:1479`) over `showCupertinoDialog`'s non-dismissible
//! barrier (`:1414`), modal popup 335 ms / dismissible barrier /
//! `semanticsDismissible: false` (`:1151-1210`), per-tab navigators
//! with `NavigatorPopHandler` (`cupertino/tab_view.dart:187-222`).

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::sync::Arc;
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{Display, Node};
use bevy::ui_widgets::RequestClose;

use bevy_ui_cupertino::components::navigation::{
    CupertinoBackSwipe, CupertinoDialogRoute, CupertinoModalPopupRoute, CupertinoNavigator,
    CupertinoNavigatorMarker, CupertinoNavigatorRoutes, CupertinoNavigatorState,
    CupertinoPageRoute, CupertinoPageTransition, CupertinoRoute, CupertinoRouteEntry,
    CupertinoRouteKind, CupertinoRoutePopped, CupertinoRoutePushed, CupertinoRouteReplaced,
    CupertinoTabBar, CupertinoTabChanged, CupertinoTabContentMarker, CupertinoTabItem,
    CupertinoTabScaffold, CupertinoTabView, DIALOG_ROUTE_TRANSITION_DURATION_MS,
    MODAL_BARRIER_DISMISS_LABEL, MODAL_POPUP_ROUTE_TRANSITION_DURATION_MS,
    PAGE_TRANSITION_DURATION_MS, maybe_pop_cupertino_route, pop_cupertino_route,
    pop_until_named_cupertino_route, push_cupertino_dialog_route, push_cupertino_modal_popup_route,
    push_cupertino_page_route, push_named_cupertino_route, push_replacement_cupertino_page_route,
    restore_cupertino_routes,
};
use bevy_ui_cupertino::foundation::{HeroRegistry, HeroTag, PopScope};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_cupertino::{CupertinoContainmentPlugin, CupertinoNavigationPlugin};

use super::common::{spawn_widget, tick};

/// App with foundations + containment (dialog/sheet step systems) +
/// navigation (navigator plugin), frozen primed clock.
fn navigator_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(bevy::MinimalPlugins);
    app.add_plugins(bevy_ui_cupertino::foundations::CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoContainmentPlugin);
    app.add_plugins(CupertinoNavigationPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

/// Route lifecycle events observed by the tests.
#[derive(Resource, Default)]
struct RouteLog {
    pushed: Vec<(Entity, Entity, Option<Entity>)>,
    popped: Vec<(Entity, Entity, Option<Entity>)>,
    replaced: Vec<(Entity, Entity, Entity)>,
}

fn track_route_events(app: &mut App) {
    app.init_resource::<RouteLog>();
    app.add_observer(
        |event: On<CupertinoRoutePushed>, mut log: ResMut<RouteLog>| {
            log.pushed.push((event.entity, event.route, event.previous));
        },
    );
    app.add_observer(
        |event: On<CupertinoRoutePopped>, mut log: ResMut<RouteLog>| {
            log.popped.push((event.entity, event.route, event.previous));
        },
    );
    app.add_observer(
        |event: On<CupertinoRouteReplaced>, mut log: ResMut<RouteLog>| {
            log.replaced
                .push((event.entity, event.old_route, event.new_route));
        },
    );
}

fn theme_of(app: &App) -> CupertinoThemeData {
    app.world().resource::<CupertinoThemeData>().clone()
}

fn state_of(app: &App, navigator: Entity) -> CupertinoNavigatorState {
    app.world()
        .get::<CupertinoNavigatorState>(navigator)
        .expect("navigator state")
        .clone()
}

fn stack_names(app: &App, navigator: Entity) -> Vec<Option<String>> {
    state_of(app, navigator).route_names()
}

fn push_page(app: &mut App, navigator: Entity, route: CupertinoPageRoute) -> Entity {
    let theme = theme_of(app);
    let mut commands = app.world_mut().commands();
    let root = push_cupertino_page_route(&mut commands, navigator, route, &theme);
    app.world_mut().flush();
    root
}

fn settle(app: &mut App) {
    for _ in 0..30 {
        tick(app, Duration::from_millis(100));
    }
}

fn spawn_navigator(app: &mut App) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        CupertinoNavigator::new()
            .initial_route(CupertinoPageRoute::new().content("Home"))
            .spawn(commands, parent, theme)
    })
}

#[test]
fn route_builder_defaults_match_flutter() {
    // Page: 500 ms, maintainState true, back-swipe on (non-fullscreen).
    let page = CupertinoPageRoute::new();
    assert_eq!(page.transition_duration_ms(), PAGE_TRANSITION_DURATION_MS);
    assert_eq!(PAGE_TRANSITION_DURATION_MS, 500);
    assert!(page.is_maintain_state());
    assert!(!page.is_fullscreen_dialog());
    assert!(page.effective_pop_gesture_enabled());
    assert!(
        !CupertinoPageRoute::new()
            .fullscreen_dialog(true)
            .effective_pop_gesture_enabled(),
        "fullscreen dialogs have no back-swipe (pages.dart:63-66)"
    );
    // Dialog: 250 ms, barrier not dismissible (showCupertinoDialog).
    let dialog = CupertinoDialogRoute::new();
    assert_eq!(
        dialog.transition_duration_ms(),
        DIALOG_ROUTE_TRANSITION_DURATION_MS
    );
    assert_eq!(DIALOG_ROUTE_TRANSITION_DURATION_MS, 250);
    assert!(!dialog.is_barrier_dismissible());
    assert_eq!(
        dialog.effective_barrier_label(),
        MODAL_BARRIER_DISMISS_LABEL
    );
    assert_eq!(MODAL_BARRIER_DISMISS_LABEL, "Dismiss");
    // Modal popup: 335 ms, barrier dismissible, semantics off.
    let popup = CupertinoModalPopupRoute::new();
    assert_eq!(
        popup.transition_duration_ms(),
        MODAL_POPUP_ROUTE_TRANSITION_DURATION_MS
    );
    assert_eq!(MODAL_POPUP_ROUTE_TRANSITION_DURATION_MS, 335);
    assert!(popup.is_barrier_dismissible());
    assert!(!popup.is_semantics_dismissible());
    // Kind durations agree with the builders.
    assert_eq!(CupertinoRouteKind::ALL.len(), 3);
    assert_eq!(CupertinoRouteKind::Page.transition_duration_ms(), 500);
    assert_eq!(CupertinoRouteKind::Dialog.transition_duration_ms(), 250);
    assert_eq!(CupertinoRouteKind::ModalPopup.transition_duration_ms(), 335);
}

#[test]
fn navigator_push_pop_and_maybe_pop_root_guard() {
    let mut app = navigator_test_app();
    track_route_events(&mut app);
    let navigator = spawn_navigator(&mut app);
    app.update();

    let state = state_of(&app, navigator);
    assert_eq!(state.depth(), 1);
    assert_eq!(stack_names(&app, navigator), vec![Some("/".to_owned())]);
    let home = state.current_route().expect("initial route");
    let home_transition = app
        .world()
        .get::<CupertinoPageTransition>(home)
        .expect("initial transition");
    assert_eq!(home_transition.progress(), 1.0, "initial route settled");
    assert!(
        !home_transition.pop_gesture_enabled,
        "first route has no back-swipe (isFirst)"
    );

    let detail = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new().content("Detail").name("detail"),
    );
    app.update();
    let state = state_of(&app, navigator);
    assert_eq!(
        stack_names(&app, navigator),
        vec![Some("/".to_owned()), Some("detail".to_owned())]
    );
    assert_eq!(state.previous_route(), Some(home));
    let detail_transition = app
        .world()
        .get::<CupertinoPageTransition>(detail)
        .expect("pushed transition");
    assert_eq!(detail_transition.outgoing, Some(home));
    assert!(detail_transition.pop_gesture_enabled);
    assert_eq!(
        app.world().resource::<RouteLog>().pushed,
        vec![(navigator, detail, Some(home))]
    );

    // Push animation settles over the 500 ms page transition.
    tick(&mut app, Duration::from_millis(500));
    assert_eq!(
        app.world()
            .get::<CupertinoPageTransition>(detail)
            .expect("detail transition")
            .progress(),
        1.0
    );

    // maybePop pops the detail route; cleanup despawns it at progress 0.
    {
        let mut commands = app.world_mut().commands();
        maybe_pop_cupertino_route(&mut commands, navigator);
    }
    app.world_mut().flush();
    app.update();
    assert_eq!(state_of(&app, navigator).depth(), 1);
    assert_eq!(
        app.world().resource::<RouteLog>().popped,
        vec![(navigator, detail, Some(home))]
    );
    tick(&mut app, Duration::from_millis(500));
    app.update();
    assert!(
        app.world().get::<CupertinoRoute>(detail).is_none(),
        "popped page route despawns once its transition settles"
    );
    // The revealed root stays first: back-swipe off, maybePop a no-op.
    assert!(
        !app.world()
            .get::<CupertinoPageTransition>(home)
            .expect("home transition")
            .pop_gesture_enabled
    );
    {
        let mut commands = app.world_mut().commands();
        maybe_pop_cupertino_route(&mut commands, navigator);
    }
    app.world_mut().flush();
    app.update();
    assert_eq!(
        state_of(&app, navigator).depth(),
        1,
        "root never maybe-pops"
    );
}

#[test]
fn pop_until_name_and_push_replacement() {
    let mut app = navigator_test_app();
    track_route_events(&mut app);
    let navigator = spawn_navigator(&mut app);
    app.update();
    let a = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new().content("A").name("a"),
    );
    let _b = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new().content("B").name("b"),
    );
    let _c = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new().content("C").name("c"),
    );
    app.update();
    assert_eq!(state_of(&app, navigator).depth(), 4);

    {
        let mut commands = app.world_mut().commands();
        pop_until_named_cupertino_route(&mut commands, navigator, "a");
    }
    app.world_mut().flush();
    app.update();
    assert_eq!(
        stack_names(&app, navigator),
        vec![Some("/".to_owned()), Some("a".to_owned())]
    );
    assert_eq!(
        app.world().resource::<RouteLog>().popped.len(),
        2,
        "popUntil popped C and B, one event each"
    );

    let theme = theme_of(&app);
    let replacement = {
        let mut commands = app.world_mut().commands();
        let root = push_replacement_cupertino_page_route(
            &mut commands,
            navigator,
            CupertinoPageRoute::new().content("R").name("r"),
            &theme,
        );
        app.world_mut().flush();
        root
    };
    app.update();
    assert_eq!(
        stack_names(&app, navigator),
        vec![Some("/".to_owned()), Some("r".to_owned())]
    );
    assert_eq!(
        app.world().resource::<RouteLog>().replaced,
        vec![(navigator, a, replacement)]
    );
    settle(&mut app);
    assert!(
        app.world().get::<CupertinoRoute>(a).is_none(),
        "replaced route despawned after its exit settles"
    );
}

#[test]
fn named_route_resolution_order_and_unknown() {
    let mut app = navigator_test_app();
    track_route_events(&mut app);
    let navigator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigator::new()
            .initial_route(CupertinoPageRoute::new().content("Home"))
            .route("settings", CupertinoPageRoute::new().content("Settings"))
            .on_generate_route(Arc::new(|name: &str| {
                name.strip_prefix("gen/")
                    .map(|_| CupertinoPageRoute::new().content("Generated"))
            }))
            .on_unknown_route(Arc::new(|name: &str| {
                (name == "missing").then(|| CupertinoPageRoute::new().content("Not found"))
            }))
            .spawn(commands, parent, theme)
    });
    app.update();

    let routes = app
        .world()
        .get::<CupertinoNavigatorRoutes>(navigator)
        .expect("routing table")
        .clone();
    assert!(routes.resolve("/").is_some(), "'/' resolves via initial");
    assert!(routes.resolve("settings").is_some(), "table hit");
    assert!(routes.resolve("gen/x").is_some(), "onGenerateRoute hit");
    assert!(routes.resolve("missing").is_some(), "onUnknownRoute hit");
    assert!(routes.resolve("nope").is_none());

    for name in ["settings", "gen/x", "missing"] {
        let theme = theme_of(&app);
        let mut commands = app.world_mut().commands();
        let pushed = push_named_cupertino_route(&mut commands, navigator, &routes, name, &theme);
        app.world_mut().flush();
        assert!(pushed.is_some(), "push_named({name}) pushes");
    }
    app.update();
    assert_eq!(
        stack_names(&app, navigator),
        vec![
            Some("/".to_owned()),
            Some("settings".to_owned()),
            Some("gen/x".to_owned()),
            Some("missing".to_owned()),
        ]
    );

    // An unresolvable name pushes nothing.
    let theme = theme_of(&app);
    let mut commands = app.world_mut().commands();
    let none = push_named_cupertino_route(&mut commands, navigator, &routes, "nope", &theme);
    app.world_mut().flush();
    assert!(none.is_none());
    assert_eq!(state_of(&app, navigator).depth(), 4);
}

#[test]
fn maintain_state_false_hides_covered_page_until_reveal() {
    let mut app = navigator_test_app();
    let navigator = spawn_navigator(&mut app);
    app.update();
    let cover1 = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new()
            .content("Cover1")
            .maintain_state(false),
    );
    let _cover2 = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new().content("Cover2"),
    );
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(cover1)
            .expect("cover1 node")
            .display,
        Display::None,
        "maintainState:false hides the covered page"
    );

    {
        let mut commands = app.world_mut().commands();
        pop_cupertino_route(&mut commands, navigator);
    }
    app.world_mut().flush();
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(cover1)
            .expect("cover1 node")
            .display,
        Display::Flex,
        "popping reveals the covered page again"
    );
}

#[test]
fn pop_scope_vetoes_maybe_pop_but_not_force_pop() {
    let mut app = navigator_test_app();
    let navigator = spawn_navigator(&mut app);
    app.update();
    let detail = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new().content("Detail"),
    );
    app.update();
    app.world_mut()
        .entity_mut(detail)
        .insert(PopScope::new().can_pop(false));

    let mut commands = app.world_mut().commands();
    maybe_pop_cupertino_route(&mut commands, navigator);
    app.world_mut().flush();
    app.update();
    assert_eq!(
        state_of(&app, navigator).depth(),
        2,
        "PopScope(canPop: false) vetoes maybePop"
    );

    let mut commands = app.world_mut().commands();
    pop_cupertino_route(&mut commands, navigator);
    app.world_mut().flush();
    app.update();
    assert_eq!(
        state_of(&app, navigator).depth(),
        1,
        "force pop ignores the veto"
    );
}

#[test]
fn dialog_route_barrier_dismiss_leaves_the_stack() {
    let mut app = navigator_test_app();
    track_route_events(&mut app);
    let navigator = spawn_navigator(&mut app);
    app.update();

    let home = state_of(&app, navigator)
        .current_route()
        .expect("home route");
    let theme = theme_of(&app);
    let dialog = {
        let mut commands = app.world_mut().commands();
        let root = push_cupertino_dialog_route(
            &mut commands,
            navigator,
            CupertinoDialogRoute::new()
                .title("Title")
                .content("Message")
                .barrier_dismissible(true),
            &theme,
        );
        app.world_mut().flush();
        root
    };
    app.update();
    let state = state_of(&app, navigator);
    assert_eq!(state.depth(), 2);
    assert_eq!(
        state.current().expect("dialog entry").kind,
        CupertinoRouteKind::Dialog
    );
    settle(&mut app);

    // Barrier tap: RequestClose on the dialog's overlay root (the
    // surface's parent; `CupertinoAlertDialog::spawn` returns the
    // surface, its state lives on the overlay).
    let overlay = app
        .world()
        .get::<ChildOf>(dialog)
        .expect("dialog parent")
        .parent();
    app.world_mut().trigger(RequestClose { source: overlay });
    settle(&mut app);
    app.update();

    assert_eq!(
        state_of(&app, navigator).depth(),
        1,
        "barrier-dismissed dialog route leaves the stack"
    );
    assert!(
        app.world()
            .resource::<RouteLog>()
            .popped
            .contains(&(navigator, dialog, Some(home))),
        "the dialog pop was reported with the home route below it"
    );
    assert!(
        app.world().get::<CupertinoRoute>(dialog).is_none(),
        "dialog root despawned by the pop cleanup"
    );
    assert!(
        app.world().get::<Node>(overlay).is_none(),
        "overlay (and its barrier wrapper) despawned with its route"
    );
}

#[test]
fn modal_popup_route_push_and_force_pop() {
    let mut app = navigator_test_app();
    let navigator = spawn_navigator(&mut app);
    app.update();

    let theme = theme_of(&app);
    let popup = {
        let mut commands = app.world_mut().commands();
        let root = push_cupertino_modal_popup_route(
            &mut commands,
            navigator,
            CupertinoModalPopupRoute::new().sheet(
                bevy_ui_cupertino::CupertinoActionSheet::new()
                    .title("Sheet")
                    .action(bevy_ui_cupertino::CupertinoActionSheetAction::new("OK")),
            ),
            &theme,
        );
        app.world_mut().flush();
        root
    };
    app.update();
    assert_eq!(
        state_of(&app, navigator)
            .current()
            .expect("popup entry")
            .kind,
        CupertinoRouteKind::ModalPopup
    );
    let meta = app
        .world()
        .get::<CupertinoRoute>(popup)
        .expect("route meta");
    assert!(meta.barrier_dismissible, "modal popup barrier dismissible");
    assert!(!meta.semantics_dismissible);
    settle(&mut app);

    let mut commands = app.world_mut().commands();
    pop_cupertino_route(&mut commands, navigator);
    app.world_mut().flush();
    app.update();
    assert_eq!(state_of(&app, navigator).depth(), 1);
    settle(&mut app);
    assert!(
        app.world().get::<CupertinoRoute>(popup).is_none(),
        "popped modal popup despawns after its slide-down settles"
    );
}

/// Tab index -> navigator host: each tab view's direct navigator
/// child belongs to its tab (via the content markers).
fn tab_navigators(app: &mut App) -> Vec<(usize, Entity)> {
    let world = app.world_mut();
    let mut content_query = world.query::<(&CupertinoTabContentMarker, &Children)>();
    let mut found = Vec::new();
    for (marker, children) in content_query.iter(world) {
        for child in children {
            if world.get::<CupertinoNavigatorMarker>(*child).is_some() {
                found.push((marker.index, *child));
            }
        }
    }
    found
}

/// The only tab bar root.
fn tab_bar_root(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world
        .query_filtered::<Entity, bevy::ecs::query::With<bevy_ui_cupertino::CupertinoTabBarMarker>>(
        );
    query.iter(world).next().expect("tab bar")
}

/// Switches the tab scaffold to `index` through its public event.
fn switch_tab(app: &mut App, bar: Entity, index: usize) {
    app.world_mut()
        .trigger(CupertinoTabChanged { entity: bar, index });
    app.world_mut().flush();
    app.update();
}

#[test]
fn per_tab_navigators_are_independent_and_back_only_pops_active() {
    let mut app = navigator_test_app();
    track_route_events(&mut app);
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabScaffold::new(CupertinoTabBar::new([
            CupertinoTabItem::new(bevy_ui_cupertino::CupertinoIcon::Home, "Home"),
            CupertinoTabItem::new(bevy_ui_cupertino::CupertinoIcon::Settings, "Settings"),
        ]))
        .tab(
            CupertinoTabView::new().navigator(
                CupertinoNavigator::new()
                    .initial_route(CupertinoPageRoute::new().content("Tab0Home"))
                    .route("detail0", CupertinoPageRoute::new().content("Tab0Detail")),
            ),
        )
        .tab(
            CupertinoTabView::new().navigator(
                CupertinoNavigator::new()
                    .initial_route(CupertinoPageRoute::new().content("Tab1Home"))
                    .route("detail1", CupertinoPageRoute::new().content("Tab1Detail")),
            ),
        )
        .lazy_tabs(false)
        .spawn(commands, parent, theme)
    });
    app.update();

    let navigators = tab_navigators(&mut app);
    assert_eq!(navigators.len(), 2, "one navigator per tab");
    let nav_of = |index: usize| {
        navigators
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, n)| *n)
            .expect("tab navigator")
    };
    let (nav0, nav1) = (nav_of(0), nav_of(1));
    assert!(state_of(&app, nav0).is_active());
    assert!(
        !state_of(&app, nav1).is_active(),
        "inactive tab starts inactive"
    );

    // Push inside tab 0 only.
    let routes0 = app
        .world()
        .get::<CupertinoNavigatorRoutes>(nav0)
        .expect("tab0 routes")
        .clone();
    let theme = theme_of(&app);
    let mut commands = app.world_mut().commands();
    let detail0 = push_named_cupertino_route(&mut commands, nav0, &routes0, "detail0", &theme)
        .expect("tab0 push");
    app.world_mut().flush();
    app.update();
    assert_eq!(state_of(&app, nav0).depth(), 2);
    assert_eq!(state_of(&app, nav1).depth(), 1, "tab 1 stack untouched");

    // Switch to tab 1: active flags follow the visible tab.
    let bar = tab_bar_root(&mut app);
    switch_tab(&mut app, bar, 1);
    assert!(!state_of(&app, nav0).is_active());
    assert!(state_of(&app, nav1).is_active());
    assert_eq!(
        state_of(&app, nav0).depth(),
        2,
        "tab 0 keeps its stack while hidden"
    );

    // A back-swipe on the hidden tab's route does not pop it
    // (NavigatorPopHandler enabled only for the active tab).
    app.world_mut()
        .trigger(CupertinoBackSwipe { entity: detail0 });
    app.world_mut().flush();
    app.update();
    assert_eq!(
        state_of(&app, nav0).depth(),
        2,
        "inactive navigator ignores back"
    );

    // Back to tab 0: the same swipe now pops.
    switch_tab(&mut app, bar, 0);
    assert!(state_of(&app, nav0).is_active());
    app.world_mut()
        .trigger(CupertinoBackSwipe { entity: detail0 });
    app.world_mut().flush();
    app.update();
    assert_eq!(
        state_of(&app, nav0).depth(),
        1,
        "active navigator pops on back-swipe"
    );
    let _ = scaffold;
}

#[test]
fn restoration_snapshot_bucket_and_restore_through_named_routes() {
    // Pure state: snapshot identity + bucket nesting.
    let mut state = CupertinoNavigatorState::new(Some("app".to_owned()));
    let mut home = CupertinoRouteEntry::new(Entity::from_bits(11), CupertinoRouteKind::Page);
    home.name = Some("/".to_owned());
    home.restoration_id = Some("home".to_owned());
    let mut detail = CupertinoRouteEntry::new(Entity::from_bits(12), CupertinoRouteKind::Page);
    detail.name = Some("detail".to_owned());
    detail.restoration_id = Some("detail".to_owned());
    detail.title = Some("Detail".to_owned());
    state.push(home.clone());
    state.push(detail.clone());
    assert_eq!(state.restoration_bucket(&home), Some("app/home".to_owned()));
    assert_eq!(
        state.restoration_bucket(&detail),
        Some("app/detail".to_owned())
    );
    let snapshot = state.restoration_snapshot();
    assert_eq!(snapshot.len(), 2);
    assert_eq!(snapshot[1].name.as_deref(), Some("detail"));
    assert_eq!(snapshot[1].title.as_deref(), Some("Detail"));

    // Restore: re-push the named snapshot into an empty navigator.
    let mut app = navigator_test_app();
    let navigator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigator::new()
            .route("/", CupertinoPageRoute::new().content("Home"))
            .route("detail", CupertinoPageRoute::new().content("Detail"))
            .spawn(commands, parent, theme)
    });
    app.update();
    // The "/" table entry mounted as the initial route; reset to an
    // empty navigator for a clean restore is covered by the pure
    // snapshot above — here the named re-push appends the rest.
    let routes = app
        .world()
        .get::<CupertinoNavigatorRoutes>(navigator)
        .expect("routes")
        .clone();
    let theme = theme_of(&app);
    let mut commands = app.world_mut().commands();
    let restored = restore_cupertino_routes(&mut commands, navigator, &routes, &theme, &snapshot);
    app.world_mut().flush();
    app.update();
    assert_eq!(restored, 2, "both named entries re-pushed");
    assert_eq!(state_of(&app, navigator).depth(), 3);
}

#[test]
fn hero_tag_pairing_is_the_shared_intersection_in_incoming_order() {
    let mut state = CupertinoNavigatorState::default();
    let mut outgoing = CupertinoRouteEntry::new(Entity::from_bits(21), CupertinoRouteKind::Page);
    outgoing.hero_tags = vec![HeroTag::from("avatar"), HeroTag::from("thumb")];
    state.push(outgoing);

    let shared = state.shared_hero_tags(&[
        HeroTag::from("thumb"),
        HeroTag::from("other"),
        HeroTag::from("avatar"),
        HeroTag::from("avatar"),
    ]);
    assert_eq!(
        shared,
        vec![HeroTag::from("thumb"), HeroTag::from("avatar")],
        "Flutter pairs by shared tag; duplicates flight once"
    );
    assert_eq!(
        state.shared_hero_tags(&[]),
        Vec::<HeroTag>::new(),
        "no incoming tags, no flights"
    );

    // With hero_flights(true) the navigator host carries the
    // foundation registry that receives the flight requests.
    let mut app = navigator_test_app();
    let navigator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigator::new()
            .hero_flights(true)
            .initial_route(CupertinoPageRoute::new().content("Home").hero_tag("avatar"))
            .spawn(commands, parent, theme)
    });
    app.update();
    assert!(
        app.world().get::<HeroRegistry>(navigator).is_some(),
        "hero registry component on the navigator host"
    );
    let pushed = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new()
            .content("Detail")
            .hero_tag("avatar"),
    );
    app.update();
    let _ = pushed;
    assert_eq!(state_of(&app, navigator).depth(), 2);
}

#[test]
fn empty_navigator_has_no_initial_route_and_pushes_directly() {
    let mut app = navigator_test_app();
    let navigator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigator::new().spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(state_of(&app, navigator).depth(), 0);

    let routes = app
        .world()
        .get::<CupertinoNavigatorRoutes>(navigator)
        .expect("routes")
        .clone();
    let theme = theme_of(&app);
    let mut commands = app.world_mut().commands();
    assert!(
        push_named_cupertino_route(&mut commands, navigator, &routes, "/", &theme).is_none(),
        "no generator for '/' in an empty navigator"
    );
    app.world_mut().flush();

    let root = push_page(
        &mut app,
        navigator,
        CupertinoPageRoute::new().content("First"),
    );
    app.update();
    assert_eq!(state_of(&app, navigator).current_route(), Some(root));
    // A directly pushed first route is still the root: no back-swipe.
    assert!(
        !app.world()
            .get::<CupertinoPageTransition>(root)
            .expect("transition")
            .pop_gesture_enabled
    );
}
