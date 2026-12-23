//! Issue #121: input-mode [`Md3TimePicker`] hour/minute fields paint
//! empty in a real app although the `Text` content is set (audit B21
//! only checked the string on a layout-free harness, so it passed
//! while the sample app showed blank tiles).
//!
//! These tests run under a real `UiPlugin`/`TextPlugin` layout and
//! assert the value nodes are actually laid out: positive computed
//! size, glyphs shaped, and the rect inside the tile box.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{
    click_pointer, current_theme, install_test_font, press_logical_key, root, test_app_with_ui,
    tick, type_text,
};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::Text;
use bevy::text::{EditableText, TextLayoutInfo};
use bevy::ui::{ComputedNode, UiGlobalTransform};

use bevy_ui_material::components::selection::{
    Md3TimePicker, Md3TimePickerMode, Md3TimePickerState,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;

fn descendants(app: &App, root_entity: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut found = vec![root_entity];
    let mut index = 0;
    while index < found.len() {
        let entity = found[index];
        index += 1;
        if let Some(children) = world.get::<Children>(entity) {
            found.extend(children.iter().copied());
        }
    }
    found
}

/// Value-text entities of the input tiles: the plain `Text` nodes that
/// also carry the native `EditableText` buffer.
fn value_texts(app: &App, picker: Entity) -> Vec<Entity> {
    descendants(app, picker)
        .into_iter()
        .filter(|entity| {
            app.world().get::<Text>(*entity).is_some()
                && app.world().get::<EditableText>(*entity).is_some()
        })
        .collect()
}

fn laid_out_rect(app: &App, entity: Entity) -> bevy::math::Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

fn settle(app: &mut App) {
    app.update();
    tick(app, Duration::from_millis(250));
    tick(app, Duration::from_millis(250));
    app.update();
    app.update();
}

fn spawn_picker(
    app: &mut App,
    hour: u8,
    minute: u8,
    use_24h: bool,
    mode: Md3TimePickerMode,
    disabled: bool,
) -> Entity {
    let parent = root(app);
    let theme = current_theme(app);
    let mut picker_builder = Md3TimePicker::new(hour, minute, use_24h).mode(mode);
    if disabled {
        picker_builder = picker_builder.disabled();
    }
    let mut commands = app.world_mut().commands();
    picker_builder.spawn(&mut commands, parent, &theme)
}

fn assert_values_visible(app: &App, picker: Entity, expected: [&str; 2]) {
    let values = value_texts(app, picker);
    let texts: Vec<String> = values
        .iter()
        .map(|e| app.world().get::<Text>(*e).expect("text").0.clone())
        .collect();
    assert_eq!(texts, expected.to_vec(), "value texts mismatch");
    for entity in &values {
        let world = app.world();
        let computed = world.get::<ComputedNode>(*entity).expect("computed node");
        let size = computed.size();
        let parent = world.get::<ChildOf>(*entity).expect("tile parent").0;
        let rect = laid_out_rect(app, *entity);
        let tile_rect = laid_out_rect(app, parent);
        let info = world.get::<TextLayoutInfo>(*entity).expect("layout info");
        assert!(
            size.x > 0.0 && size.y > 0.0,
            "value text {entity:?} must have positive computed size, got {size:?}"
        );
        assert!(
            rect.min.x >= tile_rect.min.x - 0.5
                && rect.min.y >= tile_rect.min.y - 0.5
                && rect.max.x <= tile_rect.max.x + 0.5
                && rect.max.y <= tile_rect.max.y + 0.5,
            "value text {entity:?} rect {rect:?} must lie inside tile {tile_rect:?}"
        );
        assert!(
            !info.glyphs.is_empty() && info.size.x > 0.0 && info.size.y > 0.0,
            "value text {entity:?} must shape glyphs, got size {:?} glyphs {}",
            info.size,
            info.glyphs.len()
        );
        let (min, max) = info
            .glyphs
            .iter()
            .fold((f32::MAX, f32::MIN), |(min, max), glyph| {
                (min.min(glyph.position.x), max.max(glyph.position.x))
            });
        let scroll = world
            .get::<EditableText>(*entity)
            .expect("editor")
            .viewport
            .offset
            .x;
        let centre = f32::midpoint(min, max) - scroll;
        assert!(
            (centre - size.x / 2.0).abs() < 4.0,
            "digits of {entity:?} are painted at {centre}, expected the centre of {size:?}"
        );
    }
}

#[test]
fn input_915am_values_are_laid_out_visible() {
    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    let picker = spawn_picker(&mut app, 9, 15, false, Md3TimePickerMode::Input, false);
    settle(&mut app);
    assert_values_visible(&app, picker, ["09", "15"]);
}

#[test]
fn disabled_0700_24h_values_are_laid_out_visible() {
    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    let picker = spawn_picker(&mut app, 7, 0, true, Md3TimePickerMode::Input, true);
    settle(&mut app);
    assert_values_visible(&app, picker, ["07", "00"]);
}

#[test]
fn input_midnight_12am_values_are_laid_out_visible() {
    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    let picker = spawn_picker(&mut app, 0, 0, false, Md3TimePickerMode::Input, false);
    settle(&mut app);
    assert_values_visible(&app, picker, ["12", "00"]);
}

#[test]
fn switching_dial_to_input_keeps_value_visible() {
    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    let picker = spawn_picker(&mut app, 9, 15, false, Md3TimePickerMode::Dial, false);
    settle(&mut app);
    app.world_mut()
        .get_mut::<Md3TimePickerState>(picker)
        .expect("time picker state")
        .mode = Md3TimePickerMode::Input;
    settle(&mut app);
    settle(&mut app);
    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("state");
    assert_eq!((state.hour, state.minute), (9, 15));
    assert_values_visible(&app, picker, ["09", "15"]);
}

#[test]
fn typing_a_new_hour_still_commits_and_stays_visible() {
    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    let picker = spawn_picker(&mut app, 9, 15, false, Md3TimePickerMode::Input, false);
    settle(&mut app);

    let hour_box = descendants(&app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3TextFieldState>(*entity)
                .is_some_and(|state| state.value == "09")
        })
        .expect("hour box");
    click_pointer(&mut app, hour_box);
    type_text(&mut app, "11");
    press_logical_key(
        &mut app,
        bevy::input::keyboard::KeyCode::Enter,
        bevy::input::keyboard::Key::Enter,
    );
    settle(&mut app);

    let state = app
        .world()
        .get::<Md3TimePickerState>(picker)
        .expect("state");
    assert_eq!(state.hour, 11, "typed hour commits into the picker state");
    assert_values_visible(&app, picker, ["11", "15"]);
}
