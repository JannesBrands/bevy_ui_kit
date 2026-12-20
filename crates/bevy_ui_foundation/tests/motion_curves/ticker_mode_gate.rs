//! `TickerModeNode` gate tests (WP-26-4/C-L16).
//!
//! Flutter references: `widgets/ticker_provider.dart` (`TickerMode`,
//! `TickerModeData.enabled` as the logical AND over all ancestors),
//! `widgets/indexed_stack.dart:464-468` (the `Visibility`
//! `TickerMode(enabled: visible)` wrap), and
//! `scheduler/ticker.dart` (muted tickers).
//!
//! The gate semantics pinned here are Flutter's muted reading
//! (WP-27-3/C-L16, ANIM-15): while any `TickerModeNode(enabled:
//! false)` sits on the animated entity or an ancestor, elapsed
//! time keeps accruing into the animated state but no property is
//! written and no completion/status event fires; re-enabling
//! jumps to the wall-clock position (or lands the run outright if
//! the mute outlasted it). This replaces the WP-26-4 pause reading
//! from exactly the frozen elapsed time (no jump).

use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::math::Vec2;
use bevy::text::{FontSize, FontWeight, TextFont};
use bevy::time::{Time, Virtual};
use bevy::ui::{ComputedNode, Node, UiGlobalTransform, Val};
use bevy_ui_foundation::input::OverlayHost;
use bevy_ui_foundation::input::{DismissiblePhase, DismissibleState};
use bevy_ui_foundation::motion::{
    AnimatedDefaultTextStyleState, AnimatedOpacityState, AnimatedPhysicalModelState,
    AnimationControllerState, AnimationStatus, AnimationStatusChanged, AnimationValue, EasingCurve,
    FadeTransition, Hero, HeroRegistry, PhysicalModelStyle, register_animation_value_system,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{TickerMode, TickerModeNode, step_dismissibles_system};

use super::common::{self, children_of};
use super::{CompletionLog, motion_test_app};

#[derive(Resource, Default)]
struct StatusLog {
    events: Vec<(Entity, AnimationStatus, AnimationStatus)>,
}

/// Precise-clock app (like the controller suite): `common::tick`
/// steps exactly, past Bevy's default 250 ms virtual clamp.
fn gate_app() -> App {
    let mut app = common::test_app();
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    common::tick(&mut app, 0.0);
    app
}

fn set_ticker(app: &mut App, entity: Entity, enabled: bool) {
    app.world_mut()
        .entity_mut(entity)
        .insert(TickerModeNode { enabled });
}

fn clear_ticker(app: &mut App, entity: Entity) {
    app.world_mut()
        .entity_mut(entity)
        .remove::<TickerModeNode>();
}

fn opacity_of(app: &App, entity: Entity) -> f32 {
    app.world().entity(entity).get::<UiOpacity>().unwrap().0
}

fn close(app: &App, entity: Entity, expected: f32, what: &str) {
    let actual = opacity_of(app, entity);
    assert!(
        (actual - expected).abs() < 1e-4,
        "{what}: expected {expected}, got {actual}"
    );
}

#[test]
fn gated_opacity_accrues_while_muted_and_jumps_on_resume() {
    let mut app = gate_app();
    let (gate, entity) = {
        let mut commands = app.world_mut().commands();
        let gate = commands.spawn(Node::default()).id();
        let entity = AnimatedOpacity::new(1.0, 1.0).spawn_into(&mut commands, Some(gate));
        app.world_mut().flush();
        (gate, entity)
    };
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.0, 1.0, EasingCurve::Linear);

    common::tick(&mut app, 0.25);
    close(&app, entity, 0.75, "quarter-way before gating");

    // Ten seconds pass under the disabled gate: the linear 1 s fade
    // must not be written and must not report completion while
    // muted, even though its clock has long run out (Flutter:
    // "time still elapses but callbacks are not invoked").
    set_ticker(&mut app, gate, false);
    common::tick(&mut app, 10.0);
    close(&app, entity, 0.75, "no write under the disabled gate");
    let state = app
        .world()
        .entity(entity)
        .get::<AnimatedOpacityState>()
        .unwrap();
    assert!(
        state.timed.as_ref().is_some_and(|timed| !timed.completed),
        "the mute itself must not pin completion"
    );

    // Resume jumps straight to completion (the 10 s mute outlasted
    // the 1 s fade): the first enabled frame writes the end value
    // and only then pins/reports completion.
    clear_ticker(&mut app, gate);
    common::tick(&mut app, 0.0);
    close(&app, entity, 0.0, "resume jumps to the wall-clock end");
    let state = app
        .world()
        .entity(entity)
        .get::<AnimatedOpacityState>()
        .unwrap();
    assert!(
        state.timed.as_ref().is_some_and(|timed| timed.completed),
        "completion pins on the resume frame"
    );
}

