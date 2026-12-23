//! Runtime sizing, builder and escaping layout samples FND-L27..FND-L36.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, AlignSelf, JustifyContent, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    Axis, CustomMultiChildLayoutNode, FlowNode, GestureActivated, IgnoreBaselineNode,
    LayoutBuilder, OverflowBoxNode, SizedOverflowBoxNode, UnconstrainedBoxNode,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Demonstrates `IgnoreBaseline` opting a child out of baseline alignment while toggling it.
pub(super) fn sample_ignorebaseline(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "IgnoreBaseline",
        "IgnoreBaseline opts a child out of baseline alignment; click to toggle it.",
    );
    let holder = panel(cx, page, 340.0, 190.0);
    // Spacing 6 keeps the three labels (52 + 155 + 77px at their
    // demo sizes) plus padding inside the 316px panel content width.
    let row = Row::new()
        .spacing(6.0)
        .padding(8.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .text_baseline(TextBaseline::Alphabetic)
        .cross_axis_alignment(CrossAxisAlignment::Baseline)
        .spawn_into(cx.commands, Some(holder));
    UiText::new("Base 14")
        .size(14.0)
        .color(Color::WHITE)
        .spawn_into(cx.commands, Some(row));
    let ignored = IgnoreBaseline::new()
        .child(UiText::new("Ignored 30").size(30.0).color(ACCENT2))
        .spawn_into(cx.commands, Some(row));
    UiText::new("Base 20")
        .size(20.0)
        .color(Color::WHITE)
        .spawn_into(cx.commands, Some(row));
    let button = button(cx, holder, "Toggle IgnoreBaseline");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>,
              mut commands: Commands,
              markers: Query<&IgnoreBaselineNode>| {
            if markers.get(ignored).is_ok() {
                commands.entity(ignored).remove::<IgnoreBaselineNode>();
            } else {
                commands.entity(ignored).insert(IgnoreBaselineNode);
            }
        },
    );
}

/// Demonstrates `Flow` painting children through a delegate that switches between two layouts.
pub(super) fn sample_flow(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Flow",
        "Flow paints children through a delegate; click to switch between two layouts.",
    );
    let holder = panel(cx, page, 340.0, 212.0);
    let spread = Arc::new(AtomicBool::new(false));
    let spread_delegate = Arc::clone(&spread);
    let delegate = FlowDelegate::new(move |context| {
        let spread = spread_delegate.load(Ordering::Relaxed);
        for index in 0..context.child_count() {
            let offset = index as f32;
            let position = if spread {
                Vec2::new(16.0 + offset * 96.0, 60.0 - offset * 18.0)
            } else {
                Vec2::new(16.0 + offset * 22.0, 16.0 + offset * 32.0)
            };
            context.paint_child(index, FlowChildPaint::new(position));
        }
    })
    .get_size(|_| Vec2::new(316.0, 120.0))
    .constraints_for_child(|_, constraints| constraints.loosen());
    // Tiles go through the builder so the flow absolutizes them at
    // the origin; appended tiles would stay relative flex children
    // and their flex slots would add onto the painted positions.
    let flow = Flow::new(delegate)
        .fluid_w(316.0)
        .h_px(120.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .child(tile_element(70.0, 32.0, "One", ACCENT))
        .child(tile_element(70.0, 32.0, "Two", ACCENT2))
        .child(tile_element(70.0, 32.0, "Three", ACCENT3))
        .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Toggle flow layout");
    let flag = Arc::clone(&spread);
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut flows: Query<&mut FlowNode>| {
            flag.store(!flag.load(Ordering::Relaxed), Ordering::Relaxed);
            // The delegate reads captured state, but the flow pass
            // is change-gated: without an explicit repaint request
            // the cached placements would stay in effect forever.
            if let Ok(mut flow_node) = flows.get_mut(flow) {
                flow_node.request_repaint();
            }
        },
    );
}

/// Demonstrates `CustomMultiChildLayout`, where a delegate lays out and positions children.
pub(super) fn sample_custommultichildlayout(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "CustomMultiChildLayout",
        "A delegate lays out and positions children; click to switch layouts.",
    );
    let holder = panel(cx, page, 340.0, 212.0);
    let horizontal = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&horizontal);
    let delegate = CustomMultiChildLayoutDelegate::new(move |context| {
        let size = context.size();
        let loose = BoxConstraints::loose(size.x, size.y);
        let horizontal = flag.load(Ordering::Relaxed);
        for index in 0..context.child_count() {
            let child = context.layout_child(index, loose);
            let offset = index as f32;
            let position = if horizontal {
                Vec2::new(10.0 + offset * 98.0, (size.y - child.y) * 0.5)
            } else {
                Vec2::new(10.0, 10.0 + offset * 32.0)
            };
            context.position_child(index, position);
        }
    })
    .get_size(|_| Vec2::new(316.0, 112.0));
    // Tiles go through the builder so the layout absolutizes them;
    // appended tiles would stay relative flex children whose slots
    // add onto the delegate-stamped offsets. Tiles are 32px tall so
    // the 32px vertical step does not overlap them (10 + 2*32 + 32
    // = 106 <= 112 container height).
    let layout = CustomMultiChildLayout::new(delegate)
        .fluid_w(316.0)
        .h_px(112.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .child(tile_element(80.0, 32.0, "One", ACCENT))
        .child(tile_element(80.0, 32.0, "Two", ACCENT2))
        .child(tile_element(80.0, 32.0, "Three", ACCENT3))
        .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Toggle delegate layout");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut layouts: Query<&mut CustomMultiChildLayoutNode>| {
            horizontal.store(!horizontal.load(Ordering::Relaxed), Ordering::Relaxed);
            // The delegate reads captured state, but the layout
            // pass is change-gated: request a relayout so flipping
            // the flag actually re-runs `perform_layout`.
            if let Ok(mut node) = layouts.get_mut(layout) {
                node.request_relayout();
            }
        },
    );
}

