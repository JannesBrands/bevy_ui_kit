//! Slider parity regressions: the 24 dp track inset, the 2023 active
//! track height (+2 dp), the round-thumb shadow elevation and the
//! overlay release latch (split from `sliders.rs` for the line limit).

use super::common::{children_of, current_theme, interaction, root, test_app, tick};
use super::descendants;

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::selection::{Md3Slider, Md3SliderOrientation, Md3SliderState};

/// Flutter insets the slider track by the overlay radius (24 dp) at
/// both ends (`BaseSliderTrackShape.getPreferredRect`,
/// `slider_parts.dart:222-259`): on a 240 dp box at value 0.25 the
/// thumb centre sits at `24 + 0.25 * (240 - 48) = 72` dp from the box
/// edge, not at the full-width quarter point (60 dp). Real Taffy layout
/// (`test_app_with_ui`) reads the painted centre.
#[test]
fn slider_track_inset_by_overlay_radius_at_both_ends() {
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    let mut app = super::common::test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    for _ in 0..5 {
        app.update();
    }

    let centre_of = |app: &App, entity: Entity| {
        let world = app.world();
        let computed = world.get::<ComputedNode>(entity).expect("laid out");
        let scale = computed.inverse_scale_factor();
        let centre = world
            .get::<UiGlobalTransform>(entity)
            .expect("global transform")
            .to_scale_angle_translation()
            .2
            * scale;
        (centre, computed.size() * scale)
    };
    let (slider_centre, slider_size) = centre_of(&app, slider);
    assert!((slider_size.x - 240.0).abs() < 0.01, "240 dp box");
    let slider_left = slider_centre.x - slider_size.x / 2.0;

    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("slider thumb");
    let (thumb_centre, _) = centre_of(&app, thumb);
    let offset = thumb_centre.x - slider_left;
    assert!(
        (offset - 72.0).abs() < 0.75,
        "thumb centre sits 24 + 0.25 * 192 = 72 dp from the box edge, got {offset} dp"
    );

    // The active track starts at the inset edge, not the box edge:
    // left = 24/240 = 10 %, spanning 24..72 dp (centre 48 dp).
    let active = descendants(&app, slider)
        .into_iter()
        .find(|child| {
            app.world().get::<Node>(*child).is_some_and(|node| {
                node.height == Val::Px(6.0)
                    && node.left == Val::Percent(10.0)
                    && node.width == Val::Percent(20.0)
            })
        })
        .expect("active track segment at the inset start");
    let (active_centre, active_size) = centre_of(&app, active);
    assert!(
        (active_centre.x - slider_left - 48.0).abs() < 0.75,
        "active track spans 24..72 dp (centre 48), got {}",
        active_centre.x - slider_left
    );
    assert!(
        (active_size.x - 48.0).abs() < 0.75,
        "active track spans to the thumb centre (0.25 * 192 = 48 dp), got {}",
        active_size.x
    );
}

/// The native `bevy_ui_widgets` slider derives its tap/drag track from
/// the first `SliderThumb` descendant's measured size; the invisible
/// measure thumb is 48 dp wide (twice the 24 dp inset), so the native
/// mapping insets by the overlay radius at both ends exactly like
/// Flutter's track-rect mapping.
#[test]
fn slider_measure_thumb_is_twice_the_track_inset() {
    use bevy::ui::ComputedNode;
    use bevy::ui_widgets::SliderThumb;

    let mut app = super::common::test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    for _ in 0..5 {
        app.update();
    }

    let measure = descendants(&app, slider)
        .into_iter()
        .find(|child| app.world().get::<SliderThumb>(*child).is_some())
        .expect("measure thumb descendant");
    let computed = app.world().get::<ComputedNode>(measure).expect("laid out");
    let size = computed.size() * computed.inverse_scale_factor();
    assert!(
        (size.x - 48.0).abs() < 0.01,
        "measure thumb is 48 dp wide (2 x the 24 dp inset), got {size:?}"
    );
}