#[test]
fn gated_opacity_partial_accrual_jumps_partway_on_resume() {
    // Flutter reference: a 1 s linear fade muted at 0.25 s elapsed
    // for 0.5 s stands at 0.75 s elapsed when unmuted — the resume
    // frame writes the 0.75 s value, not the frozen 0.25 s one.
    let mut app = gate_app();
    let (gate, entity) = {
        let mut commands = app.world_mut().commands();
        let gate = commands.spawn(Node::default()).id();
        let entity = AnimatedOpacity::new(1.0, 1.0).spawn_into(&mut commands, Some(gate));
        app.world_mut().flush();
        (gate, entity)
    };
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.0, 1.0, EasingCurve::Linear);

    common::tick(&mut app, 0.25);
    close(&app, entity, 0.75, "quarter-way before gating");

    set_ticker(&mut app, gate, false);
    common::tick(&mut app, 0.5);
    close(&app, entity, 0.75, "still unwritten while muted");

    clear_ticker(&mut app, gate);
    common::tick(&mut app, 0.0);
    close(&app, entity, 0.25, "resume jumps to the 0.75 s position");
    common::tick(&mut app, 0.25);
    close(&app, entity, 0.0, "and completes after the last quarter");
}

#[test]
fn visibility_hidden_maintain_state_subtree_is_gated_by_its_stamp() {
    // The real writer path: `Visibility` without `maintain_animation`
    // stamps `TickerModeNode(enabled: visible)` on its root
    // (`indexed_stack.dart:464-468`), and the motion steps must obey it.
    let mut app = gate_app();
    let (root, entity) = {
        let mut commands = app.world_mut().commands();
        let root = Visibility::new(false)
            .maintain_state(true)
            .child(AnimatedOpacity::new(1.0, 1.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let wrapper = children_of(&app, root)[0];
        let entity = children_of(&app, wrapper)[0];
        (root, entity)
    };
    assert_eq!(
        app.world().entity(root).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false }),
        "hidden state-only subtree carries the disabled stamp"
    );

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.0, 1.0, EasingCurve::Linear);
    common::tick(&mut app, 2.0);
    close(&app, entity, 1.0, "hidden subtree never written");

    // The 2 s mute outlasted the 1 s fade: re-enabling writes the
    // wall-clock end value on the first frame (muted accrual),
    // not a freshly started half-way value.
    set_ticker(&mut app, root, true);
    common::tick(&mut app, 0.5);
    close(&app, entity, 0.0, "re-enabled subtree jumps to completion");
}

