//! Keyboard editing tests, split from `text_inputs_feedback`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::clipboard::Clipboard;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Vec2};
use bevy::ui_widgets::Activate;
use bevy::window::Ime;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextField, CupertinoTextFieldState, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionToolbar,
};

use super::common::{component_of, spawn_widget, text_inputs_test_app};
use super::{Captured, capture_events, keyboard, toolbar_button, type_text, write_key};

/// Queues one keyboard message with an explicit press state.
fn write_key_state(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    write_key(
        app,
        KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
}

/// Queues a Ctrl+`key_code` chord (press Ctrl, press key, release Ctrl).
///
/// The keyboard system tracks modifiers from the message stream when no
/// `ButtonInput<Key>` resource exists, so the whole chord can ride one
/// frame like real key events do.
fn write_ctrl_key(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    write_key_state(app, key_code, logical_key, ButtonState::Pressed);
    write_key_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
}

/// Queues a Shift+`key_code` chord (press Shift, press key, release Shift).
fn write_shift_key(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Pressed);
    write_key_state(app, key_code, logical_key, ButtonState::Pressed);
    write_key_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Released);
}

/// Queues a Ctrl+Shift+`key_code` chord.
fn write_ctrl_shift_key(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    write_key_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Pressed);
    write_key_state(app, key_code, logical_key, ButtonState::Pressed);
    write_key_state(app, KeyCode::ShiftLeft, Key::Shift, ButtonState::Released);
    write_key_state(
        app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
}

/// Queues the Ctrl+letter shortcut for `character` on its home-row key.
fn write_ctrl_letter(app: &mut App, character: &str, key_code: KeyCode) {
    write_ctrl_key(app, key_code, Key::Character(character.into()));
}

/// Spawns a focused text field holding `value` (caret at the end).
fn focused_field_with(app: &mut App, value: &str) -> Entity {
    let root = spawn_widget(&mut *app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value(value.to_owned())
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    root
}

/// Reads the in-process clipboard text (the fallback `Clipboard` buffer).
fn clipboard_text(app: &mut App) -> String {
    let mut clipboard = app.world_mut().resource_mut::<Clipboard>();
    match clipboard.fetch_text().poll_result() {
        Some(Ok(text)) => text,
        Some(Err(error)) => panic!("clipboard read failed: {error:?}"),
        None => panic!("clipboard read unexpectedly pending"),
    }
}

/// Writes `text` into the in-process clipboard buffer.
fn set_clipboard_text(app: &mut App, text: &str) {
    app.world_mut()
        .resource_mut::<Clipboard>()
        .set_text(text)
        .expect("in-process clipboard write succeeds");
}

// ---------------------------------------------------------------------------
// Selection, clipboard, and IME (keyboard system + toolbar)
// ---------------------------------------------------------------------------

#[test]
fn keyboard_select_all_then_typing_replaces_the_selection() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = focused_field_with(&mut app, "hello");

    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert!(state.has_selection(), "Ctrl+A selects the whole value");
    assert_eq!(state.selection_range(), Some((0, 5)));
    assert_eq!(state.selected_text(), "hello");
    assert_eq!(state.cursor, 5);

    type_text(&mut app, "x");
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "x", "typing replaces the selection");
    assert!(!state.has_selection());
    assert_eq!(state.cursor, 1);
    assert_eq!(
        app.world()
            .resource::<Captured>()
            .changed
            .last()
            .map(|(_, text)| text.as_str()),
        Some("x")
    );
}

/// Found-text-input WP-3/T24: Ctrl+A on a read-only *secure* field
/// selects nothing, while the same read-only plain field selects all.
///
/// Sources: Flutter `editable_text.dart:960`
/// (`enableInteractiveSelection` defaults to `!readOnly || !obscureText`),
/// `:2164` (`_userSelectionEnabled` repeats the guard), and `:965-981`
/// (empty default `ToolbarOptions` for read-only obscured fields).
#[test]
fn keyboard_select_all_is_refused_for_read_only_secure_fields() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("secret".to_owned())
            .secure(true)
            .read_only(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);

    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert!(!state.selection_policy().can_select_all);
    assert!(!state.selection_policy().can_select);
    assert!(!state.can_select_all());
    assert!(!state.can_copy());

    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "secret");
    assert!(!state.has_selection(), "Ctrl+A selects nothing");
    assert_eq!(state.selection_range(), None);

    // The plain read-only field (not secure) still selects all.
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("secret".to_owned())
            .read_only(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((0, 6)));
}

