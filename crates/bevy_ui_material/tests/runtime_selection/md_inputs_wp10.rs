//! md-inputs WP-10 acceptance tests (`plans/md-inputs.md` WP-10).

use super::common::{children_of, current_theme, root, test_app};
use super::helpers::has_label;
use super::{click_pointer, descendants, labeled_descendant};

use bevy::app::App;
use bevy::ecs::entity::Entity;

use bevy_ui_foundation::date::Locale;
use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState, Md3InputDateFormFieldState,
    Md3InputDatePickerFormField,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::events::{Md3Date, Md3TextSubmitted};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::theme::Md3Theme;

/// Returns the content container of a spawned picker (WP-10 structure:
/// root children are [header block, content, actions?]).
fn content_of(app: &App, picker: Entity) -> Entity {
    children_of(app, picker)[1]
}

/// Returns the input field entity inside the content container
/// (the portrait input form wraps it in its 98 dp band).
fn input_field(app: &App, picker: Entity) -> Entity {
    let mut stack = vec![content_of(app, picker)];
    while let Some(entity) = stack.pop() {
        if app.world().get::<Md3TextFieldState>(entity).is_some() {
            return entity;
        }
        if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    panic!("input field not found");
}

/// Sets and submits a date input field by entity.
fn submit_field(app: &mut App, field: Entity, text: &str) {
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        text.clone_into(&mut state.value);
        state.cursor = state.value.len();
        state.selection = None;
    }
    app.world_mut().trigger(Md3TextSubmitted {
        entity: field,
        value: text.to_owned(),
    });
    app.update();
}

/// WP-10/DP3: `ModalInput` starts in the input presentation; flipping
/// `show_input` rebuilds the content and preserves the selection.
#[test]
fn modal_input_toggle_rebuilds_and_preserves_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let initial = Md3Date::new(2026, 8, 31);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::ModalInput,
            initial,
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Input presentation: one text field, no day cells. The header
    // toggle offers the calendar view ("Calendar" label).
    let fields = children_of(&app, content_of(&app, picker));
    assert_eq!(fields.len(), 1, "single input field");
    let field = input_field(&app, picker);
    assert!(
        app.world().get::<Md3TextFieldState>(field).is_some(),
        "content child is the text field"
    );
    assert!(
        !has_label(&app, picker, "Monday, Aug 31, 2026"),
        "no day cells yet"
    );
    let toggle = labeled_descendant(&app, picker, "Calendar");
    click_pointer(&mut app, toggle);
    app.update();

    // Calendar presentation rebuilt; selection preserved.
    assert!(
        has_label(&app, picker, "Monday, Aug 31, 2026"),
        "day cells rebuilt"
    );
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.selection.start(), initial);
    assert!(!state.show_input);

    // Toggling back to input rebuilds the field again.
    let toggle = labeled_descendant(&app, picker, "Input");
    click_pointer(&mut app, toggle);
    app.update();
    let fields = children_of(&app, content_of(&app, picker));
    assert_eq!(fields.len(), 1);
    let field = input_field(&app, picker);
    assert!(app.world().get::<Md3TextFieldState>(field).is_some());
}

/// WP-10/DP3: `InputOnly` never shows day cells or a toggle;
/// `CalendarOnly` never shows a field or a toggle.
#[test]
fn input_only_and_calendar_only_modes() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let input_only = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::InputOnly,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(!has_label(&app, input_only, "Monday, Aug 31, 2026"));
    assert!(
        !has_label(&app, input_only, "Calendar"),
        "no toggle in InputOnly"
    );
    assert!(
        !has_label(&app, input_only, "Input"),
        "no toggle in InputOnly"
    );

    let calendar_only = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::CalendarOnly,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(has_label(&app, calendar_only, "Monday, Aug 31, 2026"));
    assert!(
        !has_label(&app, calendar_only, "Input"),
        "no toggle in CalendarOnly"
    );
    let fields = children_of(&app, content_of(&app, calendar_only));
    assert!(
        fields
            .iter()
            .all(|field| app.world().get::<Md3TextFieldState>(*field).is_none()),
        "no text field in CalendarOnly content"
    );
}

/// WP-10/DP3: the year grid pages by decade via the chevrons and a
/// year pick returns to the day grid on that year.
#[test]
fn year_grid_paging_and_pick() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 8, 31),
        ))
        .show_years(true)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        has_label(&app, picker, "2026"),
        "year buttons show the decade"
    );
    assert!(
        !has_label(&app, picker, "Monday, Aug 31, 2026"),
        "no day cells in year grid"
    );

    // Next chevron pages a decade forward (2020s -> 2030s).
    let next = labeled_descendant(&app, picker, "Next month");
    click_pointer(&mut app, next);
    app.update();
    assert!(has_label(&app, picker, "2039"), "next decade page");
    assert!(!has_label(&app, picker, "2026"), "previous decade gone");

    // Picking 2035 returns to the day grid on that year.
    let year_button = labeled_descendant(&app, picker, "2035");
    click_pointer(&mut app, year_button);
    app.update();
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.visible_year, 2035);
    assert!(!state.show_years);
    assert!(has_label(&app, picker, "Friday, Aug 31, 2035"));
}

