//! WP-25-4 (NAV-12) stepper controls live-repaint tests, split from
//! `steppers.rs` for the 1,000-line limit.

use super::common::{
    children_of, press_key_chord, spawn_ui, spawn_ui_frame, test_app, test_app_containment,
    test_app_with_keyboard, tick,
};
use super::helpers::{control_buttons, follow_events, observe_controls, scroll_view_of};
use super::{click_pointer, subtree};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::Add;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::Node;
use bevy::ui::InteractionDisabled;
use bevy::ui::widget::Text;

use bevy_ui_foundation::EnsureVisible;
use bevy_ui_material::components::containment::{
    Md3Step, Md3StepContent, Md3StepControlKind, Md3StepHeader, Md3StepState, Md3Stepper,
    Md3StepperAxis, Md3StepperControls, Md3StepperState, Md3StepperSteps,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3FocusRing};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::states::Md3Disabled;

/// Asserts the full disabled repaint surface of one default control:
/// the `Md3Disabled`/`InteractionDisabled` gate components against the
/// `TabIndex`/`Md3FocusRing` focus components, plus the a11y and
/// interaction mirrors — exactly the pair spawn stamps.
fn assert_control_disabled(app: &App, entity: Entity, disabled: bool, context: &str) {
    assert_eq!(
        app.world().get::<Md3Disabled>(entity).is_some(),
        disabled,
        "{context}: Md3Disabled presence"
    );
    assert_eq!(
        app.world().get::<InteractionDisabled>(entity).is_some(),
        disabled,
        "{context}: InteractionDisabled presence"
    );
    assert_eq!(
        app.world().get::<TabIndex>(entity).is_some(),
        !disabled,
        "{context}: TabIndex presence"
    );
    assert_eq!(
        app.world().get::<Md3FocusRing>(entity).is_some(),
        !disabled,
        "{context}: Md3FocusRing presence"
    );
    assert_eq!(
        app.world()
            .get::<Md3A11yMeta>(entity)
            .expect("control a11y meta")
            .disabled,
        disabled,
        "{context}: a11y disabled mirror"
    );
    assert_eq!(
        app.world()
            .get::<Md3InteractionState>(entity)
            .expect("control interaction state")
            .disabled,
        disabled,
        "{context}: interaction disabled mirror"
    );
}

/// #414: both default controls are enabled on every step, so an app can
/// finish with Continue on the last step; it disables them through
/// `Md3StepperControls`, at spawn or later, in both layouts.
#[test]
fn stepper_controls_follow_the_enabled_component() {
    for axis in [Md3StepperAxis::Vertical, Md3StepperAxis::Horizontal] {
        let mut app = test_app();
        let stepper = spawn_ui_frame(&mut app, |parent, theme| {
            Md3Stepper::new()
                .axis(axis)
                .controls_enabled(Md3StepperControls {
                    continue_enabled: true,
                    cancel_enabled: false,
                })
                .step(Md3Step::new("One").content("First"))
                .step(Md3Step::new("Two").content("Second"))
                .spawn(parent, theme)
        });
        let continues = control_buttons(&app, stepper, Md3StepControlKind::Continue);
        let cancels = control_buttons(&app, stepper, Md3StepControlKind::Cancel);
        let (continue_log, cancel_log) = observe_controls(&mut app, stepper);
        for entity in &cancels {
            assert_control_disabled(&app, *entity, true, "spawned disabled");
        }

        // Continue on the last step reports.
        app.world_mut()
            .get_mut::<Md3StepperState>(stepper)
            .expect("stepper state")
            .current_step = 1;
        app.update();
        let last = *continues.last().expect("continue");
        assert_control_disabled(&app, last, false, "last step continue");
        click_pointer(&mut app, last);
        assert_eq!(continue_log.lock().expect("continue log").as_slice(), &[1]);

        let set = |app: &mut App, continue_enabled: bool, cancel_enabled: bool| {
            *app.world_mut()
                .get_mut::<Md3StepperControls>(stepper)
                .expect("controls") = Md3StepperControls {
                continue_enabled,
                cancel_enabled,
            };
            app.update();
            app.update();
        };
        set(&mut app, false, true);
        assert_control_disabled(&app, last, true, "disabled later");
        click_pointer(&mut app, last);
        assert_eq!(continue_log.lock().expect("continue log").as_slice(), &[1]);
        for entity in &cancels {
            assert_control_disabled(&app, *entity, false, "enabled later");
        }
        click_pointer(&mut app, *cancels.last().expect("cancel"));
        assert_eq!(cancel_log.lock().expect("cancel log").as_slice(), &[1]);
    }
}

