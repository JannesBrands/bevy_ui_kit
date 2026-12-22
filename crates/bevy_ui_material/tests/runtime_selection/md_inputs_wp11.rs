//! md-inputs WP-11 acceptance tests (`plans/md-inputs.md` WP-11).

use super::common::{children_of, current_theme, has_text, root, test_app};
use super::{click_pointer, descendants, labeled_descendant};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{Display, Node};
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderColor, UiRect, Val};

use bevy_ui_foundation::date::Locale;
use bevy_ui_material::components::selection::{
    Md3HourFormat, Md3TimePicker, Md3TimePickerMode, Md3TimePickerState,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::events::Md3TextSubmitted;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::component_themes_more::Md3TimePickerThemeData;
use bevy_ui_material::foundations::theme::Md3Theme;

const fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        _ => f32::NAN,
    }
}

/// Returns true when any descendant carries this a11y label.
fn has_label(app: &App, root: Entity, label: &str) -> bool {
    descendants(app, root).into_iter().any(|entity| {
        app.world()
            .get::<Md3A11yMeta>(entity)
            .and_then(|meta| meta.label.as_deref())
            == Some(label)
    })
}

/// Returns the input box entities of a picker (descendant order).
fn input_boxes(app: &App, picker: Entity) -> Vec<Entity> {
    descendants(app, picker)
        .into_iter()
        .filter(|entity| app.world().get::<Md3TextFieldState>(*entity).is_some())
        .collect()
}

/// Returns the hour/minute box showing `value` at spawn time.
fn box_with_value(app: &App, picker: Entity, value: &str) -> Entity {
    input_boxes(app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3TextFieldState>(*entity)
                .is_some_and(|state| state.value == value)
        })
        .expect("input box with initial value")
}

fn press_key(app: &mut App, key: KeyCode) {
    if !app.world().contains_resource::<ButtonInput<KeyCode>>() {
        app.world_mut()
            .insert_resource(ButtonInput::<KeyCode>::default());
    }
    // No input plugin clears edges in this harness; emulate per-frame.
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.press(key);
}

fn set_focus(app: &mut App, entity: Entity) {
    if !app.world().contains_resource::<InputFocus>() {
        app.world_mut().insert_resource(InputFocus::default());
    }
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

/// WP-11/TP2: the header toggle switches Dial ↔ Input with a content
/// rebuild that preserves the time; `DialOnly` has no toggle.
#[test]
fn mode_toggle_rebuilds_and_preserves_time() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(has_label(&app, picker, "3 o'clock"), "dial digits present");
    assert!(
        has_text(&app, picker, "Select time"),
        "default dial help text"
    );

    let toggle = labeled_descendant(&app, picker, "Enter time");
    click_pointer(&mut app, toggle);
    app.update();
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("state");
    assert_eq!(state.mode, Md3TimePickerMode::Input);
    assert_eq!((state.hour, state.minute), (10, 30), "time preserved");
    assert!(
        !has_label(&app, picker, "3 o'clock"),
        "dial digits rebuilt away"
    );
    assert_eq!(input_boxes(&app, picker).len(), 2, "input boxes spawned");
    assert!(
        has_label(&app, picker, "Select time"),
        "toggle offers the dial"
    );

    // The toggle carries the "Select time" a11y label in input mode
    // (the help text entity has no meta, so it never matches).
    let toggle = labeled_descendant(&app, picker, "Select time");
    let toggle = descendants(&app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3A11yMeta>(*entity)
                .is_some_and(|meta| meta.label.as_deref() == Some("Select time"))
                && app
                    .world()
                    .get::<Md3InteractionState>(*entity)
                    .is_some_and(|interaction| !interaction.disabled)
        })
        .unwrap_or(toggle);
    click_pointer(&mut app, toggle);
    app.update();
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("state");
    assert_eq!(state.mode, Md3TimePickerMode::Dial);
    assert!(has_label(&app, picker, "3 o'clock"), "dial rebuilt");

    // DialOnly: no toggle button at all.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::DialOnly)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        !has_label(&app, picker, "Enter time"),
        "no toggle in DialOnly"
    );
}

