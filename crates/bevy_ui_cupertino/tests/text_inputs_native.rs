//! WP-11 (bevy-ui-integration A-03) acceptance tests: with Bevy's
//! native text pipeline installed, `EditableText` is the live editor
//! and `CupertinoTextFieldState` is its controller projection;
//! without it, the Cupertino state machine remains the headless
//! editor through the same state.
//!
//! Flutter references: `widgets/editable_text.dart:231` (the
//! `TextEditingController` owns the value the widget edits through),
//! `widgets/editable_text.dart:990-994` (`maxLines == 1` installs the
//! single-line formatter that strips breaks),
//! `services/text_formatter.dart:578-602` (length limiting counts
//! user-perceived grapheme clusters), and
//! `cupertino/text_field.dart:274,330-345` (`obscureText` masks at
//! paint/semantics time only — a secure field's raw value reaches no
//! clipboard, buffer, or accessibility sink, and copy/cut are
//! no-ops while paste is allowed).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

#[path = "text_inputs_native/pointer.rs"]
mod pointer;
#[path = "text_inputs_native/soft_keyboard.rs"]
mod soft_keyboard;
#[path = "text_inputs_native/tab_traversal.rs"]
mod tab_traversal;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::{App, PostUpdate};
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::schedule::IntoScheduleConfigs as _;
use bevy::ecs::system::Commands;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::MinimalPlugins;
use bevy::text::{EditableText, Font, FontSource, TextFont, TextLayoutInfo, TextReadWriteMode};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::widget::{text_system, update_editable_text_layout};
use bevy::ui::{ComputedNode, Node, UiGlobalTransform, Val};
use bevy::window::Ime;
use bevy_a11y::AccessibilityNode;
use bevy_ui_cupertino::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoNativeTextEditingEnabled, CupertinoNativeTextInput, CupertinoSearchTextField,
    CupertinoTextAlign, CupertinoTextChanged, CupertinoTextField, CupertinoTextFieldCaret,
    CupertinoTextFieldState, CupertinoTextInputsPlugin,
};
use bevy_ui_cupertino::foundation::SemanticsProperties;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

/// App with Bevy's real text-input pipeline installed *before* the
/// Cupertino text-inputs plugin, so the native probe latches on.
fn native_app() -> App {
    use bevy::asset::AssetApp as _;

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::input_focus::InputFocusPlugin,
        bevy::input_focus::InputDispatchPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy::ui_widgets::TextInputPlugin,
        bevy_a11y::AccessibilityPlugin,
        CupertinoFoundationsPlugin,
        CupertinoTextInputsPlugin,
    ));
    // `TextInputPlugin`'s IME observer reads `Ime` messages, normally
    // registered by `WindowPlugin`; registering directly keeps the
    // harness windowless (adding the real `WindowPlugin` would also
    // trip `CupertinoPlugin`'s full-widget-stack fill-in).
    app.add_message::<Ime>();
    // Focused-input dispatch only runs when a primary window exists.
    app.world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow));
    // The foundation accessibility sync publishes nodes only when
    // assistive technology requests accessibility (WP-5/A-07).
    app.world_mut()
        .resource_mut::<bevy::a11y::AccessibilityRequested>()
        .set(true);
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

/// Headless app: `MinimalPlugins` + foundations + text inputs only,
/// no native pipeline (the fallback editor's home).
fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoTextInputsPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn spawn_field(
    app: &mut App,
    spawn: impl FnOnce(&mut Commands, Entity, &CupertinoThemeData) -> Entity,
) -> Entity {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let root = spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    root
}

fn state_of(app: &App, owner: Entity) -> CupertinoTextFieldState {
    app.world()
        .get::<CupertinoTextFieldState>(owner)
        .expect("field state")
        .clone()
}

/// Finds the native value entity owned by `owner`.
fn native_of(app: &mut App, owner: Entity) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoNativeTextInput)>();
    query
        .iter(app.world())
        .find(|(_, mirror)| mirror.owner == owner)
        .map(|(entity, _)| entity)
        .expect("native mirror entity")
}

/// Focuses the native mirror of `owner` and lets the focus/visual/
/// baseline passes settle, exactly like a pointer click on the field
/// does once the sync's focus redirect has run.
fn focus_native(app: &mut App, owner: Entity) -> Entity {
    let native = native_of(app, owner);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(native, FocusCause::Pressed);
    settle(app, 3);
    native
}

