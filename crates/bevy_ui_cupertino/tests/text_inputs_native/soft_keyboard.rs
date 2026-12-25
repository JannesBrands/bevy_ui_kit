//! The hints for the on-screen keyboard follow the state of the field.

use super::{native_app, native_of, settle, spawn_field};

use bevy::app::App;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy_ui_cupertino::components::text_inputs::{CupertinoTextField, CupertinoTextFieldState};
use bevy_ui_foundation::input::soft_keyboard::SoftKeyboardHints;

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
