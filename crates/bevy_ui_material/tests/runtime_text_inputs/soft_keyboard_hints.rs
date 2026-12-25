//! The hints for the on-screen keyboard follow the state of the field.

use super::common::{settle, spawn_ui};
use super::md_inputs_wp1_native_sync::native_app;
use super::{find_marked, with_field_state};
use bevy::app::App;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy_ui_foundation::input::soft_keyboard::SoftKeyboardHints;
use bevy_ui_material::components::text_inputs::{Md3NativeTextInput, Md3TextField};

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