#[test]
fn shift_extend_then_backspace_and_delete_remove_the_selection() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = focused_field_with(&mut app, "hello world");
    write_key(&mut app, keyboard(KeyCode::Home, Key::Home));
    for _ in 0..5 {
        write_shift_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    }
    app.update();
    let mut state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((0, 5)));
    assert_eq!(state.selected_text(), "hello");

    write_key(&mut app, keyboard(KeyCode::Backspace, Key::Backspace));
    app.update();
    state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, " world", "Backspace deletes the selection");
    assert_eq!(state.cursor, 0);
    assert!(!state.has_selection());

    // Forward Delete over a selection behaves the same way.
    for _ in 0..6 {
        write_shift_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    }
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).selected_text(),
        " world"
    );
    write_key(&mut app, keyboard(KeyCode::Delete, Key::Delete));
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "");
    assert_eq!(state.cursor, 0);
}

#[test]
fn ctrl_arrows_jump_words_and_ctrl_shift_arrows_extend_over_words() {
    let mut app = text_inputs_test_app();
    let root = focused_field_with(&mut app, "foo bar baz");
    // The builder leaves the caret at the end (after "baz").
    write_ctrl_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.cursor, 8, "Ctrl+Left lands at the start of 'baz'");
    assert!(!state.has_selection());

    write_ctrl_shift_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.cursor, 4, "Ctrl+Shift+Left extends to 'bar'");
    assert_eq!(state.selection_range(), Some((4, 8)));
    assert_eq!(state.selected_text(), "bar ");

    // Typing over the word selection replaces exactly that range.
    type_text(&mut app, "x");
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "foo xbaz");
    assert_eq!(state.cursor, 5);

    // Ctrl+Right jumps forward word-wise as well.
    write_ctrl_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.cursor, 8, "Ctrl+Right lands at the end of 'baz'");
}

#[test]
fn shift_home_and_shift_end_extend_to_the_boundaries() {
    let mut app = text_inputs_test_app();
    let root = focused_field_with(&mut app, "hello world");

    // Caret starts at the end; Shift+Home selects everything backwards.
    write_shift_key(&mut app, KeyCode::Home, Key::Home);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((0, 11)));
    assert_eq!(state.selected_text(), "hello world");
    assert_eq!(state.cursor, 0);

    // Plain Home collapses, then Shift+End selects forwards from home.
    write_key(&mut app, keyboard(KeyCode::Home, Key::Home));
    write_shift_key(&mut app, KeyCode::End, Key::End);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((0, 11)));
    assert_eq!(state.cursor, 11);

    write_key(&mut app, keyboard(KeyCode::Backspace, Key::Backspace));
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        ""
    );
}

#[test]
fn keyboard_clipboard_copy_cut_and_paste_round_trip() {
    let mut app = text_inputs_test_app();
    app.world_mut().init_resource::<Clipboard>();
    capture_events(&mut app);
    let root = focused_field_with(&mut app, "hello world");
    write_key(&mut app, keyboard(KeyCode::Home, Key::Home));
    for _ in 0..5 {
        write_shift_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    }
    app.update();

    // Copy keeps the selection and writes the raw selected text.
    write_ctrl_letter(&mut app, "c", KeyCode::KeyC);
    app.update();
    assert_eq!(clipboard_text(&mut app), "hello");
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "hello world", "copy never mutates the value");
    assert_eq!(state.selected_text(), "hello", "copy keeps the selection");

    // Cut writes the clipboard and deletes the selection.
    write_ctrl_letter(&mut app, "x", KeyCode::KeyX);
    app.update();
    assert_eq!(clipboard_text(&mut app), "hello");
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, " world");
    assert!(!state.has_selection());
    assert_eq!(
        app.world()
            .resource::<Captured>()
            .changed
            .last()
            .map(|(_, text)| text.as_str()),
        Some(" world"),
        "cut emits the change event"
    );

    // Paste inserts at the caret; control characters are stripped.
    set_clipboard_text(&mut app, "a\nb\tc!");
    write_ctrl_letter(&mut app, "v", KeyCode::KeyV);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "abc! world");
    assert_eq!(state.cursor, 4);
}

