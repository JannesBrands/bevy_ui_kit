use super::common::{
    component, field_state, interaction, press_key, press_logical_key, settle, spawn_ui, test_app,
    text_content, text_field_container, tick, type_text,
};

use super::{
    EPSILON, blur, click_pointer, find_marked, focus, observe_text_changed, observe_text_submitted,
    press_select_all, with_field_state,
};

use std::assert_matches;

use std::time::Duration;

use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};

use bevy::prelude::Node;

use bevy::text::{EditableText, TextReadWriteMode};

use bevy::ui::{UiRect, Val};

use bevy::input_focus::tab_navigation::TabIndex;

use bevy_ui_material::components::text_inputs::{
    Md3NativeTextInput, Md3TextField, Md3TextFieldCounterText, Md3TextFieldState,
    Md3TextFieldValueText,
};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing, Md3FocusTraversal};

use bevy_ui_material::core::interaction::Md3PointerCursor;
use bevy_ui_material::core::states::Md3Disabled;

/// Typing, deletion, cursor movement, `Home`/`End`, `Ctrl+A`, and `Enter` drive
/// the real keyboard system and emit `Md3TextChanged`/`Md3TextSubmitted`.
///
/// Sources: `handle_field_key` maps `Backspace`, `Delete`, `ArrowLeft/Right`,
/// `Home`, `End`, `Ctrl+A`/`Cmd+A`, `Enter`/`NumpadEnter`, and non-control
/// `Key::Character` messages. Flutter parity: `EditableText` shortcuts
/// (`editable_text.dart`, `DefaultTextEditingShortcuts`) and
/// `TextField.onChanged`/`onSubmitted` (`text_field.dart:286, 604`).
#[test]
fn keyboard_typing_backspace_delete_arrows_home_end_select_all_and_enter() {
    let mut app = test_app();
    // WP-28-1: this ops chain drives edits back-to-back across
    // submits, so it opts out of the Flutter default submit-unfocus
    // (that default is covered in `md_inputs_wp28_1`).
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query")
            .unfocus_on_submit(false)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Pressed);

    let changed = observe_text_changed(&mut app, field);
    let submitted = observe_text_submitted(&mut app, field);

    type_text(&mut app, "ab");
    assert_eq!(field_state(&app, field).value, "ab");
    assert_eq!(field_state(&app, field).cursor, 2);

    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    assert_eq!(field_state(&app, field).value, "a");

    // Forward delete at the end of the value is a no-op.
    press_logical_key(&mut app, KeyCode::Delete, Key::Delete);
    assert_eq!(field_state(&app, field).value, "a");

    // `ArrowLeft` moves to offset 0, where `Delete` removes the character.
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(field_state(&app, field).cursor, 0);
    press_logical_key(&mut app, KeyCode::Delete, Key::Delete);
    assert_eq!(field_state(&app, field).value, "");

    type_text(&mut app, "Bo");
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["Bo"],
        "Enter submits the current value"
    );

    type_text(&mut app, "x");
    press_logical_key(&mut app, KeyCode::NumpadEnter, Key::Enter);
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["Bo", "Box"],
        "NumpadEnter submits as well"
    );

    // `Home` and `End` move the cursor without editing.
    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(field_state(&app, field).cursor, 0);
    assert_eq!(field_state(&app, field).selection, None);
    press_logical_key(&mut app, KeyCode::End, Key::End);
    assert_eq!(field_state(&app, field).cursor, 3);

    // `Ctrl+A` selects the whole value without inserting an `a`.
    press_select_all(&mut app);
    assert_eq!(field_state(&app, field).value, "Box");
    assert_eq!(field_state(&app, field).selection, Some((0, 3)));
    assert_eq!(field_state(&app, field).cursor, 3);

    // Deleting the selection emits a change and clears the value.
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    assert_eq!(field_state(&app, field).value, "");
    assert_eq!(field_state(&app, field).selection, None);

    // A control character is rejected before it reaches the state machine.
    type_text(&mut app, "q");
    press_logical_key(&mut app, KeyCode::KeyA, Key::Character("\u{7f}".into()));
    assert_eq!(field_state(&app, field).value, "q");

    assert_eq!(
        *changed.lock().expect("text log"),
        vec!["a", "ab", "a", "", "B", "Bo", "Box", "", "q"],
        "every accepted edit emits exactly one Md3TextChanged"
    );
}

