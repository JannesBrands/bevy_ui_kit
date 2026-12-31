//! The date and time picker cases: a button that opens the picker's
//! dialog route.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_material::{
    Md3DatePickerEntryMode, Md3Theme, Md3TimePicker,
    core::events::{Activate, Md3Date},
    md_filled_button, show_date_picker, show_time_picker,
};

use crate::widgets::spawn_window_host;

/// Spawns the `date_picker` or `time_picker` case under `root`.
pub(crate) fn spawn(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    case_id: &str,
    theme: &Md3Theme,
) {
    match case_id {
        // Flutter: a FilledButton 'Show date picker' that calls
        // showDatePicker(initialDate: 2024-05-17, firstDate: 2024-01-01,
        // lastDate: 2024-12-31, currentDate: 2024-05-17). The fixed
        // currentDate keeps the calendar off the real today; it equals
        // the initial date, so no today outline paints. The route is a
        // window-level dialog like Flutter's, so the kit side shows it
        // through show_date_picker under a window-level host.
        "date_picker" => {
            let button = md_filled_button(commands, root, theme, "Show date picker");
            let window_host = spawn_window_host(commands, root);
            commands.entity(button).observe(
                move |_: On<Activate>, mut commands: Commands, theme: Res<Md3Theme>| {
                    let _ = show_date_picker(
                        &mut commands,
                        window_host,
                        &theme,
                        Md3Date::new(2024, 5, 17),
                        Md3Date::new(2024, 1, 1),
                        Md3Date::new(2024, 12, 31),
                        Some(Md3Date::new(2024, 5, 17)),
                        Md3DatePickerEntryMode::Calendar,
                        |_| {},
                    );
                },
            );
        }
        // Flutter: a FilledButton 'Show time picker' that calls
        // showTimePicker(initialTime: TimeOfDay(hour: 10, minute: 30)).
        "time_picker" => {
            let button = md_filled_button(commands, root, theme, "Show time picker");
            let window_host = spawn_window_host(commands, root);
            commands.entity(button).observe(
                move |_: On<Activate>, mut commands: Commands, theme: Res<Md3Theme>| {
                    let _ = show_time_picker(
                        &mut commands,
                        window_host,
                        &theme,
                        Md3TimePicker::new(10, 30, false),
                        |_| {},
                    );
                },
            );
        }
        _ => {}
    }
}