#[test]
fn multiline_paste_and_ime_commit_keep_newlines_single_line_strips_them() {
    // C59: multiline fields accept `\n` from paste/IME; single-line
    // fields strip it, as the old paste path always did.
    let mut app = text_inputs_test_app();
    app.world_mut().init_resource::<Clipboard>();
    app.add_message::<Ime>();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .max_lines(None)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);

    set_clipboard_text(&mut app, "a\nb");
    write_ctrl_letter(&mut app, "v", KeyCode::KeyV);
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "a\nb",
        "multiline paste keeps the newline"
    );

    assert!(
        app.world_mut()
            .write_message(Ime::Commit {
                window: Entity::PLACEHOLDER,
                value: "\nsecond".to_owned(),
            })
            .is_some()
    );
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "a\nb\nsecond",
        "multiline IME commit keeps the newline"
    );
}

#[test]
fn keyboard_shortcuts_without_a_clipboard_resource_still_edit_state() {
    // No Clipboard resource: every shortcut must stay panic-free and the
    // state/event side of cut must still happen.
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    assert!(!app.world().contains_resource::<Clipboard>());
    let root = focused_field_with(&mut app, "hello");

    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    write_ctrl_letter(&mut app, "x", KeyCode::KeyX);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "", "cut deletes even without a clipboard");
    assert_eq!(
        app.world().resource::<Captured>().changed,
        vec![(root, String::new())]
    );

    // Paste with nowhere to read from is a no-op, not a panic.
    write_ctrl_letter(&mut app, "v", KeyCode::KeyV);
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        ""
    );
}

#[test]
fn toolbar_actions_drive_the_focused_field_and_clipboard() {
    let mut app = text_inputs_test_app();
    app.world_mut().init_resource::<Clipboard>();
    capture_events(&mut app);
    let root = focused_field_with(&mut app, "hello world");
    write_key(&mut app, keyboard(KeyCode::Home, Key::Home));
    for _ in 0..5 {
        write_shift_key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    }
    app.update();

    let anchor = Rect::from_corners(Vec2::new(10.0, 10.0), Vec2::new(90.0, 30.0));
    let toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });

    // Copy: clipboard written, selection and value kept, event emitted.
    let copy = toolbar_button(&mut app, CupertinoTextSelectionActionKind::Copy);
    app.world_mut().trigger(Activate { entity: copy });
    app.update();
    assert_eq!(clipboard_text(&mut app), "hello");
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "hello world");
    assert_eq!(state.selected_text(), "hello");

    // Cut: clipboard written, selection deleted, change event emitted.
    let cut = toolbar_button(&mut app, CupertinoTextSelectionActionKind::Cut);
    app.world_mut().trigger(Activate { entity: cut });
    app.update();
    assert_eq!(clipboard_text(&mut app), "hello");
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, " world");
    assert_eq!(state.cursor, 0);

    // Paste: clipboard inserted at the caret.
    let paste = toolbar_button(&mut app, CupertinoTextSelectionActionKind::Paste);
    app.world_mut().trigger(Activate { entity: paste });
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "hello world");
    assert_eq!(state.cursor, 5);

    // Select All selects the whole value.
    let select_all = toolbar_button(&mut app, CupertinoTextSelectionActionKind::SelectAll);
    app.world_mut().trigger(Activate { entity: select_all });
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((0, 11)));

    assert_eq!(
        app.world().resource::<Captured>().toolbar,
        vec![
            (toolbar, CupertinoTextSelectionActionKind::Copy),
            (toolbar, CupertinoTextSelectionActionKind::Cut),
            (toolbar, CupertinoTextSelectionActionKind::Paste),
            (toolbar, CupertinoTextSelectionActionKind::SelectAll),
        ],
        "every toolbar button still emits its group-local event"
    );
    assert_eq!(
        app.world()
            .resource::<Captured>()
            .changed
            .last()
            .map(|(_, text)| text.as_str()),
        Some("hello world"),
        "paste emitted the change event"
    );
}

