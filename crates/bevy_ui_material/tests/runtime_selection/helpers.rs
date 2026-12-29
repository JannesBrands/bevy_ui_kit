//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::{children_of, hit_data, pointer};
use super::descendants;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::PointerDragStart;
use bevy::picking::pointer::PointerButton;
use bevy::ui::Val;
use bevy_ui_material::ValueChange;
use bevy_ui_material::components::selection::Md3SliderChangeEnd;
use bevy_ui_material::core::a11y::Md3A11yMeta;
use std::sync::{Arc, Mutex};

pub(crate) const fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        _ => f32::NAN,
    }
}

pub(crate) fn button_trigger(app: &App, dropdown: Entity) -> Entity {
    children_of(app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<TabIndex>(*child).is_some())
        .expect("trigger tab stop")
}

/// Observes `Md3SliderChangeEnd` and records value/range-end pairs.
pub(crate) fn observe_ends(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<(f32, Option<f32>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SliderChangeEnd>| {
            sink.lock()
                .expect("slider end log")
                .push((event.value, event.range_end));
        });
    events
}

/// Drives one native drag-start gesture event on `entity`.
pub(crate) fn drag_start(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

/// Returns true when any descendant carries this a11y label.
pub(crate) fn has_label(app: &App, root: Entity, label: &str) -> bool {
    descendants(app, root).into_iter().any(|entity| {
        app.world()
            .get::<Md3A11yMeta>(entity)
            .and_then(|meta| meta.label.as_deref())
            == Some(label)
    })
}

pub(crate) fn set_focus(app: &mut App, entity: Entity) {
    if !app.world().contains_resource::<InputFocus>() {
        app.world_mut().insert_resource(InputFocus::default());
    }
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

/// Drives one native value-change payload on `slider`.
pub(crate) fn value_change(app: &mut App, slider: Entity, value: f32, is_final: bool) {
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value,
        is_final,
    });
    app.update();
}

pub(crate) fn disc_width(app: &App, disc: Entity) -> f32 {
    match app
        .world()
        .get::<bevy::ui::Node>(disc)
        .expect("disc node")
        .width
    {
        Val::Px(width) => width,
        other => panic!("expected px disc width, got {other:?}"),
    }
}

pub(crate) fn assert_disc_color_close(actual: bevy::color::Color, expected: bevy::color::Color) {
    let actual = actual.to_srgba();
    let expected = expected.to_srgba();
    assert!(
        (actual.red - expected.red).abs() < 1e-4
            && (actual.green - expected.green).abs() < 1e-4
            && (actual.blue - expected.blue).abs() < 1e-4
            && (actual.alpha - expected.alpha).abs() < 1e-4,
        "disc colour {actual:?} vs expected {expected:?}"
    );
}

pub(crate) fn disc_color(app: &App, disc: Entity) -> bevy::color::Color {
    app.world()
        .get::<bevy::ui::BackgroundColor>(disc)
        .expect("disc background")
        .0
}