/// Demonstrates `LayoutBuilder` rebuilding from incoming constraints as it is resized.
pub(super) fn sample_layoutbuilder(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "LayoutBuilder",
        "LayoutBuilder rebuilds from incoming constraints; click to resize it.",
    );
    let holder = panel(cx, page, 360.0, 188.0);
    let builder = LayoutBuilder::new(|constraints, root, commands| {
        let compact = constraints.max_width < 220.0;
        let color = if compact { ACCENT2 } else { ACCENT };
        let label = format!("LayoutBuilder max width: {:.0}px", constraints.max_width);
        Container::new()
            .w_full()
            .h_full()
            .rounded(10.0)
            .bg(color)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(UiText::new(label).size(13.0).color(Color::WHITE))
            .spawn_into(commands, Some(root));
    })
    .fluid_w(300.0)
    .h_px(84.0)
    .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Toggle builder width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(builder) {
                node.width = if node.width == Val::Px(300.0) {
                    Val::Px(170.0)
                } else {
                    Val::Px(300.0)
                };
            }
        },
    );
}

/// Demonstrates `OrientationBuilder` rebuilding only when the orientation flips.
pub(super) fn sample_orientationbuilder(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "OrientationBuilder",
        "OrientationBuilder rebuilds only on orientation flips; click to resize the stage.",
    );
    let holder = panel(cx, page, 340.0, 250.0);
    let stage = Container::new()
        .fluid_w(300.0)
        .h_px(110.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    OrientationBuilder::new(|orientation, root, commands| {
        let portrait = orientation == MediaQueryOrientation::Portrait;
        Container::new()
            .w_full()
            .h_full()
            .rounded(8.0)
            .bg(if portrait { ACCENT2 } else { ACCENT })
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(
                UiText::new(format!("Orientation: {orientation:?}"))
                    .size(13.0)
                    .color(Color::WHITE),
            )
            .spawn_into(commands, Some(root));
    })
    .w_full()
    .h_full()
    .spawn_into(cx.commands, Some(stage));
    let button = button(cx, holder, "Flip stage size");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(stage) {
                let portrait = node.height == Val::Px(190.0);
                if portrait {
                    node.width = Val::Px(300.0);
                    node.height = Val::Px(110.0);
                } else {
                    node.width = Val::Px(150.0);
                    node.height = Val::Px(190.0);
                }
            }
        },
    );
}

/// Demonstrates `DeviceOrientationBuilder` reading the media query orientation.
pub(super) fn sample_deviceorientationbuilder(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "DeviceOrientationBuilder",
        "DeviceOrientationBuilder reads MediaQuery orientation; click to flip the media query.",
    );
    let holder = panel(cx, page, 340.0, 204.0);
    let stage = Container::new()
        .fluid_w(300.0)
        .h_px(104.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(stage)
        .insert(MediaQueryDataComponent::new(MediaQueryData::new(
            Vec2::new(300.0, 104.0),
            1.0,
        )));
    DeviceOrientationBuilder::new(|orientation, root, commands| {
        let portrait = orientation == MediaQueryOrientation::Portrait;
        Container::new()
            .w_full()
            .h_full()
            .rounded(8.0)
            .bg(if portrait { ACCENT3 } else { ACCENT4 })
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(
                UiText::new(format!("Device: {orientation:?}"))
                    .size(13.0)
                    .color(Color::WHITE),
            )
            .spawn_into(commands, Some(root));
    })
    .w_full()
    .h_full()
    .spawn_into(cx.commands, Some(stage));
    let button = button(cx, holder, "Flip media query");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut queries: Query<&mut MediaQueryDataComponent>| {
            if let Ok(mut media) = queries.get_mut(stage) {
                let landscape = media.0.size.x >= media.0.size.y;
                media.0.size = if landscape {
                    Vec2::new(104.0, 300.0)
                } else {
                    Vec2::new(300.0, 104.0)
                };
            }
        },
    );
}