#[test]
fn ime_commit_inserts_selection_aware_and_preedit_is_ignored() {
    let mut app = text_inputs_test_app();
    app.add_message::<Ime>();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("ab")
            .spawn(commands, parent, theme)
    });

    // A commit with nothing focused is drained, never replayed later.
    assert!(
        app.world_mut()
            .write_message(Ime::Commit {
                window: Entity::PLACEHOLDER,
                value: "nope".to_owned(),
            })
            .is_some()
    );
    app.update();

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "ab"
    );

    assert!(
        app.world_mut()
            .write_message(Ime::Commit {
                window: Entity::PLACEHOLDER,
                value: "z".to_owned(),
            })
            .is_some()
    );
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "z", "the commit replaces the selection");
    assert_eq!(state.cursor, 1);
    assert!(!state.has_selection());

    // Preedit composition text is not applied or rendered by this layer.
    assert!(
        app.world_mut()
            .write_message(Ime::Preedit {
                window: Entity::PLACEHOLDER,
                value: "q".to_owned(),
                cursor: None,
            })
            .is_some()
    );
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "z"
    );
}

#[test]
fn read_only_field_copies_but_never_cuts_or_pastes() {
    let mut app = text_inputs_test_app();
    app.world_mut().init_resource::<Clipboard>();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("secret")
            .read_only(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);

    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    write_ctrl_letter(&mut app, "c", KeyCode::KeyC);
    app.update();
    assert_eq!(clipboard_text(&mut app), "secret", "copy works read-only");
    assert!(
        component_of::<CupertinoTextFieldState>(&app, root).has_selection(),
        "select-all works read-only"
    );

    write_ctrl_letter(&mut app, "x", KeyCode::KeyX);
    set_clipboard_text(&mut app, "replacement");
    write_ctrl_letter(&mut app, "v", KeyCode::KeyV);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "secret", "cut/paste never mutate read-only");
    assert!(state.has_selection(), "rejected edits keep the selection");
    assert_eq!(
        app.world().resource::<Captured>().changed,
        Vec::<(Entity, String)>::new()
    );
}

#[test]
fn secure_field_ime_commit_applies_masked_and_toolbar_copy_is_suppressed() {
    let mut app = text_inputs_test_app();
    app.world_mut().init_resource::<Clipboard>();
    app.add_message::<Ime>();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("ab")
            .secure(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);

    // Selecting all of a secure field masks the selected text.
    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "ab");
    assert_eq!(
        state.selected_text(),
        "\u{2022}\u{2022}",
        "secure selection reads back as bullets, never the raw secret"
    );

    // An IME commit still applies (replacing the selection)…
    assert!(
        app.world_mut()
            .write_message(Ime::Commit {
                window: Entity::PLACEHOLDER,
                value: "z".to_owned(),
            })
            .is_some()
    );
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(
        state.value, "z",
        "the commit is applied to the secure value"
    );
    assert_eq!(state.cursor, 1);

    // …and re-selecting shows one bullet for the one committed cluster.
    write_ctrl_letter(&mut app, "a", KeyCode::KeyA);
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).selected_text(),
        "\u{2022}"
    );

    // Neither the toolbar Copy nor the keyboard copy may write the
    // clipboard or emit a selection action for a secure field.
    set_clipboard_text(&mut app, "before");
    let anchor = Rect::from_corners(Vec2::new(10.0, 10.0), Vec2::new(90.0, 30.0));
    let _toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });
    let copy = toolbar_button(&mut app, CupertinoTextSelectionActionKind::Copy);
    app.world_mut().trigger(Activate { entity: copy });
    app.update();
    assert_eq!(
        clipboard_text(&mut app),
        "before",
        "toolbar copy on a secure field writes nothing"
    );
    assert!(
        app.world().resource::<Captured>().toolbar.is_empty(),
        "toolbar copy on a secure field emits no selection action"
    );

    write_ctrl_letter(&mut app, "c", KeyCode::KeyC);
    app.update();
    assert_eq!(
        clipboard_text(&mut app),
        "before",
        "keyboard copy on a secure field writes nothing"
    );
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "z", "suppressed copies never mutate the value");
    assert!(
        state.has_selection(),
        "suppressed copies keep the selection"
    );
}