/// Flutter's 2023 track shapes paint the active segment
/// `additionalActiveTrackHeight` (2 dp) taller than the inactive rail,
/// centred on the track (`slider_parts.dart:478,516-518`,
/// `range_slider_parts.dart:683-685`): at the default 4 dp track the
/// active segment is 6 dp high, disabled included. The 2024 gapped
/// track paints both segments at the 16 dp track height.
#[test]
fn slider_active_track_is_two_dp_taller_in_2023() {
    use bevy_ui_material::components::selection::Md3SliderGeneration;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let spawn = |app: &mut App, builder: Md3Slider| {
        let mut commands = app.world_mut().commands();
        builder.spawn(&mut commands, parent, &theme)
    };
    let standard = spawn(
        &mut app,
        Md3Slider::new().bounds(0.0, 1.0).value(0.25).length(240.0),
    );
    let range = spawn(
        &mut app,
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0),
    );
    let discrete = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .steps(Some(4))
            .length(240.0),
    );
    let disabled = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .disabled(),
    );
    let vertical = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .orientation(Md3SliderOrientation::Vertical),
    );
    let gen2024 = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .generation(Md3SliderGeneration::M2024),
    );
    app.update();

    // Spawn order: inactive rail first, active segment second (the
    // trailing range segment and decorations follow).
    let track_nodes = |app: &App, slider: Entity| {
        let vertical = matches!(
            app.world()
                .get::<Md3SliderState>(slider)
                .expect("state")
                .orientation,
            Md3SliderOrientation::Vertical
        );
        let cross = |app: &App, child: Entity| {
            let node = app.world().get::<Node>(child).expect("track node");
            if vertical { node.width } else { node.height }
        };
        let kids = children_of(app, slider);
        (Some(cross(app, kids[1])), Some(cross(app, kids[0])))
    };

    for (label, slider) in [
        ("standard", standard),
        ("range", range),
        ("discrete", discrete),
        ("disabled", disabled),
    ] {
        let (active, inactive) = track_nodes(&app, slider);
        assert_eq!(
            active,
            Some(Val::Px(6.0)),
            "{label}: active segment is trackHeight + 2"
        );
        assert_eq!(
            inactive,
            Some(Val::Px(4.0)),
            "{label}: inactive rail is the 4 dp track height"
        );
    }
    let (active, inactive) = track_nodes(&app, vertical);
    assert_eq!(active, Some(Val::Px(6.0)), "vertical active width");
    assert_eq!(inactive, Some(Val::Px(4.0)), "vertical inactive width");

    let (active, inactive) = track_nodes(&app, gen2024);
    assert_eq!(
        active,
        Some(Val::Px(16.0)),
        "2024: both segments at the 16 dp track height"
    );
    assert_eq!(inactive, Some(Val::Px(16.0)), "2024 inactive height");
}

/// The 2023 round thumb casts a shadow (`RoundSliderThumbShape`
/// elevation 1, pressed elevation 6, `slider_parts.dart:693-694,780`):
/// the binding rests at 1 dp and tweens to 6 dp with the overlay
/// reaction. The 2024 handle casts none.
#[test]
fn slider_round_thumb_shadow_tweens_with_activation() {
    use bevy::ui::BoxShadow;
    use bevy_ui_material::components::selection::Md3SliderGeneration;
    use bevy_ui_material::core::interaction::Md3InteractionState;
    use bevy_ui_material::foundations::elevation::ThemeElevation;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .spawn(&mut commands, parent, &theme)
    };
    let gen2024 = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let thumb_of = |app: &App, slider: Entity, width: f32| {
        children_of(app, slider)
            .into_iter()
            .find(|child| {
                app.world()
                    .get::<Node>(*child)
                    .is_some_and(|node| node.width == Val::Px(width))
            })
            .expect("thumb handle")
    };
    let elevation_of = |app: &App, thumb: Entity| {
        app.world()
            .get::<ThemeElevation>(thumb)
            .copied()
            .map(ThemeElevation::dp)
    };

    let thumb = thumb_of(&app, slider, 20.0);
    assert_eq!(elevation_of(&app, thumb), Some(1.0), "resting elevation 1");
    assert!(
        app.world().get::<BoxShadow>(thumb).is_some(),
        "the resting shadow paints"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("slider interaction")
        .pressed = true;
    tick(&mut app, Duration::from_millis(150));
    let pressed_dp = elevation_of(&app, thumb).expect("pressed elevation");
    assert!(
        (pressed_dp - 6.0).abs() < 0.01,
        "pressed elevation tweens to 6, got {pressed_dp}"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("slider interaction")
        .pressed = false;
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        elevation_of(&app, thumb),
        Some(1.0),
        "release settles back to elevation 1"
    );

    let handle2024 = children_of(&app, gen2024)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(4.0) && node.height == Val::Px(44.0))
        })
        .expect("2024 handle");
    assert_eq!(
        elevation_of(&app, handle2024),
        None,
        "the 2024 handle casts no shadow"
    );
}

