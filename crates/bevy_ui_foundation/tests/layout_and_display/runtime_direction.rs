//! Runtime directionality sync tests (WP-28-1/C-L05).
//!
//! Flutter's `Directionality` (`widgets/basic.dart:177-207`) changes the
//! layout of existing `Row`/`Wrap`/`Stack`/`Table`/`Padding` subtrees
//! when the inherited direction changes. Here the runtime component
//! [`UiDirectionality`] on an ancestor plays that role; the sync runs in
//! `UiSystems::PostLayout`, so widget queries update after one frame
//! and layout geometry after the following layout pass.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::ecs::entity::Entity;
use bevy::ui::{AlignItems, FlexDirection, FlexWrap, InlineDirection, JustifyContent, Node, Val};
use bevy_ui_foundation::layout::TableNode;
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, component_of, global_centre, node, px, test_app, test_app_with_ui,
};

fn spawn_under(app: &mut bevy::app::App, host: Entity, element: impl IntoUiElement) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = element.spawn_into(&mut commands, Some(host));
    drop(commands);
    app.world_mut().flush();
    entity
}

fn set_host_direction(app: &mut bevy::app::App, host: Entity, direction: TextDirection) {
    let mut marker = app
        .world_mut()
        .get_mut::<UiDirectionality>(host)
        .expect("UiDirectionality host");
    marker.direction = direction;
}

fn settle(app: &mut bevy::app::App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

#[test]
fn runtime_ui_directionality_updates_row_column_and_wrap() {
    let mut app = test_app();
    let host = app
        .world_mut()
        .spawn((Node::default(), UiDirectionality::ltr()))
        .id();
    let row = spawn_under(&mut app, host, Row::new());
    let column = spawn_under(&mut app, host, Column::new());
    let wrap = spawn_under(&mut app, host, Wrap::new());
    let vertical_wrap = spawn_under(&mut app, host, Wrap::new().direction(Axis::Vertical));
    let explicit_ltr = spawn_under(
        &mut app,
        host,
        Row::new().text_direction(TextDirection::Ltr),
    );

    app.update();
    assert_eq!(node(&app, row).direction, InlineDirection::Ltr);
    assert_eq!(node(&app, column).direction, InlineDirection::Ltr);
    assert_eq!(node(&app, wrap).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, wrap).flex_wrap, FlexWrap::Wrap);
    assert_eq!(
        node(&app, vertical_wrap).flex_direction,
        FlexDirection::Column
    );
    assert_eq!(node(&app, vertical_wrap).flex_wrap, FlexWrap::Wrap);

    set_host_direction(&mut app, host, TextDirection::Rtl);
    app.update();

    assert_eq!(node(&app, row).direction, InlineDirection::Rtl);
    assert_eq!(node(&app, column).direction, InlineDirection::Rtl);
    assert_eq!(node(&app, row).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, wrap).flex_direction, FlexDirection::RowReverse);
    assert_eq!(node(&app, wrap).flex_wrap, FlexWrap::Wrap);
    // Vertical wrap under RTL flips the cross (run) axis (`rendering/wrap.dart:594`).
    assert_eq!(
        node(&app, vertical_wrap).flex_direction,
        FlexDirection::Column
    );
    assert_eq!(node(&app, vertical_wrap).flex_wrap, FlexWrap::WrapReverse);
    // Explicit widget direction always wins over the runtime ancestor.
    assert_eq!(node(&app, explicit_ltr).direction, InlineDirection::Ltr);

    set_host_direction(&mut app, host, TextDirection::Ltr);
    app.update();

    assert_eq!(node(&app, row).direction, InlineDirection::Ltr);
    assert_eq!(node(&app, column).direction, InlineDirection::Ltr);
    assert_eq!(node(&app, wrap).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, wrap).flex_wrap, FlexWrap::Wrap);
    assert_eq!(node(&app, vertical_wrap).flex_wrap, FlexWrap::Wrap);
}

