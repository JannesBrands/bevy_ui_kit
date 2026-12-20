//! found-text-input WP-2 acceptance tests (profile + keyboard wiring).

use super::common::{field_state, press_logical_key, settle, spawn_ui, test_app};

use super::focus;

use std::sync::{Arc, Mutex};

use bevy::ecs::observer::On;
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusCause;

use bevy_ui_foundation::TextEditShortcutProfile;

use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldState, Md3TextSelectionAction, Md3TextSelectionActionRequested,
};

fn set_profile(app: &mut bevy::app::App, profile: TextEditShortcutProfile) {
    app.world_mut().insert_resource(profile);
}

fn press_modifier(app: &mut bevy::app::App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
}

/// WP-2/T07: Windows profile — Super+A is inert, Ctrl+A selects all.
#[test]
fn windows_profile_command_is_ctrl_only() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::WindowsLinux);
    // WP-28-1: selection below is driven by the shortcut profile
    // alone; the desktop focus select-all would pre-select.
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("abcd")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    press_modifier(&mut app, KeyCode::SuperLeft);
    press_logical_key(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    assert_eq!(
        field_state(&app, field).selection,
        None,
        "Super+A must not select on the Windows profile"
    );
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::SuperLeft);
    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    assert_eq!(
        field_state(&app, field).selection,
        Some((0, 4)),
        "Ctrl+A selects all on the Windows profile"
    );
}

/// WP-2/T07+F01: macOS profile — Cmd+A selects, plain Ctrl+A goes to
/// the line start instead of selecting.
#[test]
fn macos_profile_command_is_super_and_ctrl_a_is_line_start() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::MacOs);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("abcd").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    assert_eq!(field_state(&app, field).cursor, 4);

    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    let state = field_state(&app, field);
    assert_eq!(state.cursor, 0, "macOS Ctrl+A moves to the line start");
    assert_eq!(state.selection, None, "macOS Ctrl+A does not select all");
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ControlLeft);

    press_modifier(&mut app, KeyCode::SuperLeft);
    press_logical_key(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    assert_eq!(
        field_state(&app, field).selection,
        Some((0, 4)),
        "Cmd+A selects all on macOS"
    );
}

/// WP-2/T21: logical key matching — AZERTY Ctrl+A arrives as logical
/// "a" on physical KeyQ and still selects.
#[test]
fn azerty_logical_a_on_physical_q_selects_all() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::WindowsLinux);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("abcd").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::KeyQ, Key::Character("a".into()));
    assert_eq!(
        field_state(&app, field).selection,
        Some((0, 4)),
        "logical 'a' on physical KeyQ triggers Ctrl+A"
    );
}

/// WP-2/T03+T04: Ctrl+Backspace deletes to the word boundary;
/// Home goes to the line start, Ctrl+Home to the document start.
#[test]
fn word_delete_and_home_line_vs_document() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::WindowsLinux);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio")
            .value("hello world\nsecond line")
            .max_lines(2)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    let value = field_state(&app, field).value;
    assert!(
        !value.contains("line"),
        "Ctrl+Backspace deletes to the word boundary, got {value:?}"
    );
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ControlLeft);

    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    let state = field_state(&app, field);
    assert_eq!(
        state.cursor, 12,
        "Home goes to the current line start (after the newline)"
    );
    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(
        field_state(&app, field).cursor,
        0,
        "Ctrl+Home goes to the document start"
    );
}

/// WP-2/F02: Shift+Delete cuts the selection.
#[test]
fn shift_delete_cuts_selection() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::WindowsLinux);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("abcd").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .select_all();

    let actions: Arc<Mutex<Vec<Md3TextSelectionAction>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&actions);
    app.world_mut()
        .entity_mut(field)
        .observe(move |event: On<Md3TextSelectionActionRequested>| {
            sink.lock().expect("action log").push(event.action);
        });

    press_modifier(&mut app, KeyCode::ShiftLeft);
    press_logical_key(&mut app, KeyCode::Delete, Key::Delete);
    assert_eq!(
        *actions.lock().expect("action log"),
        vec![Md3TextSelectionAction::Cut],
        "Shift+Delete emits Cut"
    );
    assert_eq!(field_state(&app, field).value, "", "selection deleted");
}

