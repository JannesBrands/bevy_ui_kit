//! WP-8 virtualization tests (found-scroll-sliver WP-8: S-22 pixel
//! cache extent, S-23 physics builder + horizontal lists, S-24
//! occupied-position updates + keep-alive retention, F-09 fixed
//! virtual grid).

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

use bevy::camera::visibility::Visibility;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{Node, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    ScrollPhysics, ScrollViewState, VirtualGridState, VirtualListItemPosition, VirtualListState,
};

use super::common::{scroll_test_app, tick};
use super::{command_drag_end, command_drag_start, command_trigger_drag};

fn text_item(index: usize, commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
}

#[test]
fn cache_extent_derives_overscan_items_per_side() {
    // S-22 (Flutter `ScrollCacheExtent.viewport(0.8)`,
    // `rendering/viewport.dart:294-303`): 10px rows in an 800px
    // viewport cache 640px = 64 items per side; 200px rows cache
    // ceil(640/200) = 4.
    let mut small_rows = VirtualListState::new(1_000, 10.0, 800.0);
    assert_eq!(small_rows.effective_overscan(), 64);
    assert_eq!(small_rows.visible_range(), 0..144);
    small_rows.scroll_offset_px = 4_000.0;
    assert_eq!(small_rows.visible_range(), 336..544);

    let tall_rows = VirtualListState::new(1_000, 200.0, 800.0);
    assert_eq!(tall_rows.effective_overscan(), 4);
    assert_eq!(tall_rows.visible_range(), 0..8);
}

#[test]
fn explicit_overscan_overrides_pixel_cache() {
    // S-22 documented override priority: an explicit `overscan` wins
    // over the derived pixel cache, via the builder flag or a
    // non-default direct assignment.
    let mut state = VirtualListState::new(1_000, 10.0, 800.0);
    state.overscan = 2;
    assert_eq!(state.effective_overscan(), 2);
    assert_eq!(state.visible_range(), 0..82);

    let mut flagged = VirtualListState::new(1_000, 10.0, 800.0);
    flagged.overscan_is_explicit = true;
    assert_eq!(flagged.effective_overscan(), 3);
}

#[test]
fn cache_extent_falls_back_to_250px_at_zero_viewport() {
    // S-22 fallback (`rendering/viewport.dart:1818-1821`): with no
    // viewport extent the cache resolves to 250px (25 rows of 10px).
    let mut state = VirtualListState::new(1_000, 10.0, 0.0);
    assert_eq!(state.resolved_cache_extent_px(), 250.0);
    assert_eq!(state.effective_overscan(), 25);
    // A configured cache extent wins over both defaults.
    state.cache_extent_px = Some(100.0);
    assert_eq!(state.resolved_cache_extent_px(), 100.0);
}

#[test]
fn bouncing_physics_builder_applies_and_rubber_bands_list_drag() {
    // S-23: `physics()` wires into the spawned `ScrollViewState`
    // (previously hard-wired clamping, so a list could not bounce).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(100, 50.0, 200.0, text_item)
            .physics(ScrollPhysics::Bouncing)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .physics,
        ScrollPhysics::Bouncing
    );

    // Dragging down at the start rubber-bands past the edge instead
    // of clamping hard at 0.
    command_drag_start(&mut app, root);
    tick(&mut app, 0.01);
    command_trigger_drag(&mut app, root, Vec2::new(0.0, 50.0), Vec2::new(0.0, 50.0));
    let offset = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y;
    assert!(offset < -5.0, "bouncing drag overscrolls, got {offset}");

    // Release after the tracker stop-gap so no fling is seeded; the
    // rubber band then springs back on its own.
    tick(&mut app, 0.05);
    command_drag_end(&mut app, root, Vec2::new(0.0, 50.0));
    for _ in 0..30 {
        tick(&mut app, 0.05);
    }
    let settled = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y;
    assert!(
        settled.abs() < 2.0,
        "overscroll springs back, got {settled}"
    );
}

#[test]
fn horizontal_list_positions_rows_along_left() {
    // S-23 horizontal variant: spacer extends along X and rows
    // position at `left = index * extent`.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::horizontal(100, 50.0, 200.0, text_item)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let (third, content) = {
        let state = app.world().entity(root).get::<VirtualListState>().unwrap();
        assert_eq!(state.axis, ScrollAxis::Horizontal);
        (
            state.materialized[&3],
            state.content_entity.expect("spacer"),
        )
    };
    assert_eq!(
        app.world()
            .entity(third)
            .get::<VirtualListItemPosition>()
            .unwrap()
            .axis,
        ScrollAxis::Horizontal
    );
    let node = app.world().entity(third).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(150.0), "index 3 * 50px along X");
    assert_eq!(node.top, Val::Px(0.0));
    let spacer = app.world().entity(content).get::<Node>().unwrap();
    assert_eq!(spacer.width, Val::Px(5_000.0), "100 * 50px main extent");
}

