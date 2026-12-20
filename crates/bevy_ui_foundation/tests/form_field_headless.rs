//! Headless bare-`FormFieldState` tests (found-text-input WP-26-3,
//! TXT-26/09/10): the foundation keyboard drain edits a field with
//! no design-crate shell, masked word ops ride the document
//! boundary, and an `OnUnfocus` field validates (and announces)
//! on blur with no manual call.

// Integration tests assert on spawned ECS state: unwraps and
// assertion failures here are test failures, not production panics.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use accesskit::Invalid;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy_ui_foundation::{
    AnnounceOverride, AutovalidateMode, FormFieldState, MediaQueryData, NativeTextInputActive,
    ScrollAxis, ScrollViewState, SemanticsProperties, TextEditShortcutProfile,
};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

/// Blur validator as a plain `fn` pointer (the stored-validator shape).
fn required(field: &FormFieldState) -> Option<String> {
    field.value.is_empty().then(|| "Required".to_owned())
}

/// Headless app with the keyboard message store and a focus resource.
fn headless_app() -> App {
    let mut app = common::test_app();
    app.add_message::<KeyboardInput>();
    if app.world().get_resource::<InputFocus>().is_none() {
        app.init_resource::<InputFocus>();
    }
    app
}

/// Queues one keyboard message with an explicit press state.
fn write_key_state(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    app.world_mut()
        .write_message(KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        })
        .expect("keyboard message store");
}

/// Queues a character key press.
fn write_char(app: &mut App, character: &str) {
    let key_code = match character {
        "a" => KeyCode::KeyA,
        "h" => KeyCode::KeyH,
        "i" => KeyCode::KeyI,
        "x" => KeyCode::KeyX,
        "z" => KeyCode::KeyZ,
        _ => KeyCode::Digit0,
    };
    write_key_state(
        app,
        key_code,
        Key::Character(character.to_owned().into()),
        ButtonState::Pressed,
    );
}

/// Queues a Ctrl+`key_code` chord (press Ctrl, press key, release Ctrl).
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

/// Spawns a focused bare field carrying `field`.
fn focused_field(app: &mut App, field: FormFieldState) -> Entity {
    let entity = app.world_mut().spawn(field).id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
    app.update();
    entity
}

fn field_of(app: &App, entity: Entity) -> FormFieldState {
    app.world()
        .entity(entity)
        .get::<FormFieldState>()
        .unwrap()
        .clone()
}

