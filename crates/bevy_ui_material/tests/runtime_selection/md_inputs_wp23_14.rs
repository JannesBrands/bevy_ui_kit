//! md-inputs WP-23-14 acceptance tests (MAT-07/MAT-08 + MAT-29 rest).
//!
//! * MAT-07: Flutter's default date-picker mode is a calendar start
//!   with the header toggle available on both sides
//!   (`date_picker.dart:202,318`, `initialEntryMode` default
//!   `DatePickerEntryMode.calendar`); the entry mode is settable
//!   independently of the presentation mode.
//! * MAT-08: bounds are a configured pair (`firstDate`/`lastDate`,
//!   `date_picker.dart:366-369`) whose ordering and seed are
//!   debug-asserted at spawn (`date_picker.dart:341-349`).
//! * MAT-29: `show_date_picker`/`show_date_range_picker`/
//!   `show_time_picker` complete exactly once — `Some(..)` on OK,
//!   `None` on Cancel — like Flutter's route futures.

use super::common::{activate, children_of, current_theme, root, test_app};
use super::{descendants, labeled_descendant};

use std::sync::Mutex;

use bevy::app::App;
use bevy::ecs::entity::Entity;

use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerEntryMode, Md3DatePickerMode, Md3DatePickerState, Md3TimePicker,
    show_date_picker, show_date_range_picker, show_time_picker,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::events::Md3Date;

/// Returns the content container of a spawned picker (root children
/// are [header block, content, actions?]).
fn content_of(app: &App, picker: Entity) -> Entity {
    children_of(app, picker)[1]
}

/// Returns true when any descendant carries this a11y label.
fn has_label(app: &App, root_entity: Entity, label: &str) -> bool {
    descendants(app, root_entity).into_iter().any(|entity| {
        app.world()
            .get::<Md3A11yMeta>(entity)
            .and_then(|meta| meta.label.as_deref())
            == Some(label)
    })
}

/// Completion sink of the confirm test (fn-pointer callback).
static DATE_CONFIRM_LOG: Mutex<Vec<Option<Md3Date>>> = Mutex::new(Vec::new());
fn record_date_confirm(value: Option<Md3Date>) {
    DATE_CONFIRM_LOG
        .lock()
        .expect("date confirm log")
        .push(value);
}

/// Completion sink of the cancel test (fn-pointer callback).
static DATE_CANCEL_LOG: Mutex<Vec<Option<Md3Date>>> = Mutex::new(Vec::new());
fn record_date_cancel(value: Option<Md3Date>) {
    DATE_CANCEL_LOG.lock().expect("date cancel log").push(value);
}

/// Completion sink of the range test (fn-pointer callback).
static RANGE_LOG: Mutex<Vec<Option<(Md3Date, Option<Md3Date>)>>> = Mutex::new(Vec::new());
fn record_range(value: Option<(Md3Date, Option<Md3Date>)>) {
    RANGE_LOG.lock().expect("range log").push(value);
}

/// Completion sink of the time test (fn-pointer callback).
static TIME_LOG: Mutex<Vec<Option<(u8, u8)>>> = Mutex::new(Vec::new());
fn record_time(value: Option<(u8, u8)>) {
    TIME_LOG.lock().expect("time log").push(value);
}

