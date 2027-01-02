//! The two stepper cases.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_material::components::containment::{
    Md3Step, Md3StepCancelled, Md3StepContinue, Md3StepTapped, Md3Stepper, Md3StepperAxis,
    Md3StepperControls, Md3StepperState,
};
use bevy_ui_material::foundations::theme::Md3Theme;

/// Spawns the two-step stepper of both cases under `root`.
pub(crate) fn spawn_stepper(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &Md3Theme,
    axis: Md3StepperAxis,
) {
    commands.entity(root).with_children(|parent| {
        let stepper = Md3Stepper::new()
            .axis(axis)
            .controls_enabled(stepper_controls(0))
            .step(Md3Step::new("Account").content("Enter your name"))
            .step(Md3Step::new("Address").content("Enter your address"))
            .spawn(parent, theme);
        wire_stepper(&mut parent.commands(), stepper);
    });
}

/// The stepper cases pass `onStepContinue`/`onStepCancel` only where
/// there is a step to go to.
const fn stepper_controls(step: usize) -> Md3StepperControls {
    Md3StepperControls {
        continue_enabled: step == 0,
        cancel_enabled: step > 0,
    }
}

/// Keeps the controls of a two-step stepper in step with its state.
fn wire_stepper(commands: &mut Commands<'_, '_>, stepper: Entity) {
    let sync =
        |entity: Entity,
         steppers: &mut Query<'_, '_, (&Md3StepperState, &mut Md3StepperControls)>| {
            if let Ok((state, mut controls)) = steppers.get_mut(entity) {
                *controls = stepper_controls(state.current_step);
            }
        };
    commands
        .entity(stepper)
        .observe(
            move |event: On<Md3StepTapped>,
                  mut steppers: Query<'_, '_, (&Md3StepperState, &mut Md3StepperControls)>| {
                sync(event.entity, &mut steppers);
            },
        )
        .observe(
            move |event: On<Md3StepContinue>,
                  mut steppers: Query<'_, '_, (&Md3StepperState, &mut Md3StepperControls)>| {
                sync(event.entity, &mut steppers);
            },
        )
        .observe(
            move |event: On<Md3StepCancelled>,
                  mut steppers: Query<'_, '_, (&Md3StepperState, &mut Md3StepperControls)>| {
                sync(event.entity, &mut steppers);
            },
        );
}
