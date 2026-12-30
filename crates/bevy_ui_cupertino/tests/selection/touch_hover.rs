//! Real-touch hover residue for the Cupertino switch (#349): a touch
//! tap must never leave hover state, while a later mouse move hovers
//! normally. Input travels the genuine picking path.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use super::common::{checkbox_state, spawn_widget, test_app_with_ui};
use super::helpers::switch_state;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::math::Vec2;
use bevy::window::WindowEvent;

use bevy_ui_cupertino::components::selection::{CupertinoCheckbox, CupertinoSwitch};

fn centre_of(app: &App, entity: Entity) -> Vec2 {
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    let world = app.world();
    let computed = world.get::<ComputedNode>(entity).expect("laid out");
    let inv = computed.inverse_scale_factor();
    world
        .get::<UiGlobalTransform>(entity)
        .expect("global transform")
        .to_scale_angle_translation()
        .2
        * inv
}

#[test]
fn touch_tap_leaves_no_hover_on_cupertino_switch() {
    use bevy::picking::pointer::PointerId;

    let mut app = test_app_with_ui();
    app.add_message::<WindowEvent>();
    app.add_message::<bevy::window::CursorMoved>();
    app.add_message::<TouchInput>();
    app.add_plugins(bevy::picking::input::PointerInputPlugin);
    app.world_mut().spawn(PointerId::Mouse);
    let window = app
        .world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow))
        .id();
    app.world_mut().spawn((
        bevy::camera::Camera::default(),
        bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary),
        bevy::prelude::UiPickingCamera,
    ));
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    let mut centre = centre_of(&app, switch);
    for _ in 0..30 {
        app.update();
        let next = centre_of(&app, switch);
        if next == centre {
            break;
        }
        centre = next;
    }

    let touch = |app: &mut App, phase: TouchPhase, position: Vec2| {
        let input = TouchInput {
            phase,
            position,
            window,
            force: None,
            id: 7,
        };
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
            .write(WindowEvent::TouchInput(input));
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<TouchInput>>()
            .write(input);
    };

    touch(&mut app, TouchPhase::Started, centre);
    app.update();
    app.update();
    assert!(
        !switch_state(&app, switch).hovered,
        "a touch press never hovers the Cupertino switch"
    );

    touch(&mut app, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        !switch_state(&app, switch).hovered,
        "no hover survives the touch release"
    );

    // A mouse move onto the same switch afterwards hovers normally.
    let moved = bevy::window::CursorMoved {
        window,
        position: centre,
        delta: Some(Vec2::ZERO),
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::CursorMoved(moved.clone()));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::window::CursorMoved>>()
        .write(moved);
    for _ in 0..4 {
        app.update();
    }
    assert!(
        switch_state(&app, switch).hovered,
        "the mouse hover lands after the touch"
    );
}

#[test]
fn touch_tap_leaves_no_hover_on_cupertino_checkbox() {
    use bevy::picking::pointer::PointerId;

    let mut app = test_app_with_ui();
    app.add_message::<WindowEvent>();
    app.add_message::<bevy::window::CursorMoved>();
    app.add_message::<TouchInput>();
    app.add_plugins(bevy::picking::input::PointerInputPlugin);
    app.world_mut().spawn(PointerId::Mouse);
    let window = app
        .world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow))
        .id();
    app.world_mut().spawn((
        bevy::camera::Camera::default(),
        bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary),
        bevy::prelude::UiPickingCamera,
    ));
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked().spawn(commands, parent, theme)
    });
    app.update();
    let mut centre = centre_of(&app, checkbox);
    for _ in 0..30 {
        app.update();
        let next = centre_of(&app, checkbox);
        if next == centre {
            break;
        }
        centre = next;
    }

    let touch = |app: &mut App, phase: TouchPhase, position: Vec2| {
        let input = TouchInput {
            phase,
            position,
            window,
            force: None,
            id: 7,
        };
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
            .write(WindowEvent::TouchInput(input));
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<TouchInput>>()
            .write(input);
    };

    touch(&mut app, TouchPhase::Started, centre);
    app.update();
    app.update();
    assert!(
        !checkbox_state(&app, checkbox).hovered,
        "a touch press never hovers the Cupertino checkbox"
    );

    touch(&mut app, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        !checkbox_state(&app, checkbox).hovered,
        "no hover survives the touch release"
    );

    // A mouse move onto the same checkbox afterwards hovers normally.
    let moved = bevy::window::CursorMoved {
        window,
        position: centre,
        delta: Some(Vec2::ZERO),
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::CursorMoved(moved.clone()));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::window::CursorMoved>>()
        .write(moved);
    for _ in 0..4 {
        app.update();
    }
    assert!(
        checkbox_state(&app, checkbox).hovered,
        "the mouse hover lands after the touch"
    );
}