fn write_key(app: &mut App, input: KeyboardInput) {
    assert!(
        app.world_mut().write_message(input).is_some(),
        "keyboard message buffer is registered"
    );
}

fn type_native_char(app: &mut App, ch: char) {
    let text = ch.to_string();
    write_key(
        app,
        KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: Key::Character(text.clone().into()),
            state: ButtonState::Pressed,
            text: Some(text.into()),
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
    settle(app, 3);
}

/// Presses a Ctrl chord the upstream way: the Ctrl press and the key
/// press ride the *same* frame, because Bevy 0.20's
/// `keyboard_input_system` clears `ButtonInput<Key>` every `PreUpdate`
/// and rebuilds it from that frame's messages before focused-input
/// dispatch reads it — a Ctrl held across frames from messages alone
/// is invisible to the upstream observer (it tracks the stream
/// itself, like the Cupertino headless engine does).
fn press_ctrl(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key(
        app,
        KeyboardInput {
            key_code: KeyCode::ControlLeft,
            logical_key: Key::Control,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
    write_key(
        app,
        KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
    settle(app, 3);
    write_key(
        app,
        KeyboardInput {
            key_code: KeyCode::ControlLeft,
            logical_key: Key::Control,
            state: ButtonState::Released,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
    settle(app, 1);
}

fn observe_changed(app: &mut App, owner: Entity) -> Arc<Mutex<Vec<(Entity, String)>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(owner)
        .observe(move |event: On<CupertinoTextChanged>| {
            sink.lock()
                .expect("change log")
                .push((event.entity, event.text.clone()));
        });
    log
}

fn observe_submitted(app: &mut App, owner: Entity) -> Arc<Mutex<Vec<Entity>>> {
    use bevy_ui_cupertino::components::text_inputs::CupertinoSubmitted;
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(owner)
        .observe(move |event: On<CupertinoSubmitted>| {
            sink.lock().expect("submit log").push(event.entity);
        });
    log
}

fn clipboard_text(app: &mut App) -> String {
    let mut clipboard = app.world_mut().resource_mut::<bevy::clipboard::Clipboard>();
    match clipboard.fetch_text().poll_result() {
        Some(Ok(text)) => text,
        Some(Err(error)) => panic!("clipboard read failed: {error:?}"),
        None => panic!("clipboard read unexpectedly pending"),
    }
}

/// Native typing lands in the controller state exactly once per edit:
/// the upstream plugin is the only editor (no second Cupertino
/// insert), and idle frames after the pull neither re-emit nor churn
/// the buffer.
#[test]
fn native_typing_projects_into_the_state_exactly_once() {
    let mut app = native_app();
    assert!(
        app.world()
            .resource::<CupertinoNativeTextEditingEnabled>()
            .0,
        "probe sees TextPlugin + TextInputPlugin"
    );
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let changed = observe_changed(&mut app, field);
    let native = focus_native(&mut app, field);
    assert!(
        state_of(&app, field).focused,
        "native focus flags the owning field"
    );

    type_native_char(&mut app, 'a');
    type_native_char(&mut app, 'b');
    settle(&mut app, 3);

    let state = state_of(&app, field);
    assert_eq!(state.value, "ab");
    assert_eq!(state.cursor, 2, "grapheme caret mirrors the editor");
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value(),
        "ab",
        "the buffer holds the projected text"
    );
    assert_eq!(
        *changed.lock().expect("change log"),
        vec![(field, "a".to_owned()), (field, "ab".to_owned())],
        "one CupertinoTextChanged per native edit, no duplicate from the pull"
    );

    settle(&mut app, 3);
    assert_eq!(
        changed.lock().expect("change log").len(),
        2,
        "idle frames stay quiet"
    );
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value(),
        "ab"
    );
}

/// Native IME: a preedit composes in the buffer only and projects
/// into the state's `preedit` for display; the commit lands in the
/// value exactly once and clears the preedit. Flutter reference: the
/// composing range is not committed text
/// (`editable_text.dart:329-339`).
#[test]
fn native_ime_preedit_projects_and_commit_lands_once() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("ab")
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let changed = observe_changed(&mut app, field);
    let native = focus_native(&mut app, field);
    let window = Entity::PLACEHOLDER;

    app.world_mut()
        .write_message(Ime::Preedit {
            window,
            value: "に".to_owned(),
            cursor: None,
        })
        .expect("Ime messages registered");
    settle(&mut app, 4);

    let state = state_of(&app, field);
    assert_eq!(state.value, "ab", "preedit is not committed text");
    assert_eq!(state.preedit, "に", "the preedit projects into the state");
    assert!(
        changed.lock().expect("change log").is_empty(),
        "composition alone emits no change"
    );
    assert!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .is_composing(),
        "the composing state lives in the native editor"
    );

    app.world_mut()
        .write_message(Ime::Commit {
            window,
            value: "に".to_owned(),
        })
        .expect("Ime messages registered");
    settle(&mut app, 4);

    let state = state_of(&app, field);
    assert_eq!(state.value, "abに");
    assert_eq!(state.preedit, "", "commit clears the preedit");
    assert_eq!(
        *changed.lock().expect("change log"),
        vec![(field, "abに".to_owned())],
        "exactly one change for the commit"
    );
}

/// Clipboard paste through the native pipeline: the upstream paste
/// application inserts the clipboard text into the buffer and the
/// pull sanitises it — breaks stripped single-line (Flutter's
/// `singleLineFormatter`, `editable_text.dart:990-994`), kept in a
/// multiline field. The read is injected at upstream's
/// `pending_paste` seam (the exact `ClipboardRead` a Paste edit
/// polls) because headless CI has no OS clipboard.
#[test]
fn native_paste_strips_breaks_single_line_and_keeps_them_multiline() {
    let mut app = native_app();
    let single = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("x")
            .spawn(commands, parent, theme)
    });
    let multi = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("x")
            .max_lines(None)
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);

    for (owner, expected) in [(single, "xab"), (multi, "xa\nb")] {
        let native = focus_native(&mut app, owner);
        app.world_mut()
            .get_mut::<EditableText>(native)
            .expect("editable")
            .pending_paste = Some(bevy::clipboard::ClipboardRead::Ready(Ok("a\nb".to_owned())));
        settle(&mut app, 4);
        assert_eq!(
            state_of(&app, owner).value,
            expected,
            "paste pull sanitisation for owner {owner:?}"
        );
        assert_eq!(
            app.world()
                .get::<EditableText>(native)
                .expect("buffer")
                .value()
                .to_string(),
            expected,
            "the corrected representation is pushed back into the buffer"
        );
    }
}