#[test]
fn gated_controller_accrues_muted_elapsed_and_defers_completion() {
    let mut app = gate_app();
    app.init_resource::<StatusLog>().add_observer(
        |event: On<AnimationStatusChanged>, mut log: ResMut<StatusLog>| {
            log.events
                .push((event.entity, event.previous_status, event.status));
        },
    );
    let (gate, controller) = {
        let mut commands = app.world_mut().commands();
        let gate = commands.spawn(Node::default()).id();
        let controller = commands
            .spawn((ChildOf(gate), AnimationControllerState::new(1.0)))
            .id();
        app.world_mut().flush();
        (gate, controller)
    };
    app.world_mut()
        .entity_mut(controller)
        .get_mut::<AnimationControllerState>()
        .unwrap()
        .forward();

    common::tick(&mut app, 0.25);
    let state = app
        .world()
        .entity(controller)
        .get::<AnimationControllerState>()
        .unwrap()
        .clone();
    assert!((state.value() - 0.25).abs() < 1e-4, "{}", state.value());

    // Disabled gate: two seconds pass. The gate drives the
    // controller through its own muted accrual (WP-27-3/ANIM-15):
    // the reported value/elapsed stay at the pre-gate frame and no
    // completion is reported, but the 2 s is buffered and applies
    // in one step on resume.
    set_ticker(&mut app, gate, false);
    common::tick(&mut app, 2.0);
    let state = app
        .world()
        .entity(controller)
        .get::<AnimationControllerState>()
        .unwrap()
        .clone();
    assert!(
        (state.value() - 0.25).abs() < 1e-4,
        "gated controller value unwritten: {}",
        state.value()
    );
    assert_eq!(
        state.last_elapsed_secs(),
        Some(0.25),
        "reported elapsed stays at the pre-gate frame while muted"
    );
    assert_eq!(state.status(), AnimationStatus::Forward);
    assert!(
        !app.world().resource::<StatusLog>().events.contains(&(
            controller,
            AnimationStatus::Forward,
            AnimationStatus::Completed
        )),
        "no completion while gated"
    );

    // Resume: the accrued 2 s + this frame's 0.25 s overshoot the
    // 1 s run (strict `t > duration` completion), so the
    // controller jumps straight to the completed end value and
    // flushes its queued status transition on this frame.
    clear_ticker(&mut app, gate);
    common::tick(&mut app, 0.25);
    let state = app
        .world()
        .entity(controller)
        .get::<AnimationControllerState>()
        .unwrap()
        .clone();
    assert!(
        (state.value() - 1.0).abs() < 1e-4,
        "resume jumps to the wall-clock end: {}",
        state.value()
    );
    assert_eq!(state.status(), AnimationStatus::Completed);
    assert!(
        app.world().resource::<StatusLog>().events.contains(&(
            controller,
            AnimationStatus::Forward,
            AnimationStatus::Completed
        )),
        "completion reported after resume"
    );
}

#[test]
fn nested_enabled_true_does_not_reenable_inside_disabled_ancestor() {
    // Flutter's `TickerModeData.enabled` is the logical AND over all
    // ancestors (`ticker_provider.dart`): a nested `enabled: true`
    // (e.g. a hero restore stamp) never re-enables ticking inside a
    // disabled ancestor.
    let mut app = gate_app();
    let (outer, entity) = {
        let mut commands = app.world_mut().commands();
        let outer = commands
            .spawn((Node::default(), TickerModeNode { enabled: false }))
            .id();
        let mid = commands
            .spawn((
                Node::default(),
                ChildOf(outer),
                TickerModeNode { enabled: true },
            ))
            .id();
        let entity = AnimatedOpacity::new(1.0, 1.0).spawn_into(&mut commands, Some(mid));
        app.world_mut().flush();
        (outer, entity)
    };
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.0, 1.0, EasingCurve::Linear);

    common::tick(&mut app, 2.0);
    close(&app, entity, 1.0, "outer false wins over nested true");

    // The 2 s mute outlasted the 1 s fade: lifting the outer false
    // completes the fade on the first enabled frame.
    clear_ticker(&mut app, outer);
    common::tick(&mut app, 0.5);
    close(&app, entity, 0.0, "completes once the outer false is gone");
}

#[test]
fn self_marked_entity_is_gated() {
    // The hero self-hidden shape: the stamp sits on the animated
    // entity itself, with no ancestor mark at all.
    let mut app = gate_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedOpacity::new(1.0, 1.0).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(entity)
        .insert(TickerModeNode { enabled: false });
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.0, 1.0, EasingCurve::Linear);

    common::tick(&mut app, 2.0);
    close(
        &app,
        entity,
        1.0,
        "self-stamped entity unwritten while muted",
    );
    clear_ticker(&mut app, entity);
    common::tick(&mut app, 0.5);
    close(&app, entity, 0.0, "self-stamp removal jumps to completion");
}

