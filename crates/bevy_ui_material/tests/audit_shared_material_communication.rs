//! Audit shared regression tests for material_communication (C07-1/C08-1/C07-2).
//!
//! Deterministic headless tests with real `UiPlugin` layout: a shown
//! snackbar surface must lay out at bar height (not 0), and a
//! non-persistent standalone snackbar must expire after its duration.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::AssetApp as _;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::*;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::ComputedNode;
use bevy_ui_foundation::UiFoundationPlugin;
use bevy_ui_material::Md3Plugin;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::{
    Md3Snackbar, Md3SnackbarEntry, Md3SnackbarTransition,
};

fn ui_app() -> (App, Entity, Md3Theme) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::camera::visibility::VisibilityPlugin,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        UiFoundationPlugin,
        Md3Plugin,
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.init_asset::<Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    for _ in 0..3 {
        app.update();
    }
    let theme = app.world().resource::<Md3Theme>().clone();
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(1200.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();
    (app, root, theme)
}

fn pump(app: &mut App, secs: f32) {
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            secs.max(0.0),
        )));
    app.update();
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
}

fn logical_size(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .get::<ComputedNode>(entity)
        .map_or(Vec2::ZERO, |c| c.size() * c.inverse_scale_factor())
}

fn debug_sizes(app: &App, surface: Entity, step: usize) {
    let content = app
        .world()
        .get::<Children>(surface)
        .and_then(|c| c.first().copied());
    let trans = app.world().get::<Md3SnackbarTransition>(surface);
    eprintln!(
        "step {step}: surface_size={:?} surface_h={:?} content_size={:?} content_h={:?} enter={:?} exiting={:?}",
        logical_size(app, surface),
        app.world().get::<Node>(surface).map(|n| n.height),
        content.map(|e| logical_size(app, e)),
        content
            .and_then(|e| app.world().get::<Node>(e))
            .map(|n| n.height),
        trans.map(|t| t.enter),
        trans.map(|t| t.exiting),
    );
}

#[test]
fn audit_c07_shown_snackbar_has_visible_height() {
    let (mut app, root, theme) = ui_app();
    let surface = {
        let mut commands = app.world_mut().commands();
        Md3Snackbar::new("Message archived")
            .floating()
            .with_action("Undo")
            .with_close_icon()
            .spawn(&mut commands, root, &theme)
    };
    app.world_mut().flush();
    for step in 0..10 {
        pump(&mut app, 0.1);
        debug_sizes(&app, surface, step);
    }
    pump(&mut app, 0.0);
    let size = logical_size(&app, surface);
    assert!(
        size.y >= 40.0,
        "C07-1 shared: shown surface height must be >=40px, got {size:?}"
    );
}

#[test]
fn audit_c07_standalone_close_only_snackbar_expires() {
    let (mut app, root, theme) = ui_app();
    let surface = {
        let mut commands = app.world_mut().commands();
        Md3Snackbar::new("Connection restored")
            .with_close_icon()
            .spawn(&mut commands, root, &theme)
    };
    app.world_mut().flush();
    // Default duration is 4s, persist=false (no action).
    for _ in 0..20 {
        pump(&mut app, 0.5);
    }
    pump(&mut app, 0.0);
    debug_sizes(&app, surface, 99);
    let entry_alive = app.world().get::<Md3SnackbarEntry>(surface).is_some();
    let exiting = app
        .world()
        .get::<Md3SnackbarTransition>(surface)
        .is_some_and(|t| t.exiting);
    assert!(
        !entry_alive || exiting,
        "C07-2 shared: non-persistent standalone must expire (alive={entry_alive} exiting={exiting})"
    );
}

#[test]
fn audit_c07_persistent_standalone_does_not_expire() {
    let (mut app, root, theme) = ui_app();
    let surface = {
        let mut commands = app.world_mut().commands();
        Md3Snackbar::new("Kept")
            .with_action("Undo")
            .spawn(&mut commands, root, &theme)
    };
    app.world_mut().flush();
    for _ in 0..20 {
        pump(&mut app, 0.5);
    }
    let entry_alive = app.world().get::<Md3SnackbarEntry>(surface).is_some();
    let exiting = app
        .world()
        .get::<Md3SnackbarTransition>(surface)
        .is_some_and(|t| t.exiting);
    assert!(
        entry_alive && !exiting,
        "persistent (action) standalone must not auto-expire (alive={entry_alive} exiting={exiting})"
    );
}
