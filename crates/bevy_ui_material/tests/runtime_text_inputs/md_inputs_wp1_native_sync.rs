//! md-inputs WP-1 acceptance tests (`plans/md-inputs.md` WP-1: T01/T02/T03).
//!
//! Flutter references: `material/text_field.dart:274,330-345`
//! (`obscureText`/`obscuringCharacter = '•'`, masked paint, raw model
//! value only), `widgets/editable_text.dart:848-852,2285-2290` (the
//! keyboard type is inferred multiline unless `maxLines == 1`) and
//! `widgets/editable_text.dart:990-994` (`maxLines == 1` installs the
//! single-line formatter that strips breaks).

use super::common::{
    component, field_state, press_logical_key, search_state, settle, spawn_ui, test_app, tick,
    type_text, write_key,
};
use super::{find_marked, focus, observe_text_submitted, with_field_state};

use std::time::Duration;

use bevy::app::App;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::MinimalPlugins;
use bevy::text::EditableText;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::widget::Text;
use bevy_a11y::AccessibilityNode;
use bevy_ui_material::Md3Plugin;
use bevy_ui_material::components::text_inputs::{
    Md3NativeTextInput, Md3Search, Md3TextField, Md3TextFieldValueText, Md3TextInputAction,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;

/// One mask character per grapheme of `"secret"` (Flutter default
/// `obscuringCharacter`, `text_field.dart:273`).
const MASKED_SECRET: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// T01 (headless): an obscured field's native buffer, mirror stand,
/// `Md3A11yMeta::value_text`, and AccessKit value contain only mask
/// characters — at spawn and after headless typing — while the state
/// keeps the raw value.
#[test]
fn obscured_headless_buffer_and_a11y_never_contain_the_raw_value() {
    let mut app = test_app();
    // WP-28-1: typing below appends at the caret end; the desktop
    // focus select-all would replace the secret instead.
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .value("secret")
            .obscure_text(true)
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let native = find_marked::<Md3NativeTextInput>(&app, field).expect("native mirror");
    assert_eq!(
        component::<EditableText>(&app, native).value(),
        MASKED_SECRET,
        "the native buffer holds masks only, never the raw secret"
    );
    assert_eq!(
        component::<Md3NativeTextInput>(&app, native).synced_value,
        MASKED_SECRET,
        "the mirror comparison stand is masked"
    );
    assert_eq!(
        component::<Md3A11yMeta>(&app, field).value_text.as_deref(),
        Some(MASKED_SECRET),
        "a11y metadata never receives the raw value"
    );
    let node = app
        .world()
        .get::<AccessibilityNode>(field)
        .expect("accesskit node");
    assert_eq!(node.0.value(), Some(MASKED_SECRET));

    // Headless typing edits the raw state; the push re-masks.
    focus(&mut app, field, FocusCause::Pressed);
    type_text(&mut app, "x");
    settle(&mut app);
    assert_eq!(field_state(&app, field).value, "secretx");
    assert_eq!(
        component::<EditableText>(&app, native).value(),
        "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}"
    );
    assert_eq!(
        component::<Md3A11yMeta>(&app, field).value_text.as_deref(),
        Some("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}")
    );
    let value_child = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text");
    assert!(!component::<Text>(&app, value_child).0.contains("secret"));
}

/// T03 (headless): `max_lines(3)` alone (default keyboard hint and
/// submit action) makes Enter insert a break instead of submitting;
/// an explicit `Next` action still traverses focus, and a single-line
/// field still submits.
#[test]
fn multiline_enter_inserts_break_headless_and_next_still_traverses() {
    let mut app = test_app();
    let multi = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio")
            .value("ab")
            .max_lines(3)
            .spawn(parent, theme)
    });
    let single = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("xy").spawn(parent, theme)
    });
    settle(&mut app);
    let multi_submitted = observe_text_submitted(&mut app, multi);
    let single_submitted = observe_text_submitted(&mut app, single);

    focus(&mut app, multi, FocusCause::Pressed);
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    settle(&mut app);
    assert_eq!(
        field_state(&app, multi).value,
        "ab\n",
        "max_lines > 1 infers multiline Enter (editable_text.dart:848-852)"
    );
    assert!(
        multi_submitted.lock().expect("submit log").is_empty(),
        "a multiline Enter must not submit"
    );

    focus(&mut app, single, FocusCause::Pressed);
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    assert_eq!(
        *single_submitted.lock().expect("submit log"),
        vec!["xy"],
        "a single-line Enter still submits"
    );
    assert_eq!(field_state(&app, single).value, "xy");

    // Explicit Next suppresses the break even in a multiline field.
    let next_app_field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Next")
            .tab_index(10)
            .max_lines(3)
            .text_input_action(Md3TextInputAction::Next)
            .value("n")
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, next_app_field, FocusCause::Navigated);
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    settle(&mut app);
    assert_eq!(field_state(&app, next_app_field).value, "n");
    assert_ne!(
        app.world().resource::<InputFocus>().get(),
        Some(next_app_field),
        "Enter/Next moved focus away from the multiline field"
    );
}

