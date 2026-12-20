use super::common::{component, keyboard_input, settle, spawn_ui, test_app, type_text, write_key};

use super::focus;

use std::sync::{Arc, Mutex};

use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};

use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldState};

use bevy_ui_material::core::events::{Md3TextChanged, Md3TextSubmitted};

/// Typing updates the value and emits `Md3TextChanged`; Enter emits
/// `Md3TextSubmitted`, mirroring Flutter's `onChanged` / `onSubmitted`.
///
/// Ports `test/text_field_test.dart` ("TextField passes onEditingComplete to
/// EditableText") and `test/text_form_field_test.dart` ("onFieldSubmit
/// callbacks are called").
#[test]
fn keyboard_typing_backspace_and_enter_emit_events() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field);

    let changed = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&changed);
    app.world_mut()
        .entity_mut(field)
        .observe(move |event: On<Md3TextChanged>| {
            sink.lock().expect("change log").push(event.value.clone());
        });
    let submitted = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&submitted);
    app.world_mut()
        .entity_mut(field)
        .observe(move |event: On<Md3TextSubmitted>| {
            sink.lock().expect("submit log").push(event.value.clone());
        });

    type_text(&mut app, "ab");
    write_key(&mut app, keyboard_input(KeyCode::Backspace, Key::Backspace));
    app.update();
    write_key(&mut app, keyboard_input(KeyCode::Enter, Key::Enter));
    app.update();

    assert_eq!(component::<Md3TextFieldState>(&app, field).value, "a");
    let log = changed.lock().expect("change log").join(",");
    assert_eq!(log, "a,ab,a");
    let log = submitted.lock().expect("submit log").join(",");
    assert_eq!(log, "a");
}

/// `maxLength` truncates typed input to the limit and rejects further input.
///
/// Ports `test/text_field_test.dart` ("maxLength limits input.").
#[test]
fn max_length_limits_typed_input() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextField::new("Code").max_chars(10).build();
    assert!(field.insert_str(entity, "0123456789101112").is_some());
    assert_eq!(field.value, "0123456789");
    assert!(field.insert_char(entity, 'x').is_none());
    assert_eq!(field.value, "0123456789");
    assert_eq!(field.counter_text().as_deref(), Some("10/10"));
}

/// A surrogate pair counts as one character, matching Flutter's
/// "maxLength limits input with surrogate pairs".
///
/// Ports `test/text_field_test.dart` (same-named test).
#[test]
fn max_length_keeps_surrogate_pairs_intact() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextField::new("Code").max_chars(10).build();
    assert!(field.insert_str(entity, "😆0123456789101112").is_some());
    assert_eq!(field.value, "😆012345678");
    assert_eq!(field.char_count(), 10);
}

/// A maxed-out field ignores inserts in the middle; a full controller update
/// with a non-collapsed selection is truncated to the limit like Flutter's
/// enforced formatter.
///
/// Ports `test/text_field_test.dart` ("maxLength limits input in the center of
/// a maxed-out field" and the non-collapsed selection variant).
#[test]
fn max_length_blocks_center_insert_and_truncates_replacement() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextField::new("Code")
        .max_chars(10)
        .value("0123456789")
        .build();

    field.set_cursor(4);
    assert!(field.insert_str(entity, "9999999").is_none());
    assert_eq!(field.value, "0123456789");

    field.set_selection(8, 10);
    assert!(field.set_value(entity, "01234569999999").is_some());
    assert_eq!(field.value, "0123456999");
    assert_eq!(field.cursor, 10);
}

/// A pending IME preedit is displayed but not committed until `commit_ime`.
///
/// Ports `test/text_field_test.dart` ("Composing change does not hide selection
/// handle caret") for the composition/value split.
#[test]
fn ime_preedit_stays_separate_until_committed() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextFieldState::with_value("ab");
    field.set_ime_preedit("にほ");
    assert!(field.is_composing());
    assert_eq!(field.value, "ab");
    assert_eq!(field.display_text(), "abにほ");

    assert!(field.commit_ime(entity, "日本").is_some());
    assert_eq!(field.value, "ab日本");
    assert!(!field.is_composing());

    field.set_ime_preedit("");
    assert!(!field.is_composing());
}

/// Selection offsets snap to UTF-8 boundaries and replacing a selection keeps
/// the cursor consistent with the text length.
///
/// Ports `test/text_field_test.dart` ("Selection is consistent with text
/// length") and "Can long press to select".
#[test]
fn selection_offsets_stay_on_char_boundaries() {
    let entity = Entity::PLACEHOLDER;
    let mut field = Md3TextFieldState::with_value("aéb");
    field.set_selection(1, 3);
    assert_eq!(field.selected_text(), Some("é"));
    assert_eq!(field.selection_range(), Some((1, 3)));

    assert!(field.insert_char(entity, 'x').is_some());
    assert_eq!(field.value, "axb");
    assert_eq!(field.cursor, 2);

    field.select_all();
    assert_eq!(field.selected_text(), Some("axb"));
    field.set_cursor(1);
    assert_eq!(field.selected_text(), None);
    field.set_cursor(99);
    assert_eq!(field.cursor, 3);
}

/// Flutter's `maxLength` counts grapheme clusters, so a family emoji is one
/// character; the Rust state now matches that counting rule.
///
/// Ports `test/text_field_test.dart` ("maxLength limits input with grapheme
/// clusters.").
#[test]
fn max_length_counts_grapheme_clusters() {
    let field = Md3TextField::new("Emoji")
        .max_chars(10)
        .value("👨‍👩‍👦0123456789101112")
        .build();
    assert_eq!(field.value, "👨‍👩‍👦012345678");
}

/// A single-line field drops newlines from pasted text.
///
/// Ports `test/text_field_test.dart` ("Cannot enter new lines onto single line
/// TextField").
#[test]
fn single_line_field_strips_newlines() {
    let mut field = Md3TextFieldState::new();
    assert!(field.insert_str(Entity::PLACEHOLDER, "abc\ndef").is_some());
    assert_eq!(field.value, "abcdef");
}
