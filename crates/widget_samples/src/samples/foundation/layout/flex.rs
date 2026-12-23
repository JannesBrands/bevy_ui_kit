//! Flex/layout container samples FND-L01..FND-L12.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, FlexDirection, JustifyContent, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{FlexContainerNode, GestureActivated, StackNode};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Demonstrates `Row`, a horizontal flex container, cycling the main-axis alignment.
pub(super) fn sample_row(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Row",
        "Horizontal flex container; click the button to cycle main-axis alignment.",
    );
    let holder = panel(cx, page, 320.0, 124.0);
    let row = Row::new()
        .w_full()
        .h_px(64.0)
        .spacing(8.0)
        .padding(6.0)
        .rounded(8.0)
        .bg(PANEL_LIGHT)
        .main_axis_alignment(MainAxisAlignment::Start)
        .spawn_into(cx.commands, Some(holder));
    for (label, color) in [("A", ACCENT), ("B", ACCENT2), ("C", ACCENT3)] {
        tile(cx, row, label, color);
    }
    let button = button(cx, holder, "Cycle alignment");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(row) {
                node.justify_content = match node.justify_content {
                    JustifyContent::FlexStart => JustifyContent::Center,
                    JustifyContent::Center => JustifyContent::FlexEnd,
                    JustifyContent::FlexEnd => JustifyContent::SpaceBetween,
                    JustifyContent::SpaceBetween => JustifyContent::SpaceAround,
                    _ => JustifyContent::FlexStart,
                };
            }
        },
    );
}

/// Demonstrates `Column`, a vertical flex container, cycling the main-axis distribution.
pub(super) fn sample_column(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Column",
        "Vertical flex container; click to cycle the main-axis distribution.",
    );
    let holder = panel(cx, page, 280.0, 196.0);
    let column = Column::new()
        .w_full()
        .h_px(104.0)
        .spacing(6.0)
        .padding(6.0)
        .rounded(8.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    for (label, color) in [("Top", ACCENT), ("Middle", ACCENT2), ("Bottom", ACCENT3)] {
        tile_wh(cx, column, 100.0, 24.0, label, color);
    }
    let button = button(cx, holder, "Cycle alignment");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(column) {
                node.justify_content = match node.justify_content {
                    JustifyContent::FlexStart => JustifyContent::Center,
                    JustifyContent::Center => JustifyContent::FlexEnd,
                    JustifyContent::FlexEnd => JustifyContent::SpaceBetween,
                    _ => JustifyContent::FlexStart,
                };
            }
        },
    );
}

/// Demonstrates `Flex` and toggles it between row and column directions.
pub(super) fn sample_flex(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Flex",
        "Direction-agnostic flex container; click to toggle between row and column.",
    );
    let holder = panel(cx, page, 320.0, 190.0);
    let flex_box = Flex::new(FlexDirection::Row)
        .w_full()
        .h_px(104.0)
        .gap(8.0)
        .padding(8.0)
        .rounded(8.0)
        .bg(PANEL_LIGHT)
        .main_axis_alignment(MainAxisAlignment::Start)
        .spawn_into(cx.commands, Some(holder));
    for (label, color) in [("One", ACCENT), ("Two", ACCENT2), ("Three", ACCENT3)] {
        tile_wh(cx, flex_box, 64.0, 30.0, label, color);
    }
    let button = button(cx, holder, "Toggle direction");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<(&mut Node, &mut FlexContainerNode)>| {
            if let Ok((mut node, mut marker)) = boxes.get_mut(flex_box) {
                let to_column = matches!(
                    node.flex_direction,
                    FlexDirection::Row | FlexDirection::RowReverse
                );
                let next = if to_column {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                };
                node.flex_direction = next;
                marker.direction = next;
                node.column_gap = if to_column {
                    Val::Px(0.0)
                } else {
                    Val::Px(8.0)
                };
                node.row_gap = if to_column {
                    Val::Px(8.0)
                } else {
                    Val::Px(0.0)
                };
            }
        },
    );
}

/// Demonstrates `Expanded` children filling the main axis while cycling their flex weights.
pub(super) fn sample_expanded(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Expanded",
        "Expanded children fill the main axis; click to cycle their flex weights.",
    );
    let holder = panel(cx, page, 340.0, 170.0);
    let row = Row::new()
        .w_full()
        .h_px(58.0)
        .spacing(8.0)
        .padding(6.0)
        .rounded(8.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let mut expanded = Vec::new();
    for (index, color) in [ACCENT, ACCENT2, ACCENT3].into_iter().enumerate() {
        let child = Container::new()
            .w_full()
            .h_px(40.0)
            .rounded(8.0)
            .bg(color)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(
                UiText::new(format!("{}", index + 1))
                    .size(12.0)
                    .color(Color::WHITE),
            );
        expanded.push(
            Expanded::with_flex(1.0)
                .child(child)
                .spawn_into(cx.commands, Some(row)),
        );
    }
    let (a, b, c) = (expanded[0], expanded[1], expanded[2]);
    let button = button(cx, holder, "Cycle flex weights");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            let weights = [(3.0, 1.0, 1.0), (1.0, 2.0, 1.0), (1.0, 1.0, 1.0)];
            let current_a = nodes.get(a).map_or(1.0, |node| node.flex_grow);
            let current_b = nodes.get(b).map_or(1.0, |node| node.flex_grow);
            let next = if current_a > 2.5 {
                weights[1]
            } else if current_b > 1.5 {
                weights[2]
            } else {
                weights[0]
            };
            if let Ok(mut node) = nodes.get_mut(a) {
                node.flex_grow = next.0;
            }
            if let Ok(mut node) = nodes.get_mut(b) {
                node.flex_grow = next.1;
            }
            if let Ok(mut node) = nodes.get_mut(c) {
                node.flex_grow = next.2;
            }
        },
    );
}

