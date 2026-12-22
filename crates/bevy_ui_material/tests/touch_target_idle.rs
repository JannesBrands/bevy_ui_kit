//! Regression tests for issue #50: the minimum-touch-target enforcement
//! must not mark `Md3LayoutSpec` (and therefore `Node`/`ZIndex` through
//! the layout apply) as changed on idle frames once the minimum is met.
//!
//! A probe system in `Last` records the entities matching
//! `Changed<Md3LayoutSpec>`, `Changed<Node>`, and `Changed<ZIndex>` for
//! the most recent frame, mirroring the gallery measurement in the issue.

#![allow(clippy::expect_used, clippy::float_cmp_const)]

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
use common::{current_theme, spawn_parent, test_app_with_a11y};

use bevy::app::{App, Last};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::ui::{Node, Val, ZIndex};

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::Md3CommonButton;
use bevy_ui_material::components::containment::{Md3Card, Md3ListItem};
use bevy_ui_material::core::a11y::MIN_TOUCH_TARGET_DP;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3SizeMode};
use bevy_ui_material::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

/// Entities matched by the `Changed` probes on the most recent frame.
#[derive(Resource, Default, Debug)]
struct ChangedProbe {
    /// Entities whose `Md3LayoutSpec` changed.
    spec: Vec<Entity>,
    /// Entities whose `Node` changed.
    node: Vec<Entity>,
    /// Entities whose `ZIndex` changed.
    z_index: Vec<Entity>,
}

/// Records one frame of `Changed` matches in `Last`.
fn probe_system(
    specs: Query<Entity, Changed<Md3LayoutSpec>>,
    nodes: Query<Entity, Changed<Node>>,
    z_indexes: Query<Entity, Changed<ZIndex>>,
    mut probe: ResMut<ChangedProbe>,
) {
    probe.spec = specs.iter().collect();
    probe.node = nodes.iter().collect();
    probe.z_index = z_indexes.iter().collect();
}

/// Builds a headless app with the `Changed` probe running in `Last`.
fn probed_app() -> App {
    let mut app = test_app_with_a11y();
    app.init_resource::<ChangedProbe>();
    app.add_systems(Last, probe_system);
    app
}

/// Runs a few frames so spawn-time writes and the one-time minimum
/// enforcement settle.
fn settle(app: &mut App) {
    for _ in 0..3 {
        app.update();
    }
}

/// Asserts none of `targets` changed spec, node, or z-index on the
/// most recent (idle) frame.
fn assert_idle(app: &App, targets: &[Entity], context: &str) {
    let probe = app.world().resource::<ChangedProbe>();
    for target in targets {
        assert!(
            !probe.spec.contains(target),
            "{context}: {target:?} spec changed on an idle frame"
        );
        assert!(
            !probe.node.contains(target),
            "{context}: {target:?} node changed on an idle frame"
        );
        assert!(
            !probe.z_index.contains(target),
            "{context}: {target:?} z-index changed on an idle frame"
        );
    }
}

/// Runs one idle frame and asserts `targets` stayed change-free.
fn assert_idle_frame(app: &mut App, targets: &[Entity], context: &str) {
    app.update();
    assert_idle(app, targets, context);
}

/// Returns a clone of the layout spec on `entity`.
fn spec_of(app: &App, entity: Entity) -> Md3LayoutSpec {
    *app.world()
        .get::<Md3LayoutSpec>(entity)
        .expect("entity layout spec")
}

#[test]
fn bare_interactive_spec_does_not_relayout_on_idle_frames() {
    let mut app = probed_app();
    let entity = app
        .world_mut()
        .spawn((Md3LayoutSpec::default(), Md3InteractionState::default()))
        .id();
    settle(&mut app);

    // Enforcement ran exactly once: the minimum is met and stays put.
    let spec = spec_of(&app, entity);
    assert_eq!(spec.min_width, Some(MIN_TOUCH_TARGET_DP));
    assert_eq!(spec.min_height, Some(MIN_TOUCH_TARGET_DP));

    assert_idle_frame(&mut app, &[entity], "bare interactive spec");
    assert_idle_frame(
        &mut app,
        &[entity],
        "bare interactive spec, second idle frame",
    );

    // The single-entity world has no other spec/node/z-index churn.
    let probe = app.world().resource::<ChangedProbe>();
    assert!(probe.spec.is_empty(), "idle spec churn: {:?}", probe.spec);
    assert!(probe.node.is_empty(), "idle node churn: {:?}", probe.node);
    assert!(
        probe.z_index.is_empty(),
        "idle z-index churn: {:?}",
        probe.z_index
    );
}

