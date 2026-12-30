//! Real-touch hover residue (#349): a tap must never leave hover or
//! focus-highlight state, for the toggles and for the other
//! `Md3InteractionState`-driven surfaces (button, chip, list tile).
//!
//! Input travels the genuine picking path (`TouchInput` window events
//! through `PointerInputPlugin`, UI backend hits, press, release,
//! pointer despawn); nothing is set on the widgets by hand.

use super::common::{children_of, current_theme, interaction, root, spawn_ui_frame, tick};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Vec2;
use bevy::window::WindowEvent;

use bevy_ui_material::components::actions::buttons::Md3CommonButton;
use bevy_ui_material::components::containment::Md3ListItem;
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3Chip, Md3ChipKind, Md3RadioButton, Md3Switch,
};

fn picking_app() -> (App, Entity) {
    use bevy::picking::pointer::PointerId;
    let mut app = super::common::test_app_with_ui();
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
    (app, window)
}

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

fn settle(app: &mut App, entity: Entity) -> Vec2 {
    let mut centre = centre_of(app, entity);
    for _ in 0..30 {
        app.update();
        let next = centre_of(app, entity);
        if next == centre {
            break;
        }
        centre = next;
    }
    centre
}

fn touch(app: &mut App, window: Entity, phase: TouchPhase, position: Vec2) {
    touch_with_id(app, window, phase, position, 42);
}

fn touch_with_id(app: &mut App, window: Entity, phase: TouchPhase, position: Vec2, id: u64) {
    // Both channels the winit backend writes: picking reads the
    // `WindowEvent`, pointer despawn reads the typed message.
    let input = TouchInput {
        phase,
        position,
        window,
        force: None,
        id,
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::TouchInput(input));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<TouchInput>>()
        .write(input);
}

fn mouse_move(app: &mut App, window: Entity, position: Vec2) {
    let moved = bevy::window::CursorMoved {
        window,
        position,
        delta: Some(Vec2::ZERO),
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::CursorMoved(moved.clone()));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::window::CursorMoved>>()
        .write(moved);
}

/// A full touch tap on `entity`: pressed (never hovered, never
/// focus-highlighted) while the finger is down, and nothing left
/// after it lifts and the reactions settle.
fn assert_no_touch_hover(app: &mut App, window: Entity, entity: Entity, label: &str) {
    let centre = settle(app, entity);
    touch(app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    let state = interaction(app, entity);
    assert!(state.pressed, "{label}: touch press is pressed");
    assert!(!state.hovered, "{label}: touch press must not hover");
    touch(app, window, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    let state = interaction(app, entity);
    assert!(!state.hovered, "{label}: no hover after touch release");
    assert!(!state.pressed, "{label}: no press after touch release");
    tick(app, Duration::from_millis(500));
    for _ in 0..3 {
        app.update();
    }
    let state = interaction(app, entity);
    assert!(!state.hovered, "{label}: no hover after settling");
}

/// The toggle reaction disc at rest: no child carries the full
/// 40 dp splash diameter a hover or focus highlight would paint
/// (`TOGGLE_REACTION_RADIUS_DP` = 20 dp on every toggle).
fn assert_no_full_disc(app: &App, entity: Entity, label: &str) {
    use bevy::prelude::Node;
    use bevy::ui::Val;
    let full = children_of(app, entity).iter().copied().any(|child| {
        matches!(
            app.world().get::<Node>(child).map(|node| node.width),
            Some(Val::Px(width)) if (width - 40.0).abs() < 1e-3
        )
    });
    assert!(!full, "{label}: no full-size reaction disc at rest");
}

#[test]
fn touch_tap_leaves_no_hover_on_checkbox() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_no_touch_hover(&mut app, window, checkbox, "checkbox");
    assert_no_full_disc(&app, checkbox, "checkbox");
}

#[test]
fn touch_tap_leaves_no_hover_on_radio() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_no_touch_hover(&mut app, window, radio, "radio");
    assert_no_full_disc(&app, radio, "radio");
}

#[test]
fn touch_tap_leaves_no_hover_on_switch() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_no_touch_hover(&mut app, window, switch, "switch");
    assert_no_full_disc(&app, switch, "switch");
}

#[test]
fn touch_tap_leaves_no_hover_on_button() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Tap").spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_no_touch_hover(&mut app, window, button, "button");
}

