use super::common::{press_pointer, spawn_ui, test_app_with_keyboard, tick};
use super::tab_items;

use std::time::Duration;

use bevy::color::Color;
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerId;
use bevy::ui::BackgroundColor;

use bevy_ui_material::components::navigation::Md3Tabs;
use bevy_ui_material::core::interaction::Md3TouchGestureState;
use bevy_ui_material::effects::{Md3RipplePhase, Md3StackedHighlights};
use bevy_ui_material::{Md3RippleSplashAlpha, Md3RippleState};

/// The real picking path: a touch pointer entity driven through
/// Bevy's touch input, UI backend hits, press, release, and despawn
/// must leave no hover state layer on the tab it touched.
#[test]
fn real_touch_press_and_release_leaves_no_hover_on_tab() {
    use bevy::app::App;
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy::window::WindowEvent;
    use bevy_ui_material::core::interaction::Md3InteractionState;

    let mut app = super::common::test_app_with_ui();
    // No winit plugin headlessly: register the window-event store the
    // picking touch path reads.
    app.add_message::<WindowEvent>();
    app.add_message::<bevy::window::CursorMoved>();
    app.add_plugins(bevy::picking::input::PointerInputPlugin);
    // The harness primes one update before this plugin lands, so its
    // `Startup` mouse-pointer spawn already ran; spawn it by hand like
    // a running app's `DefaultPlugins` would.
    app.world_mut()
        .spawn(PointerId::Mouse);
    let window = app
        .world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow))
        .id();
    // The UI picking backend only hits nodes for a camera whose render
    // target matches the pointer's window.
    app.world_mut().spawn((
        bevy::camera::Camera::default(),
        bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary),
        bevy::prelude::UiPickingCamera,
    ));
    // Icon-only tabs: their layout does not depend on text
    // measurement, so the measured centre cannot shift underfoot when
    // an async font load lands late (feature-unified test builds).
    spawn_ui(&mut app, |parent, theme| {
        use bevy_ui_material::components::navigation::destinations::Md3TabSpec;
        use bevy_ui_material::core::assets::Md3IconId;
        Md3Tabs::from_specs([
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon(Md3IconId::Star),
            Md3TabSpec::icon(Md3IconId::Settings),
        ])
        .spawn(parent, theme)
    });
    let inactive = tab_items(&mut app)[1].0;
    // Let the real layout settle: text measurement can move the tab
    // over the first frames (more under parallel test load), so wait
    // until its rect stops changing before touching it.
    let rect_of = |app: &App| {
        let world = app.world();
        let computed = world.get::<ComputedNode>(inactive).expect("tab laid out");
        let size = computed.size() * computed.inverse_scale_factor();
        let centre = world
            .get::<UiGlobalTransform>(inactive)
            .expect("tab global transform")
            .to_scale_angle_translation()
            .2
            * computed.inverse_scale_factor();
        (centre, size)
    };
    let (mut centre, mut size) = rect_of(&app);
    for _ in 0..30 {
        app.update();
        let next = rect_of(&app);
        if next == (centre, size) && size.x > 0.0 {
            break;
        }
        (centre, size) = next;
    }
    assert!(
        size.x > 0.0 && size.y > 0.0,
        "tab has a laid-out size {size:?}"
    );

    let touch = |app: &mut App, phase: TouchPhase| {
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
            .write(WindowEvent::TouchInput(TouchInput {
                phase,
                position: centre,
                window,
                force: None,
                id: 42,
            }));
    };

    touch(&mut app, TouchPhase::Started);
    app.update();
    app.update();
    assert_eq!(
        app.world().entity(inactive).get::<PickingInteraction>(),
        Some(&PickingInteraction::Pressed),
        "the touch press reaches the tab through the picking backend"
    );
    // The touch twin of the mouse ripple case: the same `Pressed`
    // edge starts the slot's splash (Flutter's `InkWell` on the tab),
    // with no hover rectangle involved.
    let ripple = app
        .world()
        .entity(inactive)
        .get::<Md3RippleState>()
        .expect("tab ripple state");
    assert_eq!(
        ripple.phase,
        Md3RipplePhase::Expanding,
        "the touch press expands the ripple"
    );
    assert!(
        app.world()
            .entity(inactive)
            .get::<Md3RippleSplashAlpha>()
            .is_some(),
        "the touch press snapshots the splash strength"
    );

    // Finger up: Bevy despawns the touch pointer without a
    // `PointerOut`; no hover may survive on the tab.
    touch(&mut app, TouchPhase::Ended);
    for _ in 0..3 {
        app.update();
    }
    let ripple = app
        .world()
        .entity(inactive)
        .get::<Md3RippleState>()
        .expect("tab ripple state");
    assert_eq!(
        ripple.phase,
        Md3RipplePhase::FadingOutConfirmed,
        "the release confirms the ripple like a tap (its sparkle timeline runs on)"
    );
    assert!(
        !app.world()
            .entity(inactive)
            .get::<Md3InteractionState>()
            .is_some_and(|state| state.hovered || state.pressed),
        "no hover or press survives the touch release"
    );
    assert_eq!(
        app.world()
            .entity(inactive)
            .get::<BackgroundColor>()
            .expect("tab background")
            .0,
        Color::NONE,
        "no state layer stays painted after the real touch"
    );
    // 180 ms after the release every highlight channel must be back
    // at zero (the splash disc keeps running on its own timeline,
    // but no state layer may stay painted).
    tick(&mut app, Duration::from_millis(180));
    {
        let ripple = app
            .world()
            .entity(inactive)
            .get::<Md3RippleState>()
            .expect("tab ripple state");
        let stacked = app
            .world()
            .entity(inactive)
            .get::<Md3StackedHighlights>()
            .expect("tab stacked highlights");
        assert!(
            ripple.state_alpha < 0.01,
            "no highlight channel survives 180 ms after the touch release, got {} (hover {}, focus {}, pressed {})",
            ripple.state_alpha,
            stacked.hover.progress(),
            stacked.focus.progress(),
            stacked.pressed.progress()
        );
    }

    // A real mouse move onto the same tab afterwards must still hover
    // it: the touch pointer's sticky hover cleanup must not poison
    // the mouse path (Flutter shows the hover layer to the mouse
    // regardless of an earlier touch).
    let moved = bevy::window::CursorMoved {
        window,
        position: centre,
        delta: Some(bevy::math::Vec2::ZERO),
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::CursorMoved(moved.clone()));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::window::CursorMoved>>()
        .write(moved);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        app.world().entity(inactive).get::<PickingInteraction>(),
        Some(&PickingInteraction::Hovered),
        "the mouse move hovers the previously touched tab"
    );
    assert!(
        app.world()
            .entity(inactive)
            .get::<Md3InteractionState>()
            .is_some_and(|state| state.hovered),
        "the mirrored interaction state hovers the tab"
    );
    tick(&mut app, Duration::from_millis(60));
    let ripple = app
        .world()
        .entity(inactive)
        .get::<Md3RippleState>()
        .expect("tab ripple state");
    assert!(
        (ripple.state_alpha - 0.08).abs() < 0.01,
        "the mouse hover settles the hover layer at 8 %, got {}",
        ripple.state_alpha
    );
}