/// Demonstrates loose versus tight `Flexible` children by widening the loose one.
pub(super) fn sample_flexible(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Flexible",
        "Loose vs tight flexible children; click to widen the loose child.",
    );
    let holder = panel(cx, page, 340.0, 176.0);
    let row = Row::new()
        .w_full()
        .h_px(64.0)
        .spacing(8.0)
        .padding(6.0)
        .rounded(8.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let loose_wrap = Flexible::new(1.0).spawn_into(cx.commands, Some(row));
    let loose_tile = tile_wh(cx, loose_wrap, 60.0, 40.0, "Loose", ACCENT);
    let tight_wrap = Flexible::with_fit(1.0, FlexFit::Tight).spawn_into(cx.commands, Some(row));
    Container::new()
        .w_full()
        .h_px(40.0)
        .rounded(8.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Tight").size(12.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(tight_wrap));
    let button = button(cx, holder, "Widen loose child");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(loose_tile) {
                node.width = if node.width == Val::Px(60.0) {
                    Val::Px(240.0)
                } else {
                    Val::Px(60.0)
                };
            }
        },
    );
}

/// Demonstrates `Spacer` sharing leftover space while cycling one spacer's flex factor.
pub(super) fn sample_spacer(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Spacer",
        "Spacers share leftover space; click to change one spacer's flex factor.",
    );
    let holder = panel(cx, page, 340.0, 160.0);
    let row = Row::new()
        .w_full()
        .h_px(52.0)
        .padding(6.0)
        .rounded(8.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .spawn_into(cx.commands, Some(holder));
    tile_wh(cx, row, 44.0, 32.0, "A", ACCENT);
    let spacer_one = Spacer::new().spawn_into(cx.commands, Some(row));
    tile_wh(cx, row, 44.0, 32.0, "B", ACCENT2);
    Spacer::new().spawn_into(cx.commands, Some(row));
    tile_wh(cx, row, 44.0, 32.0, "C", ACCENT3);
    let button = button(cx, holder, "Cycle spacer flex");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(spacer_one) {
                node.flex_grow = if (node.flex_grow - 1.0).abs() < 0.1 {
                    3.0
                } else if (node.flex_grow - 3.0).abs() < 0.1 {
                    0.5
                } else {
                    1.0
                };
            }
        },
    );
}

/// Demonstrates `Stack` overlapping children while moving a positioned badge.
pub(super) fn sample_stack(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Stack",
        "Children overlap in a stack; click to move the positioned badge.",
    );
    let holder = panel(cx, page, 280.0, 224.0);
    // The layer tile goes through the builder so the stack absolutizes
    // it at spawn; appending it afterwards would leave it relative.
    let stack = Stack::new()
        .w_px(220.0)
        .h_px(120.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .child(tile_element(220.0, 120.0, "Stack layer", ACCENT))
        .spawn_into(cx.commands, Some(holder));
    let badge = Positioned::new()
        .left(Val::Px(14.0))
        .top(Val::Px(14.0))
        .child(tile_element(76.0, 34.0, "Badge", ACCENT2))
        .spawn_into(cx.commands, Some(stack));
    let button = button(cx, holder, "Move badge");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(badge) {
                let corner = (node.left, node.top);
                let (left, top) = if corner == (Val::Px(14.0), Val::Px(14.0)) {
                    (Val::Px(70.0), Val::Px(52.0))
                } else if corner == (Val::Px(70.0), Val::Px(52.0)) {
                    (Val::Px(130.0), Val::Px(72.0))
                } else {
                    (Val::Px(14.0), Val::Px(14.0))
                };
                node.left = left;
                node.top = top;
            }
        },
    );
}

