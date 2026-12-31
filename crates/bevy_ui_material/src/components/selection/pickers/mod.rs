//! Material Design 3 date and time pickers.
//!
//! The date picker supports docked, modal, and modal-input presentations, a
//! single-date or date-range selection, a six-week calendar grid, and minimum,
//! maximum, and explicitly disabled dates. The time picker supports dial, input,
//! and expressive-scroll presentations in 12-hour or 24-hour mode, with
//! horizontal or vertical layout.
//!
//! All state is stored in core `Md3Date` / `u8` values and never depends on a
//! rendering backend, so the pickers are fully testable headlessly.
//!
//! Presentation contract (WP-22-7, F-09): a picker `spawn` always
//! returns the picker entity and, for inline presentations (docked
//! date picker, default time picker), spawns a naked content surface.
//!
//! Modal presentations, the date picker's `Modal` family and a time
//! picker built with `.modal(true)`, compose the same content surface
//! into an `Md3Dialog` hosted through `Md3Dialog::spawn_with_content`
//! (scrim, focus trap, barrier dismissal, Escape). This mirrors
//! Flutter's `DatePickerDialog` / `TimePickerDialog` building a
//! `Dialog` around their content. See the `dialog_host` module.

mod common;
mod date_actions;
mod date_animation;
mod date_builder;
mod date_components;
mod date_spawn;
mod date_state;
mod date_visuals;
mod date_year_spawn;
mod dialog_host;
mod routes;
mod time_builder;
mod time_containers;
mod time_dial_spawn;
mod time_fields;
mod time_hand;
mod time_handlers;
mod time_state;
mod time_visuals;

pub use common::{
    DATE_PICKER_CELL_DP, DATE_PICKER_GRID_CELLS, DATE_PICKER_WIDTH_DP, Md3DateChanged,
    Md3PickerCancelled, Md3PickerDialogOrientation,
};
pub use date_builder::{Md3DatePicker, Md3InputDatePickerFormField, md_date_picker};
pub use date_state::{
    Md3DatePickerEntryMode, Md3DatePickerMode, Md3DatePickerSelection, Md3DatePickerState,
    Md3SelectableRangePredicate, weekday,
};
pub use date_visuals::Md3InputDateFormFieldState;
pub use routes::{
    Md3DatePickerCompletion, Md3DateRangePickerCompletion, Md3TimePickerCompletion,
    show_date_picker, show_date_range_picker, show_time_picker,
};
pub use time_builder::{Md3TimePicker, md_time_picker};
pub use time_state::{
    Md3HourFormat, Md3TimePickerField, Md3TimePickerMode, Md3TimePickerOrientation,
    Md3TimePickerState,
};
pub use time_visuals::{Md3TimeDial, Md3TimeDialHand};

pub(in crate::components::selection) use date_visuals::sync_date_picker_visuals_system;
pub(in crate::components::selection) use time_handlers::sync_time_picker_visuals_system;
