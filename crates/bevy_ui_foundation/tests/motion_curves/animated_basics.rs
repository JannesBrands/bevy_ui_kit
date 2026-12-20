//! Animated basics tests, split from `motion_curves`.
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

use bevy::color::Color;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::world::World;
use bevy::math::Vec2;
use bevy::ui::{
    AlignContent, AlignItems, ComputedNode, Display, GridPlacement, JustifyContent, JustifyItems,
    Node, Overflow, PositionType, UiTransform, Val,
};
use bevy_ui_foundation::display::UiClipBehavior;
use bevy_ui_foundation::motion::{
    AnimatedCrossFade, AnimatedCrossFadeState, AnimatedRotation, AnimatedScale, AnimatedSlide,
    AnimatedSwitcher, AnimatedSwitcherState, AnimatedTransformState, AnimatedVisibilityState,
    AnimatedVisibilityTimed, CrossFadeLayer, CrossFadeLayoutBuilder, HeroState,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{AnimatedBoxState, AnimatedOpacityState, UiOpacity};

use super::common::{
    angle_close, assert_close, children_of, computed_size, global_centre, px, spawn_root,
    test_app_with_ui,
};
use super::{CompletionLog, motion_test_app};

#[test]
fn animated_box_timed_size_completes_and_emits_event() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedBox::new(0.3)
            .size_px(56.0, 56.0)
            .bg(Color::srgb(0.2, 0.4, 0.2))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // The very first `App::update` only records the time baseline (delta 0).
    app.update();

    {
        let mut entity_mut = app.world_mut().entity_mut(entity);
        let mut state = entity_mut.get_mut::<AnimatedBoxState>().unwrap();
        state.set_timed_size(72.0, 72.0, 0.3, EasingCurve::EaseOut);
        state.set_timed_bg(Color::srgb(0.6, 0.9, 0.6), 0.3, EasingCurve::Emphasized);
    }

    // 100 ms into a 300 ms transition.
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    let width = px(node.width);
    assert!(width > 56.0 && width < 72.0, "width {width}");
    assert!(app.world().resource::<CompletionLog>().events.is_empty());

    // 300 ms: both the size and the colour transition complete.
    app.update();
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert!((px(node.width) - 72.0).abs() < 1e-3);
    assert!((px(node.height) - 72.0).abs() < 1e-3);
    let bg = app
        .world()
        .entity(entity)
        .get::<bevy::ui::BackgroundColor>()
        .unwrap()
        .0
        .to_srgba();
    assert!(bg.green > 0.9 - 1e-3);

    let log = app.world().resource::<CompletionLog>();
    assert!(
        log.events.contains(&entity),
        "completion event must fire for the timed transition"
    );
}

#[test]
fn animated_box_and_animated_opacity_states_coexist_on_one_entity() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedBox::new_spring(SpringDescription::new(1.0, 300.0, 32.0))
            .size_px(40.0, 40.0)
            .spawn_into(&mut commands, None);
        commands
            .entity(entity)
            .insert((UiOpacity(1.0), AnimatedOpacityState::default()));
        app.world_mut().flush();
        entity
    };

    // Consume the zero-delta time baseline frame.
    app.update();

    {
        let mut entity_mut = app.world_mut().entity_mut(entity);
        let mut state = entity_mut.get_mut::<AnimatedBoxState>().unwrap();
        state.set_target_size(80.0, 80.0);
    }
    {
        let mut entity_mut = app.world_mut().entity_mut(entity);
        let mut opacity = entity_mut.get_mut::<AnimatedOpacityState>().unwrap();
        opacity.set_target(0.4);
    }

    for _ in 0..3 {
        app.update();
    }

    let node = app.world().entity(entity).get::<Node>().unwrap();
    let width = px(node.width);
    assert!(
        width > 40.0 && width < 120.0,
        "box spring must run, width {width}"
    );

    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(
        opacity < 1.0 && opacity > 0.0,
        "opacity spring must run, opacity {opacity}"
    );
}

