//! md-inputs WP-12 acceptance tests (`plans/md-inputs.md` WP-12).

use super::common::{current_theme, keyboard_input, test_app};
use super::{blur, descendants, focus};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, FocusedInput};
use bevy::prelude::Node;
use bevy::ui::{Display, Val};

use bevy_ui_material::components::text_inputs::{
    Md3Autocomplete, Md3AutocompleteDirection, Md3AutocompleteSelected, Md3AutocompleteState,
    Md3TextFieldState,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::interaction::Md3InteractionState;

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

fn press_key(app: &mut App, field: Entity, key_code: KeyCode, logical: Key) {
    app.world_mut().trigger(FocusedInput::new(
        field,
        keyboard_input(key_code, logical),
        Entity::PLACEHOLDER,
    ));
    app.update();
}

/// Rows currently painted in the pane, by a11y label.
fn pane_rows(app: &App, root: Entity) -> Vec<String> {
    let pane = state(app, root).pane;
    descendants(app, pane)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .get::<Md3A11yMeta>(entity)
                .and_then(|meta| meta.label.clone())
        })
        .collect()
}

/// WP-12/AC1+AC2: typing filters, arrows highlight, Enter selects
/// (event + write-back + suppression), Escape closes only the pane.
#[test]
fn autocomplete_filter_navigate_select_escape() {
    let mut app = test_app();
    let root = spawn_autocomplete(&mut app);
    app.update();
    let field = state(&app, root).field;
    focus(&mut app, field, FocusCause::Navigated);

    let selected: Arc<Mutex<Vec<(usize, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&selected);
    app.world_mut()
        .entity_mut(root)
        .observe(move |event: On<Md3AutocompleteSelected>| {
            sink.lock()
                .expect("selected log")
                .push((event.index, event.text.clone()));
        });

    // Type "ap": two matches, highlight on the first, pane visible.
    type_text(&mut app, field, "ap");
    let current = state(&app, root);
    assert_eq!(current.filtered_indices, vec![0, 1]);
    assert_eq!(current.highlighted, Some(0));
    assert!(current.is_open);
    assert_eq!(pane_rows(&app, root), vec!["Apple", "Apricot"]);
    let pane_node = app.world().get::<Node>(current.pane).expect("pane node");
    assert_eq!(
        pane_node.display,
        Display::Flex,
        "pane visible while focused+open"
    );

    // ArrowDown moves the highlight; Enter selects Apricot.
    press_key(&mut app, field, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(state(&app, root).highlighted, Some(1));
    press_key(&mut app, field, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *selected.lock().expect("selected log"),
        vec![(1, "Apricot".to_owned())],
        "selection event carries index + text"
    );
    let field_state = app.world().get::<Md3TextFieldState>(field).expect("field");
    assert_eq!(field_state.value, "Apricot", "selection written back");
    assert!(!state(&app, root).is_open, "selection closes the pane");

    // Requery suppression: the write-back change did not recompute
    // (filtered list still the "ap" result, flag consumed).
    let current = state(&app, root);
    assert_eq!(
        current.filtered_indices,
        vec![0, 1],
        "no requery on write-back"
    );
    assert!(!current.suppress_requery, "suppression consumed once");

    // Type again: recompute happens, Escape closes only the pane.
    type_text(&mut app, field, "ban");
    assert_eq!(state(&app, root).filtered_indices, vec![2]);
    press_key(&mut app, field, KeyCode::Escape, Key::Escape);
    let current = state(&app, root);
    assert!(!current.is_open, "Escape closes the pane");
    assert_eq!(current.query, "ban", "Escape keeps the query text");
    let field_state = app.world().get::<Md3TextFieldState>(field).expect("field");
    assert_eq!(field_state.value, "ban", "Escape keeps the field text");

    // Enter with the pane closed selects the first match.
    press_key(&mut app, field, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *selected.lock().expect("selected log"),
        vec![(1, "Apricot".to_owned()), (2, "Banana".to_owned())]
    );
}

/// WP-12/AC2: pane visibility is focus-gated.
#[test]
fn autocomplete_pane_is_focus_gated() {
    let mut app = test_app();
    let root = spawn_autocomplete(&mut app);
    app.update();
    let field = state(&app, root).field;
    focus(&mut app, field, FocusCause::Navigated);
    type_text(&mut app, field, "a");
    let pane = state(&app, root).pane;

    blur(&mut app);
    app.update();
    let pane_node = app.world().get::<Node>(pane).expect("pane node");
    assert_eq!(
        pane_node.display,
        Display::None,
        "blurred field hides the pane"
    );
    assert!(
        state(&app, root).is_open,
        "logical open state survives blur"
    );
}

/// WP-12/AC1: configurable pane height and a custom options builder.
fn prefix_only(text: &str, options: &[String]) -> Vec<usize> {
    options
        .iter()
        .enumerate()
        .filter(|(_, option)| option.starts_with(text))
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn autocomplete_custom_builder_and_max_height() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = current_theme(&app);
    let root = {
        let mut commands = app.world_mut().commands();
        Md3Autocomplete::new("Fruit")
            .options(["Apple", "Pineapple", "Apricot"])
            .options_builder(prefix_only)
            .options_max_height(96.0)
            .open_direction(Md3AutocompleteDirection::Up)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let current = state(&app, root);
    let pane_node = app.world().get::<Node>(current.pane).expect("pane node");
    assert_eq!(
        pane_node.max_height,
        Val::Px(96.0),
        "configurable pane height"
    );
    assert_eq!(
        pane_node.bottom,
        Val::Percent(100.0),
        "up direction anchors above"
    );

    let field = current.field;
    focus(&mut app, field, FocusCause::Navigated);
    // "Ap" prefix-matches Apple and Apricot (not Pineapple): the
    // custom builder is case-sensitive where the default is not.
    type_text(&mut app, field, "Ap");
    assert_eq!(state(&app, root).filtered_indices, vec![0, 2]);
    assert_eq!(pane_rows(&app, root), vec!["Apple", "Apricot"]);

    // PageDown jumps four, clamped to the last row.
    press_key(&mut app, field, KeyCode::PageDown, Key::PageDown);
    assert_eq!(state(&app, root).highlighted, Some(1));
    let _ = Md3InteractionState::new();
}

/// Issue #33: selecting the option that already equals the field text
/// emits no change event, so no suppression may stay armed — the next
/// input must recompute instead of being swallowed.
#[test]
fn autocomplete_selecting_current_text_does_not_swallow_next_input() {
    let mut app = test_app();
    let root = spawn_autocomplete(&mut app);
    app.update();
    let field = state(&app, root).field;
    focus(&mut app, field, FocusCause::Navigated);

    let selected: Arc<Mutex<Vec<(usize, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&selected);
    app.world_mut()
        .entity_mut(root)
        .observe(move |event: On<Md3AutocompleteSelected>| {
            sink.lock()
                .expect("selected log")
                .push((event.index, event.text.clone()));
        });

    type_text(&mut app, field, "Apple");
    assert_eq!(state(&app, root).filtered_indices, vec![0]);
    press_key(&mut app, field, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *selected.lock().expect("selected log"),
        vec![(0, "Apple".to_owned())],
        "selection event still fires for the equal option"
    );
    let current = state(&app, root);
    assert!(!current.is_open, "selection closes the pane");
    assert!(
        !current.suppress_requery,
        "no change event was emitted, so no suppression may stay armed"
    );

    // The next input recomputes instead of being swallowed.
    type_text(&mut app, field, "B");
    let current = state(&app, root);
    assert_eq!(current.query, "B", "query follows the next input");
    assert_eq!(
        current.filtered_indices,
        vec![2],
        "options recompute for the next input"
    );
    assert!(current.is_open, "pane reopens for the new query");
}