/// Flutter reverses the overlay unconditionally at interaction end
/// (`_endInteraction`, `slider.dart:1696-1710`) even when the pointer
/// still hovers the slider and the slider keeps focus; only a fresh
/// hover entry or focus gain forwards it again (`_updateForHover`/
/// `_updateForFocus`, `slider.dart:1509-1533`). The thumb elevation
/// (1 ↔ 6 through the same animation) follows that latch.
#[test]
fn slider_overlay_latch_reverses_on_release_despite_hover_and_focus() {
    use bevy_ui_material::core::interaction::Md3InteractionState;
    use bevy_ui_material::foundations::elevation::ThemeElevation;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("thumb handle");
    let elevation = |app: &App| {
        app.world()
            .get::<ThemeElevation>(thumb)
            .copied()
            .map(ThemeElevation::dp)
    };
    let set_flags = |app: &mut App, hovered: bool, pressed: bool, focused: bool| {
        let mut state = app
            .world_mut()
            .get_mut::<Md3InteractionState>(slider)
            .expect("slider interaction");
        state.hovered = hovered;
        state.pressed = pressed;
        state.focused = focused;
    };

    // Hover entry forwards the overlay: elevation tweens to 6.
    set_flags(&mut app, true, false, false);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(elevation(&app), Some(6.0), "hover entry raises elevation");

    // Press, then release while still hovered and focused: the overlay
    // reverses (Flutter `_endInteraction`) despite both staying set.
    set_flags(&mut app, true, true, true);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(elevation(&app), Some(6.0), "pressed elevation");
    set_flags(&mut app, true, false, true);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        elevation(&app),
        Some(1.0),
        "release reverses despite hover and focus"
    );

    // Pointer leaves (re-arms) and re-enters: forwards again.
    set_flags(&mut app, false, false, true);
    tick(&mut app, Duration::from_millis(150));
    set_flags(&mut app, true, false, true);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(elevation(&app), Some(6.0), "hover re-entry forwards again");
}

/// Real-picking harness for the thumb-hover regressions below (the
/// same `PointerInputPlugin` + window-message setup as
/// `toggle_parity`): a `CursorMoved` travels the genuine
/// `bevy_picking` UI backend instead of a hand-set
/// `PickingInteraction`.
fn slider_picking_app() -> (App, Entity) {
    use bevy::picking::pointer::PointerId;
    use bevy::window::WindowEvent;

    let mut app = super::common::test_app_with_ui();
    app.add_message::<WindowEvent>();
    app.add_message::<bevy::window::CursorMoved>();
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
    (app, window)
}

/// Logical centre and size of a laid-out node.
fn laid_out_centre(app: &App, entity: Entity) -> (bevy::math::Vec2, bevy::math::Vec2) {
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    let world = app.world();
    let computed = world.get::<ComputedNode>(entity).expect("laid out");
    let scale = computed.inverse_scale_factor();
    let centre = world
        .get::<UiGlobalTransform>(entity)
        .expect("global transform")
        .to_scale_angle_translation()
        .2
        * scale;
    (centre, computed.size() * scale)
}

/// Runs frames until `entity`'s laid-out centre stops moving.
fn settle_centre(app: &mut App, entity: Entity) -> bevy::math::Vec2 {
    let (mut centre, mut size) = laid_out_centre(app, entity);
    for _ in 0..30 {
        app.update();
        let next = laid_out_centre(app, entity);
        if next == (centre, size) && size.x > 0.0 && size.y > 0.0 {
            break;
        }
        (centre, size) = next;
    }
    assert!(size.x > 0.0 && size.y > 0.0, "node laid out at {size:?}");
    centre
}

/// Moves the mouse pointer through the real picking pipeline.
fn move_mouse(app: &mut App, window: Entity, position: bevy::math::Vec2) {
    use bevy::window::WindowEvent;

    let moved = bevy::window::CursorMoved {
        window,
        position,
        delta: Some(bevy::math::Vec2::ZERO),
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::CursorMoved(moved.clone()));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::window::CursorMoved>>()
        .write(moved);
    for _ in 0..3 {
        app.update();
    }
}

/// Presses or releases the left mouse button through the real
/// picking pipeline.
fn set_mouse_button(app: &mut App, window: Entity, pressed: bool) {
    use bevy::input::ButtonState;
    use bevy::input::mouse::{MouseButton, MouseButtonInput};
    use bevy::window::WindowEvent;

    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::MouseButtonInput(MouseButtonInput {
            button: MouseButton::Left,
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            window,
        }));
    for _ in 0..3 {
        app.update();
    }
}

/// The 20x20 dp round handles of one slider.
fn thumb_handles(app: &App, slider: Entity) -> Vec<Entity> {
    children_of(app, slider)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0) && node.height == Val::Px(20.0))
        })
        .collect()
}

