//! Virtual list tests, split from `scroll_and_virtual`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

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
use bevy::ui::{Node, PositionType, ScrollPosition, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    ScrollPhysics, ScrollViewState, VirtualListItemPosition, VirtualListState,
};

use super::common::scroll_test_app;
use super::send_wheel;

#[test]
fn virtual_list_materializes_under_40_items_for_1000_entries_and_clamps_on_shrink() {
    let mut app = scroll_test_app();
    let list_entity = {
        let mut commands = app.world_mut().commands();
        let e = VirtualListView::new(1_000, 48.0, 600.0, |index, commands, parent| {
            UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
        })
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        e
    };

    app.update();

    // SC-003: < 40 active item subtrees materialized for 1,000 items.
    {
        let state = app
            .world()
            .entity(list_entity)
            .get::<VirtualListState>()
            .unwrap();
        assert!(
            state.materialized.len() < 40,
            "expected < 40 materialized items, got {}",
            state.materialized.len()
        );
        assert!(!state.materialized.is_empty());
    }

    // Scroll deep into the list (around item 500) and verify bounded window.
    let _ = app
        .world_mut()
        .entity_mut(list_entity)
        .get_mut::<VirtualListState>()
        .unwrap()
        .scroll_by(24_000.0);
    app.update();

    {
        let state = app
            .world()
            .entity(list_entity)
            .get::<VirtualListState>()
            .unwrap();
        assert!(state.materialized.len() < 40);
        assert!(state.materialized.contains_key(&500));
        assert!(!state.materialized.contains_key(&0));
    }

    // Edge case: shrink total_count to 0 -> offset clamps to 0 and all items despawn cleanly.
    app.world_mut()
        .entity_mut(list_entity)
        .get_mut::<VirtualListState>()
        .unwrap()
        .set_total_count(0);
    app.update();

    let state = app
        .world()
        .entity(list_entity)
        .get::<VirtualListState>()
        .unwrap();
    assert_eq!(state.scroll_offset_px, 0.0);
    assert!(state.materialized.is_empty());
}

#[test]
fn virtual_list_positions_rows_at_index_times_extent() {
    let mut app = scroll_test_app();
    let list_entity = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(1_000, 48.0, 480.0, |index, commands, parent| {
            UiText::new(format!("Entry {index:04}")).spawn_into(commands, Some(parent))
        })
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let state = app
        .world()
        .entity(list_entity)
        .get::<VirtualListState>()
        .unwrap();
    assert_eq!(
        state.viewport_extent_px, 480.0,
        "the explicit viewport must survive until layout measures one"
    );

    // The content spacer carries the full virtual height.
    let content = state.content_entity.expect("content spacer entity");
    let content_node = app.world().entity(content).get::<Node>().unwrap();
    assert_eq!(content_node.height, Val::Px(1_000.0 * 48.0));

    let mut rows: Vec<(usize, Entity)> = state
        .materialized
        .iter()
        .map(|(index, entity)| (*index, *entity))
        .collect();
    rows.sort_unstable();
    assert!(!rows.is_empty());

    for (index, entity) in rows {
        let node = app.world().entity(entity).get::<Node>().unwrap();
        assert_eq!(node.position_type, PositionType::Absolute);
        assert_eq!(node.top, Val::Px(index as f32 * 48.0));
        assert_eq!(node.left, Val::Px(0.0));
        assert!(
            app.world()
                .entity(entity)
                .contains::<VirtualListItemPosition>()
        );
    }
}

