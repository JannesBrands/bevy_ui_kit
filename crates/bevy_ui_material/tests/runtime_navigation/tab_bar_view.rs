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
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::Node;
use bevy::ui::{FlexDirection, ScrollPosition, Val};
use bevy_ui_foundation::{
    AxisDirection, PageSnap, ScrollAxis, ScrollConfig, ScrollPhysics, ScrollViewState,
};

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

/// The pager's single inner content row (#374).
fn content_row(app: &App, view: Entity) -> Entity {
    let children = children_of(app, view);
    assert_eq!(children.len(), 1, "one inner content row under the root");
    children[0]
}

fn painted_position(app: &App, view: Entity) -> f32 {
    app.world()
        .entity(view)
        .get::<ScrollPosition>()
        .expect("scroll position")
        .x
}

fn content_flex(app: &App, view: Entity) -> FlexDirection {
    app.world()
        .entity(content_row(app, view))
        .get::<Node>()
        .expect("content node")
        .flex_direction
}

/// Sets the theme direction the way a runtime locale flip would.
fn set_rtl(app: &mut App, rtl: bool) {
    app.world_mut().resource_mut::<Md3Theme>().direction = if rtl {
        bevy_ui_material::foundations::theme::LayoutDirection::Rtl
    } else {
        bevy_ui_material::foundations::theme::LayoutDirection::Ltr
    };
}

/// [`spawn_linked`] in an RTL theme (#374).
fn spawn_linked_rtl(
    app: &mut App,
    labels: &[&str],
    selected_index: usize,
    page_count: usize,
) -> (Entity, Entity, Vec<Entity>) {
    set_rtl(app, true);
    spawn_linked(app, labels, selected_index, page_count)
}

fn pointer() -> Pointer {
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
}