/// WP-11/TP4: typing two valid hour digits auto-advances focus to
/// the minute box and commits the hour; invalid digits stay put.
#[test]
fn input_typing_auto_advances_after_two_digits() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(9, 0, false)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let hour_box = box_with_value(&app, picker, "09");
    let minute_box = box_with_value(&app, picker, "00");
    set_focus(&mut app, hour_box);

    // Two valid digits (no submit) commit + advance.
    app.world_mut()
        .get_mut::<Md3TextFieldState>(hour_box)
        .expect("hour box")
        .value = "11".to_owned();
    app.update();
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("state");
    assert_eq!(state.hour, 11, "typed hour committed");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(minute_box),
        "focus advanced to the minute box"
    );

    // Invalid two digits in 12-hour mode do not advance.
    set_focus(&mut app, hour_box);
    app.world_mut()
        .get_mut::<Md3TextFieldState>(hour_box)
        .expect("hour box")
        .value = "99".to_owned();
    app.update();
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("state");
    assert_eq!(state.hour, 11, "invalid digits do not commit");
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(hour_box));
}

/// WP-11/TP5: arrow keys increment/decrement the active field while
/// a picker control is focused, wrapping at the field bounds.
#[test]
fn arrow_keys_increment_active_field() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Focus the hour headline field; Right/Left step the hour.
    let hour_field = labeled_descendant(&app, picker, "Hour");
    set_focus(&mut app, hour_field);
    press_key(&mut app, KeyCode::ArrowRight);
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("state")
            .hour,
        11
    );
    press_key(&mut app, KeyCode::ArrowDown);
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("state")
            .hour,
        10
    );

    // Clear the latched arrow edge before the click's frames run, so
    // it cannot apply again against the newly focused minute field.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();

    // Minute field: Up increments the minute.
    let minute_field = labeled_descendant(&app, picker, "Minute");
    click_pointer(&mut app, minute_field);
    set_focus(&mut app, minute_field);
    press_key(&mut app, KeyCode::ArrowUp);
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("state")
            .minute,
        31
    );

    // Wrap: minute 59 + Up → 00.
    app.world_mut()
        .get_mut::<Md3TimePickerState>(picker)
        .expect("state")
        .minute = 59;
    app.update();
    press_key(&mut app, KeyCode::ArrowUp);
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TimePickerState>(picker)
            .expect("state")
            .minute,
        0
    );
}

/// WP-11/TP4: empty initial time paints empty fields/dial until the
/// first pick; tile and day-period sizes follow the TP4 table.
#[test]
fn empty_initial_time_and_tile_geometry() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Input)
            .empty_initial_time(None)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let boxes = input_boxes(&app, picker);
    assert_eq!(boxes.len(), 2);
    for bx in &boxes {
        let field_state = app.world().get::<Md3TextFieldState>(*bx).expect("box");
        assert_eq!(field_state.value, "", "empty initial field text");
        let node = app.world().get::<Node>(*bx).expect("box node");
        assert!(
            (px(node.width) - 96.0).abs() < 1e-3,
            "12h input tile 96 wide"
        );
        assert!((px(node.height) - 80.0).abs() < 1e-3, "input tile 80 tall");
    }

    // 24-hour input tiles are 114 wide.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, true)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let boxes = input_boxes(&app, picker);
    let node = app.world().get::<Node>(boxes[0]).expect("box node");
    assert!(
        (px(node.width) - 114.0).abs() < 1e-3,
        "24h input tile 114 wide"
    );

    // Dial mode: empty initial hides the hand and deselects digits;
    // day-period badge is 52x80.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .empty_initial_time(None)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let hand = descendants(&app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.width == Val::Px(2.0))
        })
        .expect("dial hand");
    assert_eq!(
        app.world().get::<Node>(hand).expect("hand node").display,
        Display::None,
        "empty initial hides the hand"
    );
    // Issue #22: the portrait period control stacks both halves (AM/PM),
    // 52 dp wide and 80 dp tall overall (40 dp per half).
    let am = labeled_descendant(&app, picker, "AM");
    let pm = labeled_descendant(&app, picker, "PM");
    let am_node = app.world().get::<Node>(am).expect("AM node");
    assert_eq!(
        am_node.width,
        Val::Percent(100.0),
        "each dial period half fills the 52 dp control width"
    );
    assert!(
        (px(am_node.height) - 40.0).abs() < 1e-3,
        "dial period half 40 tall"
    );
    let column = app
        .world()
        .get::<bevy::ecs::hierarchy::ChildOf>(am)
        .expect("AM parent")
        .parent();
    let column_node = app.world().get::<Node>(column).expect("period column");
    assert!(
        (px(column_node.height) - 80.0).abs() < 1e-3,
        "dial period control 80 tall"
    );
    let pm_node = app.world().get::<Node>(pm).expect("PM node");
    assert!(
        (px(pm_node.height) - 40.0).abs() < 1e-3,
        "dial period PM half 40 tall"
    );
}

