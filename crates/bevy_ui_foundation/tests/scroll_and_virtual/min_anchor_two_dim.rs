//! WP-9 min-extent/anchor + two-dimensional composition tests
//! (found-scroll-sliver WP-9: SCROLL-05, FEHL-02).
//!
//! Flutter reference values: `ScrollMetrics.minScrollExtent`/
//! `maxScrollExtent` (`widgets/scroll_metrics.dart:88-98`),
//! `extentBefore = max(pixels - minScrollExtent, 0)` (`:129`),
//! `atEdge`/`outOfRange` (`:121-125`), viewport `anchor`
//! (`rendering/viewport.dart:1657-1665`, simplified here to a
//! fractional position in the legal range — see
//! `ScrollViewState::anchor`), and `TwoDimensionalScrollable`'s
//! two independent offsets (`widgets/two_dimensional_viewport.dart:140-205`,
//! composed here from two foundation views).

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

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::Messages;
use bevy::ecs::query::With;
use bevy::ecs::system::RunSystemOnce as _;
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::mouse::MouseWheel;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::ui::ScrollPosition;
use bevy::ui::UiTransform;
use bevy::ui::Val;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    ScrollAxis, ScrollContentWrapper, ScrollMetricsSnapshot, ScrollNotification, ScrollPhysics,
    TwoDimensionalHandles, jump_two_dimensional_scroll_to,
};

use super::common::{scroll_test_app, tick};
use super::{hover, send_wheel};

fn state_of(app: &App, entity: Entity) -> ScrollViewState {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .unwrap()
        .clone()
}

#[test]
fn negative_min_extent_extends_the_legal_range() {
    // SCROLL-05: min -200, viewport 400, content 1000 -> legal
    // range -200..=600, extentTotal 1200 (Flutter:
    // max - min + viewport, `scroll_metrics.dart:156`).
    let mut state = ScrollViewState::default();
    state.axis = ScrollAxis::Vertical;
    state.min_extent = Vec2::new(0.0, -200.0);
    state.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 1_000.0));
    assert_eq!(state.finite_min_offset(), Vec2::new(0.0, -200.0));
    assert_eq!(state.finite_max_offset(), Vec2::new(0.0, 600.0));
    assert_eq!(state.extent_total(), Vec2::new(400.0, 1_200.0));

    // A wheel-style step past the minimum is rejected with the
    // excess reported (applyBoundaryConditions at the minimum).
    let _ = state.jump_to(Vec2::new(0.0, -200.0));
    let delta = state.scroll_by(Vec2::new(0.0, -100.0));
    assert_eq!(delta, Vec2::ZERO, "at the minimum nothing is consumed");
    assert_eq!(state.offset.y, -200.0);

    // Legal negative travel works, and the metrics read relative
    // to the minimum (extentBefore = pixels - minScrollExtent).
    let consumed = state.scroll_by(Vec2::new(0.0, 50.0));
    assert_eq!(consumed, Vec2::new(0.0, 50.0));
    assert_eq!(state.offset.y, -150.0);
    assert_eq!(state.extent_before().y, 50.0);
    assert_eq!(state.extent_after().y, 750.0);
    assert!(!state.out_of_range(), "a legal negative offset is in range");
    assert!(!state.at_edge());
    assert!(state.should_accept_user_offset());

    let _ = state.jump_to(Vec2::new(0.0, -200.0));
    assert!(state.at_edge(), "at the minimum edge");

    // Clamping enforcement uses the minimum, not zero.
    let _ = state.jump_to(Vec2::new(0.0, -500.0));
    state.clamp_offset();
    assert_eq!(state.offset.y, -200.0);
}

