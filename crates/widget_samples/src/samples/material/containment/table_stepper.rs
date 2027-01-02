//! Data table and stepper samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::containment::{
    Md3DataRow, Md3DataTable, Md3DataTableCell, Md3Step, Md3StepCancelled, Md3StepContinue,
    Md3StepState, Md3StepTapped, Md3Stepper, Md3StepperAxis, Md3StepperControls, Md3StepperState,
    Md3StepperSteps,
};
use bevy_ui_material::core::events::Activate;

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-X12: a sortable data table with text and numeric columns, a selected
/// row, sort arrow, and heading activation reporting.
pub(super) fn spawn_data_table(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3DataTable",
        "A Material data table with text and numeric columns, row dividers, a selected row, and sortable headings with an animated sort arrow.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a column heading to sort the rows and toggle the sort arrow.",
    );

    let _ = cx.commands.add_observer(
        move |activate: On<Activate>,
              cells: Query<&Md3DataTableCell>,
              mut texts: Query<&mut Text>| {
            if let Ok(cell) = cells.get(activate.entity)
                && cell.row.is_none()
            {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Sorting by column {}", cell.column + 1),
                );
            }
        },
    );

    let section = helpers::section(cx, page, "Nutrition table");
    helpers::caption(
        cx,
        section,
        "Text and numeric columns; the Cupcake row starts selected.",
    );
    let theme = cx.md3_theme;
    cx.commands.entity(section).with_children(|spawner| {
        let _ = Md3DataTable::new()
            .label("Dessert nutrition")
            .column("Dessert")
            .numeric_column("Calories")
            .numeric_column("Fat (g)")
            .numeric_column("Carbs (g)")
            .row_spec(Md3DataRow::new(["Cupcake", "305", "5", "45"]).selected(true))
            .row(["Eclair", "262", "16", "52"])
            .row(["Frozen yoghurt", "159", "6", "24"])
            .row(["Pudding", "237", "9", "48"])
            .sort(0, true)
            .spawn(spawner, theme);
    });
}

/// Observes `stepper` to report continue, cancel, and tap events in `status` under `label`.
fn observe_stepper(
    cx: &mut SampleContext<'_, '_, '_>,
    stepper: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(stepper).observe(
        move |event: On<Md3StepContinue>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("{label}: continued from step {}", event.index + 1),
            );
        },
    );
    cx.commands.entity(stepper).observe(
        move |event: On<Md3StepCancelled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("{label}: cancelled back from step {}", event.index + 1),
            );
        },
    );
    cx.commands.entity(stepper).observe(
        move |event: On<Md3StepTapped>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("{label}: tapped step {}", event.index + 1),
            );
        },
    );
}

/// Moves `stepper` to `target`, which the stepper only reports: steps up to
/// it are painted active, and Cancel is enabled after the first step.
fn select_step(
    stepper: Entity,
    target: usize,
    steppers: &mut Query<(
        &mut Md3StepperState,
        &mut Md3StepperSteps,
        &mut Md3StepperControls,
    )>,
) {
    let Ok((mut state, mut steps, mut controls)) = steppers.get_mut(stepper) else {
        return;
    };
    state.go_to(target);
    let current = state.current_step;
    for (index, step) in steps.0.iter_mut().enumerate() {
        step.active = index <= current;
    }
    controls.cancel_enabled = current > 0;
}

/// The app's side of the stepper: selects the step each event asks for.
fn drive_stepper(cx: &mut SampleContext<'_, '_, '_>, stepper: Entity) {
    cx.commands
        .entity(stepper)
        .observe(
            |event: On<Md3StepTapped>,
             mut steppers: Query<(
                &mut Md3StepperState,
                &mut Md3StepperSteps,
                &mut Md3StepperControls,
            )>| select_step(event.entity, event.index, &mut steppers),
        )
        .observe(
            |event: On<Md3StepContinue>,
             mut steppers: Query<(
                &mut Md3StepperState,
                &mut Md3StepperSteps,
                &mut Md3StepperControls,
            )>| select_step(event.entity, event.index + 1, &mut steppers),
        )
        .observe(
            |event: On<Md3StepCancelled>,
             mut steppers: Query<(
                &mut Md3StepperState,
                &mut Md3StepperSteps,
                &mut Md3StepperControls,
            )>| {
                select_step(event.entity, event.index.saturating_sub(1), &mut steppers);
            },
        );
}

/// MD3-X13: vertical and horizontal steppers across indexed, editing,
/// complete, error, and disabled states with live step controls.
pub(super) fn spawn_stepper(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Stepper",
        "Vertical and horizontal steppers with indexed, editing, complete, error, and disabled steps, default controls, and tap/continue events.",
    );
    let status = helpers::status(
        cx,
        page,
        "Use the Continue/Cancel controls or tap a step header to move between steps.",
    );

    let vertical_section = helpers::section(cx, page, "Vertical stepper");
    helpers::caption(
        cx,
        vertical_section,
        "Default Continue and Cancel controls appear in the active step body.",
    );
    let vertical_column = helpers::column(cx, vertical_section);
    let theme = cx.md3_theme;
    let mut vertical = Entity::PLACEHOLDER;
    cx.commands
        .entity(vertical_column)
        .with_children(|spawner| {
            vertical = Md3Stepper::new()
                .label("Checkout steps")
                .current_step(0)
                .controls_enabled(Md3StepperControls {
                    continue_enabled: true,
                    cancel_enabled: false,
                })
                .step(
                    Md3Step::new("Address")
                        .subtitle("Active step")
                        .content("Street, city, and postal code.")
                        .state(Md3StepState::Editing)
                        .active(true),
                )
                .step(
                    Md3Step::new("Payment")
                        .content("Card details and billing address.")
                        .state(Md3StepState::Indexed),
                )
                .step(
                    Md3Step::new("Review")
                        .content("Confirm your order before submitting.")
                        .state(Md3StepState::Complete),
                )
                .step(
                    Md3Step::new("Verify")
                        .content("Verification requires attention.")
                        .state(Md3StepState::Error)
                        .marker_text("!"),
                )
                .spawn(spawner, theme);
        });
    observe_stepper(cx, vertical, status, "Vertical");
    drive_stepper(cx, vertical);

    let horizontal_section = helpers::section(cx, page, "Horizontal stepper");
    helpers::caption(
        cx,
        horizontal_section,
        "Horizontal layout with a shared controls row and a disabled step.",
    );
    let stage = helpers::stage(cx, horizontal_section, 260.0);
    let mut horizontal = Entity::PLACEHOLDER;
    cx.commands.entity(stage).with_children(|spawner| {
        horizontal = Md3Stepper::new()
            .label("Setup steps")
            .axis(Md3StepperAxis::Horizontal)
            .current_step(0)
            .controls_enabled(Md3StepperControls {
                continue_enabled: true,
                cancel_enabled: false,
            })
            .step(
                Md3Step::new("Profile")
                    .content("Profile details.")
                    .state(Md3StepState::Editing)
                    .active(true),
            )
            .step(
                Md3Step::new("Workspace")
                    .content("Workspace preferences.")
                    .state(Md3StepState::Indexed),
            )
            .step(
                Md3Step::new("Done")
                    .content("Setup complete.")
                    .state(Md3StepState::Complete),
            )
            .step(
                Md3Step::new("Archived")
                    .content("Disabled step.")
                    .state(Md3StepState::Disabled),
            )
            .spawn(spawner, theme);
    });
    observe_stepper(cx, horizontal, status, "Horizontal");
    drive_stepper(cx, horizontal);
}