#[test]
fn bare_form_field_keyboard_drain_edits_moves_and_deletes() {
    // TXT-10: without any design shell or TextInputPlugin, the
    // foundation drain owns keys for a focused FormFieldState.
    let mut app = headless_app();
    let entity = focused_field(&mut app, FormFieldState::new("name", ""));

    write_char(&mut app, "h");
    write_char(&mut app, "i");
    app.update();
    let field = field_of(&app, entity);
    assert_eq!(field.value, "hi");
    assert_eq!(field.cursor_char, 2);

    // ArrowLeft then Backspace edits through the same drain.
    write_key_state(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(field_of(&app, entity).cursor_char, 1);
    write_key_state(
        &mut app,
        KeyCode::Backspace,
        Key::Backspace,
        ButtonState::Pressed,
    );
    app.update();
    let field = field_of(&app, entity);
    assert_eq!(field.value, "i");
    assert_eq!(field.cursor_char, 0);

    // Ctrl+Z undoes through the drain.
    write_ctrl_key(&mut app, KeyCode::KeyZ, Key::Character("z".into()));
    app.update();
    assert_eq!(field_of(&app, entity).value, "hi");
}

#[test]
fn masked_bare_field_word_keys_use_the_document_boundary() {
    // TXT-26 through the bare drain: Ctrl+Arrow and Ctrl+Backspace
    // on a masked field ride the document boundary, never the
    // cleartext word edges (`editable_text.dart:5572-5573`).
    let mut app = headless_app();
    let mut field = FormFieldState::new("pass", "")
        .masked(true)
        .with_value("one two three");
    field.cursor_char = 5;
    let entity = focused_field(&mut app, field);

    write_ctrl_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    app.update();
    assert_eq!(
        field_of(&app, entity).cursor_char,
        0,
        "masked Ctrl+Left lands on the document start, not the word start"
    );

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<FormFieldState>()
        .unwrap()
        .cursor_char = 5;
    write_ctrl_key(&mut app, KeyCode::Backspace, Key::Backspace);
    app.update();
    let field = field_of(&app, entity);
    assert_eq!(
        field.value, "wo three",
        "masked Ctrl+Backspace deletes to the document start"
    );
    assert_eq!(field.cursor_char, 0);
}

#[test]
fn bare_form_field_validates_on_blur_and_announces() {
    // TXT-10 + TXT-09: losing focus validates an OnUnfocus field
    // with its stored validator — no manual validate call — the
    // `invalid` state publishes through the form bridge, and the
    // error is announced assertively (Flutter `form.dart:405-431`,
    // `887-905`).
    let mut app = headless_app();
    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let field = FormFieldState::new("name", "")
        .validator(required)
        .autovalidate_mode(Some(AutovalidateMode::OnUnfocus));
    let entity = app
        .world_mut()
        .spawn((field, SemanticsProperties::text_field("Name")))
        .id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
    app.update();
    app.update();
    assert!(
        field_of(&app, entity).error.is_none(),
        "no validation while the field still holds focus"
    );

    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    app.update();

    let field = field_of(&app, entity);
    assert_eq!(field.error.as_deref(), Some("Required"));
    assert!(field.touched);
    let properties = app
        .world()
        .entity(entity)
        .get::<SemanticsProperties>()
        .unwrap();
    assert_eq!(properties.invalid, Some(Invalid::True));
    let announcement = app
        .world()
        .entity(entity)
        .get::<AnnounceOverride>()
        .expect("blur validation announces its error");
    assert_eq!(announcement.message, "Required");
}

#[test]
fn bare_form_field_keyboard_stands_down_under_native_pipeline() {
    // TXT-10 gate: with Bevy's native TextInputPlugin probe on, the
    // headless drain only consumes keys (the native editor owns
    // them), exactly like the headless IME drain.
    let mut app = headless_app();
    let entity = focused_field(&mut app, FormFieldState::new("name", ""));
    // Insert after the priming update so plugin finishing (which
    // re-probes from the registered plugins) does not clear it.
    app.world_mut().insert_resource(NativeTextInputActive(true));

    write_char(&mut app, "x");
    app.update();
    assert_eq!(
        field_of(&app, entity).value,
        "",
        "native-active drain must not edit the bare field"
    );
}

#[test]
fn bare_keyboard_undo_grouping_splits_after_a_500ms_pause() {
    use std::time::Duration;
    // WP-27-1/TXT-07: the bare drain feeds the timed core with the
    // host `Time` clock — in-window typing bursts into one undo
    // step, a >500 ms pause starts a new one (Flutter
    // `undo_history.dart:105`).
    let mut app = headless_app();
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
    let entity = focused_field(&mut app, FormFieldState::new("name", ""));

    write_char(&mut app, "h");
    write_char(&mut app, "i");
    app.update();
    assert_eq!(field_of(&app, entity).value, "hi");

    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(700),
        ));
    // Virtual time caps a frame's delta (250 ms), so three
    // advancing frames clear the 500 ms window.
    app.update();
    app.update();
    app.update();
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
    write_char(&mut app, "x");
    app.update();
    assert_eq!(field_of(&app, entity).value, "hix");

    write_ctrl_key(&mut app, KeyCode::KeyZ, Key::Character("z".into()));
    app.update();
    assert_eq!(
        field_of(&app, entity).value,
        "hi",
        "first undo removes only the post-pause insert"
    );
    write_ctrl_key(&mut app, KeyCode::KeyZ, Key::Character("z".into()));
    app.update();
    assert_eq!(
        field_of(&app, entity).value,
        "",
        "second undo removes the whole in-window burst"
    );
}