#[test]
fn runtime_ui_directionality_updates_stack_padding_and_positioned() {
    let mut app = test_app();
    let host = app
        .world_mut()
        .spawn((Node::default(), UiDirectionality::ltr()))
        .id();
    let stack = spawn_under(&mut app, host, Stack::new());
    let indexed = spawn_under(&mut app, host, IndexedStack::new(0));
    let padding = spawn_under(&mut app, host, Padding::directional(10.0, 1.0, 20.0, 2.0));
    let positioned = spawn_under(
        &mut app,
        host,
        Positioned::new().start(Val::Px(4.0)).end(Val::Px(6.0)),
    );

    app.update();
    assert_eq!(node(&app, stack).justify_content, JustifyContent::Start);
    assert_eq!(node(&app, stack).align_items, AlignItems::Start);
    assert_eq!(node(&app, indexed).justify_content, JustifyContent::Start);
    let padding_node = node(&app, padding);
    assert_eq!(padding_node.padding.left, Val::Px(10.0));
    assert_eq!(padding_node.padding.right, Val::Px(20.0));
    assert_eq!(padding_node.padding.top, Val::Px(1.0));
    assert_eq!(padding_node.padding.bottom, Val::Px(2.0));
    let positioned_node = node(&app, positioned);
    assert_eq!(positioned_node.left, Val::Px(4.0));
    assert_eq!(positioned_node.right, Val::Px(6.0));

    set_host_direction(&mut app, host, TextDirection::Rtl);
    app.update();

    // Stack default `AlignmentDirectional.topStart` mirrors to top-right.
    assert_eq!(node(&app, stack).justify_content, JustifyContent::End);
    assert_eq!(node(&app, stack).align_items, AlignItems::Start);
    assert_eq!(node(&app, indexed).justify_content, JustifyContent::End);
    let padding_node = node(&app, padding);
    assert_eq!(padding_node.padding.left, Val::Px(20.0));
    assert_eq!(padding_node.padding.right, Val::Px(10.0));
    assert_eq!(padding_node.padding.top, Val::Px(1.0));
    assert_eq!(padding_node.padding.bottom, Val::Px(2.0));
    let positioned_node = node(&app, positioned);
    assert_eq!(positioned_node.left, Val::Px(6.0));
    assert_eq!(positioned_node.right, Val::Px(4.0));

    set_host_direction(&mut app, host, TextDirection::Ltr);
    app.update();

    assert_eq!(node(&app, stack).justify_content, JustifyContent::Start);
    assert_eq!(node(&app, stack).align_items, AlignItems::Start);
    let padding_node = node(&app, padding);
    assert_eq!(padding_node.padding.left, Val::Px(10.0));
    assert_eq!(padding_node.padding.right, Val::Px(20.0));
    let positioned_node = node(&app, positioned);
    assert_eq!(positioned_node.left, Val::Px(4.0));
    assert_eq!(positioned_node.right, Val::Px(6.0));
}

#[test]
fn runtime_ui_directionality_updates_stack_custom_alignment_offsets() {
    let mut app = test_app_with_ui();
    let host = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(200.0),
                height: Val::Px(100.0),
                ..Node::default()
            },
            UiDirectionality::ltr(),
        ))
        .id();
    let stack = spawn_under(
        &mut app,
        host,
        Stack::new()
            .size_px(200.0, 100.0)
            .alignment_directional(AlignmentDirectional::custom(0.2, 0.6))
            .child(Container::new().size_px(50.0, 50.0)),
    );
    let child = children_of(&app, stack)[0];

    settle(&mut app, 4);
    let ltr_node = node(&app, child);
    assert_close(px(ltr_node.left), 90.0, 1.0, "LTR directional custom left");
    assert_close(px(ltr_node.top), 40.0, 1.0, "LTR directional custom top");

    set_host_direction(&mut app, host, TextDirection::Rtl);
    settle(&mut app, 4);

    // RTL mirrors `AlignmentDirectional(x, y)` to `Alignment(-x, y)`:
    // (200 - 50) * (1 - 0.2) / 2 = 60.
    let rtl_node = node(&app, child);
    assert_close(px(rtl_node.left), 60.0, 1.0, "RTL directional custom left");
    assert_close(px(rtl_node.top), 40.0, 1.0, "RTL directional custom top");
}

