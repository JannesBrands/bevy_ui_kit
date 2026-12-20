//! WP-21-2 carousel tests, split out of `carousel.rs` for the
//! 1,000-line limit: per-item content builders (C1), the
//! controller/`Md3CarouselIndexChanged` events (C2), and weighted
//! morphing extents (C3) against the Flutter reference values.

use super::carousel::{
    carousel_rendered_offset, carousel_row_indices, carousel_surface, carousel_surfaces,
};
use super::click_pointer;
use super::common::{
    children_of, close_enough, hit_data, keyboard_input, observe_carousel_index_changed, pointer,
    spawn_ui_frame, test_app, test_app_with_step,
};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Vec2;
use bevy::ui::{Node, Overflow, Val};
use bevy_ui_foundation::ScrollViewState;

use bevy_ui_material::components::containment::{
    Md3Carousel, Md3CarouselController, Md3CarouselItemIndex, Md3CarouselLayout, Md3CarouselState,
    animate_carousel_to_item, jump_carousel_to_item,
};

// ===========================================================================
// WP-21-2: item content, controller/index events, morphing extents (C1-C3)
// ===========================================================================

/// Marker the content-builder closure stamps on each item child.
#[derive(bevy::ecs::component::Component)]
struct CarouselItemContent(usize);

#[test]
fn carousel_item_builder_spawns_host_content_into_each_item() {
    // C1: Flutter's `children`/`itemBuilder` content source
    // (`carousel.dart:151,244-266,601-665`) — the builder closure
    // populates every item button, and content items clip to the
    // item shape (`itemClipBehavior`, `carousel.dart:354,618`).
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(3)
            .spawn_with_item_builder(parent, theme, |child, index| {
                child.spawn(CarouselItemContent(index));
            })
    });
    let items = children_of(&app, carousel);
    assert_eq!(items.len(), 3);
    for (slot, expected) in items.iter().copied().zip(0_usize..) {
        // WP-28-1/F38: content lives on the surface button inside
        // the slot (shape-clip occluders are its other children).
        let item = carousel_surface(&app, slot);
        let node = app.world().get::<Node>(item).expect("item node");
        assert_eq!(
            node.overflow,
            Overflow::clip(),
            "content items clip to the item shape"
        );
        let mut markers: Vec<usize> = children_of(&app, item)
            .into_iter()
            .filter_map(|child| {
                app.world()
                    .get::<CarouselItemContent>(child)
                    .map(|marker| marker.0)
            })
            .collect();
        assert_eq!(markers.len(), 1, "builder spawned one content child");
        assert_eq!(
            markers.pop(),
            Some(expected),
            "content built for its item index"
        );
    }
    // The placeholder path stays marker-free for parity with the
    // pre-WP-21-2 spawn.
    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(1)
            .spawn(parent, theme)
    });
    let plain_item = carousel_surface(&app, children_of(&app, plain)[0]);
    assert!(
        children_of(&app, plain_item)
            .iter()
            .all(|child| app.world().get::<CarouselItemContent>(*child).is_none()),
        "placeholder items carry no builder content"
    );
}

#[test]
fn carousel_lazy_respawns_rebuild_item_content() {
    // C1 lazy: the builder is retained in the spawn recipe and
    // re-run for items entering the ±2 window (Flutter lazy
    // `itemBuilder` re-invocation, `carousel.dart:244-324`).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .lazy(true)
            .active_index(5)
            .spawn_with_item_builder(parent, theme, |child, index| {
                child.spawn(CarouselItemContent(index));
            })
    });
    app.update();
    let content_index = |app: &App, slot: Entity| {
        // WP-28-1/F38: content lives on the surface inside the slot.
        let item = carousel_surface(app, slot);
        let markers: Vec<usize> = children_of(app, item)
            .into_iter()
            .filter_map(|child| app.world().get::<CarouselItemContent>(child).map(|m| m.0))
            .collect();
        assert_eq!(markers.len(), 1, "every materialized item carries content");
        markers[0]
    };
    for item in children_of(&app, carousel) {
        if let Some(index) = app.world().get::<Md3CarouselItemIndex>(item) {
            assert_eq!(content_index(&app, item), index.0);
        }
    }
    // Page to item 7: items 8 and 9 enter the window and must be
    // rebuilt with content by the lazy respawn.
    let item7 = children_of(&app, carousel)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Md3CarouselItemIndex>(*child)
                .is_some_and(|index| index.0 == 7)
        })
        .expect("window item 7");
    let item7_surface = carousel_surface(&app, item7);
    click_pointer(&mut app, item7_surface);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(carousel_row_indices(&app, carousel), vec![5, 6, 7, 8, 9]);
    for item in children_of(&app, carousel) {
        if let Some(index) = app.world().get::<Md3CarouselItemIndex>(item) {
            assert_eq!(
                content_index(&app, item),
                index.0,
                "respawned item {} rebuilt its content",
                index.0
            );
        }
    }
}