/// `max_chars` counts grapheme clusters, not chars: a pull of an
/// overlong buffer truncates on cluster boundaries and pushes the
/// truncated text back. Flutter reference:
/// `LengthLimitingTextInputFormatter` (`text_formatter.dart:578-602`).
#[test]
fn native_max_chars_truncates_on_grapheme_boundaries() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .max_chars(2)
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = focus_native(&mut app, field);

    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .editor_mut()
        .set_text("e\u{301}xy");
    settle(&mut app, 4);

    let state = state_of(&app, field);
    assert_eq!(state.value, "e\u{301}x", "truncated to two graphemes");
    assert_eq!(state.grapheme_len(), 2);
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value()
            .to_string(),
        "e\u{301}x",
        "the buffer is rewritten to the truncated representation"
    );
}

/// Secure regression in native mode (WP-11/A-03): after native typing
/// into a secure field, the raw secret appears in *no* sink — not the
/// buffer, not the mirror stand, not the foundation semantics value,
/// not the published AccessKit node. Flutter reference: `obscureText`
/// masks at paint/semantics time only
/// (`cupertino/text_field.dart:274,330-345`).
#[test]
fn obscured_native_typing_never_leaks_raw_value_to_any_sink() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .secure(true)
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = focus_native(&mut app, field);

    for ch in "pw".chars() {
        type_native_char(&mut app, ch);
    }
    settle(&mut app, 3);

    assert_eq!(
        state_of(&app, field).value,
        "pw",
        "raw value stays in state"
    );
    let masked = "\u{2022}\u{2022}";
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value()
            .to_string(),
        masked,
        "the settled buffer holds masks only"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoNativeTextInput>(native)
            .expect("mirror")
            .synced_value,
        masked,
        "the mirror stand is masked"
    );
    assert_eq!(
        app.world()
            .get::<SemanticsProperties>(field)
            .expect("semantics")
            .value
            .as_deref(),
        Some(masked),
        "the foundation semantics value is masked"
    );
    let node = app
        .world()
        .get::<AccessibilityNode>(field)
        .expect("accesskit node");
    assert_eq!(node.0.value(), Some(masked));
    assert!(!node.0.value().unwrap_or_default().contains("pw"));
    // The value entity's own (required) TextInput node carries no
    // value at all: upstream never publishes the buffer there.
    let value_node = app
        .world()
        .get::<AccessibilityNode>(native)
        .expect("value accesskit node");
    assert_eq!(value_node.0.value(), None);
}