#[test]
fn gated_physical_model_accrues_and_completes_on_resume() {
    let mut app = motion_test_app();
    let (gate, entity) = {
        let mut commands = app.world_mut().commands();
        let gate = commands.spawn(Node::default()).id();
        let entity = AnimatedPhysicalModel::new(
            PhysicalModelStyle::new(2.0, Color::WHITE, Color::BLACK, 8.0),
            0.2,
        )
        .curve(EasingCurve::Linear)
        .child(Container::new().size_px(40.0, 40.0))
        .spawn_into(&mut commands, Some(gate));
        app.world_mut().flush();
        (gate, entity)
    };
    app.update(); // baseline frame
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedPhysicalModelState>()
        .unwrap()
        .set_target(PhysicalModelStyle::new(
            6.0,
            Color::BLACK,
            Color::WHITE,
            16.0,
        ));

    app.update(); // 100 ms frames over a 200 ms run: halfway
    let radius = |app: &App| {
        app.world()
            .entity(entity)
            .get::<Node>()
            .unwrap()
            .border_radius
            .top_left
    };
    assert_eq!(radius(&app), Val::Px(12.0).into());

    set_ticker(&mut app, gate, false);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        radius(&app),
        Val::Px(12.0).into(),
        "physical model unwritten while muted"
    );
    assert!(
        app.world().resource::<CompletionLog>().events.is_empty(),
        "no completion while gated"
    );

    clear_ticker(&mut app, gate);
    app.update();
    assert_eq!(radius(&app), Val::Px(16.0).into(), "resumed and completed");
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn gated_default_text_style_accrues_descendant_font() {
    let mut app = motion_test_app();
    let (gate, entity, text) = {
        let mut commands = app.world_mut().commands();
        let gate = commands.spawn(Node::default()).id();
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL),
            1.0,
        )
        .curve(EasingCurve::Linear)
        .child(UiText::new("hello").size(10.0))
        .spawn_into(&mut commands, Some(gate));
        app.world_mut().flush();
        let text = children_of(&app, entity)[0];
        (gate, entity, text)
    };
    let font_px = |app: &App| match app
        .world()
        .entity(text)
        .get::<TextFont>()
        .unwrap()
        .font_size
    {
        FontSize::Px(px) => px,
        other => panic!("expected FontSize::Px, got {other:?}"),
    };

    app.update(); // baseline applies the 20 px style
    assert!((font_px(&app) - 20.0).abs() < 1e-3);
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedDefaultTextStyleState>()
        .unwrap()
        .set_target_style(AnimatedTextStyle::new(30.0, Color::BLACK, FontWeight::BOLD));

    app.update(); // 100 ms of 1 s: 21 px
    assert!((font_px(&app) - 21.0).abs() < 1e-3);

    set_ticker(&mut app, gate, false);
    for _ in 0..5 {
        app.update();
    }
    assert!(
        (font_px(&app) - 21.0).abs() < 1e-3,
        "descendant font unwritten while muted at {}",
        font_px(&app)
    );
    assert!(
        app.world().resource::<CompletionLog>().events.is_empty(),
        "no completion while gated"
    );

    clear_ticker(&mut app, gate);
    for _ in 0..9 {
        app.update();
    }
    assert!((font_px(&app) - 30.0).abs() < 1e-3, "resumed to target");
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn gated_transition_binding_holds_while_handle_moves_on() {
    let mut app = gate_app();
    let _ = register_animation_value_system::<f32>(&mut app);
    let (gate, node) = {
        let mut commands = app.world_mut().commands();
        let controller = commands.spawn(AnimationControllerState::new(1.0)).id();
        let handle = commands
            .spawn(AnimationValue::new(0.0, 1.0, controller))
            .id();
        let gate = commands.spawn(Node::default()).id();
        let node = commands
            .spawn((
                FadeTransition::new(handle),
                UiOpacity(1.0),
                Node::default(),
                ChildOf(gate),
            ))
            .id();
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(controller)
            .get_mut::<AnimationControllerState>()
            .unwrap()
            .forward();
        (gate, node)
    };

    // `common::tick` is one frame; the host-registered handle
    // stepper is unordered against the plugin chain, so a second
    // (zero-delta) settle frame lets the propagation land — the same
    // two-frame shape as the transitions suite in `transitions.rs`.
    common::tick(&mut app, 0.25);
    app.update();
    close(&app, node, 0.25, "binding follows the handle while enabled");

    // The controller/handle are outside the gate and keep moving;
    // the gated binding node must not be written.
    set_ticker(&mut app, gate, false);
    common::tick(&mut app, 0.5);
    app.update();
    close(&app, node, 0.25, "gated binding unwritten");

    clear_ticker(&mut app, gate);
    common::tick(&mut app, 0.0);
    app.update();
    close(
        &app,
        node,
        0.75,
        "binding catches up to the handle on resume",
    );
}