#[test]
fn carousel_index_changed_fires_on_drag_tap_and_keyboard() {
    // C2: Md3CarouselIndexChanged at every Flutter
    // onIndexChanged fire point (`carousel.dart:574-586,462-488`):
    // mid-drag leading crossing, tap paging, keyboard paging.
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .spawn(parent, theme)
    });
    app.update();
    let events = observe_carousel_index_changed(&mut app, carousel);
    assert!(
        events.lock().expect("event log").is_empty(),
        "no spawn event"
    );

    let item = children_of(&app, carousel)[0];
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-160.0, 0.0),
        delta: Vec2::new(-160.0, 0.0),
    });
    app.update();
    assert_eq!(
        *events.lock().expect("event log"),
        vec![1],
        "leading crossing fires mid-drag, before release"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-160.0, 0.0),
    });
    app.update();
    assert_eq!(
        *events.lock().expect("event log"),
        vec![1],
        "settle on the same item does not re-fire"
    );

    // Tap item 3: activation pages and reports the new index.
    let items = carousel_surfaces(&app, carousel);
    click_pointer(&mut app, items[3]);
    assert_eq!(*events.lock().expect("event log"), vec![1, 3], "tap fires");

    // Keyboard: focus item 3's surface, ArrowRight pages to 4 and reports it.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(items[3], FocusCause::Navigated);
    app.world_mut().trigger(FocusedInput::new(
        items[3],
        keyboard_input(KeyCode::ArrowRight, Key::ArrowRight),
        Entity::PLACEHOLDER,
    ));
    app.update();
    assert_eq!(
        *events.lock().expect("event log"),
        vec![1, 3, 4],
        "keyboard paging fires"
    );
}

#[test]
fn carousel_controller_animates_and_jumps_to_items() {
    // C2: CarouselController.animateToItem (300 ms Curves.ease
    // defaults, `carousel.dart:1958-1961`) drives the same paging
    // path as a tap; jumpToItem lands instantly. Both report the
    // new index through Md3CarouselIndexChanged.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .controller(Md3CarouselController::new(0))
            .spawn(parent, theme)
    });
    let controller = *app
        .world()
        .get::<Md3CarouselController>(carousel)
        .expect("controller component at spawn");
    assert_eq!(controller.initial_item, 0);
    let events = observe_carousel_index_changed(&mut app, carousel);

    {
        let mut commands = app.world_mut().commands();
        controller.animate_to_item(&mut commands, carousel, 2);
    }
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 2, "animateToItem pages to the item");
    assert_eq!(*events.lock().expect("event log"), vec![2]);
    assert_eq!(
        app.world()
            .get::<ScrollViewState>(carousel)
            .expect("carousel scroll view")
            .animation_target(),
        Some(Vec2::new(state.scroll_offset, 0.0)),
        "the flight animates to the item offset"
    );

    {
        let mut commands = app.world_mut().commands();
        controller.jump_to_item(&mut commands, carousel, 4);
    }
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 4, "jumpToItem pages instantly");
    assert_eq!(*events.lock().expect("event log"), vec![2, 4]);
    assert_eq!(
        carousel_rendered_offset(&app, carousel),
        state.scroll_offset,
        "a jump lands on the target without a flight"
    );

    // The free-function form reaches the same observer.
    {
        let mut commands = app.world_mut().commands();
        jump_carousel_to_item(&mut commands, carousel, 1);
    }
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .active_index,
        1
    );
    assert_eq!(*events.lock().expect("event log"), vec![2, 4, 1]);

    // Re-animating to the current item does not re-fire.
    {
        let mut commands = app.world_mut().commands();
        animate_carousel_to_item(&mut commands, carousel, 1);
    }
    app.update();
    assert_eq!(*events.lock().expect("event log"), vec![2, 4, 1]);
}

