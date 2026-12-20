//! 10,000-item virtualization test for Material Design 3 lists.
//!
//! The test proves that a virtualized [`Md3List`] materializes only the
//! items inside the visible window plus overscan, and that the window follows
//! the scroll offset without ever spawning the full logical list.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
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
use common::{children_of, spawn_tree, test_app};

use bevy::app::App;
use bevy::ecs::entity::Entity;

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::containment::{Md3List, Md3ListItemIndex, ONE_LINE_HEIGHT_DP};
use bevy_ui_material::core::layout::{Md3ScrollViewport, Md3VirtualListState};

const TOTAL_ITEMS: usize = 10_000;
const OVERSCAN: usize = 4;
const VIEWPORT_HEIGHT: f32 = 560.0;

/// Spawns a virtualized list at `scroll_offset_dp`.
fn spawn_virtual_list(app: &mut App, scroll_offset_dp: f32) -> Entity {
    let theme = Md3Theme::default();
    let mut list = Entity::PLACEHOLDER;
    let _root = spawn_tree(app, |parent| {
        list = Md3List::new()
            .virtualized(TOTAL_ITEMS, ONE_LINE_HEIGHT_DP, OVERSCAN)
            .viewport_height(VIEWPORT_HEIGHT)
            .scroll_offset(scroll_offset_dp)
            .spawn(parent, &theme);
    });
    list
}

/// Collects the logical indices of all materialized list items.
fn item_indices(app: &mut App, list: Entity) -> Vec<usize> {
    let children = children_of(app, list);
    let world = app.world_mut();
    let mut query = world.query::<&Md3ListItemIndex>();
    let world = &*world;
    children
        .iter()
        .filter_map(|child| query.get(world, *child).ok().map(|index| index.0))
        .collect()
}

#[test]
fn ten_thousand_items_materialize_only_the_visible_window() {
    let mut app = test_app();
    let list = spawn_virtual_list(&mut app, 0.0);

    let state = app
        .world()
        .get::<Md3VirtualListState>(list)
        .cloned()
        .expect("virtual list state");
    assert_eq!(state.total_items, TOTAL_ITEMS);
    assert_eq!(state.item_height_dp, ONE_LINE_HEIGHT_DP);
    assert_eq!(state.overscan, OVERSCAN);
    assert_eq!(state.content_height_dp(), 560_000.0);
    assert_eq!(state.visible_range, 0..14);

    let indices = item_indices(&mut app, list);
    assert_eq!(indices.len(), 14);
    assert_eq!(indices.first().copied(), Some(0));
    assert_eq!(indices.last().copied(), Some(13));
    assert!(
        indices.len() < TOTAL_ITEMS / 100,
        "windowed list must not materialize thousands of items"
    );

    let children = children_of(&app, list);
    assert!(
        children.len() <= 64,
        "expected O(visible_window) entities, got {}",
        children.len()
    );

    let viewport = *app
        .world()
        .get::<Md3ScrollViewport>(list)
        .expect("scroll viewport");
    assert_eq!(viewport.content_size.y, 560_000.0);
    assert_eq!(viewport.offset.y, 0.0);
}

#[test]
fn scrolling_moves_the_window_and_keeps_the_entity_count_bounded() {
    let mut app = test_app();
    let offset_dp = 50_000.0;
    let list = spawn_virtual_list(&mut app, offset_dp);

    let state = app
        .world()
        .get::<Md3VirtualListState>(list)
        .cloned()
        .expect("virtual list state");
    assert_eq!(state.visible_range, 888..906);

    let indices = item_indices(&mut app, list);
    assert_eq!(indices.len(), 18);
    assert_eq!(indices.first().copied(), Some(888));
    assert_eq!(indices.last().copied(), Some(905));
    assert!(
        indices.windows(2).all(|pair| pair[0] + 1 == pair[1]),
        "window must be contiguous"
    );
    assert!(indices.len() < 64);

    let viewport = *app
        .world()
        .get::<Md3ScrollViewport>(list)
        .expect("scroll viewport");
    assert_eq!(viewport.offset.y, offset_dp);
}

#[test]
fn window_clamps_at_the_end_of_the_logical_list() {
    let mut app = test_app();
    let list = spawn_virtual_list(&mut app, 559_000.0);

    let state = app
        .world()
        .get::<Md3VirtualListState>(list)
        .cloned()
        .expect("virtual list state");
    assert_eq!(state.visible_range, 9_978..9_996);

    let indices = item_indices(&mut app, list);
    assert_eq!(indices.len(), 18);
    assert_eq!(indices.first().copied(), Some(9_978));
    assert_eq!(indices.last().copied(), Some(9_995));
    assert!(indices.iter().all(|index| *index < TOTAL_ITEMS));
}

#[test]
fn recompute_visible_is_pure_and_bounded() {
    let mut state = Md3VirtualListState::new(TOTAL_ITEMS, ONE_LINE_HEIGHT_DP, OVERSCAN);

    state.recompute_visible(0.0, VIEWPORT_HEIGHT);
    assert_eq!(state.visible_range, 0..14);

    state.recompute_visible(50_000.0, VIEWPORT_HEIGHT);
    assert_eq!(state.visible_range, 888..906);

    state.recompute_visible(f32::INFINITY, VIEWPORT_HEIGHT);
    assert!(state.visible_range.is_empty());
}