/// Hovering the thumb itself must hover the slider root through the
/// real picking backend: Flutter shows the hover overlay disc and
/// the raised (elevation 6) thumb shadow while the pointer rests on
/// the handle, but a blocking pickable handle kept
/// `PickingInteraction::Hovered` off the root, so the overlay
/// reaction never forwarded. Press and drag on the handle must keep
/// working through the same pipeline.
#[test]
fn real_mouse_hover_on_thumb_reaches_slider_root_and_drag_still_works() {
    use bevy::picking::hover::PickingInteraction;
    use bevy::ui_widgets::SliderThumb;

    let (mut app, window) = slider_picking_app();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let thumb = thumb_handles(&app, slider)
        .into_iter()
        .next()
        .expect("primary thumb handle");
    let centre = settle_centre(&mut app, thumb);

    move_mouse(&mut app, window, centre);
    assert_eq!(
        app.world().entity(slider).get::<PickingInteraction>(),
        Some(&PickingInteraction::Hovered),
        "the picking backend hovers the slider root over its thumb"
    );
    assert!(
        interaction(&app, slider).hovered,
        "the mirrored interaction state hovers the slider root"
    );

    // The overlay reaction forwards on hover entry: the 48 dp halo
    // around the thumb grows to full size.
    tick(&mut app, Duration::from_millis(200));
    // The overlay halo is the spawn-sized 48 dp direct child that is
    // not the invisible native measure thumb (`SliderThumb`).
    let overlay = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(48.0) && node.height == Val::Px(48.0))
                && app.world().get::<SliderThumb>(*child).is_none()
        })
        .expect("overlay disc");
    let (_, overlay_size) = laid_out_centre(&app, overlay);
    assert!(
        overlay_size.x > 40.0,
        "hover disc grows toward 48 dp, got {}",
        overlay_size.x
    );

    // Pressing the handle still reaches the root/native pipeline,
    // and dragging it moves the value.
    set_mouse_button(&mut app, window, true);
    assert_eq!(
        app.world().entity(slider).get::<PickingInteraction>(),
        Some(&PickingInteraction::Pressed),
        "the thumb press reaches the slider root"
    );
    for offset in [20.0, 40.0, 60.0] {
        move_mouse(
            &mut app,
            window,
            centre + bevy::math::Vec2::new(offset, 0.0),
        );
    }
    tick(&mut app, Duration::from_millis(50));
    let dragged = app
        .world()
        .get::<Md3SliderState>(slider)
        .expect("slider state")
        .value;
    set_mouse_button(&mut app, window, false);
    assert!(
        dragged > 0.35,
        "dragging the thumb from 0.25 moves the value up, got {dragged}"
    );
}

/// The range slider's upper handle carries the same observers as the
/// primary one; hovering or dragging it must reach the root the
/// same way (hover without blocking, press/drag still owned by the
/// upper handle).
#[test]
fn real_mouse_hover_and_drag_on_range_upper_thumb_reach_root() {
    use bevy::picking::hover::PickingInteraction;

    let (mut app, window) = slider_picking_app();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let mut handles = thumb_handles(&app, slider);
    assert_eq!(handles.len(), 2, "range slider has two handles");
    handles.sort_by(|a, b| {
        laid_out_centre(&app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(&app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let upper = handles[1];
    let centre = settle_centre(&mut app, upper);

    move_mouse(&mut app, window, centre);
    assert_eq!(
        app.world().entity(slider).get::<PickingInteraction>(),
        Some(&PickingInteraction::Hovered),
        "hover over the upper handle hovers the range root"
    );
    assert!(
        interaction(&app, slider).hovered,
        "the mirrored interaction state hovers the range root"
    );

    set_mouse_button(&mut app, window, true);
    for offset in [15.0, 30.0] {
        move_mouse(
            &mut app,
            window,
            centre + bevy::math::Vec2::new(offset, 0.0),
        );
    }
    tick(&mut app, Duration::from_millis(50));
    let end = app
        .world()
        .get::<Md3SliderState>(slider)
        .expect("slider state")
        .range_end;
    set_mouse_button(&mut app, window, false);
    assert!(
        end > 0.76,
        "dragging the upper handle moves range_end up from 0.75, got {end}"
    );
}

/// Vertical sliders mount the same handles along the other axis;
/// hover delivery over the thumb must hold there too.
#[test]
fn real_mouse_hover_on_vertical_thumb_reaches_slider_root() {
    use bevy::picking::hover::PickingInteraction;
    use bevy_ui_material::components::selection::Md3SliderOrientation;

    let (mut app, window) = slider_picking_app();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(120.0),
            height: Val::Px(480.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .orientation(Md3SliderOrientation::Vertical)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let thumb = thumb_handles(&app, slider)
        .into_iter()
        .next()
        .expect("vertical thumb handle");
    let centre = settle_centre(&mut app, thumb);

    move_mouse(&mut app, window, centre);
    assert_eq!(
        app.world().entity(slider).get::<PickingInteraction>(),
        Some(&PickingInteraction::Hovered),
        "the picking backend hovers the vertical slider root over its thumb"
    );
    assert!(
        interaction(&app, slider).hovered,
        "the mirrored interaction state hovers the vertical slider root"
    );
}