#[test]
fn animated_opacity_timed_transition_completes_and_emits_event() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedOpacity::new(1.0, 0.2).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.update();

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.25, 0.2, EasingCurve::EaseInOut);

    app.update();
    let midway = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(midway < 1.0 && midway > 0.25, "opacity {midway}");

    app.update();
    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!((opacity - 0.25).abs() < 1e-3);
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_cross_fade_switches_layers_and_emits_completion() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedCrossFade::new(true, 0.2)
            .curve(EasingCurve::EaseInOut)
            .first(UiText::new("first"))
            .second(UiText::new("second"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let (first_layer, second_layer) = {
        let state = app
            .world()
            .entity(entity)
            .get::<AnimatedCrossFadeState>()
            .expect("cross-fade state");
        assert!(state.show_first);
        assert!((state.first_value() - 1.0).abs() < 1e-6);
        assert!(state.second_value().abs() < 1e-6);
        (state.first_entity, state.second_entity)
    };
    assert!(app.world().entity(first_layer).contains::<CrossFadeLayer>());
    assert!(
        app.world()
            .entity(second_layer)
            .contains::<CrossFadeLayer>()
    );

    // Consume the zero-delta baseline frame.
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedCrossFadeState>()
        .unwrap()
        .toggle();

    // 100 ms into a 200 ms cross-fade.
    app.update();
    let first = app
        .world()
        .entity(first_layer)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    let second = app
        .world()
        .entity(second_layer)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    assert!(first < 1.0 && first > 0.0, "first opacity {first}");
    assert!(second > 0.0 && second < 1.0, "second opacity {second}");
    assert!((first + second - 1.0).abs() < 1e-3);

    // 200 ms: complete; both layers settled on the second child.
    app.update();
    let first = app
        .world()
        .entity(first_layer)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    let second = app
        .world()
        .entity(second_layer)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    assert!(first.abs() < 1e-3, "first opacity {first}");
    assert!((second - 1.0).abs() < 1e-3, "second opacity {second}");
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity),
        "cross-fade must emit the completion event"
    );
}

