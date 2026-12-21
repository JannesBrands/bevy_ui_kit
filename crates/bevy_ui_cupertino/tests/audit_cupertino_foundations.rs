//! Shared-code handoff regression test for the Cupertino foundations
//! sample audit (batch 26): the classic segmented control gives its
//! segments no minimum horizontal inset, so labels sit flush against the
//! border/separators (audit findings CUP-F03/F05/F07/F08 in the samples)
//! and the longest label can wrap inside its own segment.
//!
//! KEEP RED until `crates/bevy_ui_cupertino/src/components/selection/
//! segmented.rs` (spawn basis, lines ~561-565 and ~682) and/or
//! `segmented_shared.rs:75-80` reserve a minimum inset per segment
//! (either a wider flex basis or per-segment padding). The samples
//! cannot fix this from outside the widget.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use bevy_ui_cupertino::components::selection::CupertinoControlPart;
use bevy_ui_cupertino::{
    CupertinoFoundationsPlugin, CupertinoSegmentedControl, CupertinoSelectionPlugin,
};

/// Extracts a `Val::Px` value (0.0 for anything else).
fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        _ => 0.0,
    }
}

/// Builds the headless selection app (mirrors the shared selection harness).
fn selection_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoSelectionPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.update();
    app
}

/// Classic segmented segments must reserve a minimum horizontal inset
/// (8 dp per side) beyond the widest label's intrinsic width, so a label
/// never touches the border/separator and never wraps at the boundary.
#[test]
fn segmented_classic_segments_reserve_a_minimum_inset() {
    let mut app = selection_app();
    let theme = app
        .world()
        .resource::<bevy_ui_cupertino::CupertinoThemeData>()
        .clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let root = commands
        .spawn((
            Node {
                width: Val::Px(800.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let control = CupertinoSegmentedControl::new([(0_u32, "English"), (1, "German")], Some(0))
        .spawn(&mut commands, root, &theme);
    app.world_mut().flush();

    // Effective segment width at spawn: flex basis plus horizontal padding.
    let mut segments = Vec::new();
    let children: Vec<Entity> = app
        .world()
        .entity(control)
        .get::<Children>()
        .expect("control children")
        .iter()
        .collect();
    for child in children {
        let is_segment = app
            .world()
            .entity(child)
            .get::<CupertinoControlPart>()
            .is_some_and(|part| matches!(part, CupertinoControlPart::Segment(_)));
        if !is_segment {
            continue;
        }
        let node = app
            .world()
            .entity(child)
            .get::<Node>()
            .expect("segment node");
        let basis = px(node.flex_basis);
        let inset = px(node.padding.left) + px(node.padding.right);
        segments.push(basis + inset);
    }
    assert_eq!(segments.len(), 2, "expected both classic segments");

    // Widest label "English" (7 chars) at the shared 0.55em/char intrinsic
    // approximation and the default 17 dp text size.
    let widest_intrinsic = 7.0 * 0.55 * 17.0;
    for width in &segments {
        assert!(
            *width >= widest_intrinsic + 16.0,
            "classic segment width {width:.1} must reserve >= 8 dp inset per side \
             beyond the widest label intrinsic {widest_intrinsic:.1} \
             (labels currently sit flush against border/separators)"
        );
    }
}
