//! Every tappable part of a picker takes Flutter's tap rule, whether it
//! is an ink surface or a plain button. The dial's digits are left to the
//! dial's drag recognizer.

use bevy::ecs::entity::Entity;
use bevy::ecs::query::{With, Without};
use bevy::ui::Node;
use bevy::ui_widgets::Button;

use bevy_ui_foundation::TapSlopGuard;
use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState, Md3TimePicker,
};
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::foundations::theme::Md3Theme;

use super::common::test_app_with_ui;

fn unguarded(app: &mut bevy::app::App) -> Vec<Entity> {
    let world = app.world_mut();
    world
        .query_filtered::<Entity, (With<Button>, Without<TapSlopGuard>)>()
        .iter(world)
        .collect()
}

#[test]
fn date_picker_buttons_take_the_tap_slop() {
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<Md3Theme>().clone();
    let root = app.world_mut().spawn(Node::default()).id();
    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2024, 5, 17));
    let _ = Md3DatePicker::new(state).spawn(&mut app.world_mut().commands(), root, &theme);
    app.update();
    assert_eq!(unguarded(&mut app), Vec::<Entity>::new());
}

#[test]
fn time_picker_buttons_take_the_tap_slop_except_the_dial_digits() {
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<Md3Theme>().clone();
    let root = app.world_mut().spawn(Node::default()).id();
    let _ = Md3TimePicker::new(10, 30, false).spawn(&mut app.world_mut().commands(), root, &theme);
    app.update();
    // Twelve hour markers on the dial.
    assert_eq!(unguarded(&mut app).len(), 12);
}
