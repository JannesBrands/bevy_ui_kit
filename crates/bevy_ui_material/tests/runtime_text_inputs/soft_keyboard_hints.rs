//! The hints for the on-screen keyboard follow the state of the field.

use super::common::{settle, spawn_ui};
use super::md_inputs_wp1_native_sync::native_app;
use super::{find_marked, with_field_state};
use bevy::app::App;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy_ui_foundation::input::soft_keyboard::SoftKeyboardHints;
use bevy_ui_foundation::{AutofillHint, AutofillHints, AutofillSecret};
use bevy_ui_material::components::text_inputs::{
    Md3NativeTextInput, Md3TextField, Md3TextFieldState, Md3TextFormField,
};

#[test]
fn the_keyboard_hints_follow_the_obscure_flag() {
    let mut app = native_app();
    let owner = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Text")
            .obscure_text(true)
            .value("secret")
            .spawn(parent, theme)
    });
    let editor = find_marked::<Md3NativeTextInput>(&app, owner).expect("editor");
    settle(&mut app);
    let read = |app: &App| {
        let hints = app
            .world()
            .entity(editor)
            .get_ref::<SoftKeyboardHints>()
            .expect("hints");
        (hints.obscured, hints.last_changed())
    };
    for (obscured, changed) in [(true, false), (false, true), (false, false)] {
        let (_, before) = read(&app);
        with_field_state(&mut app, owner, |state| state.obscure_text = obscured);
        app.update();
        let (now, after) = read(&app);
        assert_eq!((now, after != before), (obscured, changed));
    }
}

#[test]
fn autofill_hints_land_on_the_text_field_root_in_order() {
    let mut app = native_app();
    let with_hints = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("User")
            .autofill_hints([AutofillHint::Username, AutofillHint::Email])
            .spawn(parent, theme)
    });
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Plain").spawn(parent, theme)
    });
    let form = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Password")
            .autofill_hints([AutofillHint::Password])
            .spawn(parent, theme)
    });

    assert!(app.world().get::<Md3TextFieldState>(with_hints).is_some());
    assert_eq!(
        app.world().get::<AutofillHints>(with_hints),
        Some(&AutofillHints(vec![
            AutofillHint::Username,
            AutofillHint::Email
        ]))
    );
    assert_eq!(app.world().get::<AutofillHints>(plain), None);
    assert!(app.world().get::<Md3TextFieldState>(form).is_some());
    assert_eq!(
        app.world().get::<AutofillHints>(form),
        Some(&AutofillHints(vec![AutofillHint::Password]))
    );
}

#[test]
fn an_obscured_field_with_hints_publishes_its_secret() {
    let mut app = native_app();
    let owner = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .obscure_text(true)
            .value("secret")
            .autofill_hints([AutofillHint::Password])
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(
        app.world()
            .get::<AutofillSecret>(owner)
            .map(AutofillSecret::text),
        Some("secret")
    );

    with_field_state(&mut app, owner, |state| {
        state.value = "changed".to_owned();
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<AutofillSecret>(owner)
            .map(AutofillSecret::text),
        Some("changed")
    );

    with_field_state(&mut app, owner, |state| state.obscure_text = false);
    app.update();
    assert!(app.world().get::<AutofillSecret>(owner).is_none());
}
