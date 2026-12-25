//! WP-10 (bevy-ui-integration A-04) acceptance tests: with Bevy's native
//! text pipeline installed, `EditableText` is the live editor and
//! `Md3TextFieldState` / `Md3SearchState` are controller projections of it.
//!
//! Flutter references: `widgets/editable_text.dart:231` (the
//! `TextEditingController` owns the value; the widget edits through it),
//! `widgets/editable_text.dart:990-994` (`maxLines == 1` installs the
//! single-line formatter that strips breaks from pasted text),
//! `services/text_formatter.dart:578-602`
//! (`LengthLimitingTextInputFormatter` counts user-perceived characters),
//! and `material/text_field.dart:274,330-345` (`obscureText` masks at the
//! paint/a11y boundary only — md-inputs WP-1/T01).

use super::common::shared::settle_frames;
use super::common::{component, field_state, search_state, spawn_ui, spawn_widget, write_key};
use super::md_inputs_wp1_native_sync::{native_app, type_native_char};
use super::{find_marked, observe_text_changed, with_field_state, with_search_state};

use bevy::app::{App, PreUpdate};
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::schedule::IntoScheduleConfigs as _;
use bevy::ecs::system::ResMut;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus, InputFocusSystems};
use bevy::text::EditableText;
use bevy_a11y::AccessibilityNode;
use bevy_ui_material::components::text_inputs::{
    Md3Autocomplete, Md3AutocompleteSelected, Md3AutocompleteState, Md3NativeTextInput, Md3Search,
    Md3SearchItem, Md3TextField, Md3TextInputAction, digits_only,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::foundation::SemanticsProperties;

/// Focuses the native mirror of `owner` and lets the focus/visual/baseline
/// passes settle, exactly like a pointer click on the field does.
fn focus_native(app: &mut App, owner: Entity) -> Entity {
    let native = find_marked::<Md3NativeTextInput>(app, owner).expect("native mirror");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(native, FocusCause::Pressed);
    settle_frames(app, 3);
    native
}

/// Native typing lands in the controller state exactly once per edit: the
/// upstream plugin is the only editor (no second Material insert), and
/// idle frames after the pull neither re-emit nor churn the buffer.
#[test]
fn native_typing_projects_into_the_state_exactly_once() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let changed = observe_text_changed(&mut app, field);
    let native = focus_native(&mut app, field);

    type_native_char(&mut app, 'a');
    type_native_char(&mut app, 'b');
    settle_frames(&mut app, 3);

    assert_eq!(field_state(&app, field).value, "ab");
    assert_eq!(field_state(&app, field).cursor, 2);
    assert_eq!(
        component::<EditableText>(&app, native).value(),
        "ab",
        "the buffer holds the projected text"
    );
    assert_eq!(
        *changed.lock().expect("change log"),
        vec!["a".to_owned(), "ab".to_owned()],
        "one Md3TextChanged per native edit, no duplicate from the pull"
    );

    // Idle frames stay quiet: no further events, buffer untouched.
    settle_frames(&mut app, 3);
    assert_eq!(changed.lock().expect("change log").len(), 2);
    assert_eq!(component::<EditableText>(&app, native).value(), "ab");
}

/// WP-10 step 2 (ordered phases): a live native edit and a programmatic
/// Material selection write in the same frame resolve by phase order —
/// the PostUpdate pull applies the native text *and* the native caret;
/// the former headless tie-break (restore the Material selection onto
/// the pulled text) is gone in native mode.
#[test]
fn native_edit_and_programmatic_selection_resolve_by_phase_not_tiebreak() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let native = focus_native(&mut app, field);

    // Same-frame race: the (simulated) live editor replaces the buffer
    // while a host writes a selection onto the controller state.
    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .editor_mut()
        .set_text("hello!");
    with_field_state(&mut app, field, |state| state.set_selection(1, 3));
    settle_frames(&mut app, 4);

    let state = field_state(&app, field);
    assert_eq!(state.value, "hello!", "the native text lands");
    assert_eq!(
        state.selection, None,
        "the programmatic selection is superseded by the pull, not restored"
    );
    let native_caret = component::<EditableText>(&app, native)
        .editor()
        .raw_selection()
        .focus()
        .index();
    assert_eq!(
        state.cursor, native_caret,
        "the controller caret is the native caret after the pull"
    );
}

