//! The selection of a text field and of its native editor stay the same.

use super::common::{field_state, settle, spawn_ui};
use super::helpers::attach_font;
use super::md_inputs_wp1_native_sync::native_app;
use super::{find_marked, focus, with_field_state};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::{FocusCause, InputFocusPlugin};
use bevy::math::Vec2;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_foundation::test_support::pointer_at;
use bevy_ui_material::components::text_inputs::{Md3NativeTextInput, Md3TextField};
use std::time::Duration;

/// A shaped field with "hello world" and its editor.
fn field(app: &mut App) -> (Entity, Entity) {
    let owner = spawn_ui(app, |parent, theme| {
        Md3TextField::new("Text")
            .value("hello world")
            .min_width(300.0)
            .spawn(parent, theme)
    });
    let editor = find_marked::<Md3NativeTextInput>(app, owner).expect("editor");
    attach_font(app, editor);
    for _ in 0..3 {
        settle(app);
    }
    (owner, editor)
}

#[test]
fn a_selection_of_the_host_keeps_its_start() {
    let mut app = native_app();
    let (owner, editor) = field(&mut app);
    focus(&mut app, editor, FocusCause::Navigated);
    for (anchor, caret) in [(6, 11), (8, 2)] {
        with_field_state(&mut app, owner, |state| {
            state.set_selection_grapheme(anchor, caret);
        });
        for _ in 0..3 {
            settle(&mut app);
        }
        assert_eq!(
            field_state(&app, owner).selection_grapheme_range(),
            Some((anchor.min(caret), anchor.max(caret)))
        );
    }
}

/// An app in which a press moves the focus.
fn pointer_app() -> App {
    let mut app = native_app();
    if !app.is_plugin_added::<InputFocusPlugin>() {
        app.add_plugins(InputFocusPlugin);
    }
    if !app.is_plugin_added::<PointerFocusPlugin>() {
        app.add_plugins(PointerFocusPlugin);
    }
    app
}

/// Clicks `clicks` times at the `share` of the text width.
fn click(app: &mut App, editor: Entity, share: f32, clicks: u8) {
    let node = app.world().get::<ComputedNode>(editor).expect("node");
    let transform = app
        .world()
        .get::<UiGlobalTransform>(editor)
        .expect("transform");
    let width = app
        .world()
        .get::<TextLayoutInfo>(editor)
        .expect("text")
        .size
        .x;
    let left = node.size().x.mul_add(-0.5, transform.translation.x);
    let position = Vec2::new(width.mul_add(share, left), transform.translation.y);
    for count in 1..=clicks {
        app.world_mut().trigger(PointerPress {
            entity: editor,
            pointer: pointer_at(position),
            button: PointerButton::Primary,
            hit: super::hit_data(),
            count,
        });
        settle(app);
        app.world_mut().trigger(PointerClick {
            entity: editor,
            pointer: pointer_at(position),
            button: PointerButton::Primary,
            hit: super::hit_data(),
            duration: Duration::from_millis(50),
            count,
        });
        for _ in 0..3 {
            settle(app);
        }
    }
}

/// The editor keeps its selection while the focus moves.
#[test]
fn a_double_click_selects_the_word_under_the_pointer() {
    let mut app = pointer_app();
    let (owner, editor) = field(&mut app);
    click(&mut app, editor, 0.8, 2);
    assert_eq!(field_state(&app, owner).selected_text(), Some("world"));
}

/// Only focus by keyboard selects the whole text. The caret of a new field is
/// at the end, so a click there does not move it.
#[test]
fn a_single_click_places_the_caret() {
    for (share, caret) in [(0.8, 9), (1.0, 11)] {
        let mut app = pointer_app();
        let (owner, editor) = field(&mut app);
        click(&mut app, editor, share, 1);
        let state = field_state(&app, owner);
        assert!(state.focused);
        assert_eq!(state.selected_text(), None, "click at {share}");
        assert_eq!(state.cursor_grapheme(), caret);
    }
}