#[test]
fn virtual_list_scrolls_with_mouse_wheel_and_stays_positioned() {
    let mut app = scroll_test_app();
    let list_entity = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(1_000, 48.0, 480.0, |index, commands, parent| {
            UiText::new(format!("Entry {index:04}")).spawn_into(commands, Some(parent))
        })
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    // 5 wheel lines * 53 px = 265 px.
    send_wheel(&mut app, -5.0);
    app.update();
    app.update();

    let state = app
        .world()
        .entity(list_entity)
        .get::<VirtualListState>()
        .unwrap();
    assert!((state.scroll_offset_px - 265.0).abs() < 1e-3);
    assert!(state.materialized.contains_key(&9));
    // WP-8/S-22: the pixel cache (0.8 * 480 = 384px = 8 rows of 48px
    // per side) now keeps row 0 materialized at this offset — first
    // visible row is 5, cache start saturates at 0.
    assert!(state.materialized.contains_key(&0));

    let scroll = app
        .world()
        .entity(list_entity)
        .get::<ScrollViewState>()
        .unwrap();
    assert!((scroll.offset.y - 265.0).abs() < 1e-3);
    let position = app
        .world()
        .entity(list_entity)
        .get::<ScrollPosition>()
        .unwrap();
    assert!((position.y - 265.0).abs() < 1e-3);

    for (index, entity) in &state.materialized {
        let node = app.world().entity(*entity).get::<Node>().unwrap();
        assert_eq!(
            node.top,
            Val::Px(*index as f32 * 48.0),
            "row {index} must stay at index * item_extent"
        );
    }
}

#[test]
fn virtual_list_wheel_scroll_clamps_at_the_end() {
    let mut app = scroll_test_app();
    let list_entity = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(10, 48.0, 480.0, |index, commands, parent| {
            UiText::new(format!("Row {index}")).spawn_into(commands, Some(parent))
        })
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    // Content 480 == viewport 480, so nothing can scroll.
    send_wheel(&mut app, -10.0);
    app.update();

    let state = app
        .world()
        .entity(list_entity)
        .get::<VirtualListState>()
        .unwrap();
    assert_eq!(state.scroll_offset_px, 0.0);
    assert!(state.materialized.contains_key(&0));
}

#[test]
fn virtual_list_keeps_a_bounded_window_for_10k_rows() {
    let mut app = scroll_test_app();
    let list = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(10_000, 48.0, 480.0, |index, commands, parent| {
            UiText::new(format!("Row {index}")).spawn_into(commands, Some(parent))
        })
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let state = app.world().entity(list).get::<VirtualListState>().unwrap();
    assert!(state.materialized.len() < 40);
    assert!((state.max_scroll() - (10_000.0 * 48.0 - 480.0)).abs() < 1e-3);

    let _ = app
        .world_mut()
        .entity_mut(list)
        .get_mut::<VirtualListState>()
        .unwrap()
        .scroll_by(240_000.0);
    app.update();

    let state = app.world().entity(list).get::<VirtualListState>().unwrap();
    assert!(
        state.materialized.len() < 40,
        "window must stay bounded for 10k rows, got {}",
        state.materialized.len()
    );
    assert!(state.materialized.contains_key(&5_000));
    assert!(!state.materialized.contains_key(&0));
}

/// #423: like Flutter's `ScrollView`, a vertical list without physics of
/// its own takes a drag even when its content fits.
#[test]
fn a_fitting_vertical_list_is_draggable_unless_physics_are_set() {
    let mut app = scroll_test_app();
    let always = |app: &mut App, list: VirtualListView| {
        let entity = {
            let mut commands = app.world_mut().commands();
            list.spawn_into(&mut commands, None)
        };
        app.world_mut().flush();
        app.update();
        app.world()
            .get::<ScrollViewState>(entity)
            .expect("scroll state")
            .always_scrollable
    };
    let list = || {
        VirtualListView::new(1, 50.0, 200.0, |_, commands, parent| {
            UiText::new("row").spawn_into(commands, Some(parent))
        })
    };
    assert!(always(&mut app, list()));
    assert!(!always(&mut app, list().physics(ScrollPhysics::Clamping)));
    let sideways = VirtualListView::horizontal(1, 50.0, 200.0, |_, commands, parent| {
        UiText::new("row").spawn_into(commands, Some(parent))
    });
    assert!(!always(&mut app, sideways));
}
