//! found-text-input WP-8 acceptance tests: clipboard-backed
//! copy/cut/paste (T23) and the smart-punctuation / capitalization
//! builder surface (T26) in the Md3 insert pipeline.

use super::common::{field_state, settle, spawn_ui, test_app};
use super::{focus, press_with_modifiers};

use std::sync::{Arc, Mutex};

use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusCause;

use bevy_ui_foundation::TextEditShortcutProfile;

use bevy_ui_material::components::text_inputs::{
    Md3TextCapitalization, Md3TextField, Md3TextFieldState, Md3TextSelectionAction,
    Md3TextSelectionActionRequested,
};

fn set_profile(app: &mut bevy::app::App, profile: TextEditShortcutProfile) {
    app.world_mut().insert_resource(profile);
}

/// Reads the whole in-process clipboard resource back (test fake:
/// `Clipboard::default()` is the in-memory fallback buffer here).
fn clipboard_contents(app: &mut bevy::app::App) -> String {
    let mut clipboard = app.world_mut().resource_mut::<bevy::clipboard::Clipboard>();
    let mut read = clipboard.fetch_text();
    match read.poll_result() {
        Some(Ok(text)) => text,
        Some(Err(_)) | None => String::new(),
    }
}

fn set_clipboard_contents(app: &mut bevy::app::App, text: &str) {
    let mut clipboard = app.world_mut().resource_mut::<bevy::clipboard::Clipboard>();
    assert!(clipboard.set_text(text.to_owned()).is_ok());
}

/// WP-8/T23: with a `Clipboard` resource present, Ctrl+C writes the
/// selection, Ctrl+X writes-then-deletes, and Ctrl+V pastes — and
/// none of them emit the legacy request event (the resource path
/// handles the action). Paste goes through the insert preparation,
/// so smart punctuation curls the pasted fragment (T26).
#[test]
fn clipboard_copy_cut_paste_round_trip_with_resource() {
    let mut app = test_app();
    set_profile(&mut app, TextEditShortcutProfile::WindowsLinux);
    app.insert_resource(bevy::clipboard::Clipboard::default());
    set_clipboard_contents(&mut app, "before");
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("secret")
            .spawn(parent, theme)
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

    // Ctrl+C: selection lands on the clipboard, value untouched.
    press_with_modifiers(
        &mut app,
        KeyCode::KeyC,
        Key::Character("c".into()),
        &[KeyCode::ControlLeft],
    );
    settle(&mut app);
    assert_eq!(
        clipboard_contents(&mut app),
        "secret",
        "copy wrote the selection"
    );
    assert_eq!(field_state(&app, field).value, "secret");

    // Ctrl+X: writes first, then deletes the selection.
    press_with_modifiers(
        &mut app,
        KeyCode::KeyX,
        Key::Character("x".into()),
        &[KeyCode::ControlLeft],
    );
    settle(&mut app);
    assert_eq!(clipboard_contents(&mut app), "secret");
    assert_eq!(
        field_state(&app, field).value,
        "",
        "cut deleted after writing"
    );

    // Ctrl+V: pastes the clipboard back at the caret.
    press_with_modifiers(
        &mut app,
        KeyCode::KeyV,
        Key::Character("v".into()),
        &[KeyCode::ControlLeft],
    );
    settle(&mut app);
    assert_eq!(field_state(&app, field).value, "secret", "paste inserted");

    // A pasted fragment passes the smart-punctuation preparation:
    // quotes curl (the leading space opens the dialogue) and `--`
    // becomes an en dash (WP-8/T26).
    set_clipboard_contents(&mut app, " \"x\" --y");
    press_with_modifiers(
        &mut app,
        KeyCode::KeyV,
        Key::Character("v".into()),
        &[KeyCode::ControlLeft],
    );
    settle(&mut app);
    assert_eq!(
        field_state(&app, field).value,
        "secret \u{201c}x\u{201d} \u{2013}y"
    );

    assert!(
        actions.lock().expect("action log").is_empty(),
        "with a clipboard resource the legacy request events stay silent"
    );
}

/// WP-8/T26: the builder surface stores the Flutter hints and
/// capitalization mode on the state with Flutter defaults
/// (`editable_text.dart:860-863,891,946-949`).
#[test]
fn builder_stores_insert_hints_with_flutter_defaults() {
    let plain = Md3TextField::new("Name").build();
    assert!(plain.smart_dashes && plain.smart_quotes);
    assert!(plain.autocorrect && plain.enable_suggestions);
    assert_eq!(plain.text_capitalization, Md3TextCapitalization::None);

    let configured = Md3TextField::new("Name")
        .smart_dashes(false)
        .smart_quotes(false)
        .autocorrect(false)
        .enable_suggestions(false)
        .text_capitalization(Md3TextCapitalization::Words)
        .build();
    assert!(!configured.smart_dashes && !configured.smart_quotes);
    assert!(!configured.autocorrect && !configured.enable_suggestions);
    assert_eq!(configured.text_capitalization, Md3TextCapitalization::Words);

    // The short aliases land on the same fields.
    let aliased = Md3TextField::new("Name")
        .suggestions(false)
        .capitalization(Md3TextCapitalization::Characters)
        .build();
    assert!(!aliased.enable_suggestions);
    assert_eq!(
        aliased.text_capitalization,
        Md3TextCapitalization::Characters
    );
}
