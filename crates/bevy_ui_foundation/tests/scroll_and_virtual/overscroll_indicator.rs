//! WP-24-9 overscroll indicator tests (found-scroll-sliver
//! SCROLL-02): the `overscroll` switch is no longer inert — glow
//! edges paint from the sync pass's overscroll emissions with
//! Flutter's curve values, stretch scales the content wrapper, and
//! the inherited switch spawns/removes the default glow spec.
//!
//! Flutter references: glow pull opacity `overscroll / extent *
//! 0.8` capped at `0.5` and size `1 - 1 / (0.7 * sqrt(pull *
//! height))` (`overscroll_indicator.dart:391-395,443-457`); stretch
//! pull `0.016|n| + 0.016(1 - exp(-|n| * e/0.33))`
//! (`:1022-1039`) applied as a `1 + |strength|` diagonal
//! (`stretch_effect.dart:101-113`); one wheel notch is `53 px`
//! (`kScrollOffsetMultiplier`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::math::Vec2;
use bevy::ui::{BackgroundColor, Node, UiTransform, Val};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    OverscrollIndicatorMode, ScrollBehaviorResource, ScrollContentWrapper,
    ScrollOverscrollGlowEdge, ScrollPhysics,
};

use super::common::{scroll_test_app, tick};
use super::{hover, send_wheel};

fn spawn_indicator_view(app: &mut App, mode: OverscrollIndicatorMode) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .physics(ScrollPhysics::Clamping)
        .overscroll_indicator(mode)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    entity
}

/// `(leading, alpha, main_size_px)` per glow edge under `root`.
fn glow_edges(app: &App, root: Entity) -> Vec<(bool, f32, f32)> {
    let children = app
        .world()
        .entity(root)
        .get::<Children>()
        .expect("scroll root has children");
    let mut edges = Vec::new();
    for child in children.iter() {
        let entity = app.world().entity(*child);
        let Some(edge) = entity.get::<ScrollOverscrollGlowEdge>() else {
            continue;
        };
        let alpha = entity
            .get::<BackgroundColor>()
            .expect("glow edge paints a background")
            .0
            .alpha();
        let node = entity.get::<Node>().expect("glow edge is a node");
        let size = match node.height {
            Val::Px(px) => px,
            other => panic!("glow edge height is px, got {other:?}"),
        };
        edges.push((edge.leading, alpha, size));
    }
    edges.sort_by_key(|(leading, ..)| *leading);
    edges
}

fn set_offset(app: &mut App, root: Entity, y: f32) {
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, y);
    app.update();
}

#[test]
fn glow_paints_trailing_edge_at_clamping_wheel_overscroll() {
    // One 53 px notch past the 800 px maximum: all of it is
    // rejected overscroll. Flutter glow: opacity
    // `53 / 200 * 0.8 = 0.212`, size fraction
    // `1 - 1 / (0.7 * sqrt(0.265 * 80.385)) ≈ 0.691` of the
    // `80.385 px` glow height ≈ `55.5 px`.
    let mut app = scroll_test_app();
    let root = spawn_indicator_view(&mut app, OverscrollIndicatorMode::Glow);
    app.update();
    assert_eq!(glow_edges(&app, root).len(), 2, "both glow edges spawned");
    set_offset(&mut app, root, 800.0);
    hover(&mut app, root);

    send_wheel(&mut app, -1.0);
    app.update();

    let edges = glow_edges(&app, root);
    let leading = edges.iter().find(|(leading, ..)| *leading).unwrap();
    let trailing = edges.iter().find(|(leading, ..)| !*leading).unwrap();
    assert_eq!(leading.1, 0.0, "leading edge stays dark");
    assert!(
        (0.18..0.24).contains(&trailing.1),
        "trailing glow alpha is 53/200*0.8 ≈ 0.212, got {}",
        trailing.1
    );
    assert!(
        (45.0..65.0).contains(&trailing.2),
        "trailing glow band ≈ 55.5 px, got {}",
        trailing.2
    );
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.overscroll_glow_opacity(false).y - trailing.1).abs() < 1e-6,
        "state accessor mirrors the painted alpha"
    );
}