#[test]
fn anchor_half_centers_the_initial_offset_with_pinned_extents() {
    // WP-9 acceptance: anchor 0.5 starts centered. Legal range
    // 0..=800 (content 1200, viewport 400) -> initial offset 400.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 1_200.0))
            .anchor(0.5)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let state = state_of(&app, root);
    assert_eq!(state.offset.y, 400.0, "anchor 0.5 lands mid-range");
    assert_eq!(state.offset.x, 0.0, "the cross axis is untouched");

    // With a negative minimum the fraction runs over min..=max:
    // -200..=800 is 1000 wide, so 0.5 lands at 300.
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 1_200.0))
            .min_extent(Vec2::new(0.0, -200.0))
            .anchor(0.5)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert_eq!(state_of(&app, root).offset.y, 300.0);
}

#[test]
fn anchor_applies_on_first_measurement_and_yields_to_jumps() {
    // Auto-measured views (no pinned extents) apply the anchor on
    // the first `set_extents` measurement...
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .anchor(0.25)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert_eq!(state_of(&app, root).offset, Vec2::ZERO);
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 1_200.0));
    assert_eq!(
        state_of(&app, root).offset.y,
        200.0,
        "anchor 0.25 of the 800px range"
    );

    // ...but an explicit jump before measurement wins (the
    // restoration lookup rides `jump_to`, so saved offsets beat
    // the anchor the same way).
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .anchor(0.5)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let mut state = app.world_mut().entity_mut(root);
        let mut state = state.get_mut::<ScrollViewState>().unwrap();
        let _ = state.jump_to(Vec2::new(0.0, 10.0));
        state.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 1_200.0));
    }
    assert_eq!(
        state_of(&app, root).offset.y,
        10.0,
        "the jump cleared the pending anchor"
    );
}

#[test]
fn negative_legal_offset_paints_through_the_wrapper() {
    // WP-9 step 3: a legal negative offset under *clamping*
    // physics (Bevy clamps ScrollPosition at 0) paints its
    // negative share through the wrapper transform and survives
    // adoption of the painted ScrollPosition.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .min_extent(Vec2::new(0.0, -200.0))
            .physics(ScrollPhysics::Clamping)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let mut wrappers = app
        .world_mut()
        .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
    let wrapper = wrappers
        .iter(app.world())
        .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
        .expect("content wrapper under the root");
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, -120.0);

    tick(&mut app, 0.016);
    let position = app.world().entity(root).get::<ScrollPosition>().unwrap();
    assert_eq!(position.0.y, 0.0, "ScrollPosition stays paint-clamped at 0");
    let transform = app
        .world()
        .entity(wrapper)
        .get::<UiTransform>()
        .expect("wrapper transform");
    assert_eq!(
        transform.translation.y,
        Val::Px(120.0),
        "the legal negative share paints through the wrapper"
    );

    // Next pass: adoption must not erase the painted share.
    tick(&mut app, 0.016);
    assert_eq!(
        state_of(&app, root).offset.y,
        -120.0,
        "the painted negative offset is not re-adopted away"
    );
}

#[test]
fn negative_offset_notification_carries_the_minimum_extent() {
    // WP-9 acceptance: the metrics snapshot reports the nonzero
    // minimum and a legal negative pixel position is not
    // overscroll.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .min_extent(Vec2::new(0.0, -200.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    let _ = app
        .world_mut()
        .resource_mut::<Messages<ScrollNotification>>()
        .drain()
        .collect::<Vec<_>>();

    app.world_mut()
        .write_message(bevy_ui_foundation::scroll::ScrollTo::jump(
            root,
            Vec2::new(0.0, -100.0),
        ));
    tick(&mut app, 0.01);
    let got: Vec<ScrollNotification> = app
        .world_mut()
        .resource_mut::<Messages<ScrollNotification>>()
        .drain()
        .collect();
    let updated = got
        .iter()
        .find_map(|n| match n {
            ScrollNotification::Updated { .. } => Some(*n),
            _ => None,
        })
        .expect("the jump emits Updated");
    let metrics = updated.metrics();
    assert_eq!(metrics.pixels, Vec2::new(0.0, -100.0));
    assert_eq!(metrics.min_extent, Vec2::new(0.0, -200.0));
    assert_eq!(metrics.max_extent, Vec2::new(0.0, 800.0));
    assert!(!metrics.out_of_range(), "legal negative is in range");
    assert_eq!(metrics.extent_before(), Vec2::new(0.0, 100.0));
    assert!(
        !got.iter()
            .any(|n| matches!(n, ScrollNotification::Overscroll { .. })),
        "a legal negative jump is not overscroll, got {got:?}"
    );

    // The snapshot type agrees when built by hand from the state.
    let snapshot = ScrollMetricsSnapshot::from_state(&state_of(&app, root), 1.0);
    assert_eq!(snapshot.min_extent.y, -200.0);
    assert_eq!(snapshot.pixels.y, -100.0);
}