#[test]
fn touch_tap_leaves_no_hover_on_chip() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Tag", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_no_touch_hover(&mut app, window, chip, "chip");
}

#[test]
fn touch_tap_leaves_no_hover_on_list_tile() {
    let (mut app, window) = picking_app();
    let item = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .headline("Task")
            .spawn(parent, theme)
    });
    assert_no_touch_hover(&mut app, window, item, "list tile");
}

/// A mouse already hovering a control keeps its hover while a finger
/// presses the same control, and after the finger lifts; the mouse
/// leaving afterwards clears it.
#[test]
fn mouse_hover_survives_a_simultaneous_touch() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let centre = settle(&mut app, checkbox);
    mouse_move(&mut app, window, centre);
    for _ in 0..4 {
        app.update();
    }
    assert!(
        interaction(&app, checkbox).hovered,
        "mouse hovers the checkbox"
    );

    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    let state = interaction(&app, checkbox);
    assert!(state.pressed, "the touch press still registers");
    assert!(state.hovered, "the mouse hover stands through the touch");

    touch(&mut app, window, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    let state = interaction(&app, checkbox);
    assert!(!state.pressed, "the touch press is gone");
    assert!(state.hovered, "the mouse hover survives the touch release");

    mouse_move(&mut app, window, Vec2::new(-10_000.0, -10_000.0));
    for _ in 0..4 {
        app.update();
    }
    assert!(
        !interaction(&app, checkbox).hovered,
        "the mouse leaving clears the hover"
    );
}

/// After a touch tap, a later mouse move onto the same control
/// hovers it normally (touch-then-mouse switching).
#[test]
fn mouse_hover_after_touch_tap() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_no_touch_hover(&mut app, window, checkbox, "checkbox");

    let centre = settle(&mut app, checkbox);
    mouse_move(&mut app, window, centre);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(
        app.world().entity(checkbox).get::<PickingInteraction>(),
        Some(&PickingInteraction::Hovered),
        "the mouse move hovers the previously touched checkbox"
    );
    assert!(
        interaction(&app, checkbox).hovered,
        "the mirrored state hovers after the touch"
    );
}

/// Two fingers on two controls: each press registers, neither
/// hovers, and releasing one finger does not disturb the other.
#[test]
fn multi_touch_presses_hover_neither() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let first = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let second = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let first_centre = settle(&mut app, first);
    let second_centre = settle(&mut app, second);
    touch_with_id(&mut app, window, TouchPhase::Started, first_centre, 1);
    touch_with_id(&mut app, window, TouchPhase::Started, second_centre, 2);
    app.update();
    app.update();
    for (entity, label) in [(first, "first"), (second, "second")] {
        let state = interaction(&app, entity);
        assert!(state.pressed, "{label} finger presses");
        assert!(!state.hovered, "{label} finger never hovers");
    }

    touch_with_id(&mut app, window, TouchPhase::Ended, first_centre, 1);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        !interaction(&app, first).pressed,
        "the released finger's press clears"
    );
    assert!(
        interaction(&app, second).pressed,
        "the other finger is still down"
    );

    touch_with_id(&mut app, window, TouchPhase::Ended, second_centre, 2);
    for _ in 0..3 {
        app.update();
    }
    for (entity, label) in [(first, "first"), (second, "second")] {
        let state = interaction(&app, entity);
        assert!(!state.pressed && !state.hovered, "{label} settles clean");
    }
}

/// A cancelled touch leaves no press and no hover behind.
#[test]
fn touch_cancel_leaves_no_hover() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let centre = settle(&mut app, checkbox);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    assert!(
        interaction(&app, checkbox).pressed,
        "the touch press registers first"
    );
    touch(&mut app, window, TouchPhase::Canceled, centre);
    for _ in 0..3 {
        app.update();
    }
    let state = interaction(&app, checkbox);
    assert!(!state.pressed, "the cancel clears the press");
    assert!(!state.hovered, "the cancel leaves no hover");
    tick(&mut app, Duration::from_millis(200));
    assert!(
        !interaction(&app, checkbox).hovered,
        "no hover grows back after the cancel"
    );
}