/// MAT-07: a plain `Modal` picker (Flutter's `showDatePicker`
/// presentation) starts on the calendar with the input toggle
/// offered, flips to the input presentation, and back.
#[test]
fn modal_default_starts_calendar_with_toggle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.initial_entry_mode, Md3DatePickerEntryMode::Calendar);
    assert!(!state.input_active(), "Flutter default starts calendar");
    assert!(
        has_label(&app, picker, "Monday, Aug 31, 2026"),
        "calendar cells at spawn"
    );

    // The toggle offers the input presentation and flips to it.
    let toggle = labeled_descendant(&app, picker, "Input");
    activate(&mut app, toggle);
    app.update();
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert!(state.input_active(), "toggled to input");
    let fields = children_of(&app, content_of(&app, picker));
    assert_eq!(fields.len(), 1, "single input field after toggle");
    // The portrait input form wraps the field in its 98 dp band;
    // the text state lives on the field inside it.
    let mut stack = vec![fields[0]];
    let mut field_state_found = false;
    while let Some(entity) = stack.pop() {
        if app.world().get::<Md3TextFieldState>(entity).is_some() {
            field_state_found = true;
        }
        if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
            stack.extend(children.iter());
        }
    }
    assert!(field_state_found, "input field carries a text state");
    assert!(
        !has_label(&app, picker, "Monday, Aug 31, 2026"),
        "calendar cells replaced by the input field"
    );

    // And back to the calendar.
    let toggle = labeled_descendant(&app, picker, "Calendar");
    activate(&mut app, toggle);
    app.update();
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert!(!state.input_active(), "toggled back to calendar");
    assert!(has_label(&app, picker, "Monday, Aug 31, 2026"));
}

/// MAT-07: `initial_entry_mode` is separate from the presentation
/// mode — `Modal` can start in input, and the legacy `ModalInput`
/// shorthand can start in calendar when the entry mode is set
/// after `mode`.
#[test]
fn initial_entry_mode_overrides_the_presentation_default() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 8, 31),
        ))
        .mode(Md3DatePickerMode::Modal)
        .initial_entry_mode(Md3DatePickerEntryMode::Input)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.mode, Md3DatePickerMode::Modal);
    assert_eq!(state.initial_entry_mode, Md3DatePickerEntryMode::Input);
    assert!(state.input_active(), "starts in the input presentation");
    assert!(
        !has_label(&app, picker, "Monday, Aug 31, 2026"),
        "no calendar cells in the input-first start"
    );
    assert!(
        has_label(&app, picker, "Calendar"),
        "the toggle offers the calendar"
    );

    // The legacy shorthand obeys an explicit calendar entry mode.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 8, 31),
        ))
        .mode(Md3DatePickerMode::ModalInput)
        .initial_entry_mode(Md3DatePickerEntryMode::Calendar)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert!(!state.input_active(), "explicit calendar start wins");
    assert!(has_label(&app, picker, "Monday, Aug 31, 2026"));
    assert!(has_label(&app, picker, "Input"), "toggle still offered");
}

/// MAT-07/MAT-29: `show_date_picker` spawns the modal route with
/// required bounds; OK completes the callback once with the picked
/// date.
#[test]
fn show_date_picker_confirm_completes_once_with_the_pick() {
    DATE_CONFIRM_LOG.lock().expect("date confirm log").clear();
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        show_date_picker(
            &mut commands,
            parent,
            &theme,
            Md3Date::new(2026, 8, 10),
            Md3Date::new(2026, 1, 1),
            Md3Date::new(2026, 12, 31),
            None,
            Md3DatePickerEntryMode::Calendar,
            record_date_confirm,
        )
    };
    app.update();

    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.min_date, Some(Md3Date::new(2026, 1, 1)));
    assert_eq!(state.max_date, Some(Md3Date::new(2026, 12, 31)));
    assert!(state.seed_is_valid());

    // Pick Aug 31 (a Monday) in the calendar, then confirm.
    let day = labeled_descendant(&app, picker, "Monday, Aug 31, 2026");
    activate(&mut app, day);
    app.update();
    assert!(
        DATE_CONFIRM_LOG
            .lock()
            .expect("date confirm log")
            .is_empty(),
        "pending picks do not complete the route"
    );
    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);
    app.update();

    assert_eq!(
        *DATE_CONFIRM_LOG.lock().expect("date confirm log"),
        vec![Some(Md3Date::new(2026, 8, 31))],
        "OK completes the route exactly once with the picked date"
    );
}

/// The route's `current_date` (Flutter's `currentDate`) seeds the
/// outlined today cell state.
#[test]
fn show_date_picker_seeds_current_date() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        show_date_picker(
            &mut commands,
            parent,
            &theme,
            Md3Date::new(2026, 8, 10),
            Md3Date::new(2026, 1, 1),
            Md3Date::new(2026, 12, 31),
            Some(Md3Date::new(2026, 8, 31)),
            Md3DatePickerEntryMode::Calendar,
            record_date_confirm,
        )
    };
    app.update();
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.today, Some(Md3Date::new(2026, 8, 31)));
}