/// The keyboard system only edits the focused, enabled *owner*; keyboard
/// messages while the native buffer child owns focus are left to the native
/// `TextInputPlugin` except for `Enter`.
///
/// Sources: `handle_text_field_keyboard_system` returns early without
/// `InputFocus`, skips disabled owners, and routes `Enter` to the owner when a
/// [`Md3NativeTextInput`] entity owns focus.
#[test]
fn keyboard_edits_only_the_focused_enabled_owner() {
    let mut app = test_app();
    // WP-28-1: edits below append at the caret across focus moves;
    // the Flutter desktop focus select-all would replace instead.
    let first = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("First")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    let second = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Second").spawn(parent, theme)
    });
    let disabled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Disabled")
            .disabled(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let first_changes = observe_text_changed(&mut app, first);
    let second_changes = observe_text_changed(&mut app, second);
    let disabled_changes = observe_text_changed(&mut app, disabled);
    let submitted = observe_text_submitted(&mut app, first);

    // Only the focused field accepts characters.
    focus(&mut app, first, FocusCause::Pressed);
    type_text(&mut app, "a");
    assert_eq!(field_state(&app, first).value, "a");
    assert_eq!(field_state(&app, second).value, "");
    assert_eq!(*first_changes.lock().expect("text log"), vec!["a"]);
    assert!(second_changes.lock().expect("text log").is_empty());

    // Without focus nothing is edited.
    blur(&mut app);
    type_text(&mut app, "b");
    assert_eq!(field_state(&app, first).value, "a");
    assert_eq!(*first_changes.lock().expect("text log"), vec!["a"]);

    // A disabled field rejects edits even when it owns focus.
    focus(&mut app, disabled, FocusCause::Navigated);
    type_text(&mut app, "c");
    assert_eq!(field_state(&app, disabled).value, "");
    assert!(disabled_changes.lock().expect("text log").is_empty());

    // The native mirror owns focus after a click. A full app installs
    // `TextInputPlugin`, which edits the native buffer and feeds the result
    // back; this headless bundle has no native pipeline, so the Material state
    // machine is the fallback and edits the owner directly. `Enter` always
    // submits the owner in both configurations.
    let native = find_marked::<Md3NativeTextInput>(&app, first).expect("native mirror");
    let owner = component::<Md3NativeTextInput>(&app, native).owner;
    assert_eq!(owner, first);
    focus(&mut app, native, FocusCause::Pressed);
    type_text(&mut app, "d");
    assert_eq!(field_state(&app, first).value, "ad");
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *submitted.lock().expect("submit log"),
        vec!["ad"],
        "Enter is forwarded to the owner while the native buffer is focused"
    );

    // The native buffer mirrors the single-line Material contract.
    let editable = component::<EditableText>(&app, native);
    assert!(!editable.allow_newlines);
    assert_eq!(editable.max_characters, None);
}

/// The character limit truncates runtime typing, updates the counter, and
/// rejects further input; changing the limit later re-truncates immediately.
///
/// Sources: `insert_char`/`insert_str` enforce `max_chars` in grapheme clusters,
/// and `sync_text_field_visuals_system` rewrites the
/// value/placeholder/counter text. Flutter parity: `TextField.maxLength`.
#[test]
fn max_chars_counter_and_input_limits_are_enforced_at_runtime() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .placeholder("Code")
            .max_chars(3)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let counter = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter text");
    assert_eq!(text_content(&app, counter).expect("text content"), "0/3");

    let changed = observe_text_changed(&mut app, field);
    focus(&mut app, field, FocusCause::Pressed);
    type_text(&mut app, "abcd");

    {
        let state = field_state(&app, field);
        assert_eq!(state.value, "abc", "the fourth character is rejected");
        assert!(state.is_at_limit());
        assert_eq!(state.remaining_chars(), Some(0));
        assert_eq!(state.counter_text().as_deref(), Some("3/3"));
    }
    assert_eq!(text_content(&app, counter).expect("text content"), "3/3");
    assert_eq!(
        *changed.lock().expect("text log"),
        vec!["a", "ab", "abc"],
        "rejected characters do not emit an event"
    );

    // A full field keeps rejecting input.
    type_text(&mut app, "z");
    assert_eq!(field_state(&app, field).value, "abc");
    assert_eq!(changed.lock().expect("text log").len(), 3);

    // Deleting frees capacity and the counter follows.
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    assert_eq!(field_state(&app, field).value, "ab");
    assert_eq!(text_content(&app, counter).expect("text content"), "2/3");
    type_text(&mut app, "z");
    assert_eq!(field_state(&app, field).value, "abz");
    assert_eq!(text_content(&app, counter).expect("text content"), "3/3");

    // A runtime limit change truncates the value and the native buffer.
    with_field_state(&mut app, field, |state| state.set_max_chars(Some(2)));
    tick(&mut app, Duration::ZERO);
    assert_eq!(field_state(&app, field).value, "ab");
    assert_eq!(text_content(&app, counter).expect("text content"), "2/2");
    let native = find_marked::<Md3NativeTextInput>(&app, field).expect("native mirror");
    assert_eq!(
        component::<EditableText>(&app, native).max_characters,
        Some(2)
    );
}