fn release_modifier(app: &mut bevy::app::App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(key);
}

fn set_cursor(app: &mut bevy::app::App, field: bevy::ecs::entity::Entity, byte: usize) {
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .set_cursor(byte);
}

/// Spawns a focused multiline field under the macOS profile.
fn macos_field(app: &mut bevy::app::App, value: &str) -> bevy::ecs::entity::Entity {
    set_profile(app, TextEditShortcutProfile::MacOs);
    let field = spawn_ui(app, |parent, theme| {
        Md3TextField::new("Notes")
            .value(value)
            .max_lines(3)
            .spawn(parent, theme)
    });
    settle(app);
    focus(app, field, FocusCause::Navigated);
    settle(app);
    field
}

/// WP-25-6/TXT-04: macOS Cmd+Left/Right are line-break moves and
/// Alt+Left/Right are word moves (`default_text_editing_shortcuts.dart:645-648,663-666`).
/// Headless without a layout snapshot the line move falls back to
/// the paragraph boundary.
#[test]
fn macos_cmd_arrows_move_to_line_break_alt_arrows_move_by_word() {
    let mut app = test_app();
    let field = macos_field(&mut app, "alpha beta\ngamma delta");
    // Caret at the end (after "delta").
    press_modifier(&mut app, KeyCode::SuperLeft);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        11,
        "Cmd+Left lands on the current line start"
    );
    press_logical_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(
        field_state(&app, field).cursor,
        22,
        "Cmd+Right returns to the line end (paragraph end here)"
    );
    release_modifier(&mut app, KeyCode::SuperLeft);

    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        17,
        "Alt+Left on macOS is the word move (start of \"delta\")"
    );
    release_modifier(&mut app, KeyCode::AltLeft);
}

/// WP-25-6/TXT-04: macOS Alt+Up/Down are line-break moves, not the
/// adjacent-line or document moves (`:649-652`); Shift+Alt extends
/// to the paragraph boundary (`:658-661`).
#[test]
fn macos_alt_up_down_are_line_break_moves() {
    let mut app = test_app();
    let field = macos_field(&mut app, "one\ntwo\nthree");
    set_cursor(&mut app, field, 9);
    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        field_state(&app, field).cursor,
        8,
        "Alt+Up lands on the line-break start, not the document start"
    );
    set_cursor(&mut app, field, 9);
    press_modifier(&mut app, KeyCode::ShiftLeft);
    press_logical_key(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    let state = field_state(&app, field);
    assert_eq!(
        state.cursor, 8,
        "Shift+Alt+Up extends to the paragraph start"
    );
    assert_eq!(
        state.selection,
        Some((8, 9)),
        "extend keeps the anchor at 9"
    );
    release_modifier(&mut app, KeyCode::ShiftLeft);
    release_modifier(&mut app, KeyCode::AltLeft);
}

/// WP-25-6/TXT-04: macOS Home/End only scroll (`:684-689`), plain
/// PageUp/PageDown only scroll (`:695-702`); Shift+Home/End extends
/// to the document boundary (`:690-693`) and Shift+Page extends by
/// a page (`:703-716`).
#[test]
fn macos_home_end_and_page_scroll_without_moving_the_caret() {
    let mut app = test_app();
    let field = macos_field(&mut app, "one\ntwo\nthree");
    set_cursor(&mut app, field, 9);

    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(
        field_state(&app, field).cursor,
        9,
        "plain Home scrolls only on macOS"
    );
    press_logical_key(&mut app, KeyCode::End, Key::End);
    assert_eq!(
        field_state(&app, field).cursor,
        9,
        "plain End scrolls only on macOS"
    );
    press_logical_key(&mut app, KeyCode::PageDown, Key::PageDown);
    assert_eq!(
        field_state(&app, field).cursor,
        9,
        "plain PageDown scrolls only on macOS"
    );

    press_modifier(&mut app, KeyCode::ShiftLeft);
    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    let state = field_state(&app, field);
    assert_eq!(state.cursor, 0, "Shift+Home extends to the document start");
    assert_eq!(state.selection, Some((0, 9)));
    set_cursor(&mut app, field, 9);
    press_logical_key(&mut app, KeyCode::PageDown, Key::PageDown);
    let state = field_state(&app, field);
    assert_eq!(
        state.cursor, 13,
        "Shift+PageDown extends by a page (to the end)"
    );
    assert_eq!(state.selection, Some((9, 13)));
    release_modifier(&mut app, KeyCode::ShiftLeft);
}