/// Native IME: a preedit composes in the buffer only and projects into
/// `ime_preedit` for display; the commit lands in the value exactly once
/// and clears the preedit. Flutter reference: the composing range is
/// part of the editing value but not of the committed text
/// (`editable_text.dart:329-339`).
#[test]
fn native_ime_preedit_projects_and_commit_lands_once() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("ab")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let changed = observe_text_changed(&mut app, field);
    let native = focus_native(&mut app, field);
    let window = Entity::PLACEHOLDER;

    // Open composition at the caret (end of "ab").
    app.world_mut()
        .write_message(bevy::window::Ime::Preedit {
            window,
            value: "に".to_owned(),
            cursor: None,
        })
        .expect("Ime messages registered");
    settle_frames(&mut app, 4);

    let state = field_state(&app, field);
    assert_eq!(state.value, "ab", "preedit is not committed text");
    assert_eq!(
        state.ime_preedit.as_deref(),
        Some("に"),
        "the preedit projects into the controller state"
    );
    assert!(
        state.display_text().contains('に'),
        "the composed text splices into the display"
    );
    assert!(
        changed.lock().expect("change log").is_empty(),
        "composition alone emits no change"
    );
    assert!(
        component::<EditableText>(&app, native).is_composing(),
        "the composing state lives in the native editor"
    );

    // Commit: the composed string becomes value text exactly once.
    app.world_mut()
        .write_message(bevy::window::Ime::Commit {
            window,
            value: "に".to_owned(),
        })
        .expect("Ime messages registered");
    settle_frames(&mut app, 4);

    let state = field_state(&app, field);
    assert_eq!(state.value, "abに");
    assert_eq!(state.ime_preedit, None, "commit clears the preedit");
    assert_eq!(
        *changed.lock().expect("change log"),
        vec!["abに".to_owned()],
        "exactly one change for the commit"
    );
}

/// Clipboard paste through the native pipeline: the upstream paste
/// application inserts the clipboard text into the buffer, and the pull
/// sanitises it — breaks stripped single-line (Flutter's
/// `singleLineFormatter`, `editable_text.dart:990-994`), kept in an
/// effectively multiline field. The read is injected at upstream's
/// `pending_paste` seam (the exact `ClipboardRead` a `Ctrl+V` Paste edit
/// polls) because headless CI has no OS clipboard.
#[test]
fn native_paste_strips_breaks_single_line_and_keeps_them_multiline() {
    let mut app = native_app();
    let single = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("x")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    let multi = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio")
            .value("x")
            .select_all_on_focus(false)
            .max_lines(3)
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);

    for (owner, expected) in [(single, "xa\nb"), (multi, "xa\nb")] {
        let native = focus_native(&mut app, owner);
        app.world_mut()
            .get_mut::<EditableText>(native)
            .expect("editable")
            .pending_paste = Some(bevy_clipboard::ClipboardRead::Ready(Ok("a\nb".to_owned())));
        settle_frames(&mut app, 4);
        let expected = if owner == single { "xab" } else { expected };
        assert_eq!(
            field_state(&app, owner).value,
            expected,
            "paste pull sanitisation for owner {owner:?}"
        );
        assert_eq!(
            component::<EditableText>(&app, native).value().to_string(),
            expected,
            "the corrected representation is pushed back into the buffer"
        );
        let _ = expected;
    }
}

