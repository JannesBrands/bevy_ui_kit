//! md-inputs WP-26-9 acceptance tests (MAT-20 is covered in
//! `runtime_text_inputs`; MAT-17/18 here): `DropdownButton` styling
//! surface, typed values, feedback gate, `DropdownMenu` external
//! controller, arrow-key navigation, close behaviour, and the
//! dropdown form fields.

use super::common::{
    activate, children_of, current_theme, keyboard_input, menu_state, root, test_app,
};
use super::{click_pointer, descendants};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::Text;
use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, Node, UiRect, Val};
use bevy::ui_widgets::MenuItem;
use bevy_ui_foundation::{AutovalidateMode, FeedbackRequested};

use bevy_ui_material::components::selection::{
    Md3DropdownButton, Md3DropdownButtonFormField, Md3DropdownButtonFormFieldState,
    Md3DropdownButtonItem, Md3DropdownButtonSelected, Md3DropdownButtonState,
    Md3DropdownCloseBehavior, Md3DropdownCloseRequested, Md3DropdownMenu, Md3DropdownMenuFormField,
    Md3DropdownMenuFormFieldState, Md3DropdownMenuSelected, Md3DropdownMenuState,
    Md3DropdownOpenRequested, Md3MenuItem, Md3MenuState,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::events::Md3SelectionChanged;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::elevation::ThemeElevation;

fn button_trigger(app: &App, dropdown: Entity) -> Entity {
    children_of(app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<TabIndex>(*child).is_some())
        .expect("trigger tab stop")
}

fn menu_rows(app: &App, menu: Entity) -> Vec<Entity> {
    children_of(app, menu)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .collect()
}

fn open_menu(app: &mut App, dropdown: Entity) {
    let menu = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .menu;
    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .open();
    app.update();
}

fn set_focus(app: &mut App, entity: Entity) {
    if !app.world().contains_resource::<InputFocus>() {
        app.world_mut().insert_resource(InputFocus::default());
    }
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

/// Presses `key_code` through the field's `FocusedInput` observer
/// path (the headless equivalent of the dispatched key, like the
/// wp18 listbox tests: the minimal harness has no input-dispatch
/// plugin, so the event is triggered at the focused field).
fn press_focused(app: &mut App, field: Entity, key_code: KeyCode) {
    let logical = match key_code {
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        _ => return,
    };
    app.world_mut().trigger(FocusedInput::new(
        field,
        keyboard_input(key_code, logical),
        Entity::PLACEHOLDER,
    ));
    app.update();
}

fn field_of(app: &App, dropdown: Entity) -> Entity {
    app.world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .field
}

fn dropdown_state(app: &App, dropdown: Entity) -> Md3DropdownMenuState {
    app.world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .clone()
}

/// MAT-17: `elevation` (default 8 dp), `dropdownColor`,
/// `menuMaxHeight`, `borderRadius`, and the underline slots forward
/// to the shared menu engine / trigger paint
/// (`dropdown.dart:1001,1188-1193,1263,1285,1297`).
#[test]
fn dropdown_button_styling_forwards_to_menu() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fill = Color::srgb(0.2, 0.3, 0.4);
    let underline = Color::srgb(0.9, 0.1, 0.1);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .elevation(12.0)
            .dropdown_color(fill)
            .menu_max_height(120.0)
            .border_radius(6.0)
            .underline_color(underline)
            .underline_height(2.5)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("button state")
        .clone();
    assert_eq!(state.elevation_dp, 12.0);
    assert_eq!(state.dropdown_color, Some(fill));
    assert_eq!(state.menu_max_height, Some(120.0));

    let menu = state.menu;
    let elevation = app
        .world()
        .get::<ThemeElevation>(menu)
        .expect("menu elevation")
        .dp();
    assert_eq!(elevation, 12.0, "Flutter elevation 12 reaches the panel");
    let painted = app
        .world()
        .get::<BackgroundColor>(menu)
        .expect("menu fill")
        .0;
    assert_eq!(painted, fill, "dropdownColor paints the panel");
    assert_eq!(
        menu_state(&app, menu).max_height,
        Some(120.0),
        "menuMaxHeight wins over the viewport clamp"
    );

    let trigger = button_trigger(&app, dropdown);
    let node = app.world().get::<Node>(trigger).expect("trigger node");
    assert_eq!(node.border.bottom, Val::Px(2.5));
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(6.0)));
    let border = app
        .world()
        .get::<BorderColor>(trigger)
        .expect("trigger border");
    assert_eq!(border.top, underline, "free underline colour paints");
}

