//! WP-18/F-04 acceptance tests (`plans/bevy-ui-integration.md` WP-18):
//! the autocomplete popup adopts upstream `ListBox`/`ListItem`,
//! while Flutter `RawAutocomplete` keyboard semantics (clamp,
//! page step, focus stays in the field, options excluded from Tab
//! traversal) stay with the Md3 state machine. Flutter references
//! are to `packages/flutter/lib/src/widgets/autocomplete.dart` in
//! the Flutter checkout; upstream references are to
//! `bevy_ui_widgets-0.20.1/src/list.rs`.

use super::common::{click_pointer_no_press, current_theme, keyboard_input, test_app};
use super::{descendants, focus};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus, InputFocusVisible};
use bevy::prelude::MinimalPlugins;
use bevy::ui::{Selectable, Selected};
use bevy::ui_widgets::{ActiveDescendant, ListBox, ListItem, ReselectListRow, ValueChange};
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::SemanticsProperties;

use bevy_ui_material::components::selection::{Md3DropdownMenu, Md3DropdownMenuState, Md3MenuItem};
use bevy_ui_material::components::text_inputs::{
    Md3Autocomplete, Md3AutocompleteSelected, Md3AutocompleteState, Md3TextFieldState,
};

fn spawn_autocomplete(app: &mut App) -> Entity {
    let parent = app.world_mut().spawn_empty().id();
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Autocomplete::new("Fruit")
        .options(["Apple", "Apricot", "Banana"])
        .spawn(&mut commands, parent, &theme)
}

fn state(app: &App, root: Entity) -> Md3AutocompleteState {
    app.world()
        .get::<Md3AutocompleteState>(root)
        .expect("autocomplete state")
        .clone()
}

fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Types into the inner field and fires the text-changed event.
fn type_text(app: &mut App, field: Entity, text: &str) {
    let changed = {
        let mut field_state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        field_state.set_value(field, text.to_owned())
    };
    if let Some(changed) = changed {
        app.world_mut().trigger(changed);
    }
    app.update();
}

/// Presses `key_code` through the field's `FocusedInput` observer
/// path (the headless equivalent of the dispatched key).
fn press_key(app: &mut App, field: Entity, key_code: KeyCode, logical: Key) {
    app.world_mut().trigger(FocusedInput::new(
        field,
        keyboard_input(key_code, logical),
        Entity::PLACEHOLDER,
    ));
    app.update();
}

/// ListItem rows currently in the pane, in spawn order.
fn pane_rows(app: &App, root: Entity) -> Vec<Entity> {
    let pane = state(app, root).pane;
    descendants(app, pane)
        .into_iter()
        .filter(|entity| app.world().get::<ListItem>(*entity).is_some())
        .collect()
}

fn active_descendant(app: &App, root: Entity) -> Option<Entity> {
    let pane = state(app, root).pane;
    app.world()
        .get::<ActiveDescendant>(pane)
        .expect("pane carries ActiveDescendant")
        .0
}

fn observe_selections(app: &mut App, root: Entity) -> Arc<Mutex<Vec<(usize, String)>>> {
    let selected: Arc<Mutex<Vec<(usize, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&selected);
    app.world_mut()
        .entity_mut(root)
        .observe(move |event: On<Md3AutocompleteSelected>| {
            sink.lock()
                .expect("selected log")
                .push((event.index, event.text.clone()));
        });
    selected
}

