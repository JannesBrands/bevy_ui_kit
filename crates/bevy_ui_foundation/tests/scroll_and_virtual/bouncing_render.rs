//! Bouncing overscroll rendering + clipping tests
//! (found-scroll-sliver WP-3, S-01/S-28).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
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

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::math::Vec2;
use bevy::ui::{Node, Overflow, OverflowAxis, ScrollPosition, UiGlobalTransform, Val};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    ScrollClipBehavior, ScrollConfig, ScrollContentWrapper, ScrollPhysics, ScrollPlatform,
    VirtualListState,
};

use super::common::{scroll_test_app, test_app_with_ui, tick};

/// Finds the content wrapper spawned under `root`.
fn wrapper_of(app: &mut bevy::app::App, root: Entity) -> Entity {
    let mut wrappers = app
        .world_mut()
        .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
    wrappers
        .iter(app.world())
        .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
        .expect("scroll view should have a content wrapper")
}

#[test]
fn bouncing_overscroll_paints_through_the_wrapper_relative_offset() {
    // S-01: past-edge travel lands on the wrapper as a transform inset
    // while `ScrollPosition` stays clamped to
    // the legal range; settling returns the wrapper to zero.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
            .physics(ScrollPhysics::Bouncing)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let wrapper = wrapper_of(&mut app, root);
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 150.0);

    tick(&mut app, 0.016);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    let expected_top = -(state.offset.y - 100.0);
    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert!(
        (position.0.y - 100.0).abs() < 1e-3,
        "ScrollPosition stays legally clamped at 100, got {}",
        position.0.y
    );
    let transform = app
        .world()
        .entity(wrapper)
        .get::<bevy::ui::UiTransform>()
        .expect("wrapper transform");
    assert_eq!(
        transform.translation.y,
        Val::Px(expected_top),
        "wrapper carries the {} px overscroll as a transform inset",
        state.offset.y - 100.0
    );

    // Settle: the spring returns the offset to the edge and the
    // wrapper transform returns to zero.
    for _ in 0..20 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 100.0).abs() < 0.01);
    let transform = app
        .world()
        .entity(wrapper)
        .get::<bevy::ui::UiTransform>()
        .expect("wrapper transform");
    assert_eq!(
        transform.translation.y,
        Val::Px(0.0),
        "settled wrapper offset is zero"
    );
}

#[test]
fn wrapper_transform_shifts_real_layout_and_picking_geometry() {
    // Spike proof (WP-3): the wrapper's `UiTransform` translation is
    // applied after layout to the final global transform (which
    // bevy_picking hit-tests against) without feeding the scroll
    // clamp. (The plan's relative-inset variant was spiked first and
    // measured short — see the sync pass — because the shifted
    // wrapper shrinks the scrollable content extent.) With an
    // overscroll of 50 px past the 100 px edge, a child at the content
    // top must land 150 px above the viewport top: 100 px from the
    // clamped `ScrollPosition` plus 50 px from the wrapper transform.
    let mut app = test_app_with_ui();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
            .physics(ScrollPhysics::Bouncing)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    // Fixed root size so layout is deterministic.
    {
        let mut entity = app.world_mut().entity_mut(root);
        let mut node = entity.get_mut::<Node>().unwrap();
        node.width = Val::Px(400.0);
        node.height = Val::Px(200.0);
    }

    let wrapper = wrapper_of(&mut app, root);
    // The child is as tall as the pinned content (300 px): Bevy's
    // layout clamps the scroll offset against the *actual* laid-out
    // content height, so a short child would clamp the 100 px scroll
    // away before the wrapper inset ever applies.
    let child = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(100.0),
                height: Val::Px(300.0),
                ..Default::default()
            },
            ChildOf(wrapper),
        ))
        .id();
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 150.0);

    for _ in 0..4 {
        app.update();
    }

    let centre_y = |entity: Entity| {
        app.world()
            .entity(entity)
            .get::<UiGlobalTransform>()
            .expect("laid-out node")
            .to_scale_angle_translation()
            .2
            .y
    };
    let root_centre = centre_y(root);
    let child_centre = centre_y(child);
    // The child's painted top sits 150 px above the root top (100 px
    // from the clamped `ScrollPosition` plus the wrapper's 50 px
    // relative inset). Centres: root centre is 100 px below the root
    // top, the 300 px child's centre 150 px below its top, so the
    // centre delta must be 100 px.
    assert!(
        ((root_centre - child_centre) - 100.0).abs() < 1.0,
        "child paints 150 px past the root top (centres delta {} vs 100)",
        root_centre - child_centre
    );
}

#[test]
fn virtual_list_spacer_carries_bouncing_overscroll() {
    // WP-3 for VirtualListView: the spacer is the content wrapper, and
    // a bouncing-configured list keeps its overscroll in the state
    // while `ScrollPosition` stays clamped.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(100, 50.0, 200.0, |index, commands, parent| {
            UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
        })
        .scroll_config(ScrollConfig::platform(ScrollPlatform::Ios))
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let spacer = app
        .world()
        .entity(root)
        .get::<VirtualListState>()
        .unwrap()
        .content_entity
        .expect("virtual list spacer");
    assert!(
        app.world()
            .entity(spacer)
            .contains::<ScrollContentWrapper>()
    );

    tick(&mut app, 0.016);
    // max offset = 100*50 - 200 = 4800; park 50 px past it.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 4_850.0);

    tick(&mut app, 0.016);
    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert!(
        (position.0.y - 4_800.0).abs() < 1e-3,
        "ScrollPosition clamped at 4800, got {}",
        position.0.y
    );
    let transform = app
        .world()
        .entity(spacer)
        .get::<bevy::ui::UiTransform>()
        .expect("spacer wrapper transform");
    // The rubber settle advances within the tick (50 px of overscroll
    // decays toward the edge), so the inset is ≈-43 rather than
    // exactly -50 — but it must be clearly past-edge, not zero.
    let top = if let Val::Px(value) = transform.translation.y {
        value
    } else {
        f32::NAN
    };
    assert!(
        (-50.0..-35.0).contains(&top),
        "spacer wrapper carries the overscroll relative inset, got top {top}"
    );
}

#[test]
fn clip_behavior_none_leaves_the_cross_axis_visible() {
    // S-28: HardEdge (default) overwrites overflow from the axis
    // mapping; None forces only the cross axis visible and preserves
    // the host's styled overflow on the scroll axis.
    let mut app = scroll_test_app();

    let hard = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(hard).get::<Node>().unwrap();
    assert_eq!(
        node.overflow,
        Overflow {
            x: OverflowAxis::Clip,
            y: OverflowAxis::Scroll,
        },
        "default HardEdge clips the cross axis"
    );

    let mut view = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
        .clip_behavior(ScrollClipBehavior::None);
    // A host-customized overflow survives on the scroll axis.
    view.style_mut().overflow = Overflow {
        x: OverflowAxis::Clip,
        y: OverflowAxis::Clip,
    };
    let unclipped = {
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(unclipped).get::<Node>().unwrap();
    assert_eq!(
        node.overflow,
        Overflow {
            x: OverflowAxis::Visible,
            y: OverflowAxis::Clip,
        },
        "None forces the cross axis visible and preserves the scroll axis"
    );
}