/// Demonstrates `OverflowBox` giving its child different bounds while cycling the max width.
pub(super) fn sample_overflowbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "OverflowBox",
        "OverflowBox gives its child different bounds; click to change the max width.",
    );
    let holder = panel(cx, page, 340.0, 260.0);
    // The frame is tall enough to catch the text overflow at the
    // 100px max width (~115px of text): the escape stays inside the
    // frame instead of covering the button below it.
    let frame = Container::new()
        .fluid_w(300.0)
        .h_px(200.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    let overflow = OverflowBox::new()
        .max_width(100.0)
        .alignment(Alignment::TopLeft)
        .w_px(150.0)
        .h_px(72.0)
        .rounded(8.0)
        .bg(ACCENT4)
        .padding(6.0)
        .child(
            UiText::new("OverflowBox lays its child out under the bounds it overrides, allowing text to escape the outer box.")
                .size(13.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle max width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut OverflowBoxNode>| {
            if let Ok(mut marker) = boxes.get_mut(overflow) {
                marker.max_width = if marker.max_width == Some(100.0) {
                    Some(230.0)
                } else {
                    Some(100.0)
                };
            }
        },
    );
}

/// Demonstrates `SizedOverflowBox` requesting a size while letting its child overflow.
pub(super) fn sample_sizedoverflowbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SizedOverflowBox",
        "SizedOverflowBox has a requested size and lets its child overflow; click to resize it.",
    );
    let holder = panel(cx, page, 340.0, 204.0);
    let frame = Container::new()
        .fluid_w(300.0)
        .h_px(104.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    let sized = SizedOverflowBox::new(150.0, 70.0)
        .rounded(8.0)
        .bg(ACCENT4)
        .child(
            Container::new()
                .w_px(230.0)
                .h_px(38.0)
                .rounded(6.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("230 px child").size(12.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle requested size");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut SizedOverflowBoxNode>| {
            if let Ok(mut marker) = boxes.get_mut(sized) {
                let wide = marker.requested_width == Some(150.0);
                let (w, h) = if wide { (96.0, 48.0) } else { (150.0, 70.0) };
                marker.requested_width = Some(w);
                marker.requested_height = Some(h);
            }
        },
    );
}

/// Demonstrates `UnconstrainedBox` freeing one or both axes while cycling the constrained axis.
pub(super) fn sample_unconstrainedbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "UnconstrainedBox",
        "UnconstrainedBox frees one or both axes; click to cycle the constrained axis.",
    );
    let holder = panel(cx, page, 340.0, 212.0);
    // The frame is centered in the panel so the child's overflow
    // stays inside the demo card on both sides.
    let mut frame_builder = Container::new()
        .w_px(190.0)
        .h_px(92.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center);
    frame_builder.style_mut().align_self = AlignSelf::Center;
    let frame = frame_builder.spawn_into(cx.commands, Some(holder));
    // The child is a natural-width text (~250px on one line): free
    // axes keep it unwrapped, a constrained horizontal axis wraps
    // it into the frame. w_full hands the text the transformed
    // inner width. A fixed 250px child would keep its pixels in
    // every mode and the cycle would show no difference.
    let unconstrained = UnconstrainedBox::new()
        .child(
            UiText::new("Unwrapped child text running past the frame")
                .size(12.0)
                .color(Color::WHITE)
                .w_full(),
        )
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle constrained axis");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut UnconstrainedBoxNode>| {
            if let Ok(mut marker) = boxes.get_mut(unconstrained) {
                marker.constrained_axis = match marker.constrained_axis {
                    None => Some(Axis::Horizontal),
                    Some(Axis::Horizontal) => Some(Axis::Vertical),
                    _ => None,
                };
            }
        },
    );
}

/// Demonstrates `ConstraintsTransformBox` rewriting incoming constraints before passing them on.
pub(super) fn sample_constraintstransformbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ConstraintsTransformBox",
        "ConstraintsTransformBox transforms incoming constraints; click to change the transform.",
    );
    let holder = panel(cx, page, 340.0, 216.0);
    let frame = Container::new()
        .fluid_w(260.0)
        .h_px(106.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    let free = Arc::new(AtomicBool::new(false));
    let transform_flag = Arc::clone(&free);
    ConstraintsTransformBox::new(move |constraints| {
        if transform_flag.load(Ordering::Relaxed) {
            BoxConstraints::new(
                constraints.min_width,
                f32::INFINITY,
                constraints.min_height,
                constraints.max_height,
            )
        } else {
            BoxConstraints::new(
                constraints.min_width,
                110.0_f32.min(constraints.max_width),
                constraints.min_height,
                constraints.max_height,
            )
        }
    })
    .w_px(210.0)
    .h_px(84.0)
    .rounded(8.0)
    .bg(ACCENT4)
    .padding(6.0)
    .alignment(Alignment::TopLeft)
    .child(
        // w_full gives the text the transformed inner width: capped
        // at 110px it wraps there, uncapped it takes its natural
        // width and runs wide.
        UiText::new("ConstraintsTransformBox rewrites the bounds handed to its child, so text wraps or runs wide.")
            .size(13.0)
            .color(Color::WHITE)
            .w_full(),
    )
    .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Toggle transform");
    cx.commands
        .entity(button)
        .observe(move |_: On<GestureActivated>| {
            free.store(!free.load(Ordering::Relaxed), Ordering::Relaxed);
        });
}