/// WP-11/TP4: focused input borders paint 2 dp; an unfocused error
/// border paints the implicit 1 dp `BorderSide` width (md-inputs
/// WP-4/T16, `input_decorator.dart:5974-6009`) and the error state
/// carries no error-container fill.
#[test]
fn input_focused_and_error_borders_are_two_dp_without_fill() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Input)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let hour_box = box_with_value(&app, picker, "10");

    // Invalid submit latches the error on the unfocused box: 1 dp
    // error border (md-inputs WP-4/T16), base fill.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(hour_box)
            .expect("box");
        state.value = "99".to_owned();
        state.cursor = 2;
    }
    app.world_mut().trigger(Md3TextSubmitted {
        entity: hour_box,
        value: "99".to_owned(),
    });
    app.update();
    let node = app.world().get::<Node>(hour_box).expect("box node");
    // The shared text-field decoration sync owns border width: the
    // filled-style indicator paints 1 dp on unfocused error and
    // 2 dp on focus (md-inputs WP-4/T16).
    assert_eq!(
        node.border.bottom,
        Val::Px(1.0),
        "unfocused error border 1 dp"
    );
    let scheme = current_theme(&app).color_scheme();
    let background = app
        .world()
        .get::<BackgroundColor>(hour_box)
        .expect("box background");
    assert_ne!(
        background.0,
        scheme.color(SemanticToken::ErrorContainer),
        "no error fill token"
    );
    let border = app.world().get::<BorderColor>(hour_box).expect("border");
    assert_eq!(border.top, scheme.color(SemanticToken::Error));

    // Focused (valid) box also paints a 2 dp border. Focus lands on
    // the native text child (as a real click does), which is how the
    // decoration sync resolves the owning field's focus.
    let text_child = children_of(&app, hour_box)[0];
    set_focus(&mut app, text_child);
    // Clear the invalid latch with a valid commit first.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(hour_box)
            .expect("box");
        state.value = "10".to_owned();
        state.cursor = 2;
        state.focused = true;
    }
    app.world_mut().trigger(Md3TextSubmitted {
        entity: hour_box,
        value: "10".to_owned(),
    });
    app.update();
    // The valid hour commit auto-advanced focus to the minute box
    // (WP-11/TP4), so the minute box carries the focused 2 dp border.
    let minute_box = box_with_value(&app, picker, "30");
    let node = app.world().get::<Node>(minute_box).expect("box node");
    assert_eq!(node.border.bottom, Val::Px(2.0), "focused border 2 dp");
}

