//! Animated layout tests, split from `motion_curves`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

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

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::math::Vec2;
use bevy::ui::{AlignItems, ComputedNode, Node, Overflow, UiRect, Val};
use bevy_ui_foundation::AnimatedBoxState;
use bevy_ui_foundation::motion::{
    AnimatedFractionallySizedBoxState, AnimatedPadding, AnimatedPaddingState, AnimatedPositioned,
    AnimatedPositionedState, AnimatedSize,
};
use bevy_ui_foundation::prelude::*;

use super::common::{assert_close, px};
use super::{CompletionLog, motion_test_app};

/// Reads a `Val::Percent` node field as a plain float.
fn percent(value: Val) -> f32 {
    match value {
        Val::Percent(v) => v,
        other => panic!("expected Val::Percent, got {other:?}"),
    }
}

#[test]
fn animated_size_follows_measured_child_with_curve_and_clip() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedSize::new(0.2)
            .curve(EasingCurve::Linear)
            .reverse_duration(0.2)
            .alignment(Alignment::BottomRight)
            .child(Container::new().size_px(100.0, 50.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let child = app.world().entity(entity).get::<Children>().unwrap()[0];
    app.world_mut().entity_mut(child).insert(ComputedNode {
        size: Vec2::new(100.0, 50.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });

    // The first measurement pins the size without animating.
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(100.0));
    assert_eq!(node.height, Val::Px(50.0));
    assert_eq!(node.overflow, Overflow::clip());
    // WP-7/C02: physical `End` replaces flex-relative `FlexEnd`.
    assert_eq!(node.align_items, AlignItems::End);
    assert_eq!(node.justify_content, bevy::ui::JustifyContent::End);

    // Growing animates over the forward duration: 100 ms of 200 ms.
    app.world_mut()
        .entity_mut(child)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(200.0, 100.0);
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert!(
        (px(node.width) - 150.0).abs() < 1e-3,
        "width {:?}",
        node.width
    );
    assert!(
        (px(node.height) - 75.0).abs() < 1e-3,
        "height {:?}",
        node.height
    );

    // 200 ms: the grow animation completed and emitted the event.
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert!((px(node.width) - 200.0).abs() < 1e-3);
    assert!((px(node.height) - 100.0).abs() < 1e-3);
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );

    // Shrinking retargets through the reverse duration: 100 ms of 200 ms.
    app.world_mut()
        .entity_mut(child)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(100.0, 50.0);
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert!(
        (px(node.width) - 150.0).abs() < 1e-3,
        "width {:?}",
        node.width
    );
    assert!(
        (px(node.height) - 75.0).abs() < 1e-3,
        "height {:?}",
        node.height
    );
}