/// T02: a runtime `max_lines` change flips the native `allow_newlines`
/// flag, the Enter behaviour, and the pull sanitisation without a
/// respawn; switching back restores single-line stripping.
#[test]
fn runtime_max_lines_switch_drives_allow_newlines_enter_and_pull() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio").value("ab").spawn(parent, theme)
    });
    settle(&mut app);
    let native = find_marked::<Md3NativeTextInput>(&app, field).expect("native mirror");
    assert!(
        !component::<EditableText>(&app, native).allow_newlines,
        "single-line at spawn"
    );

    with_field_state(&mut app, field, |state| state.max_lines = 3);
    tick(&mut app, Duration::ZERO);
    assert!(
        component::<EditableText>(&app, native).allow_newlines,
        "the runtime switch reaches the native buffer"
    );

    focus(&mut app, field, FocusCause::Pressed);
    press_logical_key(&mut app, KeyCode::Enter, Key::Enter);
    settle(&mut app);
    assert_eq!(field_state(&app, field).value, "ab\n");

    // A pasted break now survives the pull (the native buffer is the
    // paste surface).
    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .editor_mut()
        .set_text("x\ny");
    settle(&mut app);
    assert_eq!(field_state(&app, field).value, "x\ny");

    // Back to single-line: flag flips off and breaks are stripped.
    with_field_state(&mut app, field, |state| state.max_lines = 1);
    tick(&mut app, Duration::ZERO);
    assert!(!component::<EditableText>(&app, native).allow_newlines);
    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .editor_mut()
        .set_text("p\nq");
    settle(&mut app);
    assert_eq!(field_state(&app, field).value, "pq");
}

/// T02: search stays strictly single-line — a manually raised native
/// flag is forced back off and pulled breaks are stripped.
#[test]
fn search_mirror_stays_single_line() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().placeholder("Search").spawn(parent, theme)
    });
    settle(&mut app);
    let native = find_marked::<Md3NativeTextInput>(&app, search).expect("native mirror");
    assert!(!component::<EditableText>(&app, native).allow_newlines);

    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .allow_newlines = true;
    tick(&mut app, Duration::ZERO);
    assert!(
        !component::<EditableText>(&app, native).allow_newlines,
        "the search sync forces single-line mode"
    );

    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .editor_mut()
        .set_text("a\nb");
    settle(&mut app);
    assert_eq!(search_state(&app, search).query, "ab");
}

/// App with Bevy's real text-input pipeline installed *before*
/// `Md3Plugin`, so `Md3NativeTextEditingEnabled` latches on.
pub fn native_app() -> App {
    use bevy::asset::AssetApp as _;

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::input_focus::InputDispatchPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy::ui_widgets::TextInputPlugin,
        Md3Plugin,
    ));
    // `TextInputPlugin`'s IME observer reads `Ime` messages, normally
    // registered by `WindowPlugin`; registering the message directly
    // keeps the harness windowless (adding the real `WindowPlugin`
    // would also trip `Md3Plugin`'s full-widget-stack fill-in).
    app.add_message::<bevy::window::Ime>();
    // Focused-input dispatch only runs when a primary window exists
    // (`dispatch_focused_input` queries `With<PrimaryWindow>`).
    app.world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow));
    // Windowed harness: the foundation accessibility sync is gated on
    // assistive technology requesting accessibility (`bevy_a11y`
    // contract; WP-5/A-07 made it the single node writer, replacing
    // Md3's formerly ungated direct writes). Request it so projected
    // nodes publish exactly as in a real AT session.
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

