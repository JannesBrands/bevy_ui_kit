//! md-nav WP-14 acceptance tests (NAV-F1): the `TabBarView` pager
//! (`material/tabs.dart:2214`) composed from the foundation horizontal
//! scroll view plus `PageSnap`, bidirectionally synced with the linked
//! `Md3TabsState` — tab activation warps the pager over the 300 ms
//! `kTabScrollDuration` (`material/constants.dart:51`,
//! `material/tab_controller.dart:262`), a swipe feeds
//! `fractional_value` continuously and selects on settle, reduced
//! motion jumps, and a page/tab count mismatch asserts in debug
//! (`tabs.dart:2508`). Flutter refs inline.

use super::common::{children_of, current_theme, test_app_with_keyboard, test_app_with_ui, tick};
use super::{select_tab, tab_items};

use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::Node;
use bevy::ui::{ScrollPosition, Val};
use bevy_ui_foundation::{PageSnap, ScrollAxis, ScrollPhysics, ScrollViewState};

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::navigation::{
    Md3TabBarView, Md3TabBarViewPage, Md3TabBarViewState, Md3Tabs, Md3TabsState,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};

/// Page width / viewport height every pinned-extent test shares:
/// 300 dp pages, viewport 300x200.
const PAGE_DP: f32 = 300.0;
const VIEWPORT_DP: Vec2 = Vec2::new(PAGE_DP, 200.0);

/// Pins deterministic extents on the pager (the headless equivalent of
/// the layout pass measuring it, as the foundation `ScrollView::extents`
/// builder does) and stops auto-measure so the values stay exact.
#[allow(
    clippy::cast_precision_loss,
    reason = "test page counts are single digits, far inside f32's exact integer range"
)]
fn pin_extents(app: &mut App, view: Entity, page_count: usize) {
    let mut entity = app.world_mut().entity_mut(view);
    let mut state = entity
        .get_mut::<ScrollViewState>()
        .expect("pager scroll state");
    state.auto_measure = false;
    state.set_extents(
        VIEWPORT_DP,
        Vec2::new(PAGE_DP * page_count as f32, VIEWPORT_DP.y),
    );
}

fn pager_offset(app: &App, view: Entity) -> f32 {
    app.world()
        .entity(view)
        .get::<ScrollViewState>()
        .expect("pager scroll state")
        .offset
        .x
}

fn tabs_state(app: &App, tabs: Entity) -> Md3TabsState {
    *app.world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("tabs state")
}

/// Spawns `page_count` plain page nodes under a fresh parent, then a
/// pager over them linked to a freshly spawned tab strip. Commands are
/// flushed but no frame runs, so tests pin extents before the first
/// sync pass.
fn spawn_linked(
    app: &mut App,
    labels: &[&str],
    selected_index: usize,
    page_count: usize,
) -> (Entity, Entity, Vec<Entity>) {
    let theme = current_theme(app);
    let mut tabs = Entity::PLACEHOLDER;
    let mut view = Entity::PLACEHOLDER;
    let mut pages = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            tabs = Md3Tabs::new(labels.iter().copied())
                .selected_index(selected_index)
                .spawn(parent, &theme);
            for _ in 0..page_count {
                pages.push(
                    parent
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..Default::default()
                        })
                        .id(),
                );
            }
            view = Md3TabBarView::new(pages.clone())
                .link_tabs(tabs)
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    (tabs, view, pages)
}

/// Ticks 100 ms steps until `condition` holds (bounded), returning the
/// final evaluation.
fn tick_until(app: &mut App, max_ticks: usize, mut condition: impl FnMut(&App) -> bool) -> bool {
    for _ in 0..max_ticks {
        if condition(app) {
            return true;
        }
        tick(app, Duration::from_millis(100));
    }
    condition(app)
}

#[test]
fn wp14_spawn_installs_pager_bundle_and_reparents_pages_into_slots() {
    // Flutter: one `TabPanel`-semantics child per tab inside the
    // PageView (`tabs.dart` › `_updateChildren`, `:2530`).
    let mut app = test_app_with_keyboard();
    let (tabs, view, pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 0, 3);

    let state = *app
        .world()
        .entity(view)
        .get::<Md3TabBarViewState>()
        .expect("pager state");
    assert_eq!(state.tabs, Some(tabs));
    assert_eq!(state.page_count, 3);
    assert!((state.viewport_fraction - 1.0).abs() < 1e-3);

    let scroll = app
        .world()
        .entity(view)
        .get::<ScrollViewState>()
        .expect("scroll state");
    assert_eq!(scroll.axis, ScrollAxis::Horizontal);
    assert_eq!(scroll.physics, ScrollPhysics::Clamping);

    let snap = app
        .world()
        .entity(view)
        .get::<PageSnap>()
        .expect("page snap");
    assert!(snap.enabled);
    assert!((snap.resolved_page_extent(PAGE_DP) - PAGE_DP).abs() < 1e-3);

    let slots = children_of(&app, view);
    assert_eq!(slots.len(), 3, "one slot per page");
    for (index, slot) in slots.iter().enumerate() {
        let marker = app
            .world()
            .entity(*slot)
            .get::<Md3TabBarViewPage>()
            .expect("page slot marker");
        assert_eq!(marker.index, index);
        let node = app.world().entity(*slot).get::<Node>().expect("slot node");
        assert_eq!(node.width, Val::Percent(100.0), "full-breadth slot");
        assert_eq!(node.height, Val::Percent(100.0));
        assert_eq!(node.flex_shrink, 0.0);
        let meta = app
            .world()
            .entity(*slot)
            .get::<Md3A11yMeta>()
            .expect("slot a11y meta");
        assert_eq!(meta.role, Md3A11yRole::TabPanel);
        // The host's page entity moved under its slot, in order.
        assert_eq!(children_of(&app, *slot), vec![pages[index]]);
        assert_eq!(
            app.world()
                .entity(pages[index])
                .get::<ChildOf>()
                .expect("page parent")
                .parent(),
            *slot
        );
    }
}