#[test]
fn bare_macos_home_end_page_scroll_the_field_viewport() {
    use bevy::math::Vec2;
    use bevy::ui::ScrollPosition;
    // WP-27-1/TXT-04 rest: on the macOS profile plain Home/End and
    // PageUp/PageDown scroll the bare field entity's own scroll
    // view to the document boundary / by a page; the caret stays.
    let mut app = headless_app();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    let mut field = FormFieldState::new("name", "").with_value("alpha beta gamma delta");
    field.cursor_char = 5;
    let mut scroll_state = ScrollViewState::default();
    scroll_state.axis = ScrollAxis::Horizontal;
    scroll_state.auto_measure = false;
    scroll_state.offset = Vec2::new(150.0, 0.0);
    scroll_state.viewport_extent = Vec2::new(200.0, 40.0);
    scroll_state.content_extent = Vec2::new(1_000.0, 40.0);
    let entity = app
        .world_mut()
        .spawn((field, scroll_state, ScrollPosition(Vec2::new(150.0, 0.0))))
        .id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
    app.update();

    let offset_of = |app: &App| {
        app.world()
            .entity(entity)
            .get::<ScrollViewState>()
            .expect("scroll state")
            .offset
            .x
    };

    write_key_state(&mut app, KeyCode::Home, Key::Home, ButtonState::Pressed);
    app.update();
    assert_eq!(
        field_of(&app, entity).cursor_char,
        5,
        "Home keeps the caret"
    );
    assert_eq!(offset_of(&app), 0.0, "Home scrolls to the start");

    write_key_state(&mut app, KeyCode::End, Key::End, ButtonState::Pressed);
    app.update();
    assert_eq!(field_of(&app, entity).cursor_char, 5, "End keeps the caret");
    assert_eq!(offset_of(&app), 800.0, "End scrolls to content - viewport");

    write_key_state(&mut app, KeyCode::Home, Key::Home, ButtonState::Pressed);
    app.update();
    write_key_state(
        &mut app,
        KeyCode::PageDown,
        Key::PageDown,
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(
        offset_of(&app),
        200.0,
        "PageDown scrolls forward one viewport page"
    );
    assert_eq!(
        field_of(&app, entity).cursor_char,
        5,
        "PageDown keeps the caret"
    );
}

#[test]
fn bare_form_field_claims_arrows_and_drains_emacs_enter() {
    // WP-30-1/TXT-10: the bare drain claims editing/navigation keys in
    // the shared frame state (so the directional pass does not steal
    // arrows), runs macOS Emacs chords, and Enter inserts a line break.
    use bevy_ui_foundation::FocusKeyFrameState;

    let mut app = headless_app();
    app.world_mut()
        .insert_resource(TextEditShortcutProfile::MacOs);
    app.init_resource::<FocusKeyFrameState>();
    let entity = focused_field(
        &mut app,
        FormFieldState::new("name", "").with_value("alpha beta"),
    );
    // Focus gained: caret at end (10 graphemes).
    assert_eq!(field_of(&app, entity).cursor_char, 10);

    // Ctrl+A / Ctrl+E (Emacs line boundaries).
    write_ctrl_key(&mut app, KeyCode::KeyA, Key::Character("a".into()));
    app.update();
    assert_eq!(field_of(&app, entity).cursor_char, 0, "Ctrl+A moves home");
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyA),
        "the drain claims the cursor key"
    );

    write_ctrl_key(&mut app, KeyCode::KeyE, Key::Character("e".into()));
    app.update();
    assert_eq!(field_of(&app, entity).cursor_char, 10, "Ctrl+E moves end");

    // Ctrl+B / Ctrl+F move by one grapheme.
    write_ctrl_key(&mut app, KeyCode::KeyB, Key::Character("b".into()));
    app.update();
    assert_eq!(field_of(&app, entity).cursor_char, 9);
    write_ctrl_key(&mut app, KeyCode::KeyF, Key::Character("f".into()));
    app.update();
    assert_eq!(field_of(&app, entity).cursor_char, 10);

    // Enter inserts a newline; Ctrl+T transposes around the caret.
    write_key_state(&mut app, KeyCode::Enter, Key::Enter, ButtonState::Pressed);
    app.update();
    assert_eq!(field_of(&app, entity).value, "alpha beta\n");
    assert_eq!(field_of(&app, entity).cursor_char, 11);

    // ArrowLeft is owned by the field and marked stopped in the frame
    // state (the foundation directional pass stands down).
    write_key_state(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(field_of(&app, entity).cursor_char, 10);
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::ArrowLeft)
    );
}