/// Secure native copy/cut are vetoed (clipboard untouched — not even
/// bullets — value and selection kept, Flutter's secure-field
/// contract), while paste into the secure field is allowed.
#[test]
fn secure_native_copy_and_cut_are_vetoed_but_paste_is_allowed() {
    let mut app = native_app();
    app.world_mut()
        .init_resource::<bevy::clipboard::Clipboard>();
    app.world_mut()
        .resource_mut::<bevy::clipboard::Clipboard>()
        .set_text("before")
        .expect("in-process clipboard write");
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("secret")
            .secure(true)
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = focus_native(&mut app, field);

    // Select all natively, then copy and cut: both must be no-ops.
    press_ctrl(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    let state = state_of(&app, field);
    assert_eq!(
        state.selection_range(),
        Some((0, 6)),
        "native select-all projects the selection"
    );

    press_ctrl(&mut app, KeyCode::KeyC, Key::Character("c".into()));
    assert_eq!(
        clipboard_text(&mut app),
        "before",
        "secure copy writes nothing"
    );
    press_ctrl(&mut app, KeyCode::KeyX, Key::Character("x".into()));
    assert_eq!(
        clipboard_text(&mut app),
        "before",
        "secure cut writes nothing"
    );
    let state = state_of(&app, field);
    assert_eq!(state.value, "secret", "secure cut keeps the value");
    assert_eq!(
        state.selection_range(),
        Some((0, 6)),
        "vetoed copies/cuts keep the selection"
    );

    // Paste is allowed into a secure field.
    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .pending_paste = Some(bevy::clipboard::ClipboardRead::Ready(Ok("!".to_owned())));
    settle(&mut app, 4);
    let state = state_of(&app, field);
    assert_eq!(state.value, "!", "paste replaces the secure selection");
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value()
            .to_string(),
        "\u{2022}",
        "the pasted character is masked in the buffer"
    );
}

/// Enter in native mode: single-line submits (forwarded by the
/// Cupertino dispatch, since upstream drops Enter there); multiline
/// inserts the break through the native editor and submits nothing.
#[test]
fn native_enter_submits_single_line_and_inserts_newline_multiline() {
    let mut app = native_app();
    let single = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("q")
            .spawn(commands, parent, theme)
    });
    let multi = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("q")
            .max_lines(None)
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let single_submitted = observe_submitted(&mut app, single);
    let multi_submitted = observe_submitted(&mut app, multi);

    let _ = focus_native(&mut app, single);
    write_key(
        &mut app,
        KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
    settle(&mut app, 4);
    assert_eq!(
        *single_submitted.lock().expect("submit log"),
        vec![single],
        "single-line Enter submits natively"
    );

    let _ = focus_native(&mut app, multi);
    write_key(
        &mut app,
        KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
    settle(&mut app, 4);
    assert!(
        multi_submitted.lock().expect("submit log").is_empty(),
        "multiline Enter does not submit"
    );
    assert_eq!(
        state_of(&app, multi).value,
        "q\n",
        "the native editor inserted the break and the pull projected it"
    );
}

/// Undo/redo have no upstream equivalent, so the Cupertino dispatch
/// forwards the chords in native mode (WP-11 narrow special rule):
/// the state walks its core history and the push phase mirrors the
/// restored value into the buffer.
#[test]
fn native_undo_and_redo_are_forwarded_by_the_dispatch() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = focus_native(&mut app, field);
    type_native_char(&mut app, 'a');
    type_native_char(&mut app, 'b');
    assert_eq!(state_of(&app, field).value, "ab");

    press_ctrl(&mut app, KeyCode::KeyZ, Key::Character("z".into()));
    assert_eq!(
        state_of(&app, field).value,
        "a",
        "one Ctrl+Z undoes the last native edit"
    );
    press_ctrl(&mut app, KeyCode::KeyZ, Key::Character("z".into()));
    assert_eq!(state_of(&app, field).value, "", "second Ctrl+Z empties");
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value(),
        "",
        "the undo reaches the native buffer via the push phase"
    );

    press_ctrl(&mut app, KeyCode::KeyY, Key::Character("y".into()));
    assert_eq!(state_of(&app, field).value, "a", "Ctrl+Y redoes");
}