/// A finger that slides far off the control and lifts there leaves
/// no hover on the control it started on.
#[test]
fn touch_slide_off_leaves_no_hover() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let centre = settle(&mut app, checkbox);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    let away = centre + Vec2::new(400.0, 400.0);
    touch(&mut app, window, TouchPhase::Moved, away);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        !interaction(&app, checkbox).hovered,
        "sliding off never hovers"
    );
    touch(&mut app, window, TouchPhase::Ended, away);
    for _ in 0..3 {
        app.update();
    }
    let state = interaction(&app, checkbox);
    assert!(!state.hovered, "no hover after lifting off");
    assert!(!state.pressed, "no press survives the slide-off release");
}

/// Despawning the touched control mid-touch must not panic, poison
/// the next control, or resurrect hover state.
#[test]
fn despawn_during_touch_leaves_no_hover() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let other = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let centre = settle(&mut app, checkbox);
    touch(&mut app, window, TouchPhase::Started, centre);
    app.update();
    app.update();
    assert!(
        interaction(&app, checkbox).pressed,
        "the touch press registers before the despawn"
    );
    app.world_mut().despawn(checkbox);
    app.update();
    touch(&mut app, window, TouchPhase::Ended, centre);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        !interaction(&app, other).hovered && !interaction(&app, other).pressed,
        "the surviving control is untouched by the despawned one's touch"
    );
    assert_no_touch_hover(&mut app, window, other, "surviving checkbox");
}

/// After a touch tap settles, idle frames write nothing on the
/// toggle: no change ticks on the interaction state, the disc node,
/// or its background.
#[test]
fn settled_toggle_is_not_rewritten_on_idle_frames() {
    use bevy::app::Last;
    use bevy::ecs::query::Changed;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::{Query, ResMut};
    use bevy::prelude::Node;
    use bevy::ui::BackgroundColor;

    use bevy_ui_material::core::interaction::Md3InteractionState;

    #[derive(Resource, Default)]
    struct IdleProbe {
        targets: Vec<Entity>,
        changed: Vec<Entity>,
    }

    fn probe(
        mut probe: ResMut<IdleProbe>,
        changed: Query<
            Entity,
            bevy::ecs::query::Or<(
                Changed<Md3InteractionState>,
                Changed<Node>,
                Changed<BackgroundColor>,
            )>,
        >,
    ) {
        probe.changed.clear();
        for entity in &changed {
            if probe.targets.contains(&entity) {
                probe.changed.push(entity);
            }
        }
    }

    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_no_touch_hover(&mut app, window, checkbox, "checkbox");

    app.init_resource::<IdleProbe>();
    app.add_systems(Last, probe);
    let mut targets = vec![checkbox];
    targets.extend(super::descendants(&app, checkbox));
    app.world_mut().resource_mut::<IdleProbe>().targets = targets;
    // Settle probe registration itself, then measure.
    app.update();
    app.world_mut().resource_mut::<IdleProbe>().changed.clear();
    for _ in 0..5 {
        app.update();
    }
    assert!(
        app.world().resource::<IdleProbe>().changed.is_empty(),
        "idle zero-time frames rewrite nothing, got {:?}",
        app.world().resource::<IdleProbe>().changed
    );
    tick(&mut app, Duration::from_millis(100));
    assert!(
        app.world().resource::<IdleProbe>().changed.is_empty(),
        "an idle ticking frame rewrites nothing, got {:?}",
        app.world().resource::<IdleProbe>().changed
    );
}

/// The thumb child of a switch: the only painted child smaller
/// than the track (16 dp at rest, transitional size mid-travel);
/// the reaction disc is 0-sized at rest and the outline unpainted.
fn switch_thumb_color(app: &App, switch: Entity) -> bevy::color::Color {
    use bevy::prelude::Node;
    use bevy::ui::{BackgroundColor, Val};
    super::descendants(app, switch)
        .into_iter()
        .find_map(|child| {
            let node = app.world().get::<Node>(child)?;
            let thumb_sized = matches!(node.width, Val::Px(width) if (1.0..40.0).contains(&width))
                && matches!(node.height, Val::Px(height) if (1.0..30.0).contains(&height));
            if thumb_sized {
                let color = app.world().get::<BackgroundColor>(child)?.0;
                (color != bevy::color::Color::NONE).then_some(color)
            } else {
                None
            }
        })
        .expect("switch thumb child")
}

/// Paints of `entity`'s subtree after a focus-highlight flip: the
/// policy gate change alone (no state/interaction change) must
/// repaint the focused toggle whose paint reads `focused`.
fn focused_toggle(app: &mut App, entity: Entity) {
    use bevy::input_focus::{FocusCause, InputFocus};
    app.world_mut().init_resource::<InputFocus>();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
    app.update();
    app.update();
    assert!(
        interaction(app, entity).focused,
        "the toggle holds raw focus"
    );
}