pub fn settle_frames(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

pub fn type_native_char(app: &mut App, ch: char) {
    let text = ch.to_string();
    write_key(
        app,
        KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: Key::Character(text.clone().into()),
            state: ButtonState::Pressed,
            text: Some(text.into()),
            repeat: false,
            window: bevy::ecs::entity::Entity::PLACEHOLDER,
        },
    );
    settle_frames(app, 3);
}

pub fn press_native_enter(app: &mut App) {
    write_key(
        app,
        KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: bevy::ecs::entity::Entity::PLACEHOLDER,
        },
    );
    settle_frames(app, 4);
}

/// T01 (native): typing into an obscured field through the installed
/// `TextInputPlugin` lands the real characters in the raw state while
/// the settled native buffer, mirror stand, and AccessKit value hold
/// masks only.
#[test]
fn obscured_native_typing_masks_the_buffer_and_a11y() {
    let mut app = native_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .obscure_text(true)
            .spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let native = find_marked::<Md3NativeTextInput>(&app, field).expect("native mirror");
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(native, FocusCause::Pressed);
    settle_frames(&mut app, 2);

    for ch in "secret".chars() {
        type_native_char(&mut app, ch);
    }
    settle_frames(&mut app, 2);

    assert_eq!(
        field_state(&app, field).value,
        "secret",
        "native typing reaches the raw state through the masked diff"
    );
    let buffer = component::<EditableText>(&app, native).value().to_string();
    assert_eq!(buffer, MASKED_SECRET, "the settled buffer is masked");
    assert!(!buffer.contains("secret"));
    assert_eq!(
        component::<Md3NativeTextInput>(&app, native).synced_value,
        MASKED_SECRET
    );
    assert_eq!(
        component::<Md3A11yMeta>(&app, field).value_text.as_deref(),
        Some(MASKED_SECRET)
    );
    let node = app
        .world()
        .get::<AccessibilityNode>(field)
        .expect("accesskit node");
    assert_eq!(node.0.value(), Some(MASKED_SECRET));

    // Deleting the last grapheme in the native editor removes the last
    // raw character and re-masks. The deletion is driven to the exact
    // post-delete buffer state the native editor produces (one mask
    // grapheme fewer, caret at the new end): this harness ships no
    // font assets (`default-assets` is off), so Parley's layout-based
    // `backdelete` has no clusters to work on here. The caret-located
    // middle deletion is covered by the pure diff oracle in
    // `native_sync.rs`.
    app.world_mut()
        .get_mut::<EditableText>(native)
        .expect("editable")
        .editor_mut()
        .set_text("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}");
    settle_frames(&mut app, 4);
    assert_eq!(field_state(&app, field).value, "secre");
    assert_eq!(
        component::<EditableText>(&app, native).value(),
        "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}"
    );
}

/// T03 (native): with the plugin installed, Enter in an effective
/// multiline field inserts one break through the native editor (no
/// submit, no double break), while a single-line field submits.
#[test]
fn native_enter_inserts_one_break_in_multiline_and_submits_single_line() {
    let mut app = native_app();
    let multi = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bio")
            .value("ab")
            .max_lines(3)
            .spawn(parent, theme)
    });
    let single = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("xy").spawn(parent, theme)
    });
    settle_frames(&mut app, 2);
    let multi_native = find_marked::<Md3NativeTextInput>(&app, multi).expect("multi native mirror");
    let single_native =
        find_marked::<Md3NativeTextInput>(&app, single).expect("single native mirror");
    assert!(
        component::<EditableText>(&app, multi_native).allow_newlines,
        "multiline spawn enables native breaks"
    );
    assert!(!component::<EditableText>(&app, single_native).allow_newlines);

    let multi_submitted = observe_text_submitted(&mut app, multi);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(multi_native, FocusCause::Pressed);
    settle_frames(&mut app, 2);
    press_native_enter(&mut app);
    assert_eq!(
        field_state(&app, multi).value,
        "ab\n",
        "exactly one break lands in the raw state"
    );
    assert!(
        multi_submitted.lock().expect("submit log").is_empty(),
        "multiline Enter does not submit"
    );

    let single_submitted = observe_text_submitted(&mut app, single);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(single_native, FocusCause::Pressed);
    settle_frames(&mut app, 2);
    press_native_enter(&mut app);
    assert_eq!(
        *single_submitted.lock().expect("submit log"),
        vec!["xy"],
        "single-line native Enter submits through the Md3 dispatch"
    );
    assert_eq!(field_state(&app, single).value, "xy");
}