/// Programmatic controller writes are the push phase's input: a host
/// `set_value` reaches the buffer with caret intact, without the
/// pull re-emitting a change.
#[test]
fn programmatic_set_value_pushes_to_native_buffer_without_change_events() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("old")
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = focus_native(&mut app, field);
    let changed = observe_changed(&mut app, field);

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("state")
        .set_value("new value");
    settle(&mut app, 4);

    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value()
            .to_string(),
        "new value",
        "the push phase forwards the controller write"
    );
    assert_eq!(state_of(&app, field).cursor, 9);
    assert!(
        changed.lock().expect("change log").is_empty(),
        "a programmatic set produces no CupertinoTextChanged echo"
    );
}

/// Search fields share the text-field state machine and stack, so
/// native typing projects into the query exactly like a text field.
#[test]
fn search_field_native_typing_projects_the_query() {
    let mut app = native_app();
    let search = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new().spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = focus_native(&mut app, search);

    type_native_char(&mut app, 'a');
    type_native_char(&mut app, 'b');
    settle(&mut app, 3);

    assert_eq!(state_of(&app, search).value, "ab");
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value()
            .to_string(),
        "ab"
    );
    let editable = app.world().get::<EditableText>(native).expect("buffer");
    assert!(!editable.allow_newlines, "search stays single-line");
}

/// Types `hello` while the app sets the focus to the field itself in every
/// frame, and returns the change log.
fn type_hello_from_root_focus(app: &mut App, owner: Entity) -> Arc<Mutex<Vec<(Entity, String)>>> {
    use bevy::ecs::schedule::IntoScheduleConfigs as _;

    settle(app, 2);
    let changed = observe_changed(app, owner);
    let mut letters = "hello".chars();
    app.add_systems(
        bevy::app::PreUpdate,
        (move |mut focus: bevy::ecs::system::ResMut<InputFocus>,
               mut keys: bevy::ecs::message::MessageWriter<KeyboardInput>| {
            let Some(letter) = letters.next() else {
                return;
            };
            focus.set(owner, FocusCause::Pressed);
            for state in [ButtonState::Pressed, ButtonState::Released] {
                keys.write(KeyboardInput {
                    key_code: KeyCode::KeyA,
                    logical_key: Key::Character(letter.to_string().into()),
                    state,
                    text: Some(letter.to_string().into()),
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                });
            }
        })
        .after(bevy::input_focus::InputFocusSystems::Dispatch),
    );
    settle(app, 15);
    changed
}

/// The first key that arrives in the same frame as the focus must not go to
/// both editors.
#[test]
fn root_focus_typing_inserts_each_letter_once() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    let changed = type_hello_from_root_focus(&mut app, field);

    assert_eq!(state_of(&app, field).value, "hello");
    let native = native_of(&mut app, field);
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value(),
        "hello"
    );
    assert_eq!(
        *changed.lock().expect("change log"),
        vec![
            (field, "h".to_owned()),
            (field, "he".to_owned()),
            (field, "hel".to_owned()),
            (field, "hell".to_owned()),
            (field, "hello".to_owned()),
        ],
        "exactly one CupertinoTextChanged per letter"
    );
}

/// Search fields share the text-field stack, so root-focus typing
/// must not double there either.
#[test]
fn root_focus_typing_inserts_each_letter_once_in_search_field() {
    let mut app = native_app();
    let search = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new().spawn(commands, parent, theme)
    });
    let changed = type_hello_from_root_focus(&mut app, search);

    assert_eq!(state_of(&app, search).value, "hello");
    assert_eq!(changed.lock().expect("change log").len(), 5);
}