/// #413: the controls of collapsed steps are not reachable with the
/// keyboard, and focus leaves a body that collapses.
#[test]
fn stepper_collapsed_bodies_are_out_of_the_tab_order() {
    let mut app = test_app_with_keyboard();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First"))
            .step(Md3Step::new("Two").content("Second"))
            .step(Md3Step::new("Three").content("Third"))
            .spawn(parent, theme)
    });
    let continues = control_buttons(&app, stepper, Md3StepControlKind::Continue);
    let cancels = control_buttons(&app, stepper, Md3StepControlKind::Cancel);
    follow_events(&mut app, stepper);
    app.update();
    let mut reached = Vec::new();
    for _ in 0..8 {
        press_key_chord(&mut app, KeyCode::Tab, false);
        reached.extend(app.world().resource::<InputFocus>().get());
    }
    assert!(reached.contains(&continues[0]) && reached.contains(&cancels[0]));
    for hidden in continues[1..].iter().chain(&cancels[1..]) {
        assert!(!reached.contains(hidden), "focus reached a collapsed body");
    }

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(continues[0], FocusCause::Navigated);
    press_key_chord(&mut app, KeyCode::Enter, false);
    for _ in 0..3 {
        app.update();
    }
    let state = app.world().get::<Md3StepperState>(stepper).expect("state");
    assert_eq!(state.current_step, 1);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "focus leaves the collapsed body"
    );
}

/// WP-25-4 (NAV-12): a vertical stepper's custom-controls entity
/// follows the active step into its body (Flutter rebuilds
/// `controlsBuilder` per step, `stepper.dart:600-611, 830`) instead of
/// staying trapped in the spawn-active body after the first step
/// change; the horizontal shared row keeps its single mount below the
/// panels.
#[test]
fn stepper_vertical_custom_controls_follow_active_step_body() {
    let mut app = test_app_containment(Duration::ZERO);
    let custom = app.world_mut().spawn(Node::default()).id();
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .custom_controls(custom)
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .step(Md3Step::new("Three").content("Third"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let body_of = |app: &App, root: Entity, step: usize| {
        subtree(app, root).into_iter().find(|entity| {
            app.world()
                .get::<Md3StepContent>(*entity)
                .is_some_and(|content| content.0 == step)
        })
    };
    let custom_parent = |app: &App| {
        app.world()
            .get::<ChildOf>(custom)
            .expect("custom controls mounted")
            .parent()
    };
    assert_eq!(
        custom_parent(&app),
        body_of(&app, stepper, 0).expect("step 0 body"),
        "spawn-active step 0 hosts the custom controls"
    );

    let set_step = |app: &mut App, step: usize| {
        app.world_mut()
            .get_mut::<Md3StepperState>(stepper)
            .expect("stepper state")
            .current_step = step;
        tick(app, Duration::ZERO);
        tick(app, Duration::from_millis(200));
    };
    set_step(&mut app, 2);
    assert_eq!(
        custom_parent(&app),
        body_of(&app, stepper, 2).expect("step 2 body"),
        "custom controls follow into the step 2 body"
    );
    assert!(
        children_of(&app, body_of(&app, stepper, 2).expect("step 2 body")).contains(&custom),
        "custom controls are a child of the step 2 body"
    );

    set_step(&mut app, 1);
    assert_eq!(
        custom_parent(&app),
        body_of(&app, stepper, 1).expect("step 1 body"),
        "custom controls follow back into the step 1 body"
    );

    // Horizontal: the custom row mounts once below the panels and a
    // step change does not move it.
    let custom_horizontal = app.world_mut().spawn(Node::default()).id();
    let horizontal = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .custom_controls(custom_horizontal)
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);
    let panels = scroll_view_of(&app, horizontal);
    let horizontal_parent = |app: &App| {
        app.world()
            .get::<ChildOf>(custom_horizontal)
            .expect("horizontal custom controls mounted")
            .parent()
    };
    assert_eq!(horizontal_parent(&app), panels);
    app.world_mut()
        .get_mut::<Md3StepperState>(horizontal)
        .expect("horizontal stepper state")
        .current_step = 1;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        horizontal_parent(&app),
        panels,
        "horizontal custom controls stay in the shared row"
    );
}