fn press_pager(app: &mut App, view: Entity) {
    app.world_mut().trigger(PointerPress {
        entity: view,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
    });
    tick(app, Duration::from_millis(16));
    app.world_mut().trigger(PointerDragStart {
        entity: view,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    tick(app, Duration::from_millis(16));
}

fn drag_move(app: &mut App, view: Entity, distance_x: f32, delta_x: f32) {
    app.world_mut().trigger(PointerDrag {
        entity: view,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
        delta: Vec2::new(delta_x, 0.0),
    });
    tick(app, Duration::from_millis(16));
}

fn release_pager(app: &mut App, view: Entity, distance_x: f32) {
    app.world_mut().trigger(PointerDragEnd {
        entity: view,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
    });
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

    // Slots sit under one inner content row (the physical scroll
    // window is the root; the row reverses in RTL, #374), in
    // logical child order, each a third of the row's 300% width so
    // it still measures one full viewport.
    let content = content_row(&app, view);
    let content_node = app
        .world()
        .entity(content)
        .get::<Node>()
        .expect("content node");
    assert_eq!(content_node.flex_direction, FlexDirection::Row);
    assert_eq!(content_node.width, Val::Percent(300.0));
    let slots = children_of(&app, content);
    assert_eq!(slots.len(), 3, "one slot per page");
    for (index, slot) in slots.iter().enumerate() {
        let marker = app
            .world()
            .entity(*slot)
            .get::<Md3TabBarViewPage>()
            .expect("page slot marker");
        assert_eq!(marker.index, index);
        let node = app.world().entity(*slot).get::<Node>().expect("slot node");
        match node.width {
            Val::Percent(pct) => {
                assert!(
                    (pct - 100.0 / 3.0).abs() < 0.01,
                    "full-breadth slot, got {pct}"
                );
            }
            other => panic!("full-breadth slot, got {other:?}"),
        }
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
    let slot = children_of(&app, content_row(&app, explicit))[0];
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
    let slot = children_of(&app, content_row(&app, fractioned))[0];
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

#[test]
fn rtl_spawn_mirrors_row_and_axis_and_keeps_logical_child_order() {
    // Flutter: `PageView` takes `AxisDirection.left` in RTL
    // (`widgets/page_view.dart:995-1001` via
    // `textDirectionToAxisDirection`, `painting/basic_types.dart:295`);
    // page 0 anchors at the right edge. Child order (and with it
    // Tab/a11y order and every tab's `TabIndex(0)`, #372) stays
    // logical under the reversed row.
    let mut app = test_app_with_keyboard();
    let (tabs, view, pages) = spawn_linked_rtl(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);

    assert_eq!(content_flex(&app, view), FlexDirection::RowReverse);
    let scroll = app
        .world()
        .entity(view)
        .get::<ScrollViewState>()
        .expect("scroll state");
    assert_eq!(scroll.axis_direction, AxisDirection::Left);
    let config = app
        .world()
        .entity(view)
        .get::<ScrollConfig>()
        .expect("scroll config");
    assert_eq!(config.axis_direction, Some(AxisDirection::Left));

    let slots = children_of(&app, content_row(&app, view));
    assert_eq!(slots.len(), 3);
    for (index, slot) in slots.iter().enumerate() {
        let marker = app
            .world()
            .entity(*slot)
            .get::<Md3TabBarViewPage>()
            .expect("page slot marker");
        assert_eq!(marker.index, index, "slots stay in logical order");
        assert_eq!(
            children_of(&app, *slot),
            vec![pages[index]],
            "page {index} stays under its logical slot"
        );
    }
    for (item, _index) in tab_items(&mut app) {
        assert_eq!(
            app.world().entity(item).get::<TabIndex>().copied(),
            Some(TabIndex(0)),
            "tab order markers stay 0 in RTL"
        );
    }
    let _ = tabs;

    // Page 0 at rest: logical offset 0 paints at the far (right)
    // end of the physical scroll range.
    tick(&mut app, Duration::from_millis(16));
    tick(&mut app, Duration::from_millis(16));
    assert!((pager_offset(&app, view)).abs() < 0.01);
    assert!(
        (painted_position(&app, view) - 2.0 * PAGE_DP).abs() < 0.01,
        "page 0 paints at physical max in RTL, got {}",
        painted_position(&app, view)
    );
}

#[test]
fn rtl_initial_offset_jumps_to_the_linked_selection_mirrored() {
    // Flutter seeds `PageController(initialPage:)` regardless of
    // direction (`tabs.dart:2333`); the page is logical, so page 2
    // is logical offset 600 painting at physical 0 in RTL.
    let mut app = test_app_with_keyboard();
    let (_tabs, view, _pages) = spawn_linked_rtl(&mut app, &["One", "Two", "Three"], 2, 3);
    pin_extents(&mut app, view, 3);
    tick(&mut app, Duration::from_millis(16));
    tick(&mut app, Duration::from_millis(16));
    assert!(
        (pager_offset(&app, view) - 2.0 * PAGE_DP).abs() < 0.01,
        "logical offset on page 2, got {}",
        pager_offset(&app, view)
    );
    assert!(
        painted_position(&app, view).abs() < 0.01,
        "page 2 paints at physical 0 in RTL, got {}",
        painted_position(&app, view)
    );
}

#[test]
fn rtl_swipe_right_advances_and_swipe_left_returns() {
    // Flutter RTL: the next page lies to the left, so a rightward
    // swipe advances (`AxisDirection.left` drag translation,
    // `widgets/scroll_position_with_single_context.dart:129-132`),
    // the fractional page grows mid-drag, settle selects, and a
    // leftward swipe goes back.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked_rtl(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();

    press_pager(&mut app, view);
    drag_move(&mut app, view, 85.0, 85.0);
    drag_move(&mut app, view, 170.0, 85.0);
    let during = tabs_state(&app, tabs);
    let fractional = during.fractional_value.expect("fractional mid-swipe");
    assert!(
        fractional > 0.3 && fractional < 0.9,
        "rightward drag reads as advancing fractional, got {fractional}"
    );
    assert_eq!(during.selected_index, 0);
    release_pager(&mut app, view, 170.0);

    let settled = tick_until(&mut app, 40, |app| {
        tabs_state(app, tabs).selected_index == 1
    });
    assert!(settled, "selection followed the RTL swipe settle");
    assert!((pager_offset(&app, view) - PAGE_DP).abs() < 0.01);
    assert!(
        (painted_position(&app, view) - PAGE_DP).abs() < 0.01,
        "page 1 paints mid-range either way, got {}",
        painted_position(&app, view)
    );
    assert_eq!(tabs_state(&app, tabs).fractional_value, None);

    // Back leftwards to page 0, painting at the physical far end.
    press_pager(&mut app, view);
    drag_move(&mut app, view, -85.0, -85.0);
    drag_move(&mut app, view, -170.0, -85.0);
    release_pager(&mut app, view, -170.0);
    let settled = tick_until(&mut app, 40, |app| {
        tabs_state(app, tabs).selected_index == 0
    });
    assert!(settled, "selection followed the return swipe");
    assert!(pager_offset(&app, view).abs() < 0.01);
    assert!(
        (painted_position(&app, view) - 2.0 * PAGE_DP).abs() < 0.01,
        "page 0 paints at physical max again, got {}",
        painted_position(&app, view)
    );
}

#[test]
fn rtl_short_swipe_snaps_back_below_the_half_page_threshold() {
    // `PageScrollPhysics` (`tabs.dart:2530`): a stationary release
    // before the half-page point springs back to the current page
    // in either direction.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked_rtl(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();

    press_pager(&mut app, view);
    drag_move(&mut app, view, 50.0, 50.0);
    // Hold still so the release velocity reads as stationary.
    tick(&mut app, Duration::from_millis(100));
    tick(&mut app, Duration::from_millis(100));
    release_pager(&mut app, view, 50.0);

    let settled = tick_until(&mut app, 40, |app| {
        pager_offset(app, view).abs() < 0.01 && tabs_state(app, tabs).fractional_value.is_none()
    });
    assert!(settled, "short swipe snapped back to page 0");
    assert_eq!(tabs_state(&app, tabs).selected_index, 0);
    assert!(
        (painted_position(&app, view) - 2.0 * PAGE_DP).abs() < 0.01,
        "back on page 0 at the physical far end, got {}",
        painted_position(&app, view)
    );
}

#[test]
fn rtl_tap_on_a_distant_tab_warps_the_pager_mirrored() {
    // Flutter: a non-adjacent warp animates the `PageController`
    // through the adjacent page (`tabs.dart:2514-2549`); in RTL the
    // travel paints right-to-left while the logical page and the
    // warp guard behave exactly as in LTR.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked_rtl(&mut app, &["One", "Two", "Three"], 0, 3);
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
    assert_eq!(tabs_state(&app, tabs).selected_index, 2);
    assert_eq!(tabs_state(&app, tabs).fractional_value, None);
    tick(&mut app, Duration::from_millis(16));
    assert!(
        painted_position(&app, view).abs() < 0.01,
        "page 2 paints at physical 0 in RTL, got {}",
        painted_position(&app, view)
    );
}

#[test]
fn runtime_direction_flip_keeps_the_settled_page() {
    // A theme direction change re-anchors the same logical page at
    // the mirrored physical window; selection and logical offset
    // do not move (#374).
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 0, 3);
    pin_extents(&mut app, view, 3);
    app.update();
    let items = tab_items(&mut app);
    select_tab(&mut app, tabs, items[2].0);
    let settled = tick_until(&mut app, 15, |app| {
        (pager_offset(app, view) - 2.0 * PAGE_DP).abs() < 0.01
    });
    assert!(settled, "settled on page 2 in LTR");

    set_rtl(&mut app, true);
    tick(&mut app, Duration::from_millis(16));
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(content_flex(&app, view), FlexDirection::RowReverse);
    assert_eq!(
        app.world()
            .entity(view)
            .get::<ScrollViewState>()
            .expect("scroll state")
            .axis_direction,
        AxisDirection::Left
    );
    assert!((pager_offset(&app, view) - 2.0 * PAGE_DP).abs() < 0.01);
    assert!(
        painted_position(&app, view).abs() < 0.01,
        "same page repaints at physical 0 after the flip, got {}",
        painted_position(&app, view)
    );
    assert_eq!(tabs_state(&app, tabs).selected_index, 2);
    assert_eq!(tabs_state(&app, tabs).fractional_value, None);

    set_rtl(&mut app, false);
    tick(&mut app, Duration::from_millis(16));
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(content_flex(&app, view), FlexDirection::Row);
    assert!(
        (painted_position(&app, view) - 2.0 * PAGE_DP).abs() < 0.01,
        "flipping back restores the LTR paint, got {}",
        painted_position(&app, view)
    );
    assert_eq!(tabs_state(&app, tabs).selected_index, 2);
}

#[test]
fn runtime_direction_flip_mid_swipe_keeps_the_fractional_page() {
    // Mid-drag the logical offset/fractional page must not jump to
    // the mirrored page when the direction flips (#374): the drag
    // tracker, snap, and warp all speak pixels space.
    let mut app = test_app_with_keyboard();
    let (tabs, view, _pages) = spawn_linked(&mut app, &["One", "Two", "Three"], 1, 3);
    pin_extents(&mut app, view, 3);
    app.update();
    assert!((pager_offset(&app, view) - PAGE_DP).abs() < 0.01);

    press_pager(&mut app, view);
    drag_move(&mut app, view, 40.0, 40.0);
    drag_move(&mut app, view, 85.0, 45.0);
    let before = tabs_state(&app, tabs)
        .fractional_value
        .expect("fractional mid-drag");
    let offset_before = pager_offset(&app, view);
    assert!(
        before > 0.6 && before < 0.85,
        "dragging back from page 1 reads ~0.72, got {before} (offset {offset_before})"
    );

    set_rtl(&mut app, true);
    tick(&mut app, Duration::from_millis(16));
    let after = tabs_state(&app, tabs)
        .fractional_value
        .expect("fractional after flip");
    assert!(
        (after - before).abs() < 0.05,
        "flip keeps the fractional page: {before} -> {after}"
    );
    assert!(
        (pager_offset(&app, view) - offset_before).abs() < 1.0,
        "flip keeps the logical offset: {offset_before} -> {}",
        pager_offset(&app, view)
    );
    assert_eq!(tabs_state(&app, tabs).selected_index, 1);
    assert_eq!(content_flex(&app, view), FlexDirection::RowReverse);

    // The finger keeps travelling right after the flip (content
    // follows the finger physically in both directions), which in
    // RTL logical space advances back toward page 1.
    drag_move(&mut app, view, 130.0, 45.0);
    release_pager(&mut app, view, 130.0);
    let settled = tick_until(&mut app, 40, |app| {
        (pager_offset(app, view) - PAGE_DP).abs() < 0.01
            && tabs_state(app, tabs).fractional_value.is_none()
    });
    assert!(settled, "settled back on page 1 after the mid-swipe flip");
    assert_eq!(tabs_state(&app, tabs).selected_index, 1);
}

#[test]
fn settled_pager_and_tabs_are_change_free_in_ltr_and_rtl() {
    // Idle cost: at rest over several frames neither the pager
    // state nor the painted components (root/content/slot nodes,
    // backend scroll position, foundation state) may be marked
    // changed, in either direction.
    fn last_changed<T: bevy::ecs::component::Component>(app: &App, entity: Entity) -> u32 {
        app.world()
            .entity(entity)
            .get_change_ticks::<T>()
            .expect("change ticks")
            .changed
            .get()
    }
    for rtl in [false, true] {
        let mut app = test_app_with_keyboard();
        let (tabs, view, _pages) = if rtl {
            spawn_linked_rtl(&mut app, &["One", "Two", "Three"], 1, 3)
        } else {
            spawn_linked(&mut app, &["One", "Two", "Three"], 1, 3)
        };
        pin_extents(&mut app, view, 3);
        tick(&mut app, Duration::from_millis(16));
        tick(&mut app, Duration::from_millis(16));
        let content = content_row(&app, view);
        let slot = children_of(&app, content)[0];
        let before = (
            last_changed::<Md3TabBarViewState>(&app, view),
            last_changed::<Md3TabsState>(&app, tabs),
            last_changed::<ScrollViewState>(&app, view),
            last_changed::<ScrollPosition>(&app, view),
            last_changed::<Node>(&app, view),
            last_changed::<Node>(&app, content),
            last_changed::<Node>(&app, slot),
        );
        for _ in 0..5 {
            tick(&mut app, Duration::from_millis(16));
        }
        let after = (
            last_changed::<Md3TabBarViewState>(&app, view),
            last_changed::<Md3TabsState>(&app, tabs),
            last_changed::<ScrollViewState>(&app, view),
            last_changed::<ScrollPosition>(&app, view),
            last_changed::<Node>(&app, view),
            last_changed::<Node>(&app, content),
            last_changed::<Node>(&app, slot),
        );
        assert_eq!(before, after, "settled pager changed at rest (rtl={rtl})");
    }
}
