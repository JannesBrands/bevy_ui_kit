//! WP-25-4 (NAV-12) stepper controls live-repaint tests, split from
//! `steppers.rs` for the 1,000-line limit.

use super::common::{children_of, spawn_ui, spawn_ui_frame, test_app, test_app_containment, tick};
use super::{click_pointer, subtree};

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::Node;
use bevy::ui::InteractionDisabled;

use bevy_ui_material::components::containment::{
    Md3Step, Md3StepCancelled, Md3StepContent, Md3StepContinue, Md3StepControlButton,
    Md3StepControlKind, Md3Stepper, Md3StepperAxis, Md3StepperScrollView, Md3StepperState,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3FocusRing};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::states::Md3Disabled;

/// Finds the stepper's single scroll container (local copy of the
/// `steppers.rs` helper, kept module-private there).
fn scroll_view_of(app: &App, stepper: Entity) -> Entity {
    subtree(app, stepper)
        .into_iter()
        .find(|entity| app.world().get::<Md3StepperScrollView>(*entity).is_some())
        .expect("stepper scroll view")
}

/// Finds every default controls button of `kind` below `root`, in
/// subtree (spawn) order (local copy of the `steppers.rs` helper).
fn control_buttons(app: &App, root: Entity, kind: Md3StepControlKind) -> Vec<Entity> {
    subtree(app, root)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3StepControlButton>(*entity)
                .is_some_and(|button| button.kind == kind)
        })
        .collect()
}

/// Observes the continue/cancel control events and records their
/// indices (local copy of the `steppers.rs` helper).
fn observe_controls(
    app: &mut App,
    entity: Entity,
) -> (Arc<Mutex<Vec<usize>>>, Arc<Mutex<Vec<usize>>>) {
    let continued = Arc::new(Mutex::new(Vec::new()));
    let cancelled = Arc::new(Mutex::new(Vec::new()));
    let continued_sink = Arc::clone(&continued);
    let cancelled_sink = Arc::clone(&cancelled);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3StepContinue>| {
            continued_sink
                .lock()
                .expect("continue log")
                .push(event.index);
        })
        .observe(move |event: On<Md3StepCancelled>| {
            cancelled_sink.lock().expect("cancel log").push(event.index);
        });
    (continued, cancelled)
}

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

/// WP-25-4 (NAV-12): the horizontal stepper's single shared controls
/// row (`stepper.dart:967`, built with `widget.currentStep` on every
/// rebuild) re-derives its disabled state from the live step index —
/// Continue disabled on the last step (3 of 3), Cancel on the first
/// (step 0) — in both directions, whether the step moved by a host
/// write or by activating a control.
#[test]
fn stepper_horizontal_controls_repaint_disabled_live_on_step_change() {
    let mut app = test_app();
    let stepper = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .step(Md3Step::new("One").content("First").active(true))
            .step(Md3Step::new("Two").content("Second"))
            .step(Md3Step::new("Three").content("Third"))
            .spawn(parent, theme)
    });
    let continues = control_buttons(&app, stepper, Md3StepControlKind::Continue);
    let cancels = control_buttons(&app, stepper, Md3StepControlKind::Cancel);
    assert_eq!(continues.len(), 1, "one shared horizontal controls row");
    assert_eq!(cancels.len(), 1, "one shared horizontal controls row");
    let (continue_log, cancel_log) = observe_controls(&mut app, stepper);
    let set_step = |app: &mut App, step: usize| {
        app.world_mut()
            .get_mut::<Md3StepperState>(stepper)
            .expect("stepper state")
            .current_step = step;
        app.update();
        app.update();
    };

    // Step 0 of 3: Continue enabled, Cancel disabled (spawn state).
    assert_control_disabled(&app, continues[0], false, "step 0 continue");
    assert_control_disabled(&app, cancels[0], true, "step 0 cancel");

    // Step 1 of 3: both enabled — Cancel must have been repainted live.
    set_step(&mut app, 1);
    assert_control_disabled(&app, continues[0], false, "step 1 continue");
    assert_control_disabled(&app, cancels[0], false, "step 1 cancel");

    // Step 2 of 3 (last): Continue repainted disabled, Cancel enabled.
    set_step(&mut app, 2);
    assert_control_disabled(&app, continues[0], true, "step 2 continue");
    assert_control_disabled(&app, cancels[0], false, "step 2 cancel");

    // The repainted-disabled Continue is inert, like a null
    // `onStepContinue` in Flutter (`stepper.dart:637`).
    click_pointer(&mut app, continues[0]);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("state")
            .current_step,
        2,
        "disabled Continue does not move the stepper"
    );
    assert!(
        continue_log.lock().expect("continue log").is_empty(),
        "disabled Continue reports nothing"
    );

    // The repainted-enabled Cancel moves back and reports the index
    // current at activation (step 2), then the row repaints again.
    click_pointer(&mut app, cancels[0]);
    assert_eq!(
        app.world()
            .get::<Md3StepperState>(stepper)
            .expect("state")
            .current_step,
        1
    );
    assert_eq!(cancel_log.lock().expect("cancel log").as_slice(), &[2]);
    app.update();
    assert_control_disabled(&app, continues[0], false, "back at step 1 continue");
    assert_control_disabled(&app, cancels[0], false, "back at step 1 cancel");

    // Returning to step 0 disables Cancel again.
    set_step(&mut app, 0);
    assert_control_disabled(&app, continues[0], false, "step 0 continue again");
    assert_control_disabled(&app, cancels[0], true, "step 0 cancel again");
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