/// `max_chars` counts grapheme clusters, not chars: a pull of an overlong
/// buffer truncates on cluster boundaries (a combining sequence is one
/// user-perceived character) and pushes the truncated text back. Flutter
/// reference: `LengthLimitingTextInputFormatter`
/// (`text_formatter.dart:578-602`).
#[test]
fn native_max_chars_truncates_on_grapheme_boundaries() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code").max_chars(2).spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let native = focus_native(&mut app, field);

    // Three graphemes: "é" (e + combining acute), "x", "y".
    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .editor_mut()
        .set_text("e\u{301}xy");
    settle_frames(&mut app, 4);

    let state = field_state(&app, field);
    assert_eq!(state.value, "e\u{301}x", "truncated to two graphemes");
    assert_eq!(state.char_count(), 2);
    assert_eq!(
        component::<EditableText>(&app, native).value().to_string(),
        "e\u{301}x",
        "the buffer is rewritten to the truncated representation"
    );
}

/// Formatters run on the native pull exactly like on the headless edit
/// path (Flutter `formatEditUpdate`, `text_formatter.dart:101-116`):
/// typing letters and digits through the native editor leaves only the
/// digits in both the state and the buffer.
#[test]
fn native_formatter_filters_typed_text() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .input_formatter(digits_only)
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let native = focus_native(&mut app, field);

    for ch in "a1b2".chars() {
        type_native_char(&mut app, ch);
    }
    settle_frames(&mut app, 3);

    assert_eq!(field_state(&app, field).value, "12");
    assert_eq!(
        component::<EditableText>(&app, native).value(),
        "12",
        "the formatted representation is pushed back to the editor"
    );
}

/// T01 regression in native mode (WP-10 step 4): after native typing into
/// an obscured field, the raw secret appears in *no* sink that leaves the
/// controller projection — not the buffer, not the mirror stand, not
/// `Md3A11yMeta::value_text`, not the foundation `SemanticsProperties`
/// value, and not the published AccessKit node. Flutter reference:
/// `obscureText` masks at paint/semantics time only
/// (`text_field.dart:274,330-345`).
#[test]
fn obscured_native_typing_never_leaks_raw_value_to_a11y_sinks() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .obscure_text(true)
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let native = focus_native(&mut app, field);

    for ch in "pw".chars() {
        type_native_char(&mut app, ch);
    }
    settle_frames(&mut app, 3);

    assert_eq!(
        field_state(&app, field).value,
        "pw",
        "raw value stays in state"
    );
    let masked = "\u{2022}\u{2022}";
    assert_eq!(
        component::<EditableText>(&app, native).value().to_string(),
        masked,
        "the settled buffer holds masks only"
    );
    assert_eq!(
        component::<Md3NativeTextInput>(&app, native).synced_value,
        masked,
        "the mirror stand is masked"
    );
    assert_eq!(
        component::<Md3A11yMeta>(&app, field).value_text.as_deref(),
        Some(masked),
        "the Md3 a11y facade value is masked"
    );
    assert_eq!(
        component::<SemanticsProperties>(&app, field)
            .value
            .as_deref(),
        Some(masked),
        "the foundation semantics value (single AccessKit writer input) is masked"
    );
    let node = app
        .world()
        .get::<AccessibilityNode>(field)
        .expect("accesskit node");
    assert_eq!(node.0.value(), Some(masked));
    assert!(!node.0.value().unwrap_or_default().contains("pw"));
}