#[test]
fn dropdown_button_underline_can_hide() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items(["One"])
            .show_underline(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let trigger = button_trigger(&app, dropdown);
    let node = app.world().get::<Node>(trigger).expect("trigger node");
    assert_eq!(node.border.bottom, Val::Px(0.0), "hidden underline is 0 dp");
    assert!(
        !app.world()
            .get::<Md3DropdownButtonState>(dropdown)
            .expect("state")
            .show_underline
    );
}

/// MAT-17: typed entries carry value != label and a disabled flag;
/// the selection event reports both (`DropdownMenuItem.value`).
#[test]
fn dropdown_button_typed_values_and_disabled_entries() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items_typed([
                Md3DropdownButtonItem::new("One"),
                Md3DropdownButtonItem::with_value("Red", "#f00"),
                Md3DropdownButtonItem::with_value("Off", "off").disabled(),
            ])
            .selected_index(0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let events: Arc<Mutex<Vec<(usize, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(dropdown)
        .observe(move |event: On<Md3DropdownButtonSelected>| {
            sink.lock().expect("event log").push((
                event.index,
                event.text.clone(),
                event.value.clone(),
            ));
        });

    let menu = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("state")
        .menu;
    let trigger = button_trigger(&app, dropdown);
    activate(&mut app, trigger);
    assert!(menu_state(&app, menu).is_open(), "menu opens");
    let rows = menu_rows(&app, menu);
    click_pointer(&mut app, rows[1]);
    app.update();

    assert_eq!(
        *events.lock().expect("event log"),
        vec![(1, "Red".to_owned(), "#f00".to_owned())],
        "label shows, value commits"
    );
    let state = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("state");
    assert_eq!(state.selected_index, Some(1));
    assert_eq!(state.value_of(1), Some("#f00"));
    assert_eq!(state.value_of(99), None);
    assert!(
        descendants(&app, dropdown).iter().any(|entity| app
            .world()
            .get::<Text>(*entity)
            .is_some_and(|text| text.0 == "Red")),
        "trigger shows the label after selection"
    );

    // A disabled entry refuses selection even via the event pipeline.
    app.world_mut().trigger(Md3SelectionChanged {
        entity: menu,
        index: 2,
    });
    app.update();
    assert_eq!(events.lock().expect("event log").len(), 1);
    assert_eq!(
        app.world()
            .get::<Md3DropdownButtonState>(dropdown)
            .expect("state")
            .selected_index,
        Some(1),
        "disabled entry did not take the selection"
    );
}

#[derive(Resource, Default)]
struct FeedbackLog(Vec<Entity>);

/// MAT-17: `enableFeedback` gates the foundation feedback request
/// on trigger activation (`dropdown.dart:1290`).
#[test]
fn dropdown_button_enable_feedback_gates_tap_feedback() {
    fn record(event: On<FeedbackRequested>, mut log: bevy::ecs::system::ResMut<FeedbackLog>) {
        log.0.push(event.entity);
    }
    for (enabled, expect_logged) in [(None, true), (Some(true), true), (Some(false), false)] {
        let mut app = test_app();
        app.world_mut().insert_resource(FeedbackLog::default());
        app.add_observer(record);
        let parent = root(&mut app);
        let theme = current_theme(&app);
        let mut builder = Md3DropdownButton::new().items(["One"]);
        if let Some(feedback) = enabled {
            builder = builder.enable_feedback(feedback);
        }
        let dropdown = {
            let mut commands = app.world_mut().commands();
            builder.spawn(&mut commands, parent, &theme)
        };
        app.update();
        let trigger = button_trigger(&app, dropdown);
        activate(&mut app, trigger);
        app.update();
        let logged = app.world().resource::<FeedbackLog>().0.clone();
        assert_eq!(
            logged.contains(&trigger),
            expect_logged,
            "enable_feedback={enabled:?}"
        );
    }
}

fn fruit_dropdown(app: &mut App, close_behavior: Md3DropdownCloseBehavior) -> Entity {
    let parent = root(app);
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3DropdownMenu::new("Fruit")
        .items([
            Md3MenuItem::new("apple", "Apple"),
            Md3MenuItem::new("banana", "Banana").disabled(),
            Md3MenuItem::new("cherry", "Cherry"),
            Md3MenuItem::new("date", "Date"),
        ])
        .close_behavior(close_behavior)
        .spawn(&mut commands, parent, &theme)
}

/// MAT-18: ArrowDown/ArrowUp cycle the highlight over enabled
/// entries while the menu is open and mirror the label into the
/// field (`dropdown_menu.dart:1053-1100`).
#[test]
fn dropdown_menu_arrows_cycle_enabled_entries() {
    let mut app = test_app();
    let dropdown = fruit_dropdown(&mut app, Md3DropdownCloseBehavior::All);
    app.update();
    open_menu(&mut app, dropdown);
    let field = field_of(&app, dropdown);
    set_focus(&mut app, field);

    let highlighted_text = |app: &App| {
        let state = dropdown_state(app, dropdown);
        let menu = menu_state(app, state.menu);
        // No filter is enabled in this test, so filtered positions
        // are the full-list indices.
        let label = menu
            .highlighted_index
            .and_then(|position| state.items.get(position))
            .map(|item| item.label.clone());
        (menu.highlighted_index, label, state.text)
    };

    press_focused(&mut app, field, KeyCode::ArrowDown);
    app.update();
    assert_eq!(
        highlighted_text(&app),
        (Some(0), Some("Apple".to_owned()), "Apple".to_owned()),
        "first Down highlights the first entry and mirrors its label"
    );
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(field)
            .expect("field state")
            .value,
        "Apple",
        "the inner field text follows the highlight"
    );

    press_focused(&mut app, field, KeyCode::ArrowDown);
    app.update();
    assert_eq!(
        highlighted_text(&app),
        (Some(2), Some("Cherry".to_owned()), "Cherry".to_owned()),
        "second Down skips the disabled Banana entry"
    );

    press_focused(&mut app, field, KeyCode::ArrowUp);
    app.update();
    assert_eq!(highlighted_text(&app).0, Some(0), "Up returns to Apple");

    press_focused(&mut app, field, KeyCode::ArrowUp);
    app.update();
    assert_eq!(
        highlighted_text(&app),
        (Some(3), Some("Date".to_owned()), "Date".to_owned()),
        "Up from the first entry wraps to the last enabled entry"
    );
}