#[test]
fn animated_transform_builders_write_ui_transform() {
    let mut app = motion_test_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;

    let (scale_entity, rotation_entity, slide_entity) = {
        let mut commands = app.world_mut().commands();
        let scale = AnimatedScale::new_spring(1.0, SpringDescription::new(1.0, 300.0, 32.0))
            .child(Container::new().size_px(20.0, 20.0))
            .spawn_into(&mut commands, None);
        let rotation = AnimatedRotation::new_spring(0.0, SpringDescription::new(1.0, 300.0, 32.0))
            .spawn_into(&mut commands, None);
        let slide = AnimatedSlide::new_spring(Vec2::ZERO, SpringDescription::new(1.0, 300.0, 32.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (scale, rotation, slide)
    };

    // Initial transforms mirror the authored values.
    assert_eq!(
        app.world()
            .entity(scale_entity)
            .get::<UiTransform>()
            .unwrap()
            .scale,
        Vec2::ONE
    );
    assert!(
        app.world()
            .entity(rotation_entity)
            .get::<UiTransform>()
            .unwrap()
            .rotation
            .as_radians()
            .abs()
            < 1e-6
    );
    assert_eq!(
        app.world()
            .entity(slide_entity)
            .get::<UiTransform>()
            .unwrap()
            .translation,
        bevy::ui::Val2::new(Val::Percent(0.0), Val::Percent(0.0))
    );

    app.world_mut()
        .entity_mut(scale_entity)
        .get_mut::<AnimatedTransformState>()
        .unwrap()
        .set_target_scale(2.0);
    app.world_mut()
        .entity_mut(rotation_entity)
        .get_mut::<AnimatedTransformState>()
        .unwrap()
        .set_target_turns(0.5);
    app.world_mut()
        .entity_mut(slide_entity)
        .get_mut::<AnimatedTransformState>()
        .unwrap()
        .set_target_offset(Vec2::new(0.5, -0.25));

    // Reduced motion snaps every spring in a single frame.
    app.update();

    let scale = app
        .world()
        .entity(scale_entity)
        .get::<UiTransform>()
        .unwrap()
        .scale;
    assert!((scale.x - 2.0).abs() < 1e-5);
    assert!((scale.y - 2.0).abs() < 1e-5);

    let rotation = app
        .world()
        .entity(rotation_entity)
        .get::<UiTransform>()
        .unwrap()
        .rotation;
    assert!(
        angle_close(rotation.as_radians(), std::f32::consts::PI, 1e-5),
        "rotation {}",
        rotation.as_radians()
    );

    let translation = app
        .world()
        .entity(slide_entity)
        .get::<UiTransform>()
        .unwrap()
        .translation;
    assert_eq!(translation.x, Val::Percent(50.0));
    assert_eq!(translation.y, Val::Percent(-25.0));
}

#[test]
fn animated_rotation_timed_transition_completes_and_emits_event() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedRotation::new(0.0, 0.2).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // Consume the zero-delta baseline frame.
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedTransformState>()
        .unwrap()
        .set_timed_turns(0.5, 0.2, EasingCurve::Linear);

    app.update();
    let radians = app
        .world()
        .entity(entity)
        .get::<UiTransform>()
        .unwrap()
        .rotation
        .as_radians();
    assert!(
        radians > 0.0 && radians < std::f32::consts::PI,
        "radians {radians}"
    );

    app.update();
    let radians = app
        .world()
        .entity(entity)
        .get::<UiTransform>()
        .unwrap()
        .rotation
        .as_radians();
    assert!(
        angle_close(radians, std::f32::consts::PI, 1e-4),
        "radians {radians}"
    );
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_visibility_respects_style_opacity_and_timed_override() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedVisibility::new(true, 0.2)
            .opacity(0.5)
            .child(UiText::new("fade"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(
        (opacity - 0.5).abs() < 1e-4,
        "style opacity must be preserved, got {opacity}"
    );

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedVisibilityState>()
        .unwrap()
        .set_visible(false);
    {
        let mut entity_mut = app.world_mut().entity_mut(entity);
        entity_mut.insert(AnimatedVisibilityTimed::default());
        entity_mut
            .get_mut::<AnimatedVisibilityTimed>()
            .unwrap()
            .set_visible(false, 1.0, 0.2, EasingCurve::Linear);
    }

    // 100 ms of the 200 ms fade: progress 0.5 -> opacity 0.25.
    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!((opacity - 0.25).abs() < 1e-3, "opacity {opacity}");
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.display, Display::Flex);

    // 200 ms: fully hidden and collapsed.
    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(opacity.abs() < 1e-4, "opacity {opacity}");
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.display, Display::None);
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_visibility_timed_uses_reverse_duration_and_switch_out_curve() {
    let mut timed = AnimatedVisibilityTimed::default()
        .reverse_duration(0.1)
        .switch_out_curve(EasingCurve::EaseOut);

    timed.set_visible(false, 1.0, 0.2, EasingCurve::Linear);
    let curve = timed.curve.as_ref().unwrap();
    assert!((curve.duration_secs - 0.1).abs() < 1e-6);
    assert_eq!(curve.curve, EasingCurve::EaseOut);

    timed.set_visible(true, 0.0, 0.2, EasingCurve::Linear);
    let curve = timed.curve.as_ref().unwrap();
    assert!((curve.duration_secs - 0.2).abs() < 1e-6);
    assert_eq!(curve.curve, EasingCurve::Linear);
}

#[test]
fn animated_cross_fade_maps_alignment_and_clip_behavior() {
    let mut app = motion_test_app();
    let (default, configured) = {
        let mut commands = app.world_mut().commands();
        let default = AnimatedCrossFade::new(true, 0.2).spawn_into(&mut commands, None);
        let configured = AnimatedCrossFade::new(true, 0.2)
            .alignment(Alignment::BottomRight)
            .clip_behavior(UiClipBehavior::None)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (default, configured)
    };

    let node = app.world().entity(default).get::<Node>().unwrap();
    assert_eq!(node.justify_items, JustifyItems::Center);
    // WP-7/C02: physical `Start` replaces flex-relative `FlexStart`.
    assert_eq!(node.align_items, AlignItems::Start);
    assert_eq!(node.overflow, Overflow::clip());

    let node = app.world().entity(configured).get::<Node>().unwrap();
    assert_eq!(node.justify_items, JustifyItems::End);
    assert_eq!(node.align_items, AlignItems::End);
    assert_eq!(node.overflow, Overflow::DEFAULT);
}

#[test]
fn visibility_builder_timed_config_fades_on_set_visible() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedVisibility::new(true, 0.2)
            .curve(EasingCurve::Linear)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline; tracked state syncs, no fade
    assert!(
        app.world().resource::<CompletionLog>().events.is_empty(),
        "no spurious completion at spawn"
    );

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedVisibilityState>()
        .unwrap()
        .set_visible(false);

    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(opacity < 1.0 && opacity > 0.0, "fading opacity {opacity}");

    app.update();
    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(opacity.abs() < 1e-3, "opacity {opacity}");
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.display, Display::None);
    let count = app
        .world()
        .resource::<CompletionLog>()
        .events
        .iter()
        .filter(|&&event| event == entity)
        .count();
    assert_eq!(count, 1, "visibility timed fade must fire once");
}