/// A disabled field blocks pointer focus and keyboard edits, never paints the
/// focus ring, and marks the inner native buffer read-only.
///
/// Sources: `on_text_input_click` skips [`Md3Disabled`],
/// `handle_text_field_keyboard_system` gates disabled owners,
/// `sync_focus_ring_system` hides the ring for disabled interaction states,
/// and `Md3InteractionState::content_alpha` resolves 38 %.
#[test]
fn disabled_field_blocks_focus_and_typing_and_marks_native_readonly() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .disabled(true)
            .max_chars(5)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_matches!(app.world().entity(field).get::<Md3Disabled>(), Some(_));
    assert!(!field_state(&app, field).read_only);
    let state = interaction(&app, field);
    assert!(state.disabled);
    assert!((state.content_alpha() - 0.38).abs() < EPSILON);
    assert!((state.container_alpha() - 0.12).abs() < EPSILON);
    let a11y = component::<Md3A11yMeta>(&app, field);
    assert!(a11y.disabled);
    assert_eq!(a11y.role, Md3A11yRole::TextInput);

    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "a disabled field ignores the pointer click"
    );
    assert!(!field_state(&app, field).focused);
    // WP-4/T6: a disabled field spawns without a focus ring/tab stop.
    assert!(
        app.world()
            .entity(field)
            .get::<Md3FocusRing>()
            .is_none_or(|ring| !ring.is_visible())
    );

    // Even a programmatic focus does not let it accept input or show a ring.
    focus(&mut app, field, FocusCause::Navigated);
    assert!(interaction(&app, field).focused);
    assert!(
        app.world()
            .entity(field)
            .get::<Md3FocusRing>()
            .is_none_or(|ring| !ring.is_visible())
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(1.0))
    );
    let changes = observe_text_changed(&mut app, field);
    type_text(&mut app, "a");
    assert_eq!(field_state(&app, field).value, "");
    assert!(changes.lock().expect("text log").is_empty());

    let value_child = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text");
    assert_eq!(
        component::<TextReadWriteMode>(&app, value_child),
        TextReadWriteMode::ReadOnly
    );
    let editable = component::<EditableText>(&app, value_child);
    assert!(!editable.allow_newlines);
    assert_eq!(editable.max_characters, Some(5));
}