#[test]
fn keyboard_undo_and_redo_restore_typed_text() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = focused_field_with(&mut app, "");

    // One IME commit is one edit step: a single Ctrl+Z restores it whole.
    app.add_message::<Ime>();
    app.world_mut()
        .write_message(Ime::Commit {
            window: Entity::PLACEHOLDER,
            value: "hello".to_owned(),
        })
        .expect("IME messages are registered");
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "hello"
    );

    write_ctrl_letter(&mut app, "z", KeyCode::KeyZ);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "", "Ctrl+Z undoes the commit");
    assert_eq!(state.cursor, 0);
    assert_eq!(
        app.world()
            .resource::<Captured>()
            .changed
            .last()
            .map(|(_, text)| text.as_str()),
        Some(""),
        "undo emits the restored value"
    );

    // Ctrl+Shift+Z redoes it.
    write_ctrl_shift_key(&mut app, KeyCode::KeyZ, Key::Character("Z".into()));
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "hello",
        "Ctrl+Shift+Z redoes the commit"
    );

    // Keystroke-by-keystroke typing coalesces into one undo burst
    // (found-text-input WP-4 grouping in the shared core).
    type_text(&mut app, "ab");
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "helloab"
    );
    write_ctrl_letter(&mut app, "z", KeyCode::KeyZ);
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "hello",
        "one Ctrl+Z undoes the whole typing burst"
    );
    write_ctrl_letter(&mut app, "z", KeyCode::KeyZ);
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "",
        "the next Ctrl+Z undoes the IME commit"
    );
}

/// Found-text-input WP-5/T17: a Bevy `Ime` preedit mirrors into the
/// backing core's composing range (not just the pub `preedit`
/// string), the commit lands once with the caret after it, and the
/// whole sequence emits a synthesised delta (M04).
#[test]
fn bevy_ime_preedit_mirrors_core_composing_and_commit_emits_delta() {
    use bevy::ecs::message::{MessageCursor, Messages};
    use bevy_ui_foundation::{ComposingRange, TextEditingDelta, TextEditingDeltaApplied};

    let mut app = text_inputs_test_app();
    app.add_message::<Ime>();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("ab")
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    let window = Entity::PLACEHOLDER;

    app.world_mut()
        .write_message(Ime::Preedit {
            window,
            value: "にほ".to_owned(),
            cursor: None,
        })
        .expect("Ime messages registered");
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "ab", "the value excludes the preedit");
    assert_eq!(state.preedit, "にほ");
    assert!(state.is_composing());
    assert_eq!(
        state.composing_range(),
        Some(ComposingRange::new(2, 2)),
        "the core composing range mirrors the composition at the caret"
    );

    app.world_mut()
        .write_message(Ime::Commit {
            window,
            value: "日本".to_owned(),
        })
        .expect("Ime messages registered");
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "ab日本", "the commit lands exactly once");
    assert_eq!(state.preedit, "");
    assert!(!state.is_composing());
    assert_eq!(state.composing_range(), None);
    assert_eq!(state.cursor, 4, "the caret rests after the committed text");

    let mut delta_cursor = MessageCursor::<TextEditingDeltaApplied>::default();
    let deltas: Vec<TextEditingDeltaApplied> = delta_cursor
        .read(app.world().resource::<Messages<TextEditingDeltaApplied>>())
        .cloned()
        .collect();
    assert!(
        deltas.iter().any(|applied| {
            applied.entity == root
                && applied.delta
                    == TextEditingDelta::Insert {
                        start: 2,
                        text: "日本".to_owned(),
                    }
        }),
        "the commit emits its synthesised delta, got {deltas:?}"
    );

    // Disabled discards a pending composition.
    app.world_mut()
        .write_message(Ime::Preedit {
            window,
            value: "か".to_owned(),
            cursor: None,
        })
        .expect("Ime messages registered");
    app.update();
    app.world_mut()
        .write_message(Ime::Disabled { window })
        .expect("Ime messages registered");
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert!(!state.is_composing(), "Disabled discards the composition");
    assert_eq!(state.value, "ab日本");
}