#[test]
fn glow_paints_leading_edge_for_bouncing_excess() {
    // A rubber-banded offset 50 px past the start paints the
    // leading glow at `50 / 200 * 0.8 = 0.2` while held.
    let mut app = scroll_test_app();
    let mut commands = app.world_mut().commands();
    let root = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .physics(ScrollPhysics::Bouncing)
        .overscroll_indicator(OverscrollIndicatorMode::Glow)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    app.update();
    set_offset(&mut app, root, -50.0);
    app.update();

    let edges = glow_edges(&app, root);
    let leading = edges.iter().find(|(leading, ..)| *leading).unwrap();
    assert!(
        (0.15..0.25).contains(&leading.1),
        "held bouncing excess glows at ≈ 0.2, got {}",
        leading.1
    );
}

#[test]
fn stretch_scales_wrapper_at_edge_and_recovers() {
    // The same 53 px rejection: normalized `53 / 200 = 0.265`,
    // stretch `0.016 * (0.265 + 1 - exp(-0.265 * e / 0.33)) ≈
    // 0.0184`, wrapper scale `1.0184` on the main axis.
    let mut app = scroll_test_app();
    let root = spawn_indicator_view(&mut app, OverscrollIndicatorMode::Stretch);
    app.update();
    set_offset(&mut app, root, 800.0);
    hover(&mut app, root);

    send_wheel(&mut app, -1.0);
    app.update();
    // One frame of lag: the emission that records the stretch runs
    // after the wrapper paint inside the sync pass, so the scale
    // lands on the next frame.
    app.update();

    let children = app
        .world()
        .entity(root)
        .get::<Children>()
        .expect("scroll root has children")
        .iter()
        .copied()
        .collect::<Vec<_>>();
    let wrapper = children
        .iter()
        .find(|child| {
            app.world()
                .entity(**child)
                .contains::<ScrollContentWrapper>()
        })
        .expect("content wrapper under the root");
    let transform = app
        .world()
        .entity(*wrapper)
        .get::<UiTransform>()
        .expect("stretch paints a wrapper transform");
    assert!(
        (1.012..1.025).contains(&transform.scale.y),
        "wrapper stretch scale ≈ 1.0184, got {}",
        transform.scale.y
    );
    assert_eq!(transform.scale.x, 1.0, "cross axis unstretched");

    // After the pull hold the stretch recedes back to identity.
    tick(&mut app, 2.0);
    app.update();
    app.update();
    let transform = app
        .world()
        .entity(*wrapper)
        .get::<UiTransform>()
        .expect("wrapper transform stays");
    assert!(
        (transform.scale.y - 1.0).abs() < 0.002,
        "stretch recedes to 1.0, got {}",
        transform.scale.y
    );
}

#[test]
fn inherited_overscroll_switch_spawns_and_removes_default_glow() {
    // SCROLL-02 gate: `ScrollBehaviorResource.overscroll` now
    // spawns the default glow spec on builder-silent roots and
    // removes the inherited one when flipped off; an explicit
    // builder spec (`None` here) is never overwritten.
    let mut app = scroll_test_app();
    app.insert_resource(ScrollBehaviorResource::default().with_overscroll(true));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let spec = app
        .world()
        .entity(root)
        .get::<OverscrollIndicator>()
        .expect("inherited switch spawns the default glow spec");
    assert_eq!(spec.mode, OverscrollIndicatorMode::Glow);
    assert_eq!(glow_edges(&app, root).len(), 2);

    let explicit = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .overscroll_indicator(OverscrollIndicatorMode::None)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    assert_eq!(
        app.world()
            .entity(explicit)
            .get::<OverscrollIndicator>()
            .unwrap()
            .mode,
        OverscrollIndicatorMode::None,
        "explicit builder spec beats the inherited switch"
    );
    assert!(glow_edges(&app, explicit).is_empty());

    app.insert_resource(ScrollBehaviorResource::default().with_overscroll(false));
    app.update();
    assert!(
        app.world()
            .entity(root)
            .get::<OverscrollIndicator>()
            .is_none(),
        "switching off removes the inherited spec"
    );
    assert!(
        glow_edges(&app, root).is_empty(),
        "switching off removes the glow edges"
    );
    assert_eq!(
        app.world()
            .entity(explicit)
            .get::<OverscrollIndicator>()
            .unwrap()
            .mode,
        OverscrollIndicatorMode::None,
        "the explicit spec survives the switch flip too"
    );
}