/// MAT-18: in `selectOnly` mode the field is read-only and Enter
/// opens a closed menu (`dropdown_menu.dart:544,1093-1100`); Enter
/// on an open menu commits the highlight.
#[test]
fn dropdown_menu_select_only_enter_opens_and_commits() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("one", "One"),
                Md3MenuItem::new("two", "Two"),
            ])
            .select_only(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let field = field_of(&app, dropdown);
    assert!(
        app.world()
            .get::<Md3TextFieldState>(field)
            .expect("field state")
            .read_only,
        "selectOnly makes the inner field read-only"
    );

    let selected: Arc<Mutex<Vec<Md3DropdownMenuSelected>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&selected);
    app.world_mut()
        .entity_mut(dropdown)
        .observe(move |event: On<Md3DropdownMenuSelected>| {
            sink.lock().expect("event log").push(event.clone());
        });

    set_focus(&mut app, field);
    press_focused(&mut app, field, KeyCode::Enter);
    app.update();
    app.update();
    let menu = dropdown_state(&app, dropdown).menu;
    assert!(
        menu_state(&app, menu).is_open(),
        "Enter opens a closed select-only menu"
    );

    press_focused(&mut app, field, KeyCode::ArrowDown);
    app.update();
    press_focused(&mut app, field, KeyCode::Enter);
    app.update();
    app.update();
    let state = dropdown_state(&app, dropdown);
    assert_eq!(state.selected_index, Some(0), "Enter commits the highlight");
    assert_eq!(state.text, "One");
    assert_eq!(
        state.selected_value().as_deref(),
        Some("one"),
        "the committed value is the entry id"
    );
    assert!(
        !menu_state(&app, menu).is_open(),
        "the default close behaviour closes after Enter"
    );
    assert_eq!(
        selected.lock().expect("event log").len(),
        1,
        "onSelected fired once"
    );
    assert_eq!(selected.lock().expect("event log")[0].value, "one");
}

/// MAT-18: `closeBehavior` governs what a selection does to open
/// menus (`dropdown_menu.dart:137-147`).
#[test]
fn dropdown_menu_close_behavior_none_keeps_menu_open() {
    let mut app = test_app();
    let dropdown = fruit_dropdown(&mut app, Md3DropdownCloseBehavior::None);
    app.update();
    open_menu(&mut app, dropdown);
    let menu = dropdown_state(&app, dropdown).menu;
    app.world_mut().trigger(Md3SelectionChanged {
        entity: menu,
        index: 2,
    });
    app.update();
    app.update();
    let state = dropdown_state(&app, dropdown);
    assert_eq!(state.selected_index, Some(2));
    assert_eq!(state.text, "Cherry");
    assert!(
        menu_state(&app, menu).is_open(),
        "closeBehavior none leaves the menu open after selection"
    );
}