/// A read-only field stays focusable and selectable but rejects every user
/// mutation, separates `readOnly` from `disabled`, and mirrors the contract to
/// the native buffer at runtime.
///
/// Sources: Flutter `TextField.readOnly` / `EditableText.readOnly`
/// (`text_field.dart:264, 523-529`, `editable_text.dart`): focus, cursor
/// movement, selection, and submission stay enabled; typing, deleting, and IME
/// composition are ignored. `TextReadWriteMode::ReadOnly`
/// (`bevy_text-0.20.1/src/editing.rs:319-330`) keeps the native
/// `bevy_ui_widgets::TextInput` from mutating as well.
#[test]
fn read_only_field_focuses_selects_and_submits_but_blocks_mutation() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .value("abc")
            .read_only(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let state = field_state(&app, field);
    assert!(state.read_only);
    assert_eq!(state.value, "abc");
    assert!(!interaction(&app, field).disabled);
    assert!(!component::<Md3A11yMeta>(&app, field).disabled);

    let value_child = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text");
    assert_eq!(
        component::<TextReadWriteMode>(&app, value_child),
        TextReadWriteMode::ReadOnly
    );

    let native = find_marked::<Md3NativeTextInput>(&app, field).expect("native mirror");
    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(native));
    assert!(field_state(&app, field).focused);
    // Clicking a read-only field still focuses it; text fields carry
    // no focus ring for pointer or keyboard focus (Flutter parity).
    assert!(
        app.world().get::<Md3FocusRing>(field).is_none(),
        "no focus ring component on a text field"
    );
    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![field];
    press_key(&mut app, KeyCode::Tab);
    assert!(
        app.world().get::<Md3FocusRing>(field).is_none(),
        "keyboard traversal paints no ring on a text field"
    );
    tick(&mut app, Duration::from_millis(167));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(2.0))
    );

    // The native buffer owns the caret while it is focused; material keyboard
    // shortcuts run when the shell itself owns focus.
    blur(&mut app);
    focus(&mut app, field, FocusCause::Pressed);

    let changes = observe_text_changed(&mut app, field);
    let submitted = observe_text_submitted(&mut app, field);

    // Typing, backspace, and forward delete do not change the value.
    type_text(&mut app, "xy");
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    press_logical_key(&mut app, KeyCode::Delete, Key::Delete);
    assert_eq!(field_state(&app, field).value, "abc");
    assert!(changes.lock().expect("text log").is_empty());

    // Selection and cursor movement remain available.
    press_logical_key(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(field_state(&app, field).cursor, 0);
    press_logical_key(&mut app, KeyCode::End, Key::End);
    assert_eq!(field_state(&app, field).cursor, 3);
    press_select_all(&mut app);
    assert_eq!(field_state(&app, field).selection, Some((0, 3)));
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    assert_eq!(
        field_state(&app, field).value,
        "abc",
        "deleting the selection is a mutation and stays blocked"
    );

    // Submission is not a mutation.
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(*submitted.lock().expect("submit log"), vec!["abc"]);

    // Clearing `read_only` at runtime restores editing on both layers.
    with_field_state(&mut app, field, |state| state.read_only = false);
    tick(&mut app, Duration::ZERO);
    // WP-28-1: the submit above unfocused by default; refocus to
    // resume (the End below collapses the selection).
    focus(&mut app, field, FocusCause::Pressed);
    assert!(
        app.world()
            .entity(value_child)
            .get::<TextReadWriteMode>()
            .is_none(),
        "the native read-only marker is removed when the state allows edits"
    );
    // The select-all selection is still active; collapsing it must stay
    // possible before the restored edit applies.
    press_logical_key(&mut app, KeyCode::End, Key::End);
    type_text(&mut app, "d");
    assert_eq!(field_state(&app, field).value, "abcd");
}

/// Found-text-input WP-3/T24: a read-only *obscured* field refuses
/// select-all (and interactive selection generally), while a plain
/// read-only field still selects all.
///
/// Sources: Flutter `editable_text.dart:960`
/// (`enableInteractiveSelection` defaults to `!readOnly || !obscureText`),
/// `:2164` (`_userSelectionEnabled` repeats the guard), and `:965-981`
/// (empty default `ToolbarOptions` for read-only obscured fields).
#[test]
fn read_only_obscured_field_refuses_select_all_but_plain_read_only_allows_it() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Pass")
            .value("secret")
            .read_only(true)
            .obscure_text(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let state = field_state(&app, field);
    assert!(!state.selection_policy().can_select_all);
    assert!(!state.selection_policy().can_select);
    assert!(!state.selection_policy().can_copy);
    assert!(!state.can_select_all());

    // The native buffer owns the caret on click focus; keyboard
    // shortcuts run when the shell itself owns focus (see the
    // read-only test above).
    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    blur(&mut app);
    focus(&mut app, field, FocusCause::Pressed);

    press_select_all(&mut app);
    let state = field_state(&app, field);
    assert_eq!(state.selection, None);
    assert_eq!(state.value, "secret");

    // Dropping `obscureText` restores select-all for the same
    // read-only field; the central policy flips with the flags.
    with_field_state(&mut app, field, |state| state.obscure_text = false);
    tick(&mut app, Duration::ZERO);
    assert!(field_state(&app, field).can_select_all());
    press_select_all(&mut app);
    assert_eq!(field_state(&app, field).selection, Some((0, 6)));
}