#[test]
fn extent_change_updates_occupied_row_positions() {
    // S-24: changing `item_extent_px` repositions already-materialized
    // rows in the same reconcile (previously occupied entries were
    // skipped and kept stale offsets until recycled).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity =
            VirtualListView::new(100, 50.0, 200.0, text_item).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let row_two = app
        .world()
        .entity(root)
        .get::<VirtualListState>()
        .unwrap()
        .materialized[&2];
    assert_eq!(
        app.world().entity(row_two).get::<Node>().unwrap().top,
        Val::Px(100.0)
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualListState>()
        .unwrap()
        .item_extent_px = 25.0;
    app.update();

    let position = app
        .world()
        .entity(row_two)
        .get::<VirtualListItemPosition>()
        .unwrap();
    assert_eq!(position.item_extent_px, 25.0);
    assert_eq!(
        app.world().entity(row_two).get::<Node>().unwrap().top,
        Val::Px(50.0),
        "index 2 * new 25px extent, same frame"
    );
}

#[test]
fn extent_change_updates_occupied_row_size_and_keeps_host_size() {
    // Regression: the position system only wrote the main-axis size
    // into `Val::Auto` slots, so after the first pass stamped a
    // pixel height, an `item_extent_px` change repositioned the row
    // but froze its height at the old extent. The size must follow
    // system-written sizes while an explicit host pixel size stays.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity =
            VirtualListView::new(100, 50.0, 200.0, text_item).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let row_two = app
        .world()
        .entity(root)
        .get::<VirtualListState>()
        .unwrap()
        .materialized[&2];
    let node = app.world().entity(row_two).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(100.0));
    assert_eq!(node.height, Val::Px(50.0), "first pass writes the size");

    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualListState>()
        .unwrap()
        .item_extent_px = 25.0;
    app.update();

    let node = app.world().entity(row_two).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(50.0), "index 2 * new 25px extent");
    assert_eq!(
        node.height,
        Val::Px(25.0),
        "system-written row size follows the extent change"
    );

    // An explicit host pixel size is not the system's write and must
    // survive the next extent change untouched.
    app.world_mut()
        .entity_mut(row_two)
        .get_mut::<Node>()
        .unwrap()
        .height = Val::Px(999.0);
    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualListState>()
        .unwrap()
        .item_extent_px = 10.0;
    app.update();

    let node = app.world().entity(row_two).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(20.0), "index 2 * new 10px extent");
    assert_eq!(node.height, Val::Px(999.0), "host pixel size is protected");
}

#[test]
fn extent_change_updates_occupied_column_size_horizontal() {
    // Horizontal twin of the vertical regression above: the width
    // stamped on the first pass must follow the extent change.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::horizontal(100, 50.0, 200.0, text_item)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let third = app
        .world()
        .entity(root)
        .get::<VirtualListState>()
        .unwrap()
        .materialized[&3];
    let node = app.world().entity(third).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(150.0));
    assert_eq!(node.width, Val::Px(50.0), "first pass writes the size");

    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualListState>()
        .unwrap()
        .item_extent_px = 25.0;
    app.update();

    let node = app.world().entity(third).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(75.0), "index 3 * new 25px extent");
    assert_eq!(
        node.width,
        Val::Px(25.0),
        "system-written column size follows the extent change"
    );
}