#[test]
fn undersized_spec_grows_once_and_then_settles() {
    let mut app = probed_app();
    let entity = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default()
                .with_width(Md3SizeMode::Fixed(32.0))
                .with_height(Md3SizeMode::Fixed(24.0)),
            Md3InteractionState::default(),
        ))
        .id();

    // The growth frame: spec, node, and z-index all change exactly once,
    // and the layout apply writes the grown bounds into the node.
    app.update();
    let spec = spec_of(&app, entity);
    assert_eq!(spec.width, Md3SizeMode::Fixed(MIN_TOUCH_TARGET_DP));
    assert_eq!(spec.height, Md3SizeMode::Fixed(MIN_TOUCH_TARGET_DP));
    assert_eq!(spec.min_width, Some(MIN_TOUCH_TARGET_DP));
    assert_eq!(spec.min_height, Some(MIN_TOUCH_TARGET_DP));
    let probe = app.world().resource::<ChangedProbe>();
    assert!(
        probe.spec.contains(&entity),
        "growth marks the spec changed"
    );
    assert!(probe.node.contains(&entity), "growth relayouts the node");
    assert!(
        probe.z_index.contains(&entity),
        "growth inserts the z-index"
    );
    let node = app
        .world()
        .get::<Node>(entity)
        .expect("layout apply writes the node");
    assert_eq!(node.width, Val::Px(MIN_TOUCH_TARGET_DP));
    assert_eq!(node.min_width, Val::Px(MIN_TOUCH_TARGET_DP));

    assert_idle_frame(&mut app, &[entity], "grown spec");
    assert_idle_frame(&mut app, &[entity], "grown spec, second idle frame");
}

#[test]
fn list_item_card_and_button_do_not_relayout_on_idle_frames() {
    let mut app = probed_app();
    let theme = current_theme(&app);
    let parent = spawn_parent(&mut app);
    let (mut list_item, mut card) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    {
        let mut commands = app.world_mut().commands();
        commands.entity(parent).with_children(|children| {
            list_item = Md3ListItem::<()>::new()
                .headline("Headline")
                .spawn(children, &theme);
            card = Md3Card::<()>::new()
                .title("Card")
                .interactive(true)
                .spawn(children, &theme);
        });
    }
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Action").spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    // Enforcement reached the widget specs (the idle assertions below
    // are not vacuous shrink-wrap skips).
    for widget in [list_item, card] {
        let spec = spec_of(&app, widget);
        assert_eq!(
            spec.min_width,
            Some(MIN_TOUCH_TARGET_DP),
            "widget {widget:?} minimum width enforced"
        );
        assert!(
            spec.min_height
                .is_some_and(|height| height >= MIN_TOUCH_TARGET_DP),
            "widget {widget:?} minimum height enforced: {:?}",
            spec.min_height
        );
    }

    let targets = [list_item, card, button];
    assert_idle_frame(&mut app, &targets, "widgets");
    assert_idle_frame(&mut app, &targets, "widgets, second idle frame");

    // No spec anywhere in the settled tree churns on idle frames.
    let probe = app.world().resource::<ChangedProbe>();
    assert!(probe.spec.is_empty(), "idle spec churn: {:?}", probe.spec);
}

#[test]
fn runtime_theme_changes_still_enforce_touch_targets() {
    // Shrink-wrap enforces nothing; switching the live theme to padded
    // grows the spec once and then settles.
    let mut app = probed_app();
    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    app.insert_resource(theme);
    let entity = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default().with_width(Md3SizeMode::Fixed(32.0)),
            Md3InteractionState::default(),
        ))
        .id();
    settle(&mut app);
    let spec = spec_of(&app, entity);
    assert_eq!(spec.width, Md3SizeMode::Fixed(32.0));
    assert_eq!(spec.min_width, None);
    assert_idle_frame(&mut app, &[entity], "shrink-wrapped spec");

    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    app.insert_resource(theme);
    app.update();
    let spec = spec_of(&app, entity);
    assert_eq!(spec.width, Md3SizeMode::Fixed(MIN_TOUCH_TARGET_DP));
    assert_eq!(spec.min_width, Some(MIN_TOUCH_TARGET_DP));
    assert!(
        app.world()
            .resource::<ChangedProbe>()
            .spec
            .contains(&entity),
        "the runtime theme change grows the spec through a real write"
    );
    assert_idle_frame(&mut app, &[entity], "spec after padded theme");

    // Compact density enforces 40 dp; switching the live theme to
    // standard raises the same spec to 48 dp.
    let mut app = probed_app();
    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::COMPACT;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    app.insert_resource(theme);
    let entity = app
        .world_mut()
        .spawn((Md3LayoutSpec::default(), Md3InteractionState::default()))
        .id();
    settle(&mut app);
    assert_eq!(spec_of(&app, entity).min_width, Some(40.0));

    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    app.insert_resource(theme);
    app.update();
    assert_eq!(spec_of(&app, entity).min_width, Some(MIN_TOUCH_TARGET_DP));
    assert!(
        app.world()
            .resource::<ChangedProbe>()
            .spec
            .contains(&entity),
        "the density change grows the spec through a real write"
    );
    assert_idle_frame(&mut app, &[entity], "spec after standard density");
}
