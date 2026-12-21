//! Shared-code regression tests for the foundation motion / reactive-a11y /
//! input handoffs (Q-01 root cause, FND-R06 preset, FND-I05 portal scrim).
//!
//! These encode the shared expectations that the audit handoff tests in
//! `audit_foundation_motion.rs`, `audit_foundation_reactive_a11y.rs`, and
//! `audit_foundation_input.rs` already cover at the sample level, plus the
//! two behaviours that had no shared-level test yet: an `InkWell` must
//! spawn as a focusable button surface, and an anchored portal must be
//! able to keep a fullscreen scrim root with an inner anchored panel.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{Node, PositionType, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{GestureDetector, InkWell, OverlayPortal};

fn shared_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin));
    app
}

fn click_event(entity: Entity) -> PointerClick {
    PointerClick {
        entity,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 800,
                    height: 600,
                },
                position: Vec2::new(10.0, 10.0),
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::from_millis(50),
        count: 1,
    }
}

/// Q-01 root cause: a shared `InkWell` is a button-like activation surface,
/// so its spawn must be a sequential tab stop carrying Button semantics.
/// (Hosts may still overwrite the semantics with a labelled set after
/// spawning, as the sample button helpers do.)
#[test]
fn inkwell_spawn_has_button_semantics_and_tab_stop() {
    let mut app = shared_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = InkWell::new()
            .child(UiText::new("Open"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    assert_eq!(
        app.world().get::<TabIndex>(entity),
        Some(&TabIndex(0)),
        "InkWell must spawn with TabIndex(0)"
    );
    let props = app
        .world()
        .get::<SemanticsProperties>(entity)
        .expect("InkWell must spawn with SemanticsProperties");
    assert_eq!(
        format!("{:?}", props.effective_role()),
        "Button",
        "InkWell semantics must resolve to the Button role"
    );
    assert_eq!(props.button, Some(true));

    // A plain GestureDetector is a generic recognizer surface, not a
    // button: it must not gain button semantics or a tab stop by itself.
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .child(UiText::new("Drag"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert_eq!(
        app.world().get::<TabIndex>(detector),
        None,
        "plain GestureDetector must not become a tab stop"
    );
    assert!(
        app.world()
            .get::<SemanticsProperties>(detector)
            .is_none_or(|props| props.button != Some(true)),
        "plain GestureDetector must not gain Button semantics"
    );
}

/// FND-R06 preset: `SemanticsProperties::progress_indicator` publishes the
/// `ProgressIndicator` role with a clamped numeric range.
#[test]
fn progress_indicator_preset_publishes_role_and_range() {
    let props = SemanticsProperties::progress_indicator("Progress: 40%", 0.4, 0.0, 1.0);
    assert_eq!(format!("{:?}", props.effective_role()), "ProgressIndicator");
    assert_eq!(props.label.as_deref(), Some("Progress: 40%"));
    assert_eq!(props.numeric_value, Some(0.4));
    assert_eq!(props.numeric_min, Some(0.0));
    assert_eq!(props.numeric_max, Some(1.0));
}

/// FND-I05: with `fullscreen_scrim(true)` the portal root is the fullscreen
/// (100% x 100%) scrim, the authored card geometry moves to an inner
/// anchored panel portal, a click on the scrim root closes the portal,
/// and a click on the panel itself does not.
#[test]
fn fullscreen_scrim_portal_root_is_scrim_and_panel_is_anchored() {
    let mut app = shared_app();
    let (anchor, holder) = {
        let mut commands = app.world_mut().commands();
        let holder = commands
            .spawn(Node {
                width: Val::Px(360.0),
                height: Val::Px(250.0),
                ..default()
            })
            .id();
        let anchor = button_for_test(&mut commands, holder);
        (anchor, holder)
    };
    app.world_mut().flush();

    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .open(true)
            .fullscreen_scrim(true)
            .anchor(anchor)
            .anchor_below()
            .dismiss_on_scrim(true)
            .dismiss_on_escape(true)
            .w_px(220.0)
            .padding(8.0)
            .spawn_into(&mut commands, Some(holder));
        app.world_mut().flush();
        entity
    };
    app.update();

    // Root is the fullscreen scrim and carries no anchor placement itself.
    let root_node = app.world().entity(portal).get::<Node>().unwrap();
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.height, Val::Percent(100.0));
    assert_eq!(root_node.position_type, PositionType::Absolute);
    let root_portal = app.world().entity(portal).get::<OverlayPortal>().unwrap();
    assert!(root_portal.anchor.is_none());
    assert!(root_portal.anchor_placement.is_none());
    assert!(root_portal.open);
    assert!(root_portal.dismiss_on_scrim);

    // Exactly one inner panel portal carries the authored card geometry
    // and the anchor placement, and never dismisses on its own click.
    let panels: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<ChildOf>>();
        query
            .iter(world)
            .filter(|entity| {
                world
                    .get::<ChildOf>(*entity)
                    .is_some_and(|c| c.parent() == portal)
                    && world.get::<OverlayPortal>(*entity).is_some()
            })
            .collect()
    };
    assert_eq!(
        panels.len(),
        1,
        "expected one inner panel portal, got {panels:?}"
    );
    let panel = panels[0];
    let panel_portal = app.world().entity(panel).get::<OverlayPortal>().unwrap();
    assert_eq!(panel_portal.anchor, Some(anchor));
    assert!(panel_portal.anchor_placement.is_some());
    assert!(!panel_portal.dismiss_on_scrim);
    assert_eq!(
        app.world().entity(panel).get::<Node>().unwrap().width,
        Val::Px(220.0)
    );

    // A click on the panel does not close the portal...
    app.world_mut().trigger(click_event(panel));
    app.update();
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open,
        "panel click must not close the portal"
    );

    // ...but a click on the fullscreen scrim root does.
    app.world_mut().trigger(click_event(portal));
    app.update();
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open,
        "scrim click must close the portal"
    );
}

fn button_for_test(commands: &mut Commands, parent: Entity) -> Entity {
    InkWell::new()
        .child(UiText::new("Open menu"))
        .spawn_into(commands, Some(parent))
}
