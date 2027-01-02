//! The two stepper cases, wired like their Flutter app.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_material::components::containment::{
    Md3Step, Md3StepCancelled, Md3StepContinue, Md3StepTapped, Md3Stepper, Md3StepperAxis,
    Md3StepperControls, Md3StepperState, Md3StepperSteps,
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
            .step(
                Md3Step::new("Account")
                    .content("Enter your name")
                    .active(true),
            )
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

type Steppers<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Md3StepperState,
        &'static mut Md3StepperSteps,
        &'static mut Md3StepperControls,
    ),
>;

/// `setState(() => _currentStep = target)` with `isActive: i == _currentStep`.
fn select_step(stepper: Entity, target: usize, steppers: &mut Steppers<'_, '_>) {
    let Ok((mut state, mut steps, mut controls)) = steppers.get_mut(stepper) else {
        return;
    };
    state.go_to(target);
    let current = state.current_step;
    for (index, step) in steps.0.iter_mut().enumerate() {
        step.active = index == current;
    }
    *controls = stepper_controls(current);
}

fn wire_stepper(commands: &mut Commands<'_, '_>, stepper: Entity) {
    commands
        .entity(stepper)
        .observe(|event: On<Md3StepTapped>, mut steppers: Steppers<'_, '_>| {
            select_step(event.entity, event.index, &mut steppers);
        })
        .observe(
            |event: On<Md3StepContinue>, mut steppers: Steppers<'_, '_>| {
                select_step(event.entity, event.index + 1, &mut steppers);
            },
        )
        .observe(
            |event: On<Md3StepCancelled>, mut steppers: Steppers<'_, '_>| {
                select_step(event.entity, event.index.saturating_sub(1), &mut steppers);
            },
        );
}