/// WP-10 step 5 (search analog): in native mode the search surface keeps
/// its suggestion highlight keys — `ArrowDown`/`ArrowUp` move the
/// highlight while expanded — and `Enter` commits the highlighted entry
/// through the controller projection, while the query text itself is
/// native-owned.
#[test]
fn native_search_arrows_highlight_and_enter_commits_via_projection() {
    let mut app = native_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search")
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Downloads"),
            ])
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let native = focus_native(&mut app, search);
    with_search_state(&mut app, search, |state| {
        let _ = state.set_expanded(true);
    });
    settle_frames(&mut app, 2);
    assert!(search_state(&app, search).expanded);

    let press_arrow = |app: &mut App, key_code: KeyCode, key: Key| {
        write_key(
            app,
            KeyboardInput {
                key_code,
                logical_key: key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
        );
        settle_frames(app, 4);
    };

    press_arrow(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(
        search_state(&app, search).selected_index,
        Some(0),
        "ArrowDown highlights the first suggestion in native mode"
    );

    press_arrow(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(search_state(&app, search).selected_index, Some(1));

    press_arrow(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(search_state(&app, search).selected_index, Some(0));

    // Enter commits the highlighted suggestion into the native-owned
    // query and submits it (the Md3 dispatch forwards the commit).
    let submitted = super::observe_text_submitted(&mut app, search);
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
    settle_frames(&mut app, 4);
    assert_eq!(
        search_state(&app, search).query,
        "Documents",
        "the highlighted entry is committed through the projection"
    );
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["Documents".to_owned()]
    );
    assert_eq!(
        component::<EditableText>(&app, native).value().to_string(),
        "Documents",
        "the committed query reaches the native buffer via the push phase"
    );
}

/// WP-10 step 5 (autocomplete analog): native typing recomputes the
/// options through the projected `Md3TextChanged`, ArrowDown moves the
/// highlight, and Enter writes the chosen option back into the field and
/// the native buffer (with requery suppression), firing
/// `Md3AutocompleteSelected` once.
#[test]
fn native_autocomplete_typing_arrows_and_enter_commit_via_projection() {
    let mut app = native_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Autocomplete::new("Fruit")
            .options(["Apple", "Apricot", "Banana"])
            .spawn(commands, parent, theme)
    });
    settle_frames(&mut app, 2);
    let auto_state = |app: &App| {
        app.world()
            .get::<Md3AutocompleteState>(root)
            .expect("autocomplete state")
            .clone()
    };
    let field = auto_state(&app).field;
    let native = focus_native(&mut app, root);
    assert_eq!(
        component::<Md3NativeTextInput>(&app, native).owner,
        field,
        "the focused mirror belongs to the autocomplete inner field"
    );

    let selected = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = std::sync::Arc::clone(&selected);
    app.world_mut().entity_mut(root).observe(
        move |event: bevy::ecs::observer::On<Md3AutocompleteSelected>| {
            sink.lock()
                .expect("selected log")
                .push((event.index, event.text.clone()));
        },
    );

    for ch in "ap".chars() {
        type_native_char(&mut app, ch);
    }
    settle_frames(&mut app, 3);
    let current = auto_state(&app);
    assert_eq!(
        current.filtered_indices,
        vec![0, 1],
        "native typing recomputes"
    );
    assert_eq!(current.highlighted, Some(0));
    assert!(current.is_open);

    // ArrowDown moves the highlight (the native editor's own caret motion
    // for the same press is single-line drift the pull mirrors harmlessly).
    write_key(
        &mut app,
        KeyboardInput {
            key_code: KeyCode::ArrowDown,
            logical_key: Key::ArrowDown,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
    settle_frames(&mut app, 4);
    assert_eq!(
        auto_state(&app).highlighted,
        Some(1),
        "ArrowDown highlights Apricot in native mode"
    );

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
    settle_frames(&mut app, 4);
    assert_eq!(
        *selected.lock().expect("selected log"),
        vec![(1, "Apricot".to_owned())]
    );
    assert_eq!(field_state(&app, field).value, "Apricot");
    assert_eq!(
        component::<EditableText>(&app, native).value().to_string(),
        "Apricot",
        "the write-back reaches the native buffer via the push phase"
    );
    assert!(!auto_state(&app).is_open, "selection closes the pane");
    assert_eq!(
        auto_state(&app).filtered_indices,
        vec![0, 1],
        "the write-back does not requery or reopen the pane"
    );
    assert!(
        !auto_state(&app).suppress_requery,
        "suppression is consumed by the write-back change"
    );

    // The next native edit after a different-option selection recomputes.
    type_native_char(&mut app, 'x');
    settle_frames(&mut app, 3);
    assert_eq!(
        auto_state(&app).query,
        "Apricotx",
        "next input after selection is processed"
    );
}

/// Issue #33 (native): selecting the option equal to the current text
/// emits no `Md3TextChanged` through the projection, so the suppression
/// must never arm — the next native edit recomputes instead of being
/// swallowed.
#[test]
fn native_autocomplete_selecting_current_text_does_not_swallow_next_edit() {
    let mut app = native_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Autocomplete::new("Fruit")
            .options(["Apple", "Apricot", "Banana"])
            .spawn(commands, parent, theme)
    });
    settle_frames(&mut app, 2);
    let auto_state = |app: &App| {
        app.world()
            .get::<Md3AutocompleteState>(root)
            .expect("autocomplete state")
            .clone()
    };
    let field = auto_state(&app).field;
    let native = focus_native(&mut app, root);

    for ch in "Apple".chars() {
        type_native_char(&mut app, ch);
    }
    settle_frames(&mut app, 3);
    assert_eq!(auto_state(&app).filtered_indices, vec![0]);
    assert!(auto_state(&app).is_open);

    // Enter selects the highlighted Apple, which already is the text.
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
    settle_frames(&mut app, 4);
    let current = auto_state(&app);
    assert!(!current.is_open, "selection closes the pane");
    assert!(
        !current.suppress_requery,
        "no change event was emitted, so no suppression may stay armed"
    );
    assert_eq!(current.query, "Apple");
    assert_eq!(field_state(&app, field).value, "Apple");
    assert_eq!(
        component::<EditableText>(&app, native).value().to_string(),
        "Apple",
        "the buffer already holds the selected text"
    );

    // The next native edit recomputes instead of being swallowed.
    type_native_char(&mut app, 'x');
    settle_frames(&mut app, 3);
    let current = auto_state(&app);
    assert_eq!(current.query, "Applex", "query follows the next edit");
    assert_eq!(
        current.filtered_indices,
        Vec::<usize>::new(),
        "options recompute for the next edit"
    );
    assert!(!current.is_open, "no matches keep the pane closed");
}