/// WP-18 step 1 (spike, pinned): upstream `ListBox` under
/// `MinimalPlugins` + `InputDispatchPlugin` drives its own
/// keyboard — arrows *wrap* (`list.rs:129-148` upstream), Home/End
/// jump (`list.rs:150-157`), Enter emits `ValueChange` for a new
/// row and `ReselectListRow` for the already-selected one
/// (`list.rs:159-179`). The wrap is exactly why the autocomplete
/// keeps Flutter's clamping state machine
/// (`autocomplete.dart:551`, `_updateHighlight` clamps) instead of
/// delegating its field-focused keys to upstream.
#[test]
fn upstream_listbox_spike_wraps_and_emits_value_change_and_reselect() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::input::InputPlugin);
    app.add_plugins(bevy::input_focus::InputDispatchPlugin);
    app.add_plugins(bevy::ui_widgets::ListBoxPlugin);
    app.init_resource::<InputFocus>();
    app.init_resource::<InputFocusVisible>();
    if !app
        .world()
        .contains_resource::<bevy::ecs::message::Messages<KeyboardInput>>()
    {
        app.add_message::<KeyboardInput>();
    }

    // `dispatch_focused_input` only runs while a primary window
    // exists (`windows.single()` gate in bevy_input_focus), so the
    // headless spike spawns the marker directly.
    app.world_mut().spawn(bevy::window::PrimaryWindow);
    let parent = app.world_mut().spawn_empty().id();
    let listbox = app.world_mut().spawn((ListBox, ChildOf(parent))).id();
    let mut rows = Vec::new();
    for _ in 0..3 {
        rows.push(app.world_mut().spawn((ListItem, ChildOf(listbox))).id());
    }
    app.world_mut()
        .entity_mut(listbox)
        .insert(ActiveDescendant(Some(rows[0])));
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(listbox, FocusCause::Navigated);

    let values: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let value_sink = Arc::clone(&values);
    app.world_mut()
        .entity_mut(listbox)
        .observe(move |event: On<ValueChange<Entity>>| {
            value_sink.lock().expect("value log").push(event.value);
        });
    let reselects: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let reselect_sink = Arc::clone(&reselects);
    app.world_mut()
        .entity_mut(listbox)
        .observe(move |event: On<ReselectListRow>| {
            reselect_sink.lock().expect("reselect log").push(event.row);
        });

    let press = |app: &mut App, key_code: KeyCode, logical: Key| {
        app.world_mut()
            .write_message(keyboard_input(key_code, logical));
        settle(app, 2);
        app.world().get::<ActiveDescendant>(listbox).expect("AD").0
    };

    assert_eq!(
        press(&mut app, KeyCode::ArrowDown, Key::ArrowDown),
        Some(rows[1])
    );
    assert_eq!(press(&mut app, KeyCode::End, Key::End), Some(rows[2]));
    assert_eq!(
        press(&mut app, KeyCode::ArrowDown, Key::ArrowDown),
        Some(rows[0]),
        "upstream wraps past the last row (unlike Flutter's clamp)"
    );
    assert_eq!(
        press(&mut app, KeyCode::ArrowDown, Key::ArrowDown),
        Some(rows[1])
    );
    assert_eq!(press(&mut app, KeyCode::Home, Key::Home), Some(rows[0]));

    // Enter on the unselected active row commits via ValueChange.
    app.world_mut()
        .write_message(keyboard_input(KeyCode::Enter, Key::Enter));
    settle(&mut app, 2);
    assert_eq!(
        *values.lock().expect("value log"),
        vec![rows[0]],
        "Enter proposes the active row as the new value"
    );
    assert!(
        reselects.lock().expect("reselect log").is_empty(),
        "no reselect for a fresh selection"
    );

    // Enter on the now-selected active row is a reselect.
    app.world_mut().entity_mut(rows[0]).insert(Selected);
    app.world_mut()
        .write_message(keyboard_input(KeyCode::Enter, Key::Enter));
    settle(&mut app, 2);
    assert_eq!(
        *reselects.lock().expect("reselect log"),
        vec![rows[0]],
        "Enter on the selected row reselects instead of changing value"
    );
    assert_eq!(
        values.lock().expect("value log").len(),
        1,
        "a reselect emits no second ValueChange"
    );
}