/// WP-11/TP2: hour-format tri-state — explicit wins, None derives
/// from the locale heuristic (de → 24h, en → 12h).
#[test]
fn hour_format_tristate_and_locale_heuristic() {
    let mut app = test_app();
    let parent = root(&mut app);
    let mut german = Md3Theme::default();
    german.set_locale(Locale::parse("de-DE").expect("de-DE locale"));
    // The frame sync repaints rings from the resource theme, so the
    // German theme must be the live resource, not just the spawn one.
    app.world_mut().insert_resource(german.clone());

    let derived = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .hour_format(None)
            .spawn(&mut commands, parent, &german)
    };
    let explicit = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, true)
            .hour_format(Some(Md3HourFormat::TwelveHour))
            .spawn(&mut commands, parent, &german)
    };
    app.update();
    assert!(
        app.world()
            .get::<Md3TimePickerState>(derived)
            .expect("state")
            .use_24h,
        "de-DE derives 24-hour"
    );
    assert!(
        !app.world()
            .get::<Md3TimePickerState>(explicit)
            .expect("state")
            .use_24h,
        "explicit override wins over the heuristic"
    );

    // German dial digit labels localize (TP5): switch to the minute
    // ring first (the dial starts on the hour ring).
    assert!(has_label(&app, derived, "3 Uhr"), "de hour digit label");
    let minute_field = labeled_descendant(&app, derived, "Minute");
    click_pointer(&mut app, minute_field);
    assert!(
        has_label(&app, derived, "05 Minuten"),
        "de minute digit label"
    );
}

/// WP-11/TP5: portrait modal surface pads 24 dp and is borderless.
#[test]
fn portrait_modal_surface_is_borderless_with_24_padding() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let node = app.world().get::<Node>(picker).expect("root node");
    assert_eq!(node.padding, UiRect::all(Val::Px(24.0)));
    assert_eq!(node.border, UiRect::ZERO);
}

/// Regression (WP-31/THEME-03 after issue #22): the themed day-period
/// segment roles paint the unselected half at spawn and move with the
/// selection when the other half is tapped — background and label swap
/// between the selected and unselected roles in both directions.
#[test]
fn time_picker_period_tap_moves_themed_segment_colors() {
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.time_picker_theme = Some(Md3TimePickerThemeData {
        day_period_background_color: Some(SemanticToken::Error),
        selected_day_period_background_color: Some(SemanticToken::Tertiary),
        day_period_text_color: Some(SemanticToken::OnError),
        selected_day_period_text_color: Some(SemanticToken::OnTertiary),
        ..Md3TimePickerThemeData::default()
    });
    let scheme = theme.color_scheme();
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .mode(Md3TimePickerMode::Dial)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let segment_colors = |app: &App, segment: Entity| {
        let background = app
            .world()
            .get::<BackgroundColor>(segment)
            .map(|color| color.0);
        let text = children_of(app, segment)
            .into_iter()
            .find_map(|child| app.world().get::<TextColor>(child).map(|color| color.0));
        (background, text)
    };
    let selected = (
        Some(scheme.color(SemanticToken::Tertiary)),
        Some(scheme.color(SemanticToken::OnTertiary)),
    );
    let unselected = (
        Some(scheme.color(SemanticToken::Error)),
        Some(scheme.color(SemanticToken::OnError)),
    );

    let am = labeled_descendant(&app, picker, "AM");
    let pm = labeled_descendant(&app, picker, "PM");
    assert_eq!(segment_colors(&app, am), selected, "spawn: AM selected");
    assert_eq!(segment_colors(&app, pm), unselected, "spawn: PM unselected");

    click_pointer(&mut app, pm);
    app.update();
    assert_eq!(
        segment_colors(&app, am),
        unselected,
        "after tapping PM: AM takes the unselected colours"
    );
    assert_eq!(
        segment_colors(&app, pm),
        selected,
        "after tapping PM: PM takes the selected colours"
    );

    let am = labeled_descendant(&app, picker, "AM");
    click_pointer(&mut app, am);
    app.update();
    assert_eq!(
        segment_colors(&app, am),
        selected,
        "after tapping AM back: AM takes the selected colours"
    );
    assert_eq!(
        segment_colors(&app, pm),
        unselected,
        "after tapping AM back: PM takes the unselected colours"
    );
}