#[test]
fn animated_size_measures_all_children_per_axis() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedSize::new(0.2)
            .curve(EasingCurve::Linear)
            .child(Container::new().size_px(100.0, 50.0))
            .child(Container::new().size_px(150.0, 30.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let children: Vec<Entity> = app
        .world()
        .entity(entity)
        .get::<Children>()
        .unwrap()
        .iter()
        .copied()
        .collect();
    assert_eq!(children.len(), 2);
    for (child, size) in children
        .iter()
        .zip([Vec2::new(100.0, 50.0), Vec2::new(150.0, 30.0)])
    {
        app.world_mut().entity_mut(*child).insert(ComputedNode {
            size,
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
    }

    app.update(); // first measurement pins the per-axis maximum
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(150.0));
    assert_eq!(node.height, Val::Px(50.0));

    // A disabled axis tracks instantly while the other tweens.
    let instant_entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedSize::new(0.2)
            .curve(EasingCurve::Linear)
            .animate_height(false)
            .child(Container::new().size_px(100.0, 50.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let instant_child = app
        .world()
        .entity(instant_entity)
        .get::<Children>()
        .unwrap()[0];
    app.world_mut()
        .entity_mut(instant_child)
        .insert(ComputedNode {
            size: Vec2::new(100.0, 50.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
    app.update(); // pin 100x50
    app.world_mut()
        .entity_mut(instant_child)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(200.0, 100.0);
    app.update(); // 100 ms of the 200 ms width tween; height already there
    let node = app.world().entity(instant_entity).get::<Node>().unwrap();
    assert!(
        (px(node.width) - 150.0).abs() < 1e-3,
        "width {:?}",
        node.width
    );
    assert_eq!(
        node.height,
        Val::Px(100.0),
        "disabled axis must track instantly"
    );
}

#[test]
fn animated_padding_timed_transition_writes_node_padding() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedPadding::new(0.2)
            .padding(8.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedPaddingState>()
        .unwrap()
        .set_timed_padding(UiRect::all(Val::Px(16.0)), 0.2, EasingCurve::Linear);

    app.update(); // 100 ms: halfway 8 -> 16
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_close(px(node.padding.left), 12.0, 1e-3, "padding left at 100 ms");
    assert_close(px(node.padding.top), 12.0, 1e-3, "padding top at 100 ms");

    app.update(); // complete
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.padding.left, Val::Px(16.0));
    assert_eq!(node.padding.bottom, Val::Px(16.0));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_positioned_timed_inset_writes_node_offsets() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedPositioned::new(0.2)
            .left(Val::Px(0.0))
            .top(Val::Px(0.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedPositionedState>()
        .unwrap()
        .set_timed_left(100.0, 0.2, EasingCurve::Linear);

    app.update(); // 100 ms: halfway
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_close(px(node.left), 50.0, 1e-3, "left at 100 ms");
    assert_eq!(node.top, Val::Px(0.0));

    app.update(); // complete
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(100.0));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );

    // Spring path also writes insets and clearing restores Auto.
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedPositionedState>()
        .unwrap()
        .set_target_left(None);
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Auto);
}

#[test]
fn animated_fractionally_sized_box_tweens_factors_and_completes() {
    let mut app = motion_test_app();
    let (entity, inner) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedFractionallySizedBox::new(0.2)
            .width_factor(0.5)
            .height_factor(0.25)
            .curve(EasingCurve::Linear)
            .child(Container::new().size_px(10.0, 10.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let inner = app
            .world()
            .entity(entity)
            .get::<AnimatedFractionallySizedBoxState>()
            .unwrap()
            .inner;
        (entity, inner)
    };

    // Initial factors equal the authored factors (no-op at spawn).
    let node = app.world().entity(inner).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Percent(50.0));
    assert_eq!(node.height, Val::Percent(25.0));

    app.update(); // baseline: settled, no completion yet
    assert!(app.world().resource::<CompletionLog>().events.is_empty());

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedFractionallySizedBoxState>()
        .unwrap()
        .set_target_factors(Some(1.0), Some(0.75));

    app.update(); // 100 ms of 200 ms: halfway
    let node = app.world().entity(inner).get::<Node>().unwrap();
    assert_close(percent(node.width), 75.0, 1e-3, "width factor at 100 ms");
    assert_close(percent(node.height), 50.0, 1e-3, "height factor at 100 ms");

    app.update(); // complete
    let node = app.world().entity(inner).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(75.0));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );

    // Clearing the factors restores pass-through (`100%`) on both axes.
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedFractionallySizedBoxState>()
        .unwrap()
        .set_target_factors(None, None);
    app.update();
    let node = app.world().entity(inner).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(100.0));
}

#[test]
fn animated_fractionally_sized_box_snaps_under_reduced_motion() {
    let mut app = motion_test_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;
    let (entity, inner) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedFractionallySizedBox::new(0.2)
            .width_factor(0.5)
            .curve(EasingCurve::Linear)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let inner = app
            .world()
            .entity(entity)
            .get::<AnimatedFractionallySizedBoxState>()
            .unwrap()
            .inner;
        (entity, inner)
    };
    app.update();

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedFractionallySizedBoxState>()
        .unwrap()
        .set_target_width_factor(Some(0.25));

    app.update(); // reduced motion: snaps in a single frame
    let node = app.world().entity(inner).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Percent(25.0));
    assert_eq!(node.height, Val::Percent(100.0));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_box_tweens_padding_and_margin_edges() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedBox::new(0.2)
            .size_px(40.0, 40.0)
            .padding(4.0)
            .margin(2.0)
            .curve(EasingCurve::Linear)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.update(); // baseline: authored padding/margin, no completion yet
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.padding.left, Val::Px(4.0));
    assert_eq!(node.margin.left, Val::Px(2.0));
    assert!(app.world().resource::<CompletionLog>().events.is_empty());

    {
        let mut entity_mut = app.world_mut().entity_mut(entity);
        let mut state = entity_mut.get_mut::<AnimatedBoxState>().unwrap();
        state.set_target_padding(UiRect::all(Val::Px(12.0)));
        state.set_target_margin(UiRect::all(Val::Px(6.0)));
    }

    app.update(); // 100 ms of 200 ms: halfway on every edge
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_close(px(node.padding.left), 8.0, 1e-3, "padding left at 100 ms");
    assert_close(
        px(node.padding.bottom),
        8.0,
        1e-3,
        "padding bottom at 100 ms",
    );
    assert_close(px(node.margin.left), 4.0, 1e-3, "margin left at 100 ms");
    assert_close(px(node.margin.bottom), 4.0, 1e-3, "margin bottom at 100 ms");

    app.update(); // complete: exactly one completion event
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.padding.left, Val::Px(12.0));
    assert_eq!(node.margin.left, Val::Px(6.0));
    let count = app
        .world()
        .resource::<CompletionLog>()
        .events
        .iter()
        .filter(|&&event| event == entity)
        .count();
    assert_eq!(count, 1);
}