/// Programmatic controller writes are the push phase's input: a host
/// `set_value` (also with a `Next` action configured, which does not
/// change the projection contract) reaches the buffer with caret and
/// masked representation intact, without the pull re-emitting a change.
#[test]
fn programmatic_set_value_pushes_to_native_buffer_without_change_events() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .text_input_action(Md3TextInputAction::Next)
            .value("old")
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let native = focus_native(&mut app, field);
    let changed = observe_text_changed(&mut app, field);

    with_field_state(&mut app, field, |state| {
        let _ = state.set_value(field, "new value".to_owned());
    });
    settle_frames(&mut app, 4);

    assert_eq!(
        component::<EditableText>(&app, native).value().to_string(),
        "new value",
        "the push phase forwards the controller write"
    );
    assert_eq!(
        field_state(&app, field).value,
        "new value",
        "the pull does not echo the push back as a new edit"
    );
    assert!(
        changed.lock().expect("change log").is_empty(),
        "a programmatic set emitted by the host itself produces no Md3TextChanged echo"
    );
}

/// An app can give the focus to the field itself. The first key that arrives
/// in the same frame must not go to both editors.
#[test]
fn typing_with_the_focus_on_the_field_inserts_each_letter_once() {
    for search in [false, true] {
        let mut app = native_app();
        let field = spawn_ui(&mut app, |parent, theme| {
            if search {
                Md3Search::new().spawn(parent, theme)
            } else {
                Md3TextField::new("Name").spawn(parent, theme)
            }
        });
        settle_frames(&mut app, 2);
        let mut letters = "hello".chars();
        app.add_systems(
            PreUpdate,
            (move |mut focus: ResMut<InputFocus>, mut keys: MessageWriter<KeyboardInput>| {
                let Some(letter) = letters.next() else {
                    return;
                };
                focus.set(field, FocusCause::Pressed);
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
            .after(InputFocusSystems::Dispatch),
        );
        settle_frames(&mut app, 10);
        let value = if search {
            search_state(&app, field).query
        } else {
            field_state(&app, field).value
        };
        assert_eq!(value, "hello", "search: {search}");
    }
}