fn set_hero_rect(app: &mut App, entity: Entity, center: Vec2, size: Vec2) {
    let mut entity_mut = app.world_mut().entity_mut(entity);
    entity_mut.insert((
        ComputedNode {
            size,
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(center.x, center.y),
    ));
}

#[test]
fn gated_hero_flight_accrues_mid_flight_and_lands_on_resume() {
    let mut app = motion_test_app();
    let (host, source, dest) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        commands.entity(host).insert(HeroRegistry::new());
        let source = Hero::new("avatar")
            .child(Container::new().size_px(40.0, 40.0))
            .spawn_into(&mut commands, None);
        let dest = Hero::new("avatar")
            .flight_shuttle_builder(|| Container::new().size_px(80.0, 80.0).into_any())
            .child(Container::new().size_px(80.0, 80.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (host, source, dest)
    };
    set_hero_rect(
        &mut app,
        source,
        Vec2::new(20.0, 20.0),
        Vec2::new(40.0, 40.0),
    );
    set_hero_rect(
        &mut app,
        dest,
        Vec2::new(220.0, 160.0),
        Vec2::new(80.0, 80.0),
    );
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.register("avatar", source));
        assert!(registry.register("avatar", dest));
        assert!(registry.start_flight("avatar", 0.3, EasingCurve::Linear, None));
    }
    app.update(); // flight spawns its shuttle and steps the first frame
    let shuttle = app
        .world()
        .entity(host)
        .get::<HeroRegistry>()
        .unwrap()
        .flight_entity("avatar")
        .expect("flight spawns its shuttle");
    let frozen_left = app.world().entity(shuttle).get::<Node>().unwrap().left;

    // Ten 100 ms frames under a disabled gate on the shuttle (the
    // occluded-overlay shape): a 300 ms flight must not land.
    set_ticker(&mut app, shuttle, false);
    for _ in 0..10 {
        app.update();
    }
    assert!(
        app.world().get_entity(shuttle).is_ok(),
        "gated shuttle still exists"
    );
    assert_eq!(
        app.world().entity(shuttle).get::<Node>().unwrap().left,
        frozen_left,
        "gated shuttle did not move"
    );
    assert!(
        app.world()
            .entity(host)
            .get::<HeroRegistry>()
            .unwrap()
            .flight_entity("avatar")
            .is_some(),
        "flight still registered while gated"
    );

    clear_ticker(&mut app, shuttle);
    for _ in 0..8 {
        app.update();
        if app.world().get_entity(shuttle).is_err() {
            break;
        }
    }
    assert!(
        app.world().get_entity(shuttle).is_err(),
        "flight lands after re-enable"
    );
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&dest),
        "arrival emits completion for the destination"
    );
}

#[test]
fn ticker_mode_widget_mutes_subtree_and_force_frames_is_accepted() {
    // The public widget (WP-27-3): `TickerMode::new(false)` stamps
    // `TickerModeNode { enabled: false }` on its root; the wrapped
    // fade accrues while muted (no writes) and jumps to its
    // wall-clock end on re-enable. `force_frames(true)` is the
    // Flutter `forceFrames` builder — a documented Bevy no-op.
    let mut app = gate_app();
    let (root, entity) = {
        let mut commands = app.world_mut().commands();
        let root = TickerMode::new(false)
            .force_frames(true)
            .child(AnimatedOpacity::new(1.0, 1.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let entity = children_of(&app, root)[0];
        (root, entity)
    };
    assert_eq!(
        app.world().entity(root).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false }),
        "widget stamps the disabled marker on its root"
    );
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.0, 1.0, EasingCurve::Linear);

    common::tick(&mut app, 2.0);
    close(&app, entity, 1.0, "widget-muted subtree unwritten");

    // Runtime flip of the marker (no respawn) re-enables: the
    // accrued 2 s outlasted the 1 s fade, so the first enabled
    // frame writes the end value.
    set_ticker(&mut app, root, true);
    common::tick(&mut app, 0.0);
    close(&app, entity, 0.0, "re-enabled widget subtree completes");
}

