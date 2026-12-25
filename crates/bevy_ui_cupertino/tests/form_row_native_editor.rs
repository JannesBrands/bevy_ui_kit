//! Regression tests for the delegated-editor double paint (issue
//! #122): a `CupertinoTextFormFieldRow` root carries `FormFieldState`
//! for validation, but its text is edited by the child
//! `CupertinoTextField`. With Bevy's native pipeline installed, the
//! foundation adoption must not attach a second `EditableText` to
//! the row root, while a bare foundation field with no editor of its
//! own is still adopted.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::MinimalPlugins;
use bevy::text::EditableText;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::Node;
use bevy::window::Ime;
use bevy_ui_cupertino::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoNativeTextInput, CupertinoTextFieldState, CupertinoTextFormFieldLink,
    CupertinoTextFormFieldRow, CupertinoTextFormFieldRowState, CupertinoTextInputsPlugin,
    CupertinoValidatorId,
};
use bevy_ui_cupertino::foundation::{AutovalidateMode, FormFieldNativeTextInput, FormFieldState};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_foundation::NativeTextInputActive;

/// App with Bevy's real text-input pipeline installed *before* the
/// Cupertino plugins, so the native probe latches on (the harness
/// shape of `text_inputs_native.rs`).
fn native_app() -> App {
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
        bevy_a11y::AccessibilityPlugin,
        CupertinoFoundationsPlugin,
        CupertinoTextInputsPlugin,
    ));
    app.add_message::<Ime>();
    app.world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow));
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

fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Spawns a form row and returns `(row root, field root)`.
fn spawn_row(app: &mut App, row: CupertinoTextFormFieldRow) -> (Entity, Entity) {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let row_entity = row.spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoTextFormFieldLink)>();
    let field = query
        .iter(app.world())
        .find(|(_, link)| link.row == row_entity)
        .map(|(entity, _)| entity)
        .expect("field linked to the row");
    (row_entity, field)
}

/// Whether `entity` is `root` or one of its descendants.
fn is_in_subtree(app: &App, entity: Entity, root: Entity) -> bool {
    let mut current = Some(entity);
    while let Some(e) = current {
        if e == root {
            return true;
        }
        current = app.world().get::<ChildOf>(e).map(|child_of| child_of.0);
    }
    false
}

/// Every entity carrying `EditableText` in `root`'s subtree.
fn editors_in_subtree(app: &mut App, root: Entity) -> Vec<Entity> {
    let mut query = app.world_mut().query::<(Entity, &EditableText)>();
    query
        .iter(app.world())
        .map(|(entity, _)| entity)
        .filter(|entity| is_in_subtree(app, *entity, root))
        .collect()
}

/// Finds the native value entity owned by `field_root`.
fn native_of(app: &mut App, field_root: Entity) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoNativeTextInput)>();
    query
        .iter(app.world())
        .find(|(_, mirror)| mirror.owner == field_root)
        .map(|(entity, _)| entity)
        .expect("native mirror entity")
}

fn type_native_char(app: &mut App, ch: char) {
    let text = ch.to_string();
    assert!(
        app.world_mut()
            .write_message(KeyboardInput {
                key_code: KeyCode::KeyA,
                logical_key: Key::Character(text.clone().into()),
                state: ButtonState::Pressed,
                text: Some(text.into()),
                repeat: false,
                window: Entity::PLACEHOLDER,
            })
            .is_some(),
        "keyboard message buffer is registered"
    );
    settle(app, 3);
}

/// A row with an initial value has exactly one editor in its subtree:
/// the child field's native buffer, never a second adopted editor on
/// the row root (which painted the value again over the label).
#[test]
fn native_row_has_exactly_one_editor_in_its_subtree() {
    let mut app = native_app();
    assert!(
        app.world().resource::<NativeTextInputActive>().0,
        "probe sees TextPlugin + TextInputPlugin"
    );
    let (row, field) = spawn_row(
        &mut app,
        CupertinoTextFormFieldRow::new("Nickname").value("Ada"),
    );
    settle(&mut app, 3);

    let editors = editors_in_subtree(&mut app, row);
    assert_eq!(
        editors.len(),
        1,
        "exactly one EditableText in the row subtree, got {editors:?}"
    );
    assert_eq!(
        editors[0],
        native_of(&mut app, field),
        "the single editor is the child field's native buffer"
    );
    assert!(
        app.world().get::<EditableText>(row).is_none(),
        "the row root must not carry an adopted editor"
    );
    assert!(
        app.world().get::<FormFieldNativeTextInput>(row).is_none(),
        "the row root must not carry adoption bookkeeping"
    );
    assert_eq!(
        app.world()
            .get::<EditableText>(editors[0])
            .expect("buffer")
            .value(),
        "Ada",
        "the initial value lives in the field's buffer"
    );
}