/// Focus entry points land on the native editor in native mode: a
/// root focus claim (tab/click/autofocus on the `TabIndex` root) is
/// redirected onto the value entity, and the owning state still
/// reports focused and paints its caret (C04: the caret is not
/// parked behind the placeholder — the placeholder stays the
/// absolute underlay while the focused editor owns the caret).
#[test]
fn root_focus_redirects_to_the_native_entity_and_flags_the_owner() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .placeholder("Name")
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = native_of(&mut app, field);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    settle(&mut app, 3);

    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(native),
        "the sync redirects root focus onto the native value entity"
    );
    assert!(
        state_of(&app, field).focused,
        "the owner state reports the native focus"
    );
}

/// A read-only field is `TextReadWriteMode::ReadOnly` natively:
/// typing is refused by the editor itself and the state is
/// untouched, while selection still projects.
#[test]
fn read_only_native_field_refuses_typing_but_keeps_selection() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("abc")
            .read_only(true)
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = focus_native(&mut app, field);
    assert_eq!(
        app.world().get::<TextReadWriteMode>(native),
        Some(&TextReadWriteMode::ReadOnly),
        "read-only mirrors onto the native mode"
    );

    type_native_char(&mut app, 'x');
    settle(&mut app, 3);
    assert_eq!(
        state_of(&app, field).value,
        "abc",
        "the native editor refused the insert"
    );

    press_ctrl(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    assert_eq!(
        state_of(&app, field).selection_range(),
        Some((0, 3)),
        "select-all still works read-only"
    );
}

/// Plugin order: the text-inputs plugin added *before* the native
/// slice still ends with the probe on, because `finish` re-evaluates
/// (WP-1/A-02 latch fix, WP-11 application).
#[test]
fn probe_follows_late_native_plugin_registration() {
    use bevy::asset::AssetApp as _;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoTextInputsPlugin);
    assert!(
        !app.world()
            .resource::<CupertinoNativeTextEditingEnabled>()
            .0,
        "no native pipeline yet at build time"
    );

    app.add_plugins((
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::input_focus::InputDispatchPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy::ui_widgets::TextInputPlugin,
    ));
    app.add_message::<Ime>();
    app.world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow));
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.finish();
    app.update();

    assert!(
        app.world()
            .resource::<CupertinoNativeTextEditingEnabled>()
            .0,
        "finish re-evaluates the probe against the final plugin set"
    );

    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let _native = focus_native(&mut app, field);
    type_native_char(&mut app, 'a');
    settle(&mut app, 3);
    assert_eq!(
        state_of(&app, field).value,
        "a",
        "native typing works after the late registration"
    );
}