/// Queues a Super+`key_code` chord (the macOS Cmd modifier).
fn write_super_key(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key_state(app, KeyCode::SuperLeft, Key::Meta, ButtonState::Pressed);
    write_key_state(app, key_code, logical_key, ButtonState::Pressed);
    write_key_state(app, KeyCode::SuperLeft, Key::Meta, ButtonState::Released);
}

/// Queues an Alt+`key_code` chord.
fn write_alt_key(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key_state(app, KeyCode::AltLeft, Key::Alt, ButtonState::Pressed);
    write_key_state(app, key_code, logical_key, ButtonState::Pressed);
    write_key_state(app, KeyCode::AltLeft, Key::Alt, ButtonState::Released);
}

fn set_state_cursor(app: &mut App, root: Entity, grapheme: usize) {
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(root)
        .expect("field state")
        .set_cursor(grapheme);
}

/// WP-25-6/TXT-04: macOS Cmd+Left is the line-break move
/// (`default_text_editing_shortcuts.dart:663-666`); without a layout
/// snapshot it falls back to the paragraph boundary instead of one
/// grapheme. Ctrl+T transposes around the caret (`:681-682`).
#[test]
fn macos_cmd_left_is_line_move_and_ctrl_t_transposes() {
    let mut app = text_inputs_test_app();
    app.world_mut()
        .insert_resource(bevy_ui_foundation::TextEditShortcutProfile::MacOs);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("one\ntwo".to_owned())
            .max_lines(Some(2))
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    app.update();

    // Caret starts at the end; Cmd+Left lands on the line start.
    write_super_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.cursor, 4, "Cmd+Left lands on the line start");

    // Ctrl+T at grapheme 5 (between 't' and 'w') swaps that pair.
    set_state_cursor(&mut app, root, 5);
    write_ctrl_letter(&mut app, "t", KeyCode::KeyT);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(
        state.value, "one\nwto",
        "Ctrl+T swaps the pair around the caret"
    );
    assert_eq!(state.cursor, 6, "the caret advances past the pair");
}

/// WP-25-6/TXT-03+05 rests: secure fields ride the document
/// boundary for line-break moves and deletes (`editable_text.dart:5574-5575`),
/// not the mask's paragraph boundary.
#[test]
fn secure_line_break_moves_and_deletes_use_the_document_boundary() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("one\ntwo\nthree".to_owned())
            .secure(true)
            .max_lines(Some(3))
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    app.update();
    set_state_cursor(&mut app, root, 9);

    // Windows/Linux profile: Alt+Left is the line-break move;
    // secure it lands on the document start, not the paragraph start (8).
    write_alt_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(
        state.cursor, 0,
        "secure Alt+Left moves to the document start"
    );

    set_state_cursor(&mut app, root, 9);
    write_alt_key(&mut app, KeyCode::Backspace, Key::Backspace);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(
        state.value, "hree",
        "secure Alt+Backspace deletes to the document start"
    );
    assert_eq!(state.cursor, 0);
}

/// WP-26-3/TXT-26: secure word moves and deletes ride the document
/// boundary (`_nextWordBoundary()` under `obscureText`,
/// `editable_text.dart:5572-5573`), never the cleartext word
/// structure the caret position would otherwise reveal.
#[test]
fn secure_word_moves_and_deletes_use_the_document_boundary() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("one two three".to_owned())
            .secure(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    app.update();
    set_state_cursor(&mut app, root, 5);

    // Ctrl+Left (word move) from inside "two" lands on the document
    // start, not the word start (grapheme 4).
    write_ctrl_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(
        state.cursor, 0,
        "secure Ctrl+Left moves to the document start"
    );

    // Ctrl+Backspace deletes everything before the caret, not one
    // cleartext word.
    set_state_cursor(&mut app, root, 5);
    write_ctrl_key(&mut app, KeyCode::Backspace, Key::Backspace);
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(
        state.value, "wo three",
        "secure Ctrl+Backspace deletes to the document start"
    );
    assert_eq!(state.cursor, 0);
}