/// WP-18 step 2+3: the autocomplete pane is a `ListBox`, rows are
/// `ListItem`+`Selectable`, `Selected`/`ActiveDescendant` mirror
/// the Md3 highlight, focus stays on the field, rows carry no
/// `TabIndex` (Flutter `ExcludeFocus`, so Tab leaves the popup to
/// the next real stop), and the single a11y writer decision is
/// pinned: pane `SemanticsProperties(Role::ListBox)` published by
/// the foundation sync, rows `Role::ListItem` with explicit
/// selected state.
#[test]
fn autocomplete_pane_is_listbox_with_mirrored_highlight_and_a11y() {
    let mut app = test_app();
    let root = spawn_autocomplete(&mut app);
    app.update();
    let field = state(&app, root).field;
    focus(&mut app, field, FocusCause::Navigated);
    type_text(&mut app, field, "ap");
    settle(&mut app, 3);

    let pane = state(&app, root).pane;
    assert!(
        app.world().get::<ListBox>(pane).is_some(),
        "the options pane carries upstream ListBox"
    );
    let properties = app
        .world()
        .get::<SemanticsProperties>(pane)
        .expect("pane semantics properties");
    assert_eq!(
        properties.role,
        accesskit::Role::ListBox,
        "pane properties pin the ListBox role for the foundation writer"
    );
    let pane_node = app
        .world()
        .get::<AccessibilityNode>(pane)
        .expect("pane node published by the foundation sync");
    assert_eq!(pane_node.role(), accesskit::Role::ListBox);

    let rows = pane_rows(&app, root);
    assert_eq!(rows.len(), 2, "two ListItem rows for \"ap\"");
    for row in &rows {
        assert!(
            app.world().get::<Selectable>(*row).is_some(),
            "ListItem requires Selectable"
        );
        assert!(
            app.world()
                .get::<bevy::input_focus::tab_navigation::TabIndex>(*row)
                .is_none(),
            "rows are excluded from Tab traversal (Flutter ExcludeFocus)"
        );
    }
    assert!(
        app.world().get::<Selected>(rows[0]).is_some(),
        "highlighted row is Selected"
    );
    assert!(
        app.world().get::<Selected>(rows[1]).is_none(),
        "non-highlighted row is not Selected"
    );
    assert_eq!(active_descendant(&app, root), Some(rows[0]));

    let row0_node = app
        .world()
        .get::<AccessibilityNode>(rows[0])
        .expect("row0 node");
    assert_eq!(row0_node.role(), accesskit::Role::ListItem);
    assert_eq!(row0_node.label(), Some("Apple"));
    assert_eq!(row0_node.is_selected(), Some(true));
    let row1_node = app
        .world()
        .get::<AccessibilityNode>(rows[1])
        .expect("row1 node");
    assert_eq!(row1_node.role(), accesskit::Role::ListItem);
    assert_eq!(row1_node.label(), Some("Apricot"));
    assert_eq!(
        row1_node.is_selected(),
        Some(false),
        "mutually-exclusive rows expose an explicit unselected state"
    );

    // ArrowDown moves highlight + Selected + ActiveDescendant, and
    // focus stays on the field (combobox pattern).
    press_key(&mut app, field, KeyCode::ArrowDown, Key::ArrowDown);
    settle(&mut app, 2);
    assert_eq!(state(&app, root).highlighted, Some(1));
    assert_eq!(active_descendant(&app, root), Some(rows[1]));
    assert!(app.world().get::<Selected>(rows[1]).is_some());
    assert!(app.world().get::<Selected>(rows[0]).is_none());
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(field),
        "popup navigation never steals field focus"
    );

    // Home/End jump while open; while closed they are ignored so
    // the field keeps caret Home/End.
    press_key(&mut app, field, KeyCode::Home, Key::Home);
    settle(&mut app, 2);
    assert_eq!(state(&app, root).highlighted, Some(0), "Home jumps first");
    assert_eq!(active_descendant(&app, root), Some(rows[0]));
    press_key(&mut app, field, KeyCode::End, Key::End);
    settle(&mut app, 2);
    assert_eq!(state(&app, root).highlighted, Some(1), "End jumps last");
    assert_eq!(active_descendant(&app, root), Some(rows[1]));

    press_key(&mut app, field, KeyCode::Escape, Key::Escape);
    settle(&mut app, 2);
    assert!(!state(&app, root).is_open, "Escape closes the pane");
    press_key(&mut app, field, KeyCode::Home, Key::Home);
    settle(&mut app, 2);
    assert_eq!(
        state(&app, root).highlighted,
        Some(1),
        "Home on a closed pane does not move the highlight"
    );
}