#[test]
fn animated_switcher_fades_incoming_and_removes_outgoing() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedSwitcher::new(0.2)
            .switch_in_curve(EasingCurve::Linear)
            .switch_out_curve(EasingCurve::Linear)
            .child(UiText::new("one"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline

    // Switch (cloning the state keeps Commands usable outside a system).
    let mut state = app
        .world()
        .entity(entity)
        .get::<AnimatedSwitcherState>()
        .unwrap()
        .clone();
    let (outgoing_layer, incoming_layer) = {
        let commands = &mut app.world_mut().commands();
        let layer = state.switch_to(commands, UiText::new("two"));
        app.world_mut().flush();
        let outgoing = state.outgoing[0].entity;
        (outgoing, layer)
    };
    app.world_mut().entity_mut(entity).insert(state);

    app.update(); // 100 ms: both layers half faded
    let outgoing_opacity = app
        .world()
        .entity(outgoing_layer)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    let incoming_opacity = app
        .world()
        .entity(incoming_layer)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    assert!(
        (outgoing_opacity - 0.5).abs() < 1e-3,
        "outgoing {outgoing_opacity}"
    );
    assert!(
        (incoming_opacity - 0.5).abs() < 1e-3,
        "incoming {incoming_opacity}"
    );

    app.update(); // 200 ms: incoming settled, outgoing despawned
    let incoming_opacity = app
        .world()
        .entity(incoming_layer)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    assert!((incoming_opacity - 1.0).abs() < 1e-3);
    let host_children = app.world().entity(entity).get::<Children>().unwrap();
    assert!(
        !host_children.contains(&outgoing_layer),
        "outgoing layer must be despawned after its fade"
    );
    assert!(host_children.contains(&incoming_layer));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity),
        "switch-in completion must fire"
    );
}

#[test]
fn hero_flight_interpolates_rect_with_fast_out_slow_in() {
    let mut hero = HeroState::new("avatar");
    assert_eq!(hero.tag.as_str(), Some("avatar"));
    hero.start_fast_out_slow_in(
        Vec2::ZERO,
        Vec2::new(10.0, 10.0),
        Vec2::new(100.0, 50.0),
        Vec2::new(20.0, 40.0),
        1.0,
    );
    let _ = hero.flight.step(0.5, false);
    // fastOutSlowIn(0.5) = 0.7756
    assert!(
        (hero.origin().x - 77.56).abs() < 0.1,
        "origin {:?}",
        hero.origin()
    );
    assert!(
        (hero.size().x - 17.756).abs() < 0.1,
        "size {:?}",
        hero.size()
    );

    let _ = hero.flight.step(0.5, false);
    assert!(hero.flight.is_complete());
    let (origin, size) = hero.rect();
    assert!((origin - Vec2::new(100.0, 50.0)).length() < 1e-4);
    assert!((size - Vec2::new(20.0, 40.0)).length() < 1e-4);
}