#[test]
fn dropdown_menu_close_behavior_all_closes_other_menus() {
    let mut app = test_app();
    let first = fruit_dropdown(&mut app, Md3DropdownCloseBehavior::All);
    let second = fruit_dropdown(&mut app, Md3DropdownCloseBehavior::All);
    app.update();
    open_menu(&mut app, first);
    open_menu(&mut app, second);
    let first_menu = dropdown_state(&app, first).menu;
    let second_menu = dropdown_state(&app, second).menu;
    app.world_mut().trigger(Md3SelectionChanged {
        entity: first_menu,
        index: 0,
    });
    app.update();
    app.update();
    assert!(
        !menu_state(&app, first_menu).is_open(),
        "the selecting menu closes"
    );
    assert!(
        !menu_state(&app, second_menu).is_open(),
        "closeBehavior all closes every other open menu"
    );
}

#[test]
fn dropdown_menu_close_behavior_self_keeps_other_menus() {
    let mut app = test_app();
    let first = fruit_dropdown(&mut app, Md3DropdownCloseBehavior::SelfOnly);
    let second = fruit_dropdown(&mut app, Md3DropdownCloseBehavior::All);
    app.update();
    open_menu(&mut app, first);
    open_menu(&mut app, second);
    let first_menu = dropdown_state(&app, first).menu;
    let second_menu = dropdown_state(&app, second).menu;
    app.world_mut().trigger(Md3SelectionChanged {
        entity: first_menu,
        index: 0,
    });
    app.update();
    app.update();
    assert!(!menu_state(&app, first_menu).is_open());
    assert!(
        menu_state(&app, second_menu).is_open(),
        "closeBehavior self leaves other menus open"
    );
}

/// MAT-18: the external controller surface — open/close requests,
/// `set_text`, and programmatic selection
/// (`dropdown_menu.dart:433,452`; `MenuController.open/close`).
#[test]
fn dropdown_menu_external_controller_surface() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("one", "One"),
                Md3MenuItem::new("two", "Two"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let menu = dropdown_state(&app, dropdown).menu;
    let field = field_of(&app, dropdown);

    app.world_mut()
        .trigger(Md3DropdownOpenRequested::new(dropdown));
    app.update();
    assert!(menu_state(&app, menu).is_open(), "open request opens");
    app.world_mut()
        .trigger(Md3DropdownCloseRequested::new(dropdown));
    app.update();
    assert!(!menu_state(&app, menu).is_open(), "close request closes");

    // Host writes the controller text; the frame sync pushes it
    // into the inner field.
    let changed = app
        .world_mut()
        .get_mut::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .set_text("Two");
    if let Some(changed) = changed {
        app.world_mut().trigger(changed);
    }
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(field)
            .expect("field state")
            .value,
        "Two",
        "controller text reaches the field"
    );
    assert_eq!(dropdown_state(&app, dropdown).selected_index, None);

    // Programmatic selection by index rejects disabled/out-of-range.
    assert!(
        app.world_mut()
            .get_mut::<Md3DropdownMenuState>(dropdown)
            .expect("dropdown state")
            .select_index(1)
    );
    app.update();
    app.update();
    let state = dropdown_state(&app, dropdown);
    assert_eq!(state.selected_index, Some(1));
    assert_eq!(state.selected_value().as_deref(), Some("two"));
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(field)
            .expect("field state")
            .value,
        "Two"
    );
    assert!(
        !app.world_mut()
            .get_mut::<Md3DropdownMenuState>(dropdown)
            .expect("dropdown state")
            .select_index(99),
        "out-of-range selection is rejected"
    );
}

/// MAT-18: `expandedInsets` as an edge-insets rect widens the root
/// past the parent width, and `initialSelection` by value preselects
/// (`dropdown_menu.dart:433,562-566`).
#[test]
fn dropdown_menu_expanded_insets_rect_and_initial_selection_value() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .initial_selection_value("b")
            .expanded_insets_rect(UiRect::horizontal(Val::Px(10.0)))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let state = dropdown_state(&app, dropdown);
    assert_eq!(state.selected_index, Some(1), "initialSelection by value");
    assert_eq!(state.text, "Beta");
    let node = app.world().get::<Node>(dropdown).expect("root node");
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.margin.left, Val::Px(-10.0));
    assert_eq!(node.margin.right, Val::Px(-10.0));
}

fn required_bad(value: &str) -> Option<String> {
    if value == "bad" {
        Some("bad value".to_owned())
    } else {
        None
    }
}

