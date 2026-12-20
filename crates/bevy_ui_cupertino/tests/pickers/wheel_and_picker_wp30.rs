//! Cupertino picker WP-30-2 acceptance tests, split from
//! `wheel_and_picker.rs` for the per-file LOC limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::{Node, Text};
use bevy::ui::Val;

use bevy_ui_cupertino::components::pickers::{
    CupertinoPicker, CupertinoWheelItemText, CupertinoWheelLayout, DEFAULT_ITEM_EXTENT,
    OVER_AND_UNDER_CENTER_OPACITY,
};
use bevy_ui_cupertino::foundations::theme::CupertinoBgColor;

use super::common::{children_of, pickers_test_app, wheel};
use super::{jump_wheel_to, spawn_picker};

fn wheel_column(app: &App, entity: Entity) -> Entity {
    app.world()
        .entity(entity)
        .get::<CupertinoWheelLayout>()
        .expect("wheel layout")
        .column
}

fn selection_overlay(app: &App, entity: Entity) -> Entity {
    children_of(app, entity)
        .into_iter()
        .find(|child| app.world().entity(*child).contains::<CupertinoBgColor>())
        .expect("selection overlay")
}

#[test]
fn overlay_magnification_and_builder_row_dimming() {
    // WP-30-2: the default selection overlay is `itemExtent * magnification`
    // even when the viewport magnifier is off (Flutter `picker.dart:326`).
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["A", "B", "C"])
            .magnification(2.0)
            .use_magnifier(false),
    );
    let overlay = selection_overlay(&app, picker);
    assert_eq!(
        app.world()
            .entity(overlay)
            .get::<Node>()
            .expect("overlay node")
            .height,
        Val::Px(2.0 * DEFAULT_ITEM_EXTENT),
        "overlay height follows magnification unconditionally"
    );

    // Builder rows paint their dimming through the slot's UiOpacity at
    // spawn (the first paint-cache pass must not skip it).
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().item_builder(3, |index, commands, parent| {
            commands
                .spawn((
                    Text::new(format!("row-{index}")),
                    Node::default(),
                    ChildOf(parent),
                ))
                .id()
        }),
    );
    let column = wheel_column(&app, picker);
    let slots = children_of(&app, column);
    let centre = slots
        .iter()
        .copied()
        .find(|slot| {
            app.world()
                .entity(*slot)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.logical_index == Some(0))
        })
        .expect("centred builder slot");
    let neighbour = slots
        .iter()
        .copied()
        .find(|slot| {
            app.world()
                .entity(*slot)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.logical_index == Some(1))
        })
        .expect("neighbour builder slot");
    assert_eq!(
        app.world()
            .entity(centre)
            .get::<bevy_ui_foundation::UiOpacity>()
            .map(|o| o.0),
        Some(1.0)
    );
    assert_eq!(
        app.world()
            .entity(neighbour)
            .get::<bevy_ui_foundation::UiOpacity>()
            .map(|o| o.0),
        Some(OVER_AND_UNDER_CENTER_OPACITY)
    );
}

#[test]
fn picker_accessibility_neighbours_and_cylindrical_tap_geometry() {
    use bevy_ui_foundation::SemanticsProperties;

    let mut app = pickers_test_app();
    let picker = spawn_picker(&mut app, &CupertinoPicker::new().items(["A", "B", "C"]));
    let props = |app: &App| {
        app.world()
            .entity(picker)
            .get::<SemanticsProperties>()
            .expect("semantics")
            .clone()
    };
    let initial = props(&app);
    assert_eq!(initial.increased_value.as_deref(), Some("B"));
    assert_eq!(initial.decreased_value, None);
    assert_eq!(initial.numeric_min, Some(0.0));
    jump_wheel_to(&mut app, picker, 1);
    app.update();
    app.update();
    let middle = props(&app);
    assert_eq!(middle.increased_value.as_deref(), Some("C"));
    assert_eq!(middle.decreased_value.as_deref(), Some("A"));

    // Looping wheels wrap the neighbour announcements.
    let looping_picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().items(["A", "B", "C"]).looping(true),
    );
    let looping = app
        .world()
        .entity(looping_picker)
        .get::<SemanticsProperties>()
        .expect("looping semantics");
    assert_eq!(looping.decreased_value.as_deref(), Some("C"));

    // Cylindrical tap geometry round-trips a projected row centre.
    let state = wheel(&app, picker);
    for index in 0..3 {
        let y = state.item_center_y(index);
        let tapped = state.tap_index_for_local_y(y);
        assert_eq!(tapped, i64::try_from(index).unwrap(), "row {index} at {y}");
    }
}
