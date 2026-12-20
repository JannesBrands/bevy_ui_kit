//! Headless tests for `EasingCurve`, timed `TimedCurve`/`TimedColor`
//! transitions, the `AnimatedPrimitiveCompleted` completion event, the
//! coexistence of `AnimatedBoxState` + `AnimatedOpacityState` on one entity,
//! the `Tween`/`ColorTween` helpers, `AnimatedCrossFade`,
//! `AnimatedScale`/`AnimatedRotation`/`AnimatedSlide`, `AnimatedVisibility`
//! opacity/timed overrides, and the display primitives' Flutter parity
//! (`UiText` limits, `Divider` space/indent, `Placeholder` strokes, `UiImage`
//! fit/tint).

// Integration tests assert on spawned ECS state: unwraps, expects, and
// assertion failures here are test failures, not production panics.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::assert_is_empty,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::unreadable_literal,
    clippy::explicit_iter_loop,
    clippy::float_cmp
)]

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::time::TimeUpdateStrategy;
use bevy_ui_foundation::AnimatedPrimitiveCompleted;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[path = "motion_curves/animated_basics.rs"]
mod animated_basics;
#[path = "motion_curves/animated_layout.rs"]
mod animated_layout;
#[path = "motion_curves/animated_text_physical.rs"]
mod animated_text_physical;
#[path = "motion_curves/controller.rs"]
mod controller;
#[path = "motion_curves/curves.rs"]
mod curves;
#[path = "motion_curves/display_primitives.rs"]
mod display_primitives;
#[path = "motion_curves/heroes.rs"]
mod heroes;
#[path = "motion_curves/ticker_mode_gate.rs"]
mod ticker_mode_gate;

#[derive(Resource, Default)]
struct CompletionLog {
    events: Vec<Entity>,
}

/// App with the completion observer: [`common::test_app`] plus the
/// `CompletionLog` resource and a deterministic 100 ms frame step.
fn motion_test_app() -> App {
    let mut app = common::test_app();
    app.init_resource::<CompletionLog>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));
    app.add_observer(
        |event: On<AnimatedPrimitiveCompleted>, mut log: ResMut<CompletionLog>| {
            log.events.push(event.entity);
        },
    );
    app
}