/// WP-10/DP5: compact text parses through the picker input in en and
/// de locales; format vs. invalid errors use the override texts.
#[test]
fn compact_input_and_split_error_texts() {
    // en: "9/1/26" is Sep 1, 2026.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::InputOnly,
            Md3Date::new(2026, 8, 31),
        ))
        .error_format_text("Bad format!")
        .error_invalid_text("Not allowed!")
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let field = input_field(&app, picker);
    submit_field(&mut app, field, "9/1/26");
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.selection.start(), Md3Date::new(2026, 9, 1));

    // Unparsable text latches the format error override.
    submit_field(&mut app, field, "hello");
    let field_state = app.world().get::<Md3TextFieldState>(field).expect("field");
    assert_eq!(field_state.error_text, "Bad format!");

    // A parsed but out-of-bounds date latches the invalid override.
    app.world_mut()
        .get_mut::<Md3DatePickerState>(picker)
        .expect("state")
        .min_date = Some(Md3Date::new(2026, 10, 1));
    app.update();
    submit_field(&mut app, field, "9/15/26");
    let field_state = app.world().get::<Md3TextFieldState>(field).expect("field");
    assert_eq!(field_state.error_text, "Not allowed!");

    // de-DE theme: day-first compact "1.9.26" (dots, day first).
    let mut app = test_app();
    let parent = root(&mut app);
    let mut german = Md3Theme::default();
    german.set_locale(Locale::parse("de-DE").expect("de-DE locale"));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::InputOnly,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &german)
    };
    app.update();
    let field = input_field(&app, picker);
    submit_field(&mut app, field, "1.9.26");
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.selection.start(), Md3Date::new(2026, 9, 1));
}

/// WP-10/DP3 range: two input fields in `InputOnly` range mode, OK
/// gated until the range completes, modal range surface is 720 wide.
#[test]
fn range_input_fields_and_ok_gating() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::InputOnly,
            Md3Date::new(2026, 8, 31),
            None,
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let fields = children_of(&app, content_of(&app, picker));
    assert_eq!(fields.len(), 2, "start and end input fields");
    let ok = labeled_descendant(&app, picker, "OK");
    assert!(
        app.world()
            .get::<Md3InteractionState>(ok)
            .expect("OK state")
            .disabled,
        "OK disabled while the range is incomplete"
    );

    // Commit the end date through the second field.
    submit_field(&mut app, fields[1], "9/5/26");
    app.update();
    let ok = labeled_descendant(&app, picker, "OK");
    assert!(
        !app.world()
            .get::<Md3InteractionState>(ok)
            .expect("OK state")
            .disabled,
        "OK enabled with a complete range"
    );
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("state");
    assert_eq!(state.selection.end(), Some(Md3Date::new(2026, 9, 5)));

    // Modal range surface uses the 720 dp full-viewport width.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
            None,
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let node = app
        .world()
        .get::<bevy::prelude::Node>(picker)
        .expect("node");
    assert_eq!(
        node.width,
        bevy::ui::Val::Px(720.0),
        "range modal fallback width"
    );
}

/// WP-10/DP5: the standalone input date form field parses compact
/// text into its marker and latches errors without losing the value.
#[test]
fn input_date_form_field_wrapper() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let wrapper = {
        let mut commands = app.world_mut().commands();
        Md3InputDatePickerFormField::new("Date")
            .value(Md3Date::new(2026, 8, 31))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let field = descendants(&app, wrapper)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3InputDateFormFieldState>(*entity)
                .is_some()
        })
        .expect("form field marker");
    let marker = app
        .world()
        .get::<Md3InputDateFormFieldState>(field)
        .expect("marker");
    assert_eq!(marker.value, Some(Md3Date::new(2026, 8, 31)));

    submit_field(&mut app, field, "9/1/26");
    let marker = app
        .world()
        .get::<Md3InputDateFormFieldState>(field)
        .expect("marker");
    assert_eq!(marker.value, Some(Md3Date::new(2026, 9, 1)));

    submit_field(&mut app, field, "nope");
    let marker = app
        .world()
        .get::<Md3InputDateFormFieldState>(field)
        .expect("marker");
    assert_eq!(
        marker.value,
        Some(Md3Date::new(2026, 9, 1)),
        "invalid submit keeps the last valid value"
    );
    let field_state = app.world().get::<Md3TextFieldState>(field).expect("field");
    assert!(
        !field_state.error_text.is_empty(),
        "invalid submit latches an error"
    );
}