/// Flutter wraps every tab in an `InkWell` (`material/tabs.dart:2071`),
/// so a mouse press on a tab starts the ripple runtime on the slot
/// (expanding splash at the pressed strength, gesture origin seeded)
/// and the state layer paints through the material rather than an
/// instant background rectangle. The touch twin of this case is the
/// real-touch test above, which drives `TouchInput` through picking.
#[test]
fn mouse_press_on_a_tab_starts_its_ripple() {
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three"]).spawn(parent, theme)
    });
    app.update();
    let tab = tab_items(&mut app)[1].0;

    press_pointer(&mut app, tab);
    app.update();

    let ripple = app
        .world()
        .entity(tab)
        .get::<Md3RippleState>()
        .expect("tab ripple state");
    assert_eq!(
        ripple.phase,
        Md3RipplePhase::Expanding,
        "the press starts the splash"
    );
    let splash_alpha = app
        .world()
        .entity(tab)
        .get::<Md3RippleSplashAlpha>()
        .expect("press-edge splash snapshot");
    assert!(
        (splash_alpha.0 - 0.10).abs() < 0.01,
        "splash strength is the pressed overlay alpha, got {}",
        splash_alpha.0
    );
    let gesture = app
        .world()
        .entity(tab)
        .get::<Md3TouchGestureState>()
        .expect("tab gesture state");
    assert!(gesture.active, "the press seeds the touch gesture");
    assert_eq!(
        app.world()
            .entity(tab)
            .get::<BackgroundColor>()
            .expect("tab background")
            .0,
        Color::NONE,
        "no grey rectangle under the ripple material"
    );
}
