//! WP-28-1/F-39: geometric directional navigation reaches every
//! `TabIndex >= 0` Cupertino family (checkbox, switch, radio, slider,
//! sliding segmented control, text field, and button) through the
//! foundation feed's generated edges.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::App;
use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{CompassOctant, Vec2};
use bevy::prelude::MinimalPlugins;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};

use bevy_ui_cupertino::{
    CupertinoButton, CupertinoCheckbox, CupertinoPlugin, CupertinoRadio, CupertinoSlider,
    CupertinoSlidingSegmentedControl, CupertinoSwitch, CupertinoTextField,
};

use super::common::{descendants, spawn_widget};

fn directional_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.init_resource::<ButtonInput<KeyCode>>();
    app
}

fn fake_geometry(app: &mut App, entity: Entity, center: Vec2, size: Vec2) {
    app.world_mut().entity_mut(entity).insert((
        ComputedUiTargetCamera::default(),
        ComputedNode {
            size,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(center),
        InheritedVisibility::VISIBLE,
    ));
}

fn find_tab_stop(app: &App, root: Entity) -> Entity {
    if app
        .world()
        .get::<TabIndex>(root)
        .is_some_and(|index| index.0 >= 0)
    {
        return root;
    }
    descendants(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<TabIndex>(*entity)
                .is_some_and(|index| index.0 >= 0)
        })
        .expect("tab stop in the widget subtree")
}

fn press_right(app: &mut App) {
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::ArrowRight);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}

fn assert_arrow_reaches(app: &mut App, root: Entity, label: &str) {
    let target = find_tab_stop(app, root);
    fake_geometry(app, target, Vec2::new(200.0, 40.0), Vec2::new(48.0, 48.0));
    let origin = app
        .world_mut()
        .spawn((
            TabIndex(0),
            ComputedUiTargetCamera::default(),
            ComputedNode {
                size: Vec2::new(48.0, 48.0),
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(40.0, 40.0)),
            InheritedVisibility::VISIBLE,
        ))
        .id();
    app.update();
    app.update();

    let map = app.world().resource::<DirectionalNavigationMap>();
    assert_eq!(
        map.get_neighbor(origin, CompassOctant::East),
        NavNeighbor::Set(target),
        "{label}: feed generates the East edge to the Cupertino TabIndex stop"
    );
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(origin, FocusCause::Navigated);
    app.update();
    press_right(app);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(target),
        "{label}: one ArrowRight reaches the Cupertino family stop"
    );
}

#[test]
fn arrow_navigation_reaches_cupertino_toggles_and_slider() {
    let mut app = directional_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, checkbox, "CupertinoCheckbox");

    let mut app = directional_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, switch, "CupertinoSwitch");

    let mut app = directional_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(0)
            .selected(true)
            .spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, radio, "CupertinoRadio");

    let mut app = directional_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.5).spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, slider, "CupertinoSlider");
}

#[test]
fn arrow_navigation_reaches_cupertino_segmented_text_field_and_button() {
    let mut app = directional_app();
    let segmented = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(0, "A"), (1, "B")], Some(0))
            .spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, segmented, "CupertinoSlidingSegmentedControl");

    let mut app = directional_app();
    let field = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, field, "CupertinoTextField");

    let mut app = directional_app();
    let button = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoButton::filled("Save").spawn(commands, parent, theme)
    });
    assert_arrow_reaches(&mut app, button, "CupertinoButton");
}