#[test]
fn switch_thumb_repaints_when_focus_highlight_flips() {
    use bevy_ui_material::core::a11y::Md3FocusRingPolicy;

    let (mut app, _window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    settle(&mut app, switch);
    focused_toggle(&mut app, switch);
    let focused_color = switch_thumb_color(&app, switch);

    // A pointer press elsewhere flips the highlight mode to touch:
    // the thumb must shed its focused colour even though neither the
    // switch state nor its interaction state changed.
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    for _ in 0..3 {
        app.update();
    }
    let resting_color = switch_thumb_color(&app, switch);
    assert_ne!(
        resting_color, focused_color,
        "the thumb sheds its focused colour when the highlight flips off"
    );

    // A key press flips it back: the focused colour returns.
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = false;
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        switch_thumb_color(&app, switch),
        focused_color,
        "the thumb regains its focused colour on the flip back"
    );
}

#[test]
fn checkbox_border_repaints_when_focus_highlight_flips() {
    use bevy::ui::BorderColor;
    use bevy_ui_material::core::a11y::Md3FocusRingPolicy;

    let (mut app, _window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    settle(&mut app, checkbox);
    focused_toggle(&mut app, checkbox);
    let border_colors = |app: &App| -> Vec<bevy::color::Color> {
        super::descendants(app, checkbox)
            .into_iter()
            .filter_map(|child| app.world().get::<BorderColor>(child))
            .map(|border| border.top)
            .filter(|color| *color != bevy::color::Color::NONE)
            .collect()
    };
    let focused_colors = border_colors(&app);
    assert!(!focused_colors.is_empty(), "the checkbox paints a border");

    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    for _ in 0..3 {
        app.update();
    }
    assert_ne!(
        border_colors(&app),
        focused_colors,
        "the checkbox border sheds its focused colour on the flip"
    );
}

#[test]
fn radio_ring_repaints_when_focus_highlight_flips() {
    use bevy::ui::BorderColor;
    use bevy_ui_material::core::a11y::Md3FocusRingPolicy;

    let (mut app, _window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let radio = {
        let mut commands = app.world_mut().commands();
        let group = commands
            .spawn((
                bevy::prelude::Node::default(),
                bevy_ui_material::components::selection::Md3RadioGroupState::new(1),
                bevy::ecs::hierarchy::ChildOf(parent),
            ))
            .id();
        Md3RadioButton::new(0)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    app.update();
    settle(&mut app, radio);
    focused_toggle(&mut app, radio);
    let ring_colors = |app: &App| -> Vec<bevy::color::Color> {
        super::descendants(app, radio)
            .into_iter()
            .filter_map(|child| app.world().get::<BorderColor>(child))
            .map(|border| border.top)
            .filter(|color| *color != bevy::color::Color::NONE)
            .collect()
    };
    let focused_colors = ring_colors(&app);
    assert!(!focused_colors.is_empty(), "the radio paints a ring");

    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    for _ in 0..3 {
        app.update();
    }
    assert_ne!(
        ring_colors(&app),
        focused_colors,
        "the radio ring sheds its focused colour on the flip"
    );
}

/// Mid-travel, the animated switch thumb colour must already use the
/// resting tokens when focus highlight is suppressed: a focused
/// switch toggled under touch mode colours its travelling thumb
/// exactly like an unfocused one.
#[test]
fn switch_thumb_colour_mid_travel_ignores_suppressed_focus() {
    use bevy::ui_widgets::Activate;
    use bevy_ui_material::core::a11y::Md3FocusRingPolicy;

    let (mut app, _window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let focused = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    settle(&mut app, plain);
    settle(&mut app, focused);
    focused_toggle(&mut app, focused);
    // Touch highlight mode: focused paint suppressed.
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;

    for entity in [plain, focused] {
        app.world_mut().trigger(Activate { entity });
    }
    app.update();
    // Half-way through the 300 ms thumb travel both thumbs lerp
    // between the same resting tokens.
    tick(&mut app, Duration::from_millis(150));
    app.update();
    assert_eq!(
        switch_thumb_color(&app, focused),
        switch_thumb_color(&app, plain),
        "mid-travel thumb colours match: suppressed focus adds no tint"
    );
}