/// #415/#416: `active` only paints, and a state the app writes later
/// rebuilds the step.
#[test]
fn stepper_follows_runtime_status() {
    let mut app = test_app_containment(Duration::ZERO);
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .current_step(1)
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("state")
            .current_step,
        1,
        "active does not select the step"
    );
    let header = |app: &App, index: usize| {
        subtree(app, stepper)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3StepHeader>(*entity)
                    .is_some_and(|header| header.0 == index)
            })
            .expect("header")
    };
    let texts = |app: &App, index: usize| -> Vec<String> {
        subtree(app, header(app, index))
            .into_iter()
            .filter_map(|entity| app.world().get::<Text>(entity).map(|text| text.0.clone()))
            .collect()
    };
    let spawned = texts(&app, 0);
    assert_eq!(spawned, ["One", "1"]);

    let set_state = |app: &mut App, state: Md3StepState| {
        app.world_mut()
            .get_mut::<Md3StepperSteps>(stepper)
            .expect("steps")
            .0[0]
            .state = state;
        app.update();
        app.update();
    };
    set_state(&mut app, Md3StepState::Disabled);
    assert_eq!(texts(&app, 0), spawned, "one marker, in the same place");
    assert!(app.world().get::<Md3Disabled>(header(&app, 0)).is_some());
    assert!(app.world().get::<TabIndex>(header(&app, 0)).is_none());

    set_state(&mut app, Md3StepState::Error);
    assert_eq!(texts(&app, 0).len(), 2, "the warning glyph replaces 1");
    assert!(!texts(&app, 0).contains(&"1".to_owned()));
    assert!(app.world().get::<Md3Disabled>(header(&app, 0)).is_none());
    assert!(app.world().get::<TabIndex>(header(&app, 0)).is_some());
}

/// Headers that asked to be scrolled into view.
#[derive(Resource, Default)]
struct ScrollRequests(Vec<Entity>);

/// #416: tapping a vertical header scrolls it into view
/// (`Scrollable.ensureVisible`); a horizontal one does not.
#[test]
fn stepper_vertical_header_tap_scrolls_into_view() {
    for (axis, scrolls) in [
        (Md3StepperAxis::Vertical, true),
        (Md3StepperAxis::Horizontal, false),
    ] {
        let mut app = test_app_containment(Duration::ZERO);
        app.init_resource::<ScrollRequests>().add_observer(
            |added: On<Add<EnsureVisible>>, mut requests: ResMut<ScrollRequests>| {
                requests.0.push(added.entity);
            },
        );
        let stepper = spawn_ui_frame(&mut app, |parent, theme| {
            Md3Stepper::new()
                .axis(axis)
                .step(Md3Step::new("One").content("First"))
                .step(Md3Step::new("Two").content("Second"))
                .spawn(parent, theme)
        });
        let header = subtree(&app, stepper)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Md3StepHeader>(*entity)
                    .is_some_and(|header| header.0 == 1)
            })
            .expect("second header");
        click_pointer(&mut app, header);
        let expected = if scrolls { vec![header] } else { Vec::new() };
        assert_eq!(app.world().resource::<ScrollRequests>().0, expected);
    }
}