fn handles_of(app: &App, root: Entity) -> TwoDimensionalHandles {
    *app.world()
        .entity(root)
        .get::<TwoDimensionalHandles>()
        .expect("two-dimensional handles reconciled onto the outer root")
}

#[test]
fn two_dimensional_composition_scrolls_both_axes_independently() {
    // FEHL-02 acceptance: outer vertical + inner horizontal, both
    // axes scroll independently, a vertical wheel over the inner
    // view reaches the outer axis (innermost-first leftover, with
    // the cross-axis component surviving in `remaining`).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = TwoDimensionalScrollView::new()
            .extents(Vec2::new(400.0, 300.0), Vec2::new(1_600.0, 1_200.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    let handles = handles_of(&app, root);
    assert_eq!(
        handles.vertical, root,
        "the outer root is the vertical view"
    );
    assert_ne!(handles.horizontal, root);
    assert_eq!(state_of(&app, root).axis, ScrollAxis::Vertical);
    assert_eq!(
        state_of(&app, handles.horizontal).axis,
        ScrollAxis::Horizontal,
        "the inner view is horizontal"
    );
    // Pinned extents split per axis: outer range 1200-300=900
    // vertically, inner range 1600-400=1200 horizontally.
    assert_eq!(state_of(&app, root).finite_max_offset().y, 900.0);
    assert_eq!(
        state_of(&app, handles.horizontal).finite_max_offset().x,
        1200.0
    );

    hover(&mut app, root);
    hover(&mut app, handles.horizontal);

    // Horizontal wheel notch (53px line step) drives the inner axis.
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 1.0,
        y: 0.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, handles.horizontal).offset.x, 53.0);
    assert_eq!(
        state_of(&app, root).offset.y,
        0.0,
        "the outer axis is untouched by a horizontal notch"
    );

    // Vertical notch over the inner view: the horizontal inner
    // view masks it out and the leftover reaches the outer axis.
    send_wheel(&mut app, -1.0);
    tick(&mut app, 0.01);
    assert_eq!(
        state_of(&app, root).offset.y,
        53.0,
        "vertical wheel reaches the outer view"
    );
    assert_eq!(
        state_of(&app, handles.horizontal).offset.x,
        53.0,
        "the inner axis did not move on a vertical notch"
    );
}

#[test]
fn two_dimensional_coupled_jump_drives_both_axes() {
    // FEHL-02's gekoppeltes ScrollTo: one helper, both handles,
    // x -> horizontal, y -> vertical.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = TwoDimensionalScrollView::new()
            .extents(Vec2::new(400.0, 300.0), Vec2::new(1_600.0, 1_200.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.01);
    let handles = handles_of(&app, root);

    // Queue the coupled jump through the public helper with a real
    // `MessageWriter` (one-shot system over the app's ScrollTo store).
    let result = app.world_mut().run_system_once(
        move |mut writer: bevy::ecs::message::MessageWriter<
            bevy_ui_foundation::scroll::ScrollTo,
        >| {
            jump_two_dimensional_scroll_to(&mut writer, handles, Vec2::new(120.0, 90.0));
        },
    );
    assert!(result.is_ok(), "helper system runs: {result:?}");
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, handles.horizontal).offset.x, 120.0);
    assert_eq!(state_of(&app, root).offset.y, 90.0);
}