#[test]
fn cross_fade_size_curve_tweens_container_size() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedCrossFade::new(true, 0.2)
            .curve(EasingCurve::Linear)
            .size_curve(EasingCurve::Linear)
            .first(Container::new().size_px(100.0, 50.0))
            .second(Container::new().size_px(200.0, 100.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (first_layer, second_layer) = {
        let state = app
            .world()
            .entity(entity)
            .get::<AnimatedCrossFadeState>()
            .unwrap();
        (state.first_entity, state.second_entity)
    };
    for (layer, size) in [
        (first_layer, Vec2::new(100.0, 50.0)),
        (second_layer, Vec2::new(200.0, 100.0)),
    ] {
        app.world_mut().entity_mut(layer).insert(ComputedNode {
            size,
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
    }

    app.update(); // pin container size to the shown (first) child
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(100.0));
    assert_eq!(node.height, Val::Px(50.0));

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedCrossFadeState>()
        .unwrap()
        .set_show_first(false);

    app.update(); // 100 ms into the 200 ms size tween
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

    app.update(); // complete
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert!((px(node.width) - 200.0).abs() < 1e-3);
    assert!((px(node.height) - 100.0).abs() < 1e-3);
}

#[test]
fn animated_cross_fade_records_stack_layout_builder() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedCrossFade::new(true, 0.2)
            .layout_builder(CrossFadeLayoutBuilder::Stack)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let state = app
        .world()
        .entity(entity)
        .get::<AnimatedCrossFadeState>()
        .expect("cross-fade state");
    assert_eq!(state.layout_builder, CrossFadeLayoutBuilder::Stack);
}

fn spawn_switcher(world: &mut World, switcher: AnimatedSwitcher) -> bevy::ecs::entity::Entity {
    let mut commands = world.commands();
    let entity = switcher.spawn_into(&mut commands, None);
    world.flush();
    entity
}

#[test]
fn switcher_interrupted_fade_in_retraces_the_same_curve() {
    // WP-3: switchIn = Decelerate (1-(1-t)^2), forward 1 s, reverse 2 s.
    // Interrupt at linear progress 0.5: rendered opacity is
    // Decelerate(0.5) = 0.75, so the outgoing leg takes
    // reverse × current_value = 2 × 0.75 = 1.5 s and retraces the
    // in-curve: halfway back (linear progress 0.25) the opacity is
    // Decelerate(0.25) = 0.4375.
    let mut world = World::new();
    let entity = spawn_switcher(
        &mut world,
        AnimatedSwitcher::new(1.0)
            .switch_in_curve(EasingCurve::Decelerate)
            .reverse_duration(2.0)
            .child(UiText::new("a")),
    );
    // Take the state out so `Commands` and the state can be held at
    // the same time (switch_to needs both), then put it back.
    let mut state = world
        .entity_mut(entity)
        .take::<AnimatedSwitcherState>()
        .expect("switcher state");
    // Simulate a fade-in interrupted halfway.
    state.current_fade =
        bevy_ui_foundation::motion::TimedCurve::new(0.0, 1.0, 1.0, EasingCurve::Decelerate);
    let _ = state.current_fade.step(0.5, false);
    assert!((state.current_fade.value() - 0.75).abs() < 1e-6);
    let mut commands = world.commands();
    let _layer = state.switch_to(&mut commands, UiText::new("b"));
    commands.entity(entity).insert(state);
    world.flush();
    let state = world
        .get::<AnimatedSwitcherState>(entity)
        .expect("switcher state");
    assert_eq!(state.outgoing.len(), 1);
    let outgoing = &state.outgoing[0];
    assert_eq!(outgoing.retrace_curve, Some(EasingCurve::Decelerate));
    assert!((outgoing.fade.duration_secs - 1.5).abs() < 1e-6);
    assert!((outgoing.opacity() - 0.75).abs() < 1e-6);

    // Halfway through the retrace leg the same curve reads 0.4375 —
    // a switch-out-curve fade would read 0.75 × (1 - Linear(0.5)) =
    // 0.375 instead.
    let mut outgoing = state.outgoing[0].clone();
    let _ = outgoing.fade.step(0.75, false);
    assert!(
        (outgoing.opacity() - 0.4375).abs() < 1e-6,
        "retraced opacity {}",
        outgoing.opacity()
    );
}

#[test]
fn switcher_settled_child_fades_out_over_proportional_reverse() {
    let mut world = World::new();
    let entity = spawn_switcher(
        &mut world,
        AnimatedSwitcher::new(1.0)
            .reverse_duration(2.0)
            .child(UiText::new("a")),
    );
    let mut state = world
        .entity_mut(entity)
        .take::<AnimatedSwitcherState>()
        .expect("switcher state");
    let mut commands = world.commands();
    let _ = state.switch_to(&mut commands, UiText::new("b"));
    commands.entity(entity).insert(state);
    world.flush();
    let state = world
        .get::<AnimatedSwitcherState>(entity)
        .expect("switcher state");
    let outgoing = &state.outgoing[0];
    assert_eq!(outgoing.retrace_curve, None);
    // Settled at opacity 1: full reverse duration, switch-out curve.
    assert!((outgoing.fade.duration_secs - 2.0).abs() < 1e-6);
    assert!((outgoing.opacity() - 1.0).abs() < 1e-6);
}

#[test]
fn switcher_same_key_switch_is_a_no_op() {
    let mut world = World::new();
    let entity = spawn_switcher(
        &mut world,
        AnimatedSwitcher::new(0.5)
            .key("first")
            .child(UiText::new("a")),
    );
    let mut state = world
        .entity_mut(entity)
        .take::<AnimatedSwitcherState>()
        .expect("switcher state");
    let mut commands = world.commands();

    assert_eq!(state.current_key(), Some("first"));
    let current = state.current_entity;
    let result = state.switch_to_keyed(&mut commands, "first", UiText::new("b"));
    assert_eq!(result, None, "same key must not spawn a new layer");
    assert_eq!(state.current_entity, current);
    assert!(state.outgoing.is_empty());

    let layer = state
        .switch_to_keyed(&mut commands, "second", UiText::new("b"))
        .expect("new key switches");
    assert_eq!(state.current_entity, Some(layer));
    assert_eq!(state.current_key(), Some("second"));
    assert_eq!(state.outgoing.len(), 1);

    // An unkeyed switch clears the identity again.
    let _ = state.switch_to(&mut commands, UiText::new("c"));
    assert_eq!(state.current_key(), None);

    commands.entity(entity).insert(state);
    world.flush();
}

#[test]
fn animated_switcher_layers_share_a_centered_grid_cell() {
    // ANIM-05: Flutter's default layout builder is a centered `Stack`
    // (`animated_switcher.dart:228-239`); the host is the shared-cell
    // grid container and each layer an in-flow grid item in cell
    // (1, 1) — not an absolute node at (0, 0) (which contributed no
    // size and no centering).
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedSwitcher::new(0.2)
            .child(Container::new().size_px(40.0, 20.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let host = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(host.display, Display::Grid);
    assert_eq!(host.align_items, AlignItems::Center);
    assert_eq!(host.justify_items, JustifyItems::Center);
    assert_eq!(host.justify_content, JustifyContent::Center);
    assert_eq!(host.align_content, AlignContent::Center);

    let layer_entity = app
        .world()
        .entity(entity)
        .get::<AnimatedSwitcherState>()
        .unwrap()
        .current_entity
        .expect("initial layer");
    assert!(
        children_of(&app, entity).contains(&layer_entity),
        "layer is an in-flow host child"
    );
    let layer = app.world().entity(layer_entity).get::<Node>().unwrap();
    assert_eq!(
        layer.position_type,
        PositionType::Relative,
        "layer is in flow, not absolute"
    );
    assert_eq!(layer.grid_row, GridPlacement::start(1));
    assert_eq!(layer.grid_column, GridPlacement::start(1));
    assert_eq!(layer.left, Val::Auto, "no absolute 0,0 inset");
    assert_eq!(layer.top, Val::Auto, "no absolute 0,0 inset");
}

#[test]
fn animated_switcher_sizes_to_largest_layer_and_centers_the_rest() {
    // Real Taffy layout (ANIM-05): in an auto-sized parent the host
    // sizes to the largest layer — first to the only child (40x20),
    // then, with both layers present mid-switch, to the larger one
    // (80x60) — and the smaller layer is centered on the larger, like
    // Flutter's `Stack` (`animated_switcher.dart:228-239`). The
    // zero-dt clock keeps both layers alive for the assertions.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(AnimatedSwitcher::new(1.0).child(Container::new().size_px(40.0, 20.0))),
    );
    let switcher = children_of(&app, root)[0];
    let small_layer = app
        .world()
        .entity(switcher)
        .get::<AnimatedSwitcherState>()
        .unwrap()
        .current_entity
        .expect("initial layer");

    app.update();
    app.update();
    app.update();
    let size = computed_size(&app, switcher);
    assert_close(size.x, 40.0, 1.0, "switcher width follows its only child");
    assert_close(size.y, 20.0, 1.0, "switcher height follows its only child");

    // Switch to a larger child (state take-out pattern, as above).
    let mut state = app
        .world_mut()
        .entity_mut(switcher)
        .take::<AnimatedSwitcherState>()
        .expect("switcher state");
    let big_layer = {
        let mut commands = app.world_mut().commands();
        let layer = state.switch_to(&mut commands, Container::new().size_px(80.0, 60.0));
        commands.entity(switcher).insert(state);
        layer
    };
    app.world_mut().flush();

    app.update();
    app.update();
    app.update();
    let size = computed_size(&app, switcher);
    assert_close(
        size.x,
        80.0,
        1.0,
        "switcher width grows to the largest layer",
    );
    assert_close(
        size.y,
        60.0,
        1.0,
        "switcher height grows to the largest layer",
    );
    let host_centre = global_centre(&app, switcher);
    let small_centre = global_centre(&app, small_layer);
    assert_close(
        small_centre.x,
        host_centre.x,
        1.0,
        "smaller layer centred horizontally in the host",
    );
    assert_close(
        small_centre.y,
        host_centre.y,
        1.0,
        "smaller layer centred vertically in the host",
    );
    let big_centre = global_centre(&app, big_layer);
    assert_close(
        big_centre.x,
        host_centre.x,
        1.0,
        "larger layer centred horizontally in the host",
    );
    assert_close(
        big_centre.y,
        host_centre.y,
        1.0,
        "larger layer centred vertically in the host",
    );
}