#[test]
fn carousel_controller_initial_item_occupies_the_max_slot_when_weighted() {
    // C2/C3: initialItem 5 with weights [1, 8, 1] over ten items —
    // item 5 expands to the maximum extent and the leading item
    // deducts the first max index (5 - 1 = 4), mirroring Flutter's
    // weighted initialItem test (`carousel.dart:588-599`): item 4
    // small in front, item 5 expanded, item 6 small behind. At the
    // nominal 360 dp viewport with the default 8 dp gap the unit
    // is 34.4 dp and the first-child step is 42.4 dp, so the spawn
    // scroll offset is 5 * 42.4 = 212 dp.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .gap(8.0)
            .flex_weights(&[1, 8, 1])
            .initial_item(5)
            .spawn(parent, theme)
    });
    let controller = app
        .world()
        .get::<Md3CarouselController>(carousel)
        .expect("controller component at spawn");
    assert_eq!(controller.initial_item, 5);
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(state.consume_max_weight, "Flutter weighted default");
    assert_eq!(
        state.active_index, 4,
        "leading = initialItem - firstMaxIndex"
    );
    assert!(
        close_enough(state.scroll_offset, 212.0, 1e-3),
        "spawn steps 5 first-child pitches, got {}",
        state.scroll_offset
    );
    let width_of = |index: usize| {
        let items = children_of(&app, carousel);
        let item = items
            .into_iter()
            .find(|child| {
                app.world()
                    .get::<Md3CarouselItemIndex>(*child)
                    .is_some_and(|entry| entry.0 == index)
            })
            .expect("spawned item");
        match app.world().get::<Node>(item).expect("item node").width {
            Val::Px(width) => width,
            other => panic!("weighted items carry absolute widths, got {other:?}"),
        }
    };
    assert!(close_enough(width_of(4), 34.4, 1e-3), "small leading item");
    assert!(
        close_enough(width_of(5), 275.2, 1e-3),
        "the initial item expands to the max weight (8 * 34.4)"
    );
    assert!(close_enough(width_of(6), 34.4, 1e-3), "small trailing item");
}

#[test]
fn carousel_weighted_extents_morph_while_scrolling() {
    // C3: no consumeMaxWeight, weights [1, 6, 1] over an 800 dp
    // viewport (gap 0), first item 30 % off-screen (30 dp of its
    // 100 dp extent): extents are 70 / 450 / 250 / 30 — Flutter's
    // documented morphing example (`carousel.dart:180-184`) plus
    // the entering item filling the remainder.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(4)
            .gap(0.0)
            .flex_weights(&[1, 6, 1])
            .consume_max_weight(false)
            .spawn(parent, theme)
    });
    app.world_mut()
        .get_mut::<bevy_ui_material::Md3ScrollViewport>(carousel)
        .expect("carousel viewport")
        .viewport_size = Vec2::new(800.0, 240.0);
    let mut state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(!state.consume_max_weight);
    state.scroll_offset = 30.0;
    app.world_mut().entity_mut(carousel).insert(state);
    app.update();
    app.update();

    let items = children_of(&app, carousel);
    let expected = [70.0, 450.0, 250.0, 30.0];
    for (item, expected_width) in items.iter().copied().zip(expected) {
        let node = app.world().get::<Node>(item).expect("item node");
        match node.width {
            Val::Px(width) => assert!(
                close_enough(width, expected_width, 1e-3),
                "morphed width {width} != expected {expected_width}"
            ),
            other => panic!("weighted items carry absolute widths, got {other:?}"),
        }
    }
}