use bevy_ui_material::components::text_inputs::{
    Md3TextSelectionAction, Md3TextSelectionActionRequested,
};

/// Control chords never insert text: `Ctrl+D` (an unbound letter) leaves
/// the value and the change log untouched, and `Ctrl+V` is event-only in
/// the headless harness — it emits exactly one paste request and does not
/// mutate the value (the host answers the event with clipboard text).
#[test]
fn ctrl_letter_does_not_insert_and_ctrl_v_paste_is_event_only() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Pressed);
    let changed = observe_text_changed(&mut app, field);

    type_text(&mut app, "ab");
    assert_eq!(field_state(&app, field).value, "ab");

    // Ctrl+D: unbound control chord — no insertion, no change event.
    super::press_with_modifiers(
        &mut app,
        KeyCode::KeyD,
        Key::Character("d".into()),
        &[KeyCode::ControlLeft],
    );
    assert_eq!(
        field_state(&app, field).value,
        "ab",
        "a control letter must never leak into the value"
    );
    assert_eq!(
        *changed.lock().expect("text log"),
        vec!["a", "ab"],
        "the control chord emits no change"
    );

    // Ctrl+V: exactly one paste request, value untouched (headless hosts
    // have no OS clipboard; the host answers the event).
    let pastes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = std::sync::Arc::clone(&pastes);
    app.world_mut().entity_mut(field).observe(
        move |event: bevy::ecs::observer::On<Md3TextSelectionActionRequested>| {
            sink.lock().expect("paste log").push(event.action);
        },
    );
    super::press_with_modifiers(
        &mut app,
        KeyCode::KeyV,
        Key::Character("v".into()),
        &[KeyCode::ControlLeft],
    );
    assert_eq!(
        *pastes.lock().expect("paste log"),
        vec![Md3TextSelectionAction::Paste],
        "Ctrl+V emits exactly one paste request"
    );
    assert_eq!(
        field_state(&app, field).value,
        "ab",
        "headless paste is event-only: no text appears by itself"
    );
    assert_eq!(
        *changed.lock().expect("text log"),
        vec!["a", "ab"],
        "the paste request alone emits no change"
    );
}

/// Text field roots carry the generic `Md3PointerCursor` marker alongside
/// the text-field state, so cursor resolution treats the field root like
/// every other action surface.
#[test]
fn text_field_root_carries_pointer_cursor_marker() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query").spawn(parent, theme)
    });
    app.update();

    assert!(
        app.world().get::<Md3PointerCursor>(field).is_some(),
        "text field roots carry the pointer cursor marker"
    );
}

/// Regression (Bug 2): flipping `Md3TextFieldState::enabled` at runtime
/// disables the live field — typing/select-all are blocked, the disabled
/// marker appears, and the tab stop drops; re-enabling restores all
/// three. Before the fix only the spawn-time snapshot translated
/// `enabled` into markers, so the flip was inert.
#[test]
fn runtime_enabled_flip_disables_and_reenables_the_field() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Pressed);
    type_text(&mut app, "ab");
    assert_eq!(field_state(&app, field).value, "ab");
    assert!(app.world().get::<TabIndex>(field).is_some());

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .enabled = false;
    settle(&mut app);

    assert!(
        app.world().get::<Md3Disabled>(field).is_some(),
        "the disabled marker follows the runtime flip"
    );
    assert!(
        app.world().get::<TabIndex>(field).is_none(),
        "the tab stop drops with the runtime flip"
    );
    type_text(&mut app, "x");
    assert_eq!(
        field_state(&app, field).value,
        "ab",
        "typing is blocked while disabled at runtime"
    );
    press_select_all(&mut app);
    assert_eq!(
        field_state(&app, field).selection,
        None,
        "select-all (and with it copy/cut entry) is blocked while disabled"
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .enabled = true;
    settle(&mut app);

    assert!(
        app.world().get::<Md3Disabled>(field).is_none(),
        "re-enabling clears the marker"
    );
    assert!(
        app.world().get::<TabIndex>(field).is_some(),
        "re-enabling restores the tab stop"
    );
    type_text(&mut app, "c");
    assert_eq!(
        field_state(&app, field).value,
        "abc",
        "typing works again after re-enabling"
    );
}