#[test]
fn runtime_ui_directionality_reverses_existing_table_columns() {
    let mut app = test_app();
    let host = app
        .world_mut()
        .spawn((Node::default(), UiDirectionality::ltr()))
        .id();
    let table = spawn_under(
        &mut app,
        host,
        Table::new()
            .column_width(TableColumnWidth::Fixed(100.0))
            .column_width(TableColumnWidth::Fixed(50.0))
            .row(
                TableRow::new()
                    .child(Container::new().w_px(20.0))
                    .child(Container::new().w_px(30.0)),
            ),
    );
    let cells = children_of(&app, table);
    assert_eq!(cells.len(), 2);
    let logical_first = cells[0];
    let logical_second = cells[1];

    app.update();
    assert_eq!(
        node(&app, table).grid_template_columns,
        vec![
            bevy::ui::RepeatedGridTrack::px(1_u16, 100.0),
            bevy::ui::RepeatedGridTrack::px(1_u16, 50.0),
        ]
    );
    assert_eq!(
        component_of::<TableNode>(&app, table).columns,
        vec![
            TableColumnWidth::Fixed(100.0),
            TableColumnWidth::Fixed(50.0),
        ]
    );

    set_host_direction(&mut app, host, TextDirection::Rtl);
    app.update();

    assert_eq!(
        node(&app, table).grid_template_columns,
        vec![
            bevy::ui::RepeatedGridTrack::px(1_u16, 50.0),
            bevy::ui::RepeatedGridTrack::px(1_u16, 100.0),
        ],
        "RTL reverses the physical grid tracks"
    );
    assert_eq!(
        component_of::<TableNode>(&app, table).columns,
        vec![
            TableColumnWidth::Fixed(50.0),
            TableColumnWidth::Fixed(100.0),
        ],
        "RTL reverses the physical column policies"
    );
    let rtl_cells = children_of(&app, table);
    assert_eq!(rtl_cells, vec![logical_second, logical_first]);

    set_host_direction(&mut app, host, TextDirection::Ltr);
    app.update();

    assert_eq!(
        node(&app, table).grid_template_columns,
        vec![
            bevy::ui::RepeatedGridTrack::px(1_u16, 100.0),
            bevy::ui::RepeatedGridTrack::px(1_u16, 50.0),
        ]
    );
    assert_eq!(
        children_of(&app, table),
        vec![logical_first, logical_second]
    );
}

#[test]
fn missing_direction_at_spawn_is_not_frozen_to_ltr() {
    let mut app = test_app();
    let host = app.world_mut().spawn(Node::default()).id();
    let row = spawn_under(&mut app, host, Row::new());
    let padding = spawn_under(&mut app, host, Padding::directional(10.0, 1.0, 20.0, 2.0));

    app.update();
    // Documented standalone fallback: LTR without a scope, no assert.
    assert_eq!(node(&app, row).direction, InlineDirection::Ltr);
    assert_eq!(node(&app, padding).padding.left, Val::Px(10.0));

    // Adding a runtime `UiDirectionality` ancestor later reaches the
    // existing nodes instead of leaving them frozen at LTR.
    app.world_mut()
        .entity_mut(host)
        .insert(UiDirectionality::rtl());
    app.update();
    assert_eq!(node(&app, row).direction, InlineDirection::Rtl);
    assert_eq!(node(&app, padding).padding.left, Val::Px(20.0));
    assert_eq!(node(&app, padding).padding.right, Val::Px(10.0));

    // Removing it restores the spawn-time fallback.
    app.world_mut()
        .entity_mut(host)
        .remove::<UiDirectionality>();
    app.update();
    assert_eq!(node(&app, row).direction, InlineDirection::Ltr);
    assert_eq!(node(&app, padding).padding.left, Val::Px(10.0));
    assert_eq!(node(&app, padding).padding.right, Val::Px(20.0));
}

#[test]
fn runtime_directionality_flips_existing_row_and_stack_geometry() {
    let mut app = test_app_with_ui();
    let host = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(200.0),
                height: Val::Px(200.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                ..Node::default()
            },
            UiDirectionality::ltr(),
        ))
        .id();
    let row = spawn_under(
        &mut app,
        host,
        Row::new()
            .size_px(100.0, 20.0)
            .main_axis_alignment(MainAxisAlignment::Start)
            .child(Container::new().size_px(20.0, 10.0)),
    );
    let stack = spawn_under(
        &mut app,
        host,
        Stack::new()
            .size_px(100.0, 50.0)
            .child(Container::new().size_px(20.0, 10.0)),
    );
    let row_child = children_of(&app, row)[0];
    let stack_child = children_of(&app, stack)[0];

    settle(&mut app, 3);
    assert_close(
        global_centre(&app, row_child).x - global_centre(&app, row).x,
        -40.0,
        1.0,
        "LTR row first child sits at the left edge",
    );
    assert_close(
        global_centre(&app, stack_child).x - global_centre(&app, stack).x,
        -40.0,
        1.0,
        "LTR stack topStart sits at the left edge",
    );

    set_host_direction(&mut app, host, TextDirection::Rtl);
    settle(&mut app, 3);

    assert_close(
        global_centre(&app, row_child).x - global_centre(&app, row).x,
        40.0,
        1.0,
        "RTL row first child moves to the right edge",
    );
    assert_close(
        global_centre(&app, stack_child).x - global_centre(&app, stack).x,
        40.0,
        1.0,
        "RTL stack topStart mirrors to the right edge",
    );
}