#[test]
fn hero_flight_request_is_deferred_while_registry_gated() {
    // WP-27-3/ANIM-15: requests queued under a disabled gate are
    // not drained — no shuttle mounts and no hero content hides —
    // and the flight begins on the first enabled frame instead.
    let mut app = motion_test_app();
    let (host, source, dest) = {
        let mut commands = app.world_mut().commands();
        let host = OverlayHost::spawn(&mut commands, None);
        commands.entity(host).insert(HeroRegistry::new());
        let source = Hero::new("avatar")
            .child(Container::new().size_px(40.0, 40.0))
            .spawn_into(&mut commands, None);
        let dest = Hero::new("avatar")
            .child(Container::new().size_px(80.0, 80.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (host, source, dest)
    };
    set_hero_rect(
        &mut app,
        source,
        Vec2::new(20.0, 20.0),
        Vec2::new(40.0, 40.0),
    );
    set_hero_rect(
        &mut app,
        dest,
        Vec2::new(220.0, 160.0),
        Vec2::new(80.0, 80.0),
    );
    set_ticker(&mut app, host, false);
    {
        let mut host_entity = app.world_mut().entity_mut(host);
        let mut registry = host_entity.get_mut::<HeroRegistry>().unwrap();
        assert!(registry.register("avatar", source));
        assert!(registry.register("avatar", dest));
        assert!(registry.start_flight("avatar", 0.3, EasingCurve::Linear, None));
    }
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(host)
            .get::<HeroRegistry>()
            .unwrap()
            .flight_entity("avatar")
            .is_none(),
        "no shuttle mounts while the registry is gated"
    );
    assert_eq!(
        app.world()
            .entity(host)
            .get::<HeroRegistry>()
            .unwrap()
            .pending_count(),
        1,
        "the request stays queued under the gate"
    );

    clear_ticker(&mut app, host);
    app.update();
    assert!(
        app.world()
            .entity(host)
            .get::<HeroRegistry>()
            .unwrap()
            .flight_entity("avatar")
            .is_some(),
        "the deferred flight begins on re-enable"
    );
}

#[test]
fn gated_dismissible_settling_accrues_and_jumps_on_resume() {
    // WP-27-3/C-L16: a settling row under a disabled gate accrues
    // settle seconds without writing its offset; the resume step
    // moves it to the wall-clock offset in one step (here: onto
    // the dismiss target, consulting confirm only then).
    let mut app = gate_app();
    app.add_systems(bevy::app::Update, step_dismissibles_system);
    let (gate, row) = {
        let mut commands = app.world_mut().commands();
        let gate = commands.spawn(Node::default()).id();
        let state = DismissibleState {
            phase: DismissiblePhase::Settling,
            offset: Vec2::ZERO,
            target_offset: Vec2::new(50.0, 0.0),
            extent: Vec2::new(200.0, 40.0),
            ..DismissibleState::default()
        };
        let row = commands.spawn((ChildOf(gate), state, Node::default())).id();
        app.world_mut().flush();
        (gate, row)
    };

    set_ticker(&mut app, gate, false);
    common::tick(&mut app, 0.1);
    let node = app.world().entity(row).get::<Node>().unwrap();
    assert_eq!(
        node.left,
        Val::Auto,
        "no offset write while the dismissible is muted"
    );
    assert_eq!(
        app.world()
            .entity(row)
            .get::<DismissibleState>()
            .unwrap()
            .offset,
        Vec2::ZERO,
        "settle offset itself has not moved yet"
    );

    clear_ticker(&mut app, gate);
    common::tick(&mut app, 0.0);
    let state = app.world().entity(row).get::<DismissibleState>().unwrap();
    assert_eq!(
        state.offset,
        Vec2::new(50.0, 0.0),
        "resume jumps to the wall-clock settle offset"
    );
    assert_eq!(
        state.muted_elapsed_secs, 0.0,
        "the accrued second bundle is consumed by the resume step"
    );
    assert_eq!(
        app.world().entity(row).get::<Node>().unwrap().left,
        Val::Px(50.0),
        "the resume step writes the jumped offset"
    );
}

#[test]
fn ancestor_walk_exhaustion_is_muted_not_enabled() {
    // WP-27-3/ANIM-15: a chain deeper than `MAX_ANCESTOR_WALK`
    // (1024) never reaches a root inside the walk, so enabledness
    // is unproven and the gate mutes instead of degrading to
    // enabled (a corrupt cycle behaves the same way).
    let mut app = gate_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let mut parent = commands.spawn(Node::default()).id();
        for _ in 0..1030 {
            parent = commands.spawn((Node::default(), ChildOf(parent))).id();
        }
        let entity = AnimatedOpacity::new(1.0, 1.0).spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.0, 1.0, EasingCurve::Linear);

    common::tick(&mut app, 2.0);
    close(
        &app,
        entity,
        1.0,
        "unproven ancestry (walk exhausted) stays muted",
    );
}