/// WP-18 step 2: a pointer click on a non-highlighted row commits
/// through upstream's `ValueChange<Entity>` bridge — exactly one
/// `Md3AutocompleteSelected`, written back into the field.
#[test]
fn autocomplete_row_click_commits_through_value_change() {
    let mut app = test_app();
    let root = spawn_autocomplete(&mut app);
    app.update();
    let field = state(&app, root).field;
    focus(&mut app, field, FocusCause::Navigated);
    let selected = observe_selections(&mut app, root);

    type_text(&mut app, field, "ap");
    settle(&mut app, 3);
    let rows = pane_rows(&app, root);
    assert_eq!(rows.len(), 2);
    assert_eq!(state(&app, root).highlighted, Some(0), "Apple highlighted");

    click_pointer_no_press(&mut app, rows[1]);
    settle(&mut app, 3);
    assert_eq!(
        *selected.lock().expect("selected log"),
        vec![(1, "Apricot".to_owned())],
        "one commit for the clicked row (no Activate double-fire)"
    );
    let field_state = app.world().get::<Md3TextFieldState>(field).expect("field");
    assert_eq!(field_state.value, "Apricot", "selection written back");
    assert!(!state(&app, root).is_open, "click closes the pane");
}

/// WP-18 step 2 (re-select trap): clicking the already-selected
/// (highlighted) row makes upstream emit `ReselectListRow`, not
/// `ValueChange` (`list.rs:268-275` upstream). The bridge routes it
/// through the same apply path, so the click still commits once.
#[test]
fn autocomplete_highlighted_row_click_commits_through_reselect() {
    let mut app = test_app();
    let root = spawn_autocomplete(&mut app);
    app.update();
    let field = state(&app, root).field;
    focus(&mut app, field, FocusCause::Navigated);
    let selected = observe_selections(&mut app, root);

    type_text(&mut app, field, "ap");
    settle(&mut app, 3);
    let rows = pane_rows(&app, root);
    assert_eq!(rows.len(), 2);
    assert!(
        app.world().get::<Selected>(rows[0]).is_some(),
        "the highlighted row is the selected one upstream will reselect"
    );

    click_pointer_no_press(&mut app, rows[0]);
    settle(&mut app, 3);
    assert_eq!(
        *selected.lock().expect("selected log"),
        vec![(0, "Apple".to_owned())],
        "reselect still commits the highlighted row exactly once"
    );
    let field_state = app.world().get::<Md3TextFieldState>(field).expect("field");
    assert_eq!(field_state.value, "Apple", "selection written back");
    assert!(!state(&app, root).is_open, "reselect closes the pane");
}

/// WP-18 step 4 (boundary pinned): the dropdown menu surface is
/// *not* a ListBox — it stays the upstream `MenuPopup` surface its
/// `Md3Menu` already builds on, because menu items are actions
/// (submenus/disabled/leading icons), not selectable listbox rows.
#[test]
fn dropdown_menu_surface_stays_menu_popup_not_listbox() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = current_theme(&app);
    let root = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app, 2);
    let menu = app
        .world()
        .get::<Md3DropdownMenuState>(root)
        .expect("dropdown state")
        .menu;
    assert!(
        app.world()
            .get::<bevy::ui_widgets::MenuPopup>(menu)
            .is_some(),
        "dropdown surface remains an upstream MenuPopup"
    );
    assert!(
        app.world().get::<ListBox>(menu).is_none(),
        "dropdown menus are not ListBoxes (items are actions)"
    );
}