#[test]
fn wp14_tab_activation_warps_pager_to_the_selected_page() {
    // Flutter: `TabController.animateTo` ticks the shared animation and
    // `TabBarView` warps its `PageController` along
    // (`tabs.dart:2393`, `:2314`); the warp guard keeps the pager's own
    // travel out of `fractional_value`.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();

    let items = tab_items(&mut app);
    select_tab(&mut app, tabs, items[2].0);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        tabs_state(&app, tabs).fractional_value,
        None,
        "warp travel must not feed back as a pager fractional value"
    );

    let settled = tick_until(&mut app, 15, |app| {
        (pager_offset(app, view) - 2.0 * PAGE_DP).abs() < 0.01
    });
    assert!(
        settled,
        "pager warped to page 2, offset {}",
        pager_offset(&app, view)
    );
    let state = tabs_state(&app, tabs);
    assert_eq!(state.selected_index, 2);
    assert_eq!(state.fractional_value, None);
    tick(&mut app, Duration::from_millis(16));
    let position = app
        .world()
        .entity(view)
        .get::<ScrollPosition>()
        .expect("scroll position");
    assert!((position.x - 2.0 * PAGE_DP).abs() < 0.01);
}

#[test]
fn wp14_scrolling_the_pager_writes_fractional_then_selects_on_settle() {
    // Flutter: scroll updates sync the controller offset
    // (`tabs.dart:2457`), and the scroll-end notification selects the
    // settled page (`tabs.dart:2488`).
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();

    // Simulate a drag release mid-page (1.5): PageSnap will spring to
    // the nearest page (2) over the following frames.
    app.world_mut()
        .entity_mut(view)
        .get_mut::<ScrollViewState>()
        .expect("scroll state")
        .offset
        .x = 450.0;
    tick(&mut app, Duration::from_millis(16));
    let mid = tabs_state(&app, tabs);
    let fractional = mid.fractional_value.expect("fractional during scroll");
    assert!(
        (fractional - 1.5).abs() < 0.05,
        "half-way scroll reads page 1.5, got {fractional}"
    );
    assert_eq!(mid.selected_index, 0, "selection waits for the settle");

    let settled = tick_until(&mut app, 30, |app| {
        tabs_state(app, tabs).selected_index == 2
    });
    assert!(settled, "selection followed the settled page");
    assert!((pager_offset(&app, view) - 2.0 * PAGE_DP).abs() < 0.01);
    assert_eq!(tabs_state(&app, tabs).fractional_value, None);
}

#[test]
fn wp14_swipe_drag_settles_on_the_adjacent_page() {
    // End-to-end swipe through the foundation drag observers: press,
    // drag left past the slop, release — PageSnap ballistics land the
    // pager on page 1 and the selection follows.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();

    let pointer = || {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 800,
                    height: 600,
                },
                position: Vec2::new(100.0, 100.0),
            },
        )
    };
    let hit = || HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    app.world_mut().trigger(PointerPress {
        entity: view,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
    tick(&mut app, Duration::from_millis(16));
    app.world_mut().trigger(PointerDragStart {
        entity: view,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
    });
    tick(&mut app, Duration::from_millis(16));
    for (distance, delta) in [(-85.0, -85.0), (-170.0, -85.0)] {
        app.world_mut().trigger(PointerDrag {
            entity: view,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: Vec2::new(distance, 0.0),
            delta: Vec2::new(delta, 0.0),
        });
        tick(&mut app, Duration::from_millis(16));
    }
    let during = tabs_state(&app, tabs);
    let fractional = during
        .fractional_value
        .expect("fractional while the swipe drags");
    assert!(
        fractional > 0.3 && fractional < 0.9,
        "drag travel reads as a fractional page, got {fractional}"
    );
    assert_eq!(during.selected_index, 0);

    app.world_mut().trigger(PointerDragEnd {
        entity: view,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-170.0, 0.0),
    });
    let settled = tick_until(&mut app, 40, |app| {
        tabs_state(app, tabs).selected_index == 1
    });
    assert!(settled, "selection followed the swipe settle");
    assert!(
        (pager_offset(&app, view) - PAGE_DP).abs() < 0.01,
        "pager settled on page 1, offset {}",
        pager_offset(&app, view)
    );
    assert_eq!(tabs_state(&app, tabs).fractional_value, None);
}

