//! #380: uncontested scroll drags follow the finger from the first
//! pixel; contested drags keep the slop.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::events::{PointerClick, PointerRelease};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;

use super::common::{scroll_test_app, tick};
use super::{
    command_drag_end, command_drag_end_with, command_drag_start, command_drag_start_with,
    command_trigger_drag, command_trigger_drag_with, command_trigger_press, drag_hit, drag_pointer,
    spawn_vertical_view, touch_pointer_at, tracker,
};

// --- #380: uncontested drags follow the finger from the first pixel ---

#[test]
fn uncontested_touch_drag_applies_full_travel_in_one_move() {
    // Nothing on the hit path competes (plain root): Flutter's lone
    // drag recognizer wins the arena at touch down, so a single
    // 80 px move applies 80 px — no slop is discarded.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let pointer = touch_pointer_at(21, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, root, pointer.clone());
    command_drag_start_with(&mut app, root, pointer.clone());
    command_trigger_drag_with(
        &mut app,
        root,
        pointer.clone(),
        Vec2::new(0.0, -80.0),
        Vec2::new(0.0, -80.0),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset.y, 80.0, "full 80 px travel applied at once");
    command_drag_end_with(&mut app, root, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn uncontested_touch_drag_applies_full_travel_incrementally() {
    // Ten 8 px moves apply the same full 80 px when uncontested.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let pointer = touch_pointer_at(22, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, root, pointer.clone());
    command_drag_start_with(&mut app, root, pointer.clone());
    for step in 1..=10 {
        tick(&mut app, 0.01);
        command_trigger_drag_with(
            &mut app,
            root,
            pointer.clone(),
            Vec2::new(0.0, -8.0 * step as f32),
            Vec2::new(0.0, -8.0),
        );
        app.update();
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset.y, 80.0, "incremental travel applies in full");
    command_drag_end_with(&mut app, root, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn uncontested_mouse_drag_applies_full_travel() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    command_trigger_press(&mut app, root, drag_pointer());
    command_drag_start(&mut app, root);
    command_trigger_drag(&mut app, root, Vec2::new(0.0, -80.0), Vec2::new(0.0, -80.0));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset.y, 80.0, "mouse travel applies in full");
    command_drag_end(&mut app, root, Vec2::new(0.0, -80.0));
}

#[test]
fn click_observer_child_contests_and_tap_still_taps() {
    // A bare host node with a PointerClick observer competes (#380
    // detection D): the drag keeps today's slop behaviour, and an
    // 8 px movement still counts as a tap without scrolling.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let clicks = Arc::new(Mutex::new(0_u32));
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        let counter = Arc::clone(&clicks);
        app.world_mut()
            .entity_mut(child)
            .observe(move |_: On<PointerClick>| *counter.lock().unwrap() += 1);
        app.world_mut().flush();
        child
    };
    let pointer = touch_pointer_at(23, Vec2::new(100.0, 100.0));

    // Small movement: no scroll, tap fires on release/click.
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    command_trigger_drag_with(
        &mut app,
        child,
        pointer.clone(),
        Vec2::new(0.0, -8.0),
        Vec2::new(0.0, -8.0),
    );
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        0.0,
        "8 px on contested content does not scroll"
    );
    command_drag_end_with(&mut app, child, pointer.clone(), Vec2::new(0.0, -8.0));
    app.world_mut().trigger(PointerClick {
        entity: child,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: drag_hit(),
        duration: Duration::from_millis(50),
        count: 1,
    });
    app.update();
    assert_eq!(*clicks.lock().unwrap(), 1, "small-move tap still taps");

    // Large travel in steps: contested pending discarded at acceptance (#384).
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    for step in 1..=10 {
        command_trigger_drag_with(
            &mut app,
            child,
            pointer.clone(),
            Vec2::new(0.0, -8.0 * step as f32),
            Vec2::new(0.0, -8.0),
        );
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        56.0,
        "contested drag discards pending travel at acceptance (#384: ten 8 px moves apply 56)"
    );
    command_drag_end_with(&mut app, child, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn hover_only_observer_does_not_contest() {
    // An observer that only watches PointerOver must not make the
    // drag contested: the travel still applies in full.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let overs = Arc::new(Mutex::new(0_u32));
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        let counter = Arc::clone(&overs);
        app.world_mut().entity_mut(child).observe(
            move |_: On<bevy::picking::events::PointerOver>| *counter.lock().unwrap() += 1,
        );
        app.world_mut().flush();
        child
    };
    let _ = overs;
    let pointer = touch_pointer_at(24, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    command_trigger_drag_with(
        &mut app,
        child,
        pointer.clone(),
        Vec2::new(0.0, -80.0),
        Vec2::new(0.0, -80.0),
    );
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        80.0,
        "hover-only observer does not contest the drag"
    );
    command_drag_end_with(&mut app, child, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn button_component_child_contests() {
    // A bevy_ui_widgets Button component (global-observer widget)
    // contests even without any entity observer of its own.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(child)
            .insert(bevy::ui_widgets::Button);
        app.world_mut().flush();
        child
    };
    let pointer = touch_pointer_at(25, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    for step in 1..=10 {
        command_trigger_drag_with(
            &mut app,
            child,
            pointer.clone(),
            Vec2::new(0.0, -8.0 * step as f32),
            Vec2::new(0.0, -8.0),
        );
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        56.0,
        "Button component contests the drag (pending discarded at acceptance, #384)"
    );
    command_drag_end_with(&mut app, child, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn touch_without_movement_stops_fling_without_dragging() {
    // A press with no movement freezes the fling at press time and
    // never becomes a scroll drag (#380 tests list).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .scroll_velocity = Vec2::new(0.0, 1_000.0);
    let pointer = touch_pointer_at(26, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, root, pointer.clone());
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.scroll_velocity, Vec2::ZERO, "press froze the fling");
    assert!(tracker(&app, root).is_holding());
    assert!(!tracker(&app, root).is_scrolling());
    app.world_mut().trigger(PointerRelease {
        entity: root,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset, Vec2::ZERO, "no movement, no scroll");
    assert_eq!(state.scroll_velocity, Vec2::ZERO, "release seeds no fling");
}

#[test]
fn second_pointer_does_not_take_over_uncontested_drag() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let first = touch_pointer_at(27, Vec2::new(100.0, 100.0));
    let second = touch_pointer_at(28, Vec2::new(200.0, 100.0));
    command_trigger_press(&mut app, root, first.clone());
    command_drag_start_with(&mut app, root, first.clone());
    command_trigger_drag_with(
        &mut app,
        root,
        first.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        10.0
    );
    command_trigger_press(&mut app, root, second.clone());
    command_drag_start_with(&mut app, root, second.clone());
    command_trigger_drag_with(
        &mut app,
        root,
        second,
        Vec2::new(0.0, -50.0),
        Vec2::new(0.0, -50.0),
    );
    app.update();
    let held = tracker(&app, root);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        10.0,
        "second pointer did not move the view"
    );
    assert!(held.is_active(), "first drag still owns the view");
    assert_eq!(held.pointer_id(), PointerId::Touch(27));
    command_drag_end_with(&mut app, root, first, Vec2::new(0.0, -10.0));
}

#[test]
fn legacy_button_child_contests() {
    // A legacy `bevy::ui::widget::Button` carries
    // `DeprecatedInteraction` (its required component) and listens
    // through systems, not entity observers — the component scan
    // must still contest the drag. The `DeprecatedButton` alias
    // target is private in bevy_ui 0.20.1, so this inserts the
    // required marker set a legacy button carries instead.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        app.world_mut().entity_mut(child).insert((
            bevy::ui::DeprecatedInteraction::Hovered,
            bevy::ui::FocusPolicy::Block,
        ));
        app.world_mut().flush();
        child
    };
    let pointer = touch_pointer_at(31, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    for step in 1..=10 {
        command_trigger_drag_with(
            &mut app,
            child,
            pointer.clone(),
            Vec2::new(0.0, -8.0 * step as f32),
            Vec2::new(0.0, -8.0),
        );
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        56.0,
        "legacy button contests the drag (pending discarded at acceptance, #384)"
    );
    command_drag_end_with(&mut app, child, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn bare_interaction_child_contests() {
    // A bare node carrying only `DeprecatedInteraction` (the type
    // behind the deprecated `bevy::ui::Interaction` alias) contests:
    // legacy systems keying on `Changed<Interaction>` are invisible
    // to the observer-descriptor scan.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(child)
            .insert(bevy::ui::DeprecatedInteraction::Hovered);
        app.world_mut().flush();
        child
    };
    let pointer = touch_pointer_at(32, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    for step in 1..=10 {
        command_trigger_drag_with(
            &mut app,
            child,
            pointer.clone(),
            Vec2::new(0.0, -8.0 * step as f32),
            Vec2::new(0.0, -8.0),
        );
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        56.0,
        "bare DeprecatedInteraction contests the drag (pending discarded at acceptance, #384)"
    );
    command_drag_end_with(&mut app, child, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn picking_presence_child_does_not_contest() {
    // `PickingInteraction`/`Hovered` are picking presence states,
    // not listeners: a plain node carrying only those stays
    // uncontested and the travel applies in full.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        app.world_mut().entity_mut(child).insert((
            bevy::picking::hover::PickingInteraction::Hovered,
            bevy::picking::hover::Hovered(true),
        ));
        app.world_mut().flush();
        child
    };
    let pointer = touch_pointer_at(33, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    command_trigger_drag_with(
        &mut app,
        child,
        pointer.clone(),
        Vec2::new(0.0, -80.0),
        Vec2::new(0.0, -80.0),
    );
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        80.0,
        "picking presence alone does not contest the drag"
    );
    command_drag_end_with(&mut app, child, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn always_keep_slop_restores_slop_over_plain_content() {
    // `ScrollConfig::always_keep_slop` opts out of the uncontested
    // fast path: plain content discards the slop again (62), where
    // the same drag without the flag applies in full (80, covered by
    // `uncontested_touch_drag_applies_full_travel_in_one_move`).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    app.world_mut()
        .entity_mut(root)
        .get_mut::<bevy_ui_foundation::ScrollConfig>()
        .expect("scroll config")
        .always_keep_slop = true;
    let pointer = touch_pointer_at(34, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, root, pointer.clone());
    command_drag_start_with(&mut app, root, pointer.clone());
    for step in 1..=10 {
        command_trigger_drag_with(
            &mut app,
            root,
            pointer.clone(),
            Vec2::new(0.0, -8.0 * step as f32),
            Vec2::new(0.0, -8.0),
        );
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        56.0,
        "always_keep_slop drops pending travel at acceptance over plain content (#384)"
    );
    command_drag_end_with(&mut app, root, pointer, Vec2::new(0.0, -80.0));
}

#[test]
fn contested_touch_4x20_discards_first_sample_and_applies_rest() {
    // Flutter measured (#384): four 20 px touch moves over tappable
    // content apply 60 px — the first sample crosses the slop and
    // its pending travel is discarded at acceptance.
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let child = {
        let mut commands = app.world_mut().commands();
        let child = Container::new().spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(child)
            .observe(|_: On<PointerClick>| {});
        app.world_mut().flush();
        child
    };
    let pointer = touch_pointer_at(35, Vec2::new(100.0, 100.0));
    command_trigger_press(&mut app, child, pointer.clone());
    command_drag_start_with(&mut app, child, pointer.clone());
    for step in 1..=4 {
        command_trigger_drag_with(
            &mut app,
            child,
            pointer.clone(),
            Vec2::new(0.0, -20.0 * step as f32),
            Vec2::new(0.0, -20.0),
        );
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y,
        60.0,
        "first 20 px sample discarded at acceptance, remaining 60 applied"
    );
    command_drag_end_with(&mut app, child, pointer, Vec2::new(0.0, -80.0));
}