/// Headless fallback: without the native pipeline the value entity
/// still carries the native pair (the bridge mirrors it), but the
/// state machine is the editor — keyboard messages on the root edit
/// the state directly and the push mirrors the buffer.
#[test]
fn headless_fallback_edits_the_state_without_the_native_pipeline() {
    let mut app = headless_app();
    assert!(
        !app.world()
            .resource::<CupertinoNativeTextEditingEnabled>()
            .0,
        "MinimalPlugins has no native pipeline"
    );
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = native_of(&mut app, field);
    assert!(
        app.world()
            .get::<bevy::ui_widgets::TextInput>(native)
            .is_some(),
        "the value entity carries the native marker even headless"
    );
    assert!(
        app.world().get::<EditableText>(native).is_some(),
        "and its buffer"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    for ch in "ab".chars() {
        let text = ch.to_string();
        write_key(
            &mut app,
            KeyboardInput {
                key_code: KeyCode::KeyA,
                logical_key: Key::Character(text.into()),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
        );
    }
    settle(&mut app, 3);

    assert_eq!(
        state_of(&app, field).value,
        "ab",
        "headless engine edits state"
    );
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value()
            .to_string(),
        "ab",
        "the headless bridge mirrors the buffer"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(field),
        "headless focus stays on the root (no redirect without the pipeline)"
    );
}

/// Fixes the order of the two systems in which Bevy lays out a native field.
/// Only `update_editable_text_layout` knows the width and the selection.
fn order_text_systems(app: &mut App, editor_first: bool) {
    let between = || {};
    if editor_first {
        app.add_systems(
            PostUpdate,
            between
                .after(update_editable_text_layout)
                .before(text_system),
        );
    } else {
        app.add_systems(
            PostUpdate,
            between
                .after(text_system)
                .before(update_editable_text_layout),
        );
    }
}

/// Adds a real font.
fn inter(app: &mut App) -> FontSource {
    let font =
        Font::from_bytes(include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec());
    let mut fonts = app.world_mut().resource_mut::<bevy::asset::Assets<Font>>();
    FontSource::Handle(fonts.add(font))
}

/// A focused, empty, single-line field with a real font.
struct AlignedField {
    app: App,
    owner: Entity,
    native: Entity,
    caret: Entity,
    /// Left edge and width of the area for the text.
    area: (f32, f32),
}

impl AlignedField {
    fn new(align: CupertinoTextAlign, editor_first: bool) -> Self {
        let mut app = native_app();
        order_text_systems(&mut app, editor_first);
        let font = inter(&mut app);
        let owner = spawn_field(&mut app, |commands, parent, theme| {
            CupertinoTextField::new()
                .text_align(align)
                .spawn(commands, parent, theme)
        });
        app.world_mut().get_mut::<Node>(owner).unwrap().width = Val::Px(300.0);
        let native = focus_native(&mut app, owner);
        app.world_mut().get_mut::<TextFont>(native).unwrap().font = font;
        settle(&mut app, 3);
        let caret = app
            .world_mut()
            .query::<(Entity, &CupertinoTextFieldCaret)>()
            .iter(app.world())
            .find(|(_, caret)| caret.owner == owner)
            .map(|(entity, _)| entity)
            .unwrap();
        let mut field = Self {
            app,
            owner,
            native,
            caret,
            area: (0.0, 0.0),
        };
        let node = field.app.world().get::<ComputedNode>(native).unwrap();
        let inner = node.content_box();
        assert!(inner.width() > 200.0, "the value fills the field");
        field.area = (
            node.size().x.mul_add(0.5, field.left(native)) + inner.min.x,
            inner.width(),
        );
        field
    }

    fn left(&self, entity: Entity) -> f32 {
        let node = self.app.world().get::<ComputedNode>(entity).unwrap();
        let transform = self.app.world().get::<UiGlobalTransform>(entity).unwrap();
        node.size().x.mul_add(-0.5, transform.translation.x)
    }
}

const ALIGNMENTS: [(CupertinoTextAlign, f32); 3] = [
    (CupertinoTextAlign::Left, 0.0),
    (CupertinoTextAlign::Center, 0.5),
    (CupertinoTextAlign::Right, 1.0),
];

/// The text and the caret stay aligned with every key, whichever of the two
/// layout systems comes last.
#[test]
fn aligned_single_line_fields_stay_aligned_while_typing() {
    for (align, share) in ALIGNMENTS {
        for editor_first in [false, true] {
            let mut field = AlignedField::new(align, editor_first);
            let (area_left, width) = field.area;
            for typed in ["a", "ab", "abc"] {
                let case = format!("{align:?}, editor first: {editor_first}, {typed}");
                type_native_char(&mut field.app, typed.chars().last().unwrap());
                assert_eq!(state_of(&field.app, field.owner).value, typed, "{case}");
                let info = field
                    .app
                    .world()
                    .get::<TextLayoutInfo>(field.native)
                    .unwrap();
                assert!(info.size.x > 1.0, "{case}: shaped");
                let start = (width - info.size.x) * share;
                let first = info.run_geometry[0].bounds.min.x;
                assert!(
                    (first - start).abs() < 1.0,
                    "{case}: starts at {first}, not {start}"
                );
                let end = area_left + start + info.size.x;
                let caret = field.left(field.caret);
                assert!(
                    (caret - end).abs() < 2.5,
                    "{case}: caret at {caret}, not {end}"
                );
            }
        }
    }
}

/// The caret of an empty field is where the text will start.
#[test]
fn the_caret_of_an_empty_field_is_aligned() {
    for (align, share) in ALIGNMENTS {
        let field = AlignedField::new(align, false);
        let start = field.area.1.mul_add(share, field.area.0);
        let caret = field.left(field.caret);
        assert!(
            (caret - start).abs() < 4.0,
            "{align:?}: caret at {caret}, not {start}"
        );
    }
}
