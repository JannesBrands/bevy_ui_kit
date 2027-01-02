//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::{hit_data, pointer};
use super::subtree;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::Commands;
use bevy::ecs::world::World;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{UiRect, Val};
use bevy_ui_material::components::containment::{
    Md3StepCancelled, Md3StepContinue, Md3StepControlButton, Md3StepControlKind, Md3StepTapped,
    Md3StepperScrollView, Md3StepperState, Md3StepperSteps,
};
use bevy_ui_material::{DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect};
use std::sync::{Arc, Mutex};

/// The app's side of a stepper, which only reports: selects the step each
/// event asks for and paints that step alone active.
pub(crate) fn follow_events(app: &mut App, stepper: Entity) {
    fn select(world: &mut World, stepper: Entity, target: usize) {
        let Some(mut state) = world.get_mut::<Md3StepperState>(stepper) else {
            return;
        };
        state.go_to(target);
        let current = state.current_step;
        if let Some(mut steps) = world.get_mut::<Md3StepperSteps>(stepper) {
            for (index, step) in steps.0.iter_mut().enumerate() {
                step.active = index == current;
            }
        }
    }
    app.world_mut()
        .entity_mut(stepper)
        .observe(|event: On<Md3StepTapped>, mut commands: Commands| {
            let (stepper, target) = (event.entity, event.index);
            commands.queue(move |world: &mut World| select(world, stepper, target));
        })
        .observe(|event: On<Md3StepContinue>, mut commands: Commands| {
            let (stepper, target) = (event.entity, event.index + 1);
            commands.queue(move |world: &mut World| select(world, stepper, target));
        })
        .observe(|event: On<Md3StepCancelled>, mut commands: Commands| {
            let (stepper, target) = (event.entity, event.index.saturating_sub(1));
            commands.queue(move |world: &mut World| select(world, stepper, target));
        });
}

/// Drives one sheet drag of `total` dp on `target`.
///
/// The drag opens with a 19 dp acceptance segment (just past the 18 dp
/// touch slop Flutter debits before the sheet starts translating); the
/// remaining `total` travels in full, so the applied travel is exactly
/// `total`.
pub(crate) fn swipe_sheet(app: &mut App, target: Entity, total: Vec2) {
    let acceptance = if total.x.abs() > total.y.abs() {
        Vec2::new(19.0 * total.x.signum(), 0.0)
    } else {
        Vec2::new(0.0, 19.0 * total.y.signum())
    };
    app.world_mut().trigger(PointerDragStart {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: acceptance,
        delta: acceptance,
    });
    app.world_mut().trigger(PointerDrag {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: total + acceptance,
        delta: total,
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: total + acceptance,
    });
    app.update();
}

/// Observes the continue/cancel control events and records their
/// indices (local copy of the `steppers.rs` helper).
pub(crate) fn observe_controls(
    app: &mut App,
    entity: Entity,
) -> (Arc<Mutex<Vec<usize>>>, Arc<Mutex<Vec<usize>>>) {
    let continued = Arc::new(Mutex::new(Vec::new()));
    let cancelled = Arc::new(Mutex::new(Vec::new()));
    let continued_sink = Arc::clone(&continued);
    let cancelled_sink = Arc::clone(&cancelled);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3StepContinue>| {
            continued_sink
                .lock()
                .expect("continue log")
                .push(event.index);
        })
        .observe(move |event: On<Md3StepCancelled>| {
            cancelled_sink.lock().expect("cancel log").push(event.index);
        });
    (continued, cancelled)
}

/// Finds the stepper's single scroll container (local copy of the
/// `steppers.rs` helper, kept module-private there).
pub(crate) fn scroll_view_of(app: &App, stepper: Entity) -> Entity {
    subtree(app, stepper)
        .into_iter()
        .find(|entity| app.world().get::<Md3StepperScrollView>(*entity).is_some())
        .expect("stepper scroll view")
}

/// Observes `Md3StepTapped` and records the reported step indices.
pub(crate) fn observe_step_tapped(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<usize>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3StepTapped>| {
            sink.lock().expect("step tap log").push(event.index);
        });
    events
}

/// Finds every default controls button of `kind` below `root`, in
/// subtree (spawn) order (local copy of the `steppers.rs` helper).
pub(crate) fn control_buttons(app: &App, root: Entity, kind: Md3StepControlKind) -> Vec<Entity> {
    subtree(app, root)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3StepControlButton>(*entity)
                .is_some_and(|button| button.kind == kind)
        })
        .collect()
}

pub(crate) const fn rect(top: f32, right: f32, bottom: f32, left: f32) -> UiRect {
    UiRect::new(Val::Px(left), Val::Px(right), Val::Px(top), Val::Px(bottom))
}

pub(crate) const fn vertical_hinge() -> DisplayFeature {
    DisplayFeature::new(
        DisplayRect::new(790.0, 0.0, 810.0, 800.0),
        DisplayFeatureType::Hinge,
        DisplayFeatureState::Unknown,
    )
}
