//! The hints for the on-screen keyboard follow the state of the field.

use super::{native_app, native_of, settle, spawn_field};

use bevy::app::App;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoSearchTextField, CupertinoTextField, CupertinoTextFieldState,
    CupertinoTextFormFieldLink, CupertinoTextFormFieldRow,
};
use bevy_ui_foundation::input::soft_keyboard::SoftKeyboardHints;
use bevy_ui_foundation::{AutofillHint, AutofillHints, AutofillSecret};

#[test]
fn the_keyboard_hints_follow_the_secure_flag() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .secure(true)
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    let native = native_of(&mut app, field);
    let read = |app: &App| {
        let hints = app
            .world()
            .entity(native)
            .get_ref::<SoftKeyboardHints>()
            .unwrap();
        (hints.obscured, hints.last_changed())
    };
    for (secure, changed) in [(true, false), (false, true), (false, false)] {
        let (_, before) = read(&app);
        let mut state = app
            .world_mut()
            .get_mut::<CupertinoTextFieldState>(field)
            .unwrap();
        state.secure = secure;
        app.update();
        let (now, after) = read(&app);
        assert_eq!((now, after != before), (secure, changed));
    }
}

#[test]
fn autofill_hints_land_on_the_field_root_in_order() {
    let mut app = native_app();
    let with_hints = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .autofill_hints([AutofillHint::Username, AutofillHint::Email])
            .spawn(commands, parent, theme)
    });
    let plain = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    let search = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .autofill_hints([AutofillHint::Email])
            .spawn(commands, parent, theme)
    });
    let form = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Password")
            .autofill_hints([AutofillHint::Password])
            .spawn(commands, parent, theme)
    });

    assert!(
        app.world()
            .get::<CupertinoTextFieldState>(with_hints)
            .is_some()
    );
    assert_eq!(
        app.world().get::<AutofillHints>(with_hints),
        Some(&AutofillHints(vec![
            AutofillHint::Username,
            AutofillHint::Email
        ]))
    );
    assert_eq!(app.world().get::<AutofillHints>(plain), None);
    assert_eq!(
        app.world().get::<AutofillHints>(search),
        Some(&AutofillHints(vec![AutofillHint::Email]))
    );
    assert_eq!(
        app.world().get::<AutofillHints>(form),
        None,
        "the form row root is not the text field root"
    );
    let mut query = app
        .world_mut()
        .query::<(&CupertinoTextFormFieldLink, &AutofillHints)>();
    let form_hints = query
        .iter(app.world())
        .find(|(link, _)| link.row == form)
        .map(|(_, hints)| hints.clone())
        .expect("form row field hints");
    assert_eq!(form_hints, AutofillHints(vec![AutofillHint::Password]));
}

#[test]
fn a_secure_field_with_hints_publishes_its_secret() {
    let mut app = native_app();
    let field = spawn_field(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .secure(true)
            .value("secret")
            .autofill_hints([AutofillHint::Password])
            .spawn(commands, parent, theme)
    });
    settle(&mut app, 2);
    assert_eq!(
        app.world()
            .get::<AutofillSecret>(field)
            .map(AutofillSecret::text),
        Some("secret")
    );

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .unwrap()
        .set_value("changed");
    app.update();
    assert_eq!(
        app.world()
            .get::<AutofillSecret>(field)
            .map(AutofillSecret::text),
        Some("changed")
    );

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .unwrap()
        .secure = false;
    app.update();
    assert!(app.world().get::<AutofillSecret>(field).is_none());
}