#[test]
fn grid_extent_change_updates_cell_size_and_keeps_host_size() {
    // Grid twin of the list regression: both the row (height) and
    // column (width) sizes stamped on the first pass were frozen by
    // the `Val::Auto` gate; both must follow extent changes, while
    // an explicit host size stays protected.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualGridView::new(100, 4, 50.0, 100.0, 200.0, text_item)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let sixth = app
        .world()
        .entity(root)
        .get::<VirtualGridState>()
        .unwrap()
        .materialized[&6];
    let node = app.world().entity(sixth).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(100.0));
    assert_eq!(node.height, Val::Px(50.0));

    {
        let mut state = app.world_mut().get_mut::<VirtualGridState>(root).unwrap();
        state.row_extent_px = 25.0;
        state.column_extent_px = 40.0;
    }
    app.update();

    let node = app.world().entity(sixth).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(25.0), "row 1 * new 25px row extent");
    assert_eq!(node.left, Val::Px(80.0), "column 2 * new 40px extent");
    assert_eq!(node.height, Val::Px(25.0), "cell height follows");
    assert_eq!(node.width, Val::Px(40.0), "cell width follows");

    app.world_mut()
        .entity_mut(sixth)
        .get_mut::<Node>()
        .unwrap()
        .height = Val::Px(999.0);
    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualGridState>()
        .unwrap()
        .row_extent_px = 10.0;
    app.update();

    let node = app.world().entity(sixth).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(10.0), "row 1 * new 10px row extent");
    assert_eq!(node.height, Val::Px(999.0), "host pixel size is protected");
}

#[derive(Component)]
struct HostMark(usize);

#[test]
fn keep_alive_retains_entity_and_host_state_out_of_range() {
    // S-24: a retained row leaving the range hides
    // (`Visibility::Hidden`; Bevy 0.20 `Display` is a Node field, not
    // a component) instead of despawning — same entity, host
    // component intact — and reappears when scrolled back.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(100, 50.0, 200.0, |index, commands, parent| {
            let entity = text_item(index, commands, parent);
            commands.entity(entity).insert(HostMark(index));
            entity
        })
        .overscan(0)
        .keep_alive_max(10)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let first = app
        .world()
        .entity(root)
        .get::<VirtualListState>()
        .unwrap()
        .materialized[&0];

    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualListState>()
        .unwrap()
        .scroll_offset_px = 500.0;
    app.update();

    let state = app.world().entity(root).get::<VirtualListState>().unwrap();
    assert_eq!(
        state.materialized.get(&0),
        Some(&first),
        "retained row stays materialized"
    );
    assert_eq!(
        app.world().entity(first).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "retained row is hidden"
    );
    assert_eq!(
        app.world()
            .entity(first)
            .get::<HostMark>()
            .map(|mark| mark.0),
        Some(0),
        "host component state survives retention"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualListState>()
        .unwrap()
        .scroll_offset_px = 0.0;
    app.update();
    assert_eq!(
        app.world()
            .entity(root)
            .get::<VirtualListState>()
            .unwrap()
            .materialized[&0],
        first,
        "re-entry reuses the retained entity"
    );
    assert_eq!(
        app.world().entity(first).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "re-entry restores visibility"
    );
}

#[test]
fn grid_range_math_covers_rows_times_columns() {
    // F-09: 4 columns, 50px rows, 200px viewport; cache rows
    // ceil(160/50) = 4 per side.
    let mut grid = VirtualGridState::new(100, 4, 50.0, 100.0, 200.0);
    assert_eq!(grid.row_count(), 25);
    assert_eq!(grid.effective_overscan_rows(), 4);
    assert_eq!(grid.visible_range(), 0..32);
    grid.scroll_offset_px = 500.0;
    assert_eq!(grid.visible_range(), 24..72);
    assert_eq!(grid.row_column(6), (1, 2));

    // A short final row clamps to the total count.
    let short = VirtualGridState::new(10, 4, 50.0, 100.0, 200.0);
    assert_eq!(short.visible_range(), 0..10);
}

#[test]
fn grid_spawns_cells_at_2d_positions_with_physics_builder() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualGridView::new(100, 4, 50.0, 100.0, 200.0, text_item)
            .physics(ScrollPhysics::Bouncing)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .physics,
        ScrollPhysics::Bouncing,
        "grid physics builder wires like the list's"
    );
    let sixth = app
        .world()
        .entity(root)
        .get::<VirtualGridState>()
        .unwrap()
        .materialized[&6];
    let node = app.world().entity(sixth).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(50.0), "row 1 * 50px");
    assert_eq!(node.left, Val::Px(200.0), "column 2 * 100px");
}

#[test]
fn virtual_list_whose_viewport_equals_its_content_does_not_scroll() {
    // 100 * 72.7 is not exactly representable in f32 and rounds down.
    let mut state = VirtualListState::new(100, 72.7, 0.0);
    state.set_viewport_extent(100.0 * 72.7);
    assert_eq!(state.max_scroll().to_bits(), 0.0_f32.to_bits());
    assert_eq!(state.scroll_by(10.0).to_bits(), 0.0_f32.to_bits());
}
