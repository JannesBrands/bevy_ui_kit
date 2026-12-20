//! Ink well tests, split from `input_and_gestures`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerOut, PointerOver, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{Node, Val};
use bevy_ui_foundation::input::GestureState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{InkWellInteraction, InkWellMarker, MIN_TOUCH_TARGET_DP};

use super::common::{gesture_test_app, test_app};
use super::{hit, pointer, pointer_at, press_at};

fn spawn_ink_well(app: &mut App) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = InkWell::new().spawn_into(&mut commands, None);
    app.world_mut().flush();
    entity
}

#[test]
fn ink_well_defaults_to_48_dp_minimum_touch_target() {
    let mut app = test_app();
    let ink_well = spawn_ink_well(&mut app);
    let node = app.world().entity(ink_well).get::<Node>().unwrap();
    assert_eq!(node.min_width, Val::Px(MIN_TOUCH_TARGET_DP));
    assert_eq!(node.min_height, Val::Px(MIN_TOUCH_TARGET_DP));
    assert!((MIN_TOUCH_TARGET_DP - 48.0).abs() < f32::EPSILON);
    assert!(app.world().entity(ink_well).contains::<InkWellMarker>());
    assert!(
        app.world()
            .entity(ink_well)
            .contains::<InkWellInteraction>()
    );

    // `shrink_wrap` opts out, matching MaterialTapTargetSize.shrinkWrap.
    let compact = {
        let mut commands = app.world_mut().commands();
        let entity = InkWell::new().shrink_wrap().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(compact).get::<Node>().unwrap();
    assert_eq!(node.min_width, Val::Auto);
    assert_eq!(node.min_height, Val::Auto);

    // An authored min size is preserved instead of being overwritten.
    let authored = {
        let mut commands = app.world_mut().commands();
        let entity = InkWell::new()
            .min_size_px(120.0, 64.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(authored).get::<Node>().unwrap();
    assert_eq!(node.min_width, Val::Px(120.0));
    assert_eq!(node.min_height, Val::Px(64.0));
}

#[test]
fn gesture_detector_does_not_force_a_touch_target() {
    let mut app = test_app();
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(detector).get::<Node>().unwrap();
    assert_eq!(node.min_width, Val::Auto);
    assert_eq!(node.min_height, Val::Auto);
    assert!(
        !app.world()
            .entity(detector)
            .contains::<InkWellInteraction>()
    );
}

#[test]
fn ink_well_tracks_hover_and_pressed_state() {
    let mut app = test_app();
    let ink_well = spawn_ink_well(&mut app);

    let interaction = |app: &App| {
        *app.world()
            .entity(ink_well)
            .get::<InkWellInteraction>()
            .unwrap()
    };
    assert_eq!(interaction(&app), InkWellInteraction::default());

    app.world_mut().trigger(PointerOver {
        entity: ink_well,
        pointer: pointer(),
        hit: hit(),
    });
    let hovered = interaction(&app);
    assert!(hovered.hovered && hovered.is_hovered() && !hovered.pressed);
    assert!((hovered.state_layer_opacity() - 0.08).abs() < f32::EPSILON);

    app.world_mut().trigger(PointerPress {
        entity: ink_well,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
    let pressed = interaction(&app);
    assert!(pressed.hovered && pressed.pressed && pressed.is_pressed());
    assert!((pressed.state_layer_opacity() - 0.12).abs() < f32::EPSILON);

    app.world_mut().trigger(PointerRelease {
        entity: ink_well,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
    });
    assert!(!interaction(&app).pressed);
    assert!(interaction(&app).hovered);

    app.world_mut().trigger(PointerOut {
        entity: ink_well,
        pointer: pointer(),
        hit: hit(),
    });
    assert_eq!(interaction(&app), InkWellInteraction::default());
}

#[test]
fn ink_well_ignores_secondary_button_presses() {
    let mut app = test_app();
    let ink_well = spawn_ink_well(&mut app);

    app.world_mut().trigger(PointerPress {
        entity: ink_well,
        pointer: pointer(),
        button: PointerButton::Secondary,
        hit: hit(),
        count: 1,
    });
    assert!(
        !app.world()
            .entity(ink_well)
            .get::<InkWellInteraction>()
            .unwrap()
            .pressed
    );
}

/// B10: InkWell pressed visuals must not stay lit through a scroll drag —
/// exceeding the slop clears `InkWellInteraction.pressed` immediately.
#[test]
fn inkwell_pressed_clears_when_drag_exceeds_slop() {
    let mut app = gesture_test_app();
    let ink_well = {
        let mut commands = app.world_mut().commands();
        let entity = InkWell::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    press_at(&mut app, ink_well, 0.0, 0.0);
    let interaction = app
        .world()
        .entity(ink_well)
        .get::<InkWellInteraction>()
        .unwrap();
    assert!(interaction.pressed && interaction.is_pressed());
    assert!((interaction.state_layer_opacity() - 0.12).abs() < f32::EPSILON);

    app.world_mut().trigger(PointerDrag {
        entity: ink_well,
        pointer: pointer_at(0.0, 40.0),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 40.0),
        delta: Vec2::new(0.0, 40.0),
    });
    app.update();
    let interaction = app
        .world()
        .entity(ink_well)
        .get::<InkWellInteraction>()
        .unwrap();
    assert!(!interaction.pressed, "ink pressed cleared past the slop");
    assert!(
        !app.world()
            .entity(ink_well)
            .get::<GestureState>()
            .unwrap()
            .pressed
    );
    assert!(
        interaction.state_layer_opacity() < 0.12,
        "state layer no longer reads pressed, got {}",
        interaction.state_layer_opacity()
    );
}