#[test]
fn wp14_reduced_motion_jumps_straight_to_the_page() {
    // Accessibility contract: reduced motion applies the warp target
    // immediately instead of animating over 300 ms.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_reduced_motion(true);

    let items = tab_items(&mut app);
    select_tab(&mut app, tabs, items[2].0);
    tick(&mut app, Duration::from_millis(16));
    assert!(
        (pager_offset(&app, view) - 2.0 * PAGE_DP).abs() < 0.01,
        "reduced motion lands on page 2 in one frame, offset {}",
        pager_offset(&app, view)
    );
    assert_eq!(tabs_state(&app, tabs).fractional_value, None);
}

#[test]
fn wp14_initial_offset_jumps_to_the_linked_selection() {
    // Flutter seeds `PageController(initialPage: controller.index)`
    // (`tabs.dart:2333`); the deferred first sync jumps there once the
    // page extent is measurable.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 2, 3);
    pin_extents(&mut app, view, 3);
    tick(&mut app, Duration::from_millis(16));
    tick(&mut app, Duration::from_millis(16));
    assert!(
        (pager_offset(&app, view) - 2.0 * PAGE_DP).abs() < 0.01,
        "first sync jumps to the selected page, offset {}",
        pager_offset(&app, view)
    );
    assert_eq!(tabs_state(&app, tabs).selected_index, 2);
}

#[test]
#[should_panic(expected = "does not match the linked Md3TabsState count")]
fn wp14_page_count_mismatch_asserts_in_debug() {
    // Flutter throws when the controller length and children length
    // disagree (`tabs.dart:2508`); the sync debug-asserts the same
    // invariant against the linked state's count marker.
    let mut app = test_app_with_keyboard();
    let (_tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();
}

#[test]
fn wp14_explicit_page_width_and_viewport_fraction_shape_slots_and_snap() {
    // `page_width_dp` pins the PageSnap extent and the slot width;
    // `viewport_fraction` (Flutter default 1.0, `tabs.dart:2224`)
    // scales both when no explicit width is set.
    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);

    let explicit = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let page = {
            let mut pages = Vec::new();
            commands.entity(parent).with_children(|parent| {
                pages.push(parent.spawn(Node::default()).id());
            });
            pages.pop().expect("page")
        };
        let mut view = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|parent| {
            view = Md3TabBarView::new(vec![page])
                .page_width_dp(240.0)
                .spawn(parent, &theme);
        });
        app.world_mut().flush();
        view
    };
    let snap = app
        .world()
        .entity(explicit)
        .get::<PageSnap>()
        .expect("snap");
    assert!((snap.resolved_page_extent(999.0) - 240.0).abs() < 1e-3);
    let slot = children_of(&app, explicit)[0];
    assert_eq!(
        app.world().entity(slot).get::<Node>().expect("slot").width,
        Val::Px(240.0)
    );

    let fractioned = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let page = {
            let mut pages = Vec::new();
            commands.entity(parent).with_children(|parent| {
                pages.push(parent.spawn(Node::default()).id());
            });
            pages.pop().expect("page")
        };
        let mut view = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|parent| {
            view = Md3TabBarView::new(vec![page])
                .viewport_fraction(0.5)
                .spawn(parent, &theme);
        });
        app.world_mut().flush();
        view
    };
    let snap = app
        .world()
        .entity(fractioned)
        .get::<PageSnap>()
        .expect("snap");
    assert!((snap.viewport_fraction - 0.5).abs() < 1e-3);
    assert!((snap.resolved_page_extent(PAGE_DP) - 150.0).abs() < 1e-3);
    let slot = children_of(&app, fractioned)[0];
    assert_eq!(
        app.world().entity(slot).get::<Node>().expect("slot").width,
        Val::Percent(50.0)
    );
}

#[test]
fn wp14_layout_measures_viewport_and_content_extents() {
    // With a real layout pass the foundation sync auto-measures the
    // pager: viewport = the sized parent (300), content = three
    // full-width slots (900).
    let mut app = test_app_with_ui();
    let theme = current_theme(&app);
    let view = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(PAGE_DP),
                height: Val::Px(200.0),
                ..Default::default()
            })
            .id();
        let mut view = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|parent| {
            let mut pages = Vec::new();
            for _ in 0..3 {
                pages.push(parent.spawn(Node::default()).id());
            }
            view = Md3TabBarView::new(pages).spawn(parent, &theme);
        });
        app.world_mut().flush();
        view
    };
    for _ in 0..5 {
        app.update();
    }
    let state = app
        .world()
        .entity(view)
        .get::<ScrollViewState>()
        .expect("scroll state");
    assert!(
        (state.viewport_extent.x - PAGE_DP).abs() < 1.0,
        "viewport measures the sized parent, got {}",
        state.viewport_extent.x
    );
    assert!(
        (state.content_extent.x - 3.0 * PAGE_DP).abs() < 1.0,
        "content measures three pages, got {}",
        state.content_extent.x
    );
}