/// Typing through the field's own editor still syncs into the row's
/// `FormFieldState` and validates, a host-side write to the row state
/// still flows back into the field, and neither direction revives a
/// second editor on the row root.
#[test]
fn native_row_typing_validation_and_reset_stay_single_editor() {
    let mut app = native_app();
    let (row, field) = spawn_row(
        &mut app,
        CupertinoTextFormFieldRow::new("Code")
            .value("ab")
            .validator(CupertinoValidatorId::MinLength(3))
            .autovalidate_mode(AutovalidateMode::Always),
    );
    settle(&mut app, 3);

    let native = native_of(&mut app, field);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(native, FocusCause::Pressed);
    settle(&mut app, 3);

    type_native_char(&mut app, 'c');
    settle(&mut app, 3);

    assert_eq!(
        app.world()
            .get::<CupertinoTextFieldState>(field)
            .expect("field state")
            .value,
        "abc",
        "typing lands in the field state once"
    );
    assert_eq!(
        app.world()
            .get::<FormFieldState>(row)
            .expect("form state")
            .value,
        "abc",
        "the row form state mirrors the field edit"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoTextFormFieldRowState>(row)
            .expect("row state")
            .error,
        None,
        "three graphemes satisfy MinLength(3) under Always"
    );
    assert_eq!(
        editors_in_subtree(&mut app, row),
        vec![native],
        "typing must not revive a second editor on the row root"
    );

    // Host-side write (reset path): the form value flows back into
    // the field state and its native buffer.
    app.world_mut()
        .get_mut::<FormFieldState>(row)
        .expect("form state")
        .set_value("zz");
    settle(&mut app, 4);
    assert_eq!(
        app.world()
            .get::<CupertinoTextFieldState>(field)
            .expect("field state")
            .value,
        "zz",
        "the reset flows back into the field state"
    );
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value(),
        "zz",
        "the reset flows back into the field's buffer"
    );
    assert!(
        app.world()
            .get::<CupertinoTextFormFieldRowState>(row)
            .expect("row state")
            .error
            .is_some(),
        "the reset value re-validates under Always"
    );
    assert_eq!(
        editors_in_subtree(&mut app, row),
        vec![native],
        "the reset must not revive a second editor on the row root"
    );
}

/// The inner field of a row takes each letter once when the app sets the
/// focus to the field itself (see `text_inputs_native.rs`).
#[test]
fn root_focus_typing_inserts_each_letter_once_in_row() {
    use bevy::ecs::schedule::IntoScheduleConfigs as _;

    let mut app = native_app();
    let (_row, field) = spawn_row(&mut app, CupertinoTextFormFieldRow::new("Nickname"));
    settle(&mut app, 2);
    let native = native_of(&mut app, field);

    let mut letters = "hello".chars();
    app.add_systems(
        bevy::app::PreUpdate,
        (move |mut focus: bevy::ecs::system::ResMut<InputFocus>,
               mut keys: bevy::ecs::message::MessageWriter<KeyboardInput>| {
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
        .after(bevy::input_focus::InputFocusSystems::Dispatch),
    );
    settle(&mut app, 15);

    let state = app
        .world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state");
    assert_eq!(state.value, "hello");
    assert_eq!(
        app.world()
            .get::<EditableText>(native)
            .expect("buffer")
            .value(),
        "hello"
    );
}

/// Guard against over-suppression: a bare foundation field with no
/// editor of its own is still adopted in the same native app.
#[test]
fn bare_foundation_field_is_still_adopted_beside_a_row() {
    let mut app = native_app();
    let (_row, _field) = spawn_row(
        &mut app,
        CupertinoTextFormFieldRow::new("Nickname").value("Ada"),
    );
    settle(&mut app, 2);

    let bare = app
        .world_mut()
        .spawn(FormFieldState::new("name", "").with_value("xy"))
        .id();
    settle(&mut app, 3);

    let editable = app
        .world()
        .get::<EditableText>(bare)
        .expect("bare field gains the adopted mirror");
    assert_eq!(editable.value(), "xy");
    assert!(
        app.world().get::<FormFieldNativeTextInput>(bare).is_some(),
        "bare field carries adoption bookkeeping"
    );
}