/// MAT-29: Cancel completes the `show_date_picker` route with
/// `None`, like Flutter popping the route with null.
#[test]
fn show_date_picker_cancel_completes_with_none() {
    DATE_CANCEL_LOG.lock().expect("date cancel log").clear();
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        show_date_picker(
            &mut commands,
            parent,
            &theme,
            Md3Date::new(2026, 8, 10),
            Md3Date::new(2026, 1, 1),
            Md3Date::new(2026, 12, 31),
            None,
            Md3DatePickerEntryMode::Calendar,
            record_date_cancel,
        )
    };
    app.update();

    let cancel = labeled_descendant(&app, picker, "Cancel");
    activate(&mut app, cancel);
    app.update();

    assert_eq!(
        *DATE_CANCEL_LOG.lock().expect("date cancel log"),
        vec![None],
        "Cancel completes the route exactly once with None"
    );
}

/// MAT-29: `show_date_range_picker` confirms the seeded pair.
#[test]
fn show_date_range_picker_confirm_completes_with_the_range() {
    RANGE_LOG.lock().expect("range log").clear();
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        show_date_range_picker(
            &mut commands,
            parent,
            &theme,
            Md3Date::new(2026, 8, 10),
            Some(Md3Date::new(2026, 8, 20)),
            Md3Date::new(2026, 1, 1),
            Md3Date::new(2026, 12, 31),
            None,
            Md3DatePickerEntryMode::Calendar,
            record_range,
        )
    };
    app.update();
    assert!(has_label(&app, picker, "OK"), "range dialog spawned");

    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);
    app.update();

    assert_eq!(
        *RANGE_LOG.lock().expect("range log"),
        vec![Some((
            Md3Date::new(2026, 8, 10),
            Some(Md3Date::new(2026, 8, 20))
        ))],
        "OK completes the range route with the seeded pair"
    );
}

/// MAT-29: `show_time_picker` forces the modal presentation and
/// completes with the confirmed (hour, minute).
#[test]
fn show_time_picker_confirm_completes_with_the_time() {
    TIME_LOG.lock().expect("time log").clear();
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        show_time_picker(
            &mut commands,
            parent,
            &theme,
            Md3TimePicker::new(10, 30, false),
            record_time,
        )
    };
    app.update();
    assert!(has_label(&app, picker, "OK"), "time dialog spawned");

    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);
    app.update();

    assert_eq!(
        *TIME_LOG.lock().expect("time log"),
        vec![Some((10, 30))],
        "OK completes the time route with the seeded time"
    );
}

/// MAT-08: spawning a picker whose seed lies after `lastDate`
/// trips the spawn debug-assert (Flutter's
/// `date_picker.dart:347-349` assert) instead of silently clamping.
#[test]
#[should_panic(expected = "Md3DatePicker seed must satisfy")]
fn spawn_with_seed_after_last_date_panics_in_debug() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut commands = app.world_mut().commands();
    let _picker = Md3DatePicker::new(Md3DatePickerState::new_single(
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 8, 31),
    ))
    .bounds(Md3Date::new(2026, 1, 1), Md3Date::new(2026, 6, 30))
    .spawn(&mut commands, parent, &theme);
}

/// MAT-08: reversed bounds (`lastDate` before `firstDate`,
/// `date_picker.dart:341`) trip the same spawn debug-assert.
#[test]
#[should_panic(expected = "Md3DatePicker seed must satisfy")]
fn spawn_with_reversed_bounds_panics_in_debug() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut commands = app.world_mut().commands();
    let _picker = Md3DatePicker::new(Md3DatePickerState::new_single(
        Md3DatePickerMode::Modal,
        Md3Date::new(2026, 3, 15),
    ))
    .bounds(Md3Date::new(2026, 12, 31), Md3Date::new(2026, 1, 1))
    .spawn(&mut commands, parent, &theme);
}