/// Demonstrates `Positioned` pinning children inside a stack and flipping edges.
pub(super) fn sample_positioned(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Positioned",
        "Positioned offsets pin children inside a stack; click to flip edges.",
    );
    let holder = panel(cx, page, 320.0, 220.0);
    let stack = Stack::new()
        .fluid_w(260.0)
        .h_px(112.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let pinned = Positioned::new()
        .start(Val::Px(12.0))
        .top(Val::Px(12.0))
        .child(tile_element(78.0, 34.0, "Pinned", ACCENT))
        .spawn_into(cx.commands, Some(stack));
    Positioned::new()
        .right(Val::Px(12.0))
        .bottom(Val::Px(12.0))
        .child(tile_element(78.0, 34.0, "Corner", ACCENT3))
        .spawn_into(cx.commands, Some(stack));
    let button = button(cx, holder, "Flip pinned edge");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(pinned) {
                let on_left = node.left != Val::Auto;
                node.left = if on_left { Val::Auto } else { Val::Px(12.0) };
                node.right = if on_left { Val::Px(12.0) } else { Val::Auto };
            }
        },
    );
}

/// Demonstrates `IndexedStack` showing one child at a time while cycling the index.
pub(super) fn sample_indexedstack(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "IndexedStack",
        "IndexedStack shows one child at a time; click to cycle its index.",
    );
    let holder = panel(cx, page, 280.0, 210.0);
    // Pages go through the builder so each one is absolutized at
    // spawn; appending them afterwards would leave them relative
    // flex children sharing the stack width.
    let mut stack_builder = IndexedStack::new(0)
        .fit(StackFit::Loose)
        .w_px(220.0)
        .h_px(96.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT);
    for (index, (color, label)) in [(ACCENT, "Page 0"), (ACCENT2, "Page 1"), (ACCENT3, "Page 2")]
        .into_iter()
        .enumerate()
    {
        stack_builder = stack_builder.child(tile_element(
            220.0,
            96.0,
            format!("{label} · index {index}"),
            color,
        ));
    }
    let stack = stack_builder.spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Next page");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut stacks: Query<&mut StackNode>| {
            if let Ok(mut marker) = stacks.get_mut(stack) {
                let current = marker.index.unwrap_or(0);
                marker.index = Some((current + 1) % 3);
            }
        },
    );
}

/// Demonstrates `Wrap` flowing children into runs that reflow as the width changes.
pub(super) fn sample_wrap(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Wrap",
        "Wrap flows children into runs; click to resize the wrap and see reflow.",
    );
    let holder = panel(cx, page, 400.0, 196.0);
    let wrap_box = Wrap::new()
        .spacing(8.0)
        .run_spacing(8.0)
        .fluid_w(340.0)
        .padding(8.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    for index in 0..6 {
        tile_wh(
            cx,
            wrap_box,
            72.0,
            32.0,
            format!("W{index}"),
            [ACCENT, ACCENT2, ACCENT3, ACCENT4][index % 4],
        );
    }
    let button = button(cx, holder, "Toggle wrap width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(wrap_box) {
                node.width = if node.width == Val::Px(340.0) {
                    Val::Px(200.0)
                } else {
                    Val::Px(340.0)
                };
            }
        },
    );
}

/// Demonstrates `OverflowBar` laying out in a row and falling back to a column on overflow.
pub(super) fn sample_overflowbar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "OverflowBar",
        "OverflowBar lays out in a row and falls back to a column on overflow.",
    );
    let holder = panel(cx, page, 400.0, 180.0);
    let bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(6.0)
        .overflow_alignment(OverflowBarAlignment::Center)
        .fluid_w(336.0)
        .padding(8.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    for (label, color) in [("Save", ACCENT), ("Cancel", ACCENT2), ("More", ACCENT3)] {
        Container::new()
            .w_px(100.0)
            .h_px(34.0)
            .rounded(8.0)
            .bg(color)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(UiText::new(label).size(12.0).color(Color::WHITE))
            .spawn_into(cx.commands, Some(bar));
    }
    let button = button(cx, holder, "Toggle bar width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(bar) {
                node.width = if node.width == Val::Px(336.0) {
                    Val::Px(220.0)
                } else {
                    Val::Px(336.0)
                };
            }
        },
    );
}

/// Demonstrates `Grid` tiling with a max cross-axis extent while resizing the grid.
pub(super) fn sample_grid(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Grid",
        "Grid tiles with max cross-axis extent; click to resize the grid.",
    );
    let holder = panel(cx, page, 420.0, 212.0);
    let grid = Grid::new(3)
        .max_cross_axis_extent(96.0)
        .main_axis_extent(36.0)
        .gap(8.0)
        .fluid_w(320.0)
        .padding(8.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    for index in 0..6 {
        Container::new()
            .h_px(36.0)
            .rounded(8.0)
            .bg([ACCENT, ACCENT2, ACCENT3, ACCENT4][index % 4])
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(
                UiText::new(format!("{}", index + 1))
                    .size(12.0)
                    .color(Color::WHITE),
            )
            .spawn_into(cx.commands, Some(grid));
    }
    let button = button(cx, holder, "Cycle grid width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(grid) {
                node.width = if node.width == Val::Px(320.0) {
                    Val::Px(220.0)
                } else if node.width == Val::Px(220.0) {
                    Val::Px(400.0)
                } else {
                    Val::Px(320.0)
                };
            }
        },
    );
}