/// WP-25-6/TXT-04: macOS Ctrl+T transposes around the caret
/// (`:681-682`, `editable_text.dart:5590-5623`); at position 0 it is
/// a no-op and never inserts the letter.
#[test]
fn macos_ctrl_t_transposes_characters() {
    let mut app = test_app();
    let field = macos_field(&mut app, "ab");
    set_cursor(&mut app, field, 1);
    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::KeyT, Key::Character("t".into()));
    let state = field_state(&app, field);
    assert_eq!(state.value, "ba", "Ctrl+T swaps the pair around the caret");
    assert_eq!(state.cursor, 2, "the caret advances past the pair");

    set_cursor(&mut app, field, 0);
    press_logical_key(&mut app, KeyCode::KeyT, Key::Character("t".into()));
    let state = field_state(&app, field);
    assert_eq!(state.value, "ba", "Ctrl+T at position 0 transposes nothing");
    assert_eq!(state.cursor, 0);
    release_modifier(&mut app, KeyCode::ControlLeft);
}

/// WP-25-6/TXT-03+05 rests: obscured fields ride the document
/// boundary for line-break moves and deletes (`editable_text.dart:5574-5575`),
/// not the mask's paragraph/visual line.
#[test]
fn obscured_line_break_moves_and_deletes_use_the_document_boundary() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::WindowsLinux);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .value("one\ntwo\nthree")
            .max_lines(3)
            .obscure_text(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    set_cursor(&mut app, field, 9);

    // Windows/Linux Alt+Left is the line-break move; obscured it
    // lands on the document start, not the paragraph start (8).
    press_modifier(&mut app, KeyCode::AltLeft);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        0,
        "obscured Alt+Left moves to the document start"
    );
    set_cursor(&mut app, field, 9);
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    let state = field_state(&app, field);
    assert_eq!(
        state.value, "hree",
        "obscured Alt+Backspace deletes to the document start"
    );
    assert_eq!(state.cursor, 0);
    release_modifier(&mut app, KeyCode::AltLeft);
}

/// WP-26-3/TXT-26: obscured word moves, extends, and deletes ride
/// the document boundary (`_nextWordBoundary()` =
/// `_documentBoundary()` under `obscureText`,
/// `editable_text.dart:5572-5573`), never the cleartext word
/// structure — the caret must not reveal the secret's word edges.
#[test]
fn obscured_word_moves_and_deletes_use_the_document_boundary() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::WindowsLinux);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .value("one two three")
            .max_lines(3)
            .obscure_text(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);

    // Ctrl+Left (word move on Windows/Linux) from inside "two"
    // lands on the document start, not the word start (byte 4).
    set_cursor(&mut app, field, 5);
    press_modifier(&mut app, KeyCode::ControlLeft);
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(
        field_state(&app, field).cursor,
        0,
        "obscured Ctrl+Left moves to the document start"
    );

    // Shift+Ctrl+Right extends to the document end.
    set_cursor(&mut app, field, 5);
    press_modifier(&mut app, KeyCode::ShiftLeft);
    press_logical_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(
        field_state(&app, field).selection,
        Some((5, 13)),
        "obscured Shift+Ctrl+Right extends to the document end"
    );
    release_modifier(&mut app, KeyCode::ShiftLeft);

    // Ctrl+Backspace deletes everything before the caret, not one
    // cleartext word.
    set_cursor(&mut app, field, 5);
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    let state = field_state(&app, field);
    assert_eq!(
        state.value, "wo three",
        "obscured Ctrl+Backspace deletes to the document start"
    );
    assert_eq!(state.cursor, 0);
    release_modifier(&mut app, KeyCode::ControlLeft);
}
