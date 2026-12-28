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
pub(super) fn slider_picking_app() -> (App, Entity) {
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
pub(super) fn laid_out_centre(app: &App, entity: Entity) -> (bevy::math::Vec2, bevy::math::Vec2) {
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
pub(super) fn settle_centre(app: &mut App, entity: Entity) -> bevy::math::Vec2 {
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
pub(super) fn move_mouse(app: &mut App, window: Entity, position: bevy::math::Vec2) {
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
pub(super) fn set_mouse_button(app: &mut App, window: Entity, pressed: bool) {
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
pub(super) fn thumb_handles(app: &App, slider: Entity) -> Vec<Entity> {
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
/// reaction never forwarded. The advance loop mirrors the thumb's
/// `HoverMap` entry onto the root's interaction flag instead of
/// making the handle non-blocking (which would deliver a second,
/// direct press/drag instance to the root — see the thumb-press
/// regressions below). Press and drag on the handle must keep
/// working through the same pipeline.
#[test]
fn real_mouse_hover_on_thumb_reaches_slider_root_and_drag_still_works() {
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
    assert!(
        interaction(&app, slider).hovered,
        "the mirrored interaction state hovers the slider root over its thumb"
    );

    // A resting pointer writes nothing: a11y and paint systems react to
    // `Changed<Md3InteractionState>`.
    let changed_tick = |app: &App| {
        use bevy::ecs::change_detection::DetectChanges as _;
        app.world()
            .entity(slider)
            .get_ref::<bevy_ui_material::core::interaction::Md3InteractionState>()
            .expect("interaction state")
            .last_changed()
    };
    app.update();
    let resting = changed_tick(&app);
    app.update();
    app.update();
    assert_eq!(changed_tick(&app), resting, "resting hover stays unchanged");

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
/// same way (hover mirrored from the handle, press/drag still
/// owned by the upper handle).
#[test]
fn real_mouse_hover_and_drag_on_range_upper_thumb_reach_root() {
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
    assert!(
        interaction(&app, slider).hovered,
        "hover over the upper handle hovers the range root (mirrored)"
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
    assert!(
        interaction(&app, slider).hovered,
        "the mirrored interaction state hovers the vertical slider root over its thumb"
    );
}

/// Observable snapshot of one thumb-press scenario phase.
struct ThumbPressSnapshot {
    value: f32,
    range_end: f32,
    value_changes: Vec<f32>,
    changed: usize,
    starts: usize,
    hovered: bool,
}

/// Drives one real-picking thumb press 8 dp right of the handle
/// centre (plus an optional +40 dp drag in four steps) on a 240 dp
/// slider at value 0.25 (range end 0.75) and snapshots value,
/// native `ValueChange` stream, Md3 change/start counts, and the
/// mirrored hover flag after press, after drag, and after release.
///
/// The asserted baselines are the pre-fix (blocking handle)
/// measurements. Making the handles non-blocking instead delivers
/// a second, direct press/drag event instance to the root (every
/// hovered entity receives the event), which the native slider
/// reads as a track click: duplicated `ValueChange`s, a snap on
/// range-thumb presses, and the lower value following an upper
/// thumb press. These snapshots fail under that variant and under
/// blocking handles without the hover mirror.
#[allow(clippy::too_many_arguments, reason = "one scenario knob per parameter")]
fn thumb_press_scenario(
    range: bool,
    upper: bool,
    mode: bevy_ui_material::components::selection::Md3SliderAllowedInteraction,
    steps: Option<u32>,
    drag: bool,
) -> (ThumbPressSnapshot, ThumbPressSnapshot, ThumbPressSnapshot) {
    use bevy::ecs::observer::On;
    use bevy::ui_widgets::ValueChange;
    use bevy_ui_material::components::selection::Md3SliderChangeStart;
    use bevy_ui_material::core::events::Md3SliderChanged;
    use std::sync::{Arc, Mutex};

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
    let mut builder = if range {
        Md3Slider::range().value(0.25).range_end(0.75)
    } else {
        Md3Slider::new().value(0.25)
    };
    builder = builder
        .bounds(0.0, 1.0)
        .length(240.0)
        .allowed_interaction(mode)
        .steps(steps);
    let slider = {
        let mut commands = app.world_mut().commands();
        builder.spawn(&mut commands, parent, &theme)
    };
    app.update();

    let vc_log: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let changed_log: Arc<Mutex<Vec<(f32, Option<f32>, bool)>>> = Arc::new(Mutex::new(Vec::new()));
    let starts_log: Arc<Mutex<Vec<(f32, Option<f32>)>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let sink = Arc::clone(&vc_log);
        app.world_mut()
            .entity_mut(slider)
            .observe(move |event: On<ValueChange<f32>>| {
                sink.lock().expect("vc log").push(event.value);
            });
        let sink = Arc::clone(&changed_log);
        app.world_mut()
            .entity_mut(slider)
            .observe(move |event: On<Md3SliderChanged>| {
                sink.lock().expect("changed log").push((
                    event.value,
                    event.range_end,
                    event.committed,
                ));
            });
        let sink = Arc::clone(&starts_log);
        app.world_mut()
            .entity_mut(slider)
            .observe(move |event: On<Md3SliderChangeStart>| {
                sink.lock()
                    .expect("starts log")
                    .push((event.value, event.range_end));
            });
    }
    let snapshot = |app: &App| {
        let state = app.world().get::<Md3SliderState>(slider).expect("state");
        ThumbPressSnapshot {
            value: state.value,
            range_end: state.range_end,
            value_changes: vc_log.lock().expect("vc log").clone(),
            changed: changed_log.lock().expect("changed log").len(),
            starts: starts_log.lock().expect("starts log").len(),
            hovered: interaction(app, slider).hovered,
        }
    };

    let mut handles = thumb_handles(&app, slider);
    handles.sort_by(|a, b| {
        laid_out_centre(&app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(&app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let thumb = if upper {
        *handles.last().expect("upper handle")
    } else {
        handles[0]
    };
    let centre = settle_centre(&mut app, thumb);
    let press_at = centre + bevy::math::Vec2::new(8.0, 0.0);
    move_mouse(&mut app, window, press_at);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(50));
    let after_press = snapshot(&app);

    if drag {
        for frac in [0.25_f32, 0.5, 0.75, 1.0] {
            let p = press_at.lerp(press_at + bevy::math::Vec2::new(40.0, 0.0), frac);
            move_mouse(&mut app, window, p);
        }
        tick(&mut app, Duration::from_millis(50));
    }
    let after_drag = snapshot(&app);
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(50));
    let after_release = snapshot(&app);
    (after_press, after_drag, after_release)
}

/// Pressing the standard thumb 8 dp beside its centre matches the
/// blocking-handle baseline exactly: one snap `ValueChange` to the
/// press position, one Md3 change per phase, and the mirrored
/// hover flag set. A non-blocking handle doubles the native
/// `ValueChange`; blocking without the mirror loses the flag.
#[test]
fn thumb_press_offset_matches_blocking_baseline() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

    let (press, _, release) = thumb_press_scenario(
        false,
        false,
        Md3SliderAllowedInteraction::TapAndSlide,
        None,
        false,
    );
    assert!(press.hovered, "thumb hover mirrors onto the root");
    assert!(
        (press.value - 0.2917).abs() < 0.001,
        "press snap matches the blocking baseline, got {}",
        press.value
    );
    assert_eq!(press.value_changes.len(), 1, "one native ValueChange");
    assert_eq!(press.changed, 1);
    assert_eq!(release.value_changes.len(), 1, "no duplicate on release");
    assert_eq!(release.changed, 2, "press change + release commit");
    assert_eq!(release.starts, 1);
}

/// A press on the upper range thumb must not move the lower value:
/// the native snap payload at the press position is suppressed by
/// the upper-thumb ownership marker. With non-blocking handles the
/// root's direct press instance races that marker and the lower
/// value jumps toward the upper thumb.
#[test]
fn range_upper_thumb_press_does_not_move_lower_value() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

    let (press, _, release) = thumb_press_scenario(
        true,
        true,
        Md3SliderAllowedInteraction::TapAndSlide,
        None,
        false,
    );
    assert!(press.hovered, "upper-thumb hover mirrors onto the root");
    assert_eq!(press.value, 0.25, "lower value untouched by upper press");
    assert_eq!(press.range_end, 0.75);
    assert_eq!(press.changed, 0, "snap payload suppressed");
    assert_eq!(release.value, 0.25);
    assert_eq!(release.range_end, 0.75);
    assert_eq!(release.value_changes.len(), 1, "single suppressed payload");
}

/// A press on the lower range thumb is a complete no-op at the
/// native level in the baseline (the handle carries `SliderThumb`,
/// so the native press branch stops propagation): no snap payload,
/// no gesture start. Non-blocking handles let the root's direct
/// instance snap the value and fire a gesture instead.
#[test]
fn range_lower_thumb_press_is_noop_at_native_level() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

    let (press, _, release) = thumb_press_scenario(
        true,
        false,
        Md3SliderAllowedInteraction::TapAndSlide,
        None,
        false,
    );
    assert!(press.hovered, "lower-thumb hover mirrors onto the root");
    assert_eq!(press.value, 0.25);
    assert!(press.value_changes.is_empty(), "no native payload");
    assert_eq!(press.starts, 0, "no gesture started");
    assert_eq!(release.value, 0.25);
    assert!(release.value_changes.is_empty());
}

/// Dragging the thumb in slide modes emits each native drag payload
/// exactly once and lands on the blocking baseline value; tapOnly
/// suppresses the slide payloads during the drag (they still reach
/// the native stream once each, as in the baseline).
#[test]
fn thumb_drag_emits_each_value_change_once() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

    for mode in [
        Md3SliderAllowedInteraction::SlideOnly,
        Md3SliderAllowedInteraction::SlideThumb,
    ] {
        let (press, drag_end, _) = thumb_press_scenario(false, false, mode, None, true);
        assert!(press.value_changes.is_empty(), "{mode:?}: no press payload");
        assert_eq!(
            drag_end.value_changes.len(),
            4,
            "{mode:?}: one payload per drag step"
        );
        assert!(
            (drag_end.value - 0.4583).abs() < 0.001,
            "{mode:?}: relative drag lands on the baseline, got {}",
            drag_end.value
        );
    }

    let (_, drag_end, _) = thumb_press_scenario(
        false,
        false,
        Md3SliderAllowedInteraction::TapOnly,
        None,
        true,
    );
    assert_eq!(
        drag_end.value_changes.len(),
        5,
        "tapOnly: snap payload plus four suppressed drag payloads, each once"
    );
    assert!(
        (drag_end.value - 0.2917).abs() < 0.001,
        "tapOnly: slide suppressed during the drag, got {}",
        drag_end.value
    );
}

/// `tapOnly` (Flutter `slider.dart:1658-1661`): the press snaps to the
/// tapped position, the drag is ignored, and the release must not jump
/// either — `_endInteraction` only fires `onChangeEnd` with the current
/// drag value (`slider.dart:1621-1635`), never a new `onChanged`. The
/// native widget's drag-end final payload arrives after the picking
/// `PointerRelease` has already torn the gesture gate down, so without
/// carrying the suppression across the release that final payload
/// applies at the dragged-to position.
#[test]
fn tap_only_thumb_drag_release_does_not_jump() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

    let (press, drag_end, release) = thumb_press_scenario(
        false,
        false,
        Md3SliderAllowedInteraction::TapOnly,
        None,
        true,
    );
    assert!(
        (press.value - 0.2917).abs() < 0.001,
        "tapOnly press snaps to the tapped position (Flutter \
         `_startInteraction`, slider.dart:1587-1589), got {}",
        press.value
    );
    assert!(
        (drag_end.value - 0.2917).abs() < 0.001,
        "tapOnly drag is ignored, got {}",
        drag_end.value
    );
    assert!(
        (release.value - drag_end.value).abs() < f32::EPSILON,
        "tapOnly release must not jump to the drag-end position, \
         drag end {} release {}",
        drag_end.value,
        release.value
    );
    assert_eq!(
        release.changed,
        drag_end.changed + 1,
        "exactly the release commit follows the drag end, no change from \
         the suppressed final payload"
    );
    assert_eq!(
        release.value_changes.len(),
        drag_end.value_changes.len() + 1,
        "the native final payload still arrives once (suppressed here)"
    );
}

/// Range upper-thumb drag (Flutter `range_slider.dart:1410-1428` drags
/// only the selected end thumb; `_endInteraction` at 1431-1446 fires
/// `onChangeEnd` only): the release must not move the lower value. The
/// native drag-end final payload is computed from the lower value's
/// offset, so it applies to the start thumb if the upper-thumb
/// suppression is torn down by `PointerRelease` before it arrives.
#[test]
fn range_upper_thumb_drag_release_does_not_move_lower_value() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

    let (press, drag_end, release) = thumb_press_scenario(
        true,
        true,
        Md3SliderAllowedInteraction::TapAndSlide,
        None,
        true,
    );
    assert_eq!(press.value, 0.25, "upper press leaves the lower value");
    assert!(
        drag_end.range_end > 0.95,
        "the upper drag moved range_end toward the drag target, got {}",
        drag_end.range_end
    );
    assert_eq!(
        drag_end.value, 0.25,
        "lower value untouched during the drag"
    );
    assert_eq!(
        release.value, 0.25,
        "release must not jump the lower value (drag end range_end {}), got {}",
        drag_end.range_end, release.value
    );
    assert!(
        (release.range_end - drag_end.range_end).abs() < f32::EPSILON,
        "release leaves range_end at {}, got {}",
        drag_end.range_end,
        release.range_end
    );
}

/// `slideThumb` off-thumb (Flutter `slider.dart:1590-1594,1649-1657`):
/// a press on the track never starts the interaction, so neither the
/// drag nor the release may move the value. The release goes through
/// the same gate teardown as the `tapOnly` case above, so the native
/// drag-end final payload must stay suppressed there too.
#[test]
fn slide_thumb_track_drag_release_does_not_move_value() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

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
            .allowed_interaction(Md3SliderAllowedInteraction::SlideThumb)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let centre = settle_centre(&mut app, slider);
    // On the track, well left of the thumb (centre 72 dp from the box
    // edge at value 0.25) and outside its 48 dp overlay.
    let press_at = centre + bevy::math::Vec2::new(-90.0, 0.0);
    let value = |app: &App| {
        app.world()
            .get::<Md3SliderState>(slider)
            .expect("state")
            .value
    };
    move_mouse(&mut app, window, press_at);
    set_mouse_button(&mut app, window, true);
    assert_eq!(value(&app), 0.25, "off-thumb press starts nothing");
    for frac in [0.25_f32, 0.5, 0.75, 1.0] {
        let p = press_at.lerp(press_at + bevy::math::Vec2::new(40.0, 0.0), frac);
        move_mouse(&mut app, window, p);
    }
    assert_eq!(value(&app), 0.25, "off-thumb drag is ignored");
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(50));
    assert_eq!(value(&app), 0.25, "release must not jump either");
}

/// Discrete slider: pressing beside the centre snaps to the same
/// stop as the baseline with a single native payload.
#[test]
fn discrete_thumb_press_emits_one_payload() {
    use bevy_ui_material::components::selection::Md3SliderAllowedInteraction;

    let (press, _, release) = thumb_press_scenario(
        false,
        false,
        Md3SliderAllowedInteraction::TapAndSlide,
        Some(4),
        false,
    );
    assert!(press.hovered, "discrete thumb hover mirrors onto the root");
    assert_eq!(press.value, 0.25, "snap lands back on the same stop");
    assert_eq!(press.value_changes.len(), 1);
    assert_eq!(release.value_changes.len(), 1);
}