/// MAT-18: `Md3DropdownMenuFormField` validates the selected value
/// and mirrors the error onto the inner field
/// (`dropdown_menu_form_field.dart:31`).
#[test]
fn dropdown_menu_form_field_validates_selected_value() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenuFormField::new("Pick")
            .items([
                Md3MenuItem::new("bad", "Bad"),
                Md3MenuItem::new("good", "Good"),
            ])
            .validator(required_bad)
            .autovalidate(AutovalidateMode::Always)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let field = field_of(&app, dropdown);

    app.world_mut()
        .get_mut::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .select_index(0);
    app.update();
    app.update();
    let form = app
        .world()
        .get::<Md3DropdownMenuFormFieldState>(dropdown)
        .expect("form state");
    assert_eq!(form.error_text, "bad value");
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(field)
            .expect("field state")
            .error_text,
        "bad value",
        "the error reaches the inner field decoration"
    );

    app.world_mut()
        .get_mut::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .select_index(1);
    app.update();
    app.update();
    let form = app
        .world()
        .get::<Md3DropdownMenuFormFieldState>(dropdown)
        .expect("form state");
    assert_eq!(form.error_text, "", "a valid value clears the error");
    assert!(form.touched);
}

#[test]
fn dropdown_menu_form_field_on_user_interaction_and_force_error() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenuFormField::new("Pick")
            .items([
                Md3MenuItem::new("bad", "Bad"),
                Md3MenuItem::new("good", "Good"),
            ])
            .initial_selection_value("bad")
            .validator(required_bad)
            .autovalidate(AutovalidateMode::OnUserInteraction)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let form = app
        .world()
        .get::<Md3DropdownMenuFormFieldState>(dropdown)
        .expect("form state");
    assert_eq!(
        form.error_text, "",
        "an untouched invalid preselection does not error yet"
    );
    assert!(!form.touched);

    // force_error_text wins over everything, in every mode.
    app.world_mut()
        .get_mut::<Md3DropdownMenuFormFieldState>(dropdown)
        .expect("form state")
        .force_error_text = Some("forced!".to_owned());

    // Drive a selection change so the sync pass runs.
    app.world_mut()
        .get_mut::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .select_index(1);
    app.update();
    app.update();
    let form = app
        .world()
        .get::<Md3DropdownMenuFormFieldState>(dropdown)
        .expect("form state");
    assert_eq!(form.error_text, "forced!", "forced error text wins");
}

/// MAT-18: `Md3DropdownButtonFormField` validates the committed
/// button value and paints the trigger error state
/// (`dropdown.dart:1792`).
#[test]
fn dropdown_button_form_field_validates_and_repaints() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let error_color = theme.color_scheme().color(SemanticToken::Error);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButtonFormField::new()
            .items_with_values([("Bad", "bad"), ("Good", "good")])
            .selected_index(0)
            .validator(required_bad)
            .autovalidate(AutovalidateMode::Always)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    // Force a changed pass in case spawn-time validation is queued.
    if app
        .world()
        .get::<Md3DropdownButtonFormFieldState>(dropdown)
        .expect("form state")
        .error_text
        .is_empty()
    {
        let menu = app
            .world()
            .get::<Md3DropdownButtonState>(dropdown)
            .expect("button state")
            .menu;
        app.world_mut().trigger(Md3SelectionChanged {
            entity: menu,
            index: 0,
        });
        app.update();
        app.update();
    }

    let form = app
        .world()
        .get::<Md3DropdownButtonFormFieldState>(dropdown)
        .expect("form state");
    assert_eq!(form.error_text, "bad value");
    let trigger = button_trigger(&app, dropdown);
    let meta = app
        .world()
        .get::<Md3A11yMeta>(trigger)
        .expect("trigger meta");
    assert_eq!(meta.error_hint.as_deref(), Some("bad value"));
    let border = app
        .world()
        .get::<BorderColor>(trigger)
        .expect("trigger border");
    assert_eq!(border.top, error_color, "the underline paints the error");

    let menu = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("button state")
        .menu;
    app.world_mut().trigger(Md3SelectionChanged {
        entity: menu,
        index: 1,
    });
    app.update();
    app.update();
    let form = app
        .world()
        .get::<Md3DropdownButtonFormFieldState>(dropdown)
        .expect("form state");
    assert_eq!(form.error_text, "", "selecting a valid value clears");
    let border = app
        .world()
        .get::<BorderColor>(trigger)
        .expect("trigger border");
    assert_ne!(border.top, error_color, "the underline restores");
}
