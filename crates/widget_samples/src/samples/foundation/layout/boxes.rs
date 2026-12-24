//! Layout boxes, tables and intrinsic sizing samples FND-L13..FND-L26.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, AlignSelf, JustifyContent, UiRect, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AlignNode, AspectRatioNode, BaselineNode, ConstrainedBoxNode, FittedBoxNode,
    FractionalSizedBoxNode, GestureActivated, IntrinsicNode, LimitedBoxNode, SizedBoxAxisExtent,
    SizedBoxNode, TableNode,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Demonstrates `Table` with flexible columns and a button that cycles the column policies.
pub(super) fn sample_table(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Table",
        "A three-column table; click to swap between flexible and priced columns.",
    );
    let holder = panel(cx, page, 380.0, 236.0);
    let mut table = Table::new()
        .w_full()
        .column_width(TableColumnWidth::Flex(2.0))
        .column_width(TableColumnWidth::Flex(1.0))
        .column_width(TableColumnWidth::Flex(1.0));
    let rows = [
        ["Metric", "Now", "Goal"],
        ["Rows", "12", "10"],
        ["Columns", "3", "3"],
    ];
    for (row_index, cells) in rows.into_iter().enumerate() {
        let mut row = TableRow::new();
        for text in cells {
            let (bg, fg) = if row_index == 0 {
                (Color::srgb(0.24, 0.29, 0.40), Color::WHITE)
            } else if row_index % 2 == 1 {
                (PANEL_LIGHT, Color::WHITE)
            } else {
                (Color::srgb(0.20, 0.23, 0.31), Color::WHITE)
            };
            row = row.child(
                Container::new()
                    .h_px(32.0)
                    .padding_xy(8.0, 0.0)
                    .bg(bg)
                    .align_items(AlignItems::Center)
                    .child(UiText::new(text).size(12.0).color(fg)),
            );
        }
        table = table.row(row);
    }
    let table = table.spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Cycle column policies");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut tables: Query<&mut TableNode>| {
            if let Ok(mut marker) = tables.get_mut(table) {
                let flexible = matches!(marker.columns.first(), Some(TableColumnWidth::Flex(_)));
                marker.columns = if flexible {
                    vec![
                        TableColumnWidth::Fixed(110.0),
                        TableColumnWidth::Intrinsic { flex: None },
                        TableColumnWidth::Flex(1.0),
                    ]
                } else {
                    vec![
                        TableColumnWidth::Flex(2.0),
                        TableColumnWidth::Flex(1.0),
                        TableColumnWidth::Flex(1.0),
                    ]
                };
            }
        },
    );
}

/// Demonstrates `Container` and cycles its alignment between corners and center.
pub(super) fn sample_container(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Container",
        "Container combines alignment, decoration and constraints; click to cycle alignment.",
    );
    let holder = panel(cx, page, 320.0, 216.0);
    let container = Container::new()
        .fluid_w(260.0)
        .h_px(102.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .alignment(Alignment::TopLeft)
        .spawn_into(cx.commands, Some(holder));
    tile_wh(cx, container, 84.0, 34.0, "Child", ACCENT);
    let button = button(cx, holder, "Cycle container alignment");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(container) {
                let (align, justify) = match node.justify_content {
                    JustifyContent::FlexStart => (AlignItems::Center, JustifyContent::Center),
                    JustifyContent::Center => (AlignItems::FlexEnd, JustifyContent::FlexEnd),
                    _ => (AlignItems::FlexStart, JustifyContent::FlexStart),
                };
                node.align_items = align;
                node.justify_content = justify;
            }
        },
    );
}

/// Demonstrates `Padding` and cycles its directional inset rect.
pub(super) fn sample_padding(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Padding",
        "Padding insets its child; click to cycle the inset rect.",
    );
    let holder = panel(cx, page, 320.0, 224.0);
    let padded = Padding::directional(24.0, 12.0, 8.0, 16.0)
        .fluid_w(260.0)
        .h_px(112.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .child(
            Container::new()
                .w_full()
                .h_full()
                .rounded(8.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Content").size(13.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Cycle padding");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(padded) {
                let (left, right) = match node.padding.left {
                    Val::Px(24.0) => (Val::Px(8.0), Val::Px(24.0)),
                    Val::Px(8.0) => (Val::Px(14.0), Val::Px(14.0)),
                    _ => (Val::Px(24.0), Val::Px(8.0)),
                };
                node.padding = UiRect::new(left, right, Val::Px(12.0), Val::Px(16.0));
            }
        },
    );
}

/// Demonstrates `Center`, which centres its child and scales to a factor of it.
pub(super) fn sample_center(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Center",
        "Center centres its child and shrinks to factor × child; click to grow the factors.",
    );
    let holder = panel(cx, page, 320.0, 224.0);
    let frame = Container::new()
        .fluid_w(280.0)
        .h_px(112.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    let center = Center::new()
        .width_factor(1.2)
        .height_factor(1.2)
        .rounded(10.0)
        .bg(ACCENT)
        .child(
            Container::new()
                .size_px(64.0, 36.0)
                .rounded(6.0)
                .bg(ACCENT2)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                // Dark text: white 12px on ACCENT2 only reaches ~3.5:1.
                .child(
                    UiText::new("Centred")
                        .size(12.0)
                        .color(Color::srgb(0.14, 0.09, 0.07)),
                ),
        )
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle factors");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut centers: Query<&mut AlignNode>| {
            if let Ok(mut marker) = centers.get_mut(center) {
                let next = if marker.width_factor.unwrap_or(1.0) > 1.8 {
                    1.2
                } else if marker.width_factor.unwrap_or(1.0) > 1.5 {
                    2.4
                } else {
                    1.6
                };
                marker.width_factor = Some(next);
                marker.height_factor = Some(next);
            }
        },
    );
}

/// Demonstrates `Align`, which positions its child inside itself, cycling the alignment.
pub(super) fn sample_align(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Align",
        "Align positions its child inside itself; click to cycle the alignment.",
    );
    let holder = panel(cx, page, 320.0, 224.0);
    let frame = Container::new()
        .fluid_w(260.0)
        .h_px(112.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let align = Align::new(Alignment::TopLeft)
        .child(tile_element(76.0, 34.0, "Aligned", ACCENT))
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle alignment");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut aligns: Query<(&mut Node, &mut AlignNode)>| {
            if let Ok((mut node, mut marker)) = aligns.get_mut(align) {
                let (alignment, align_items, justify_content) =
                    if marker.alignment == Alignment::TopLeft {
                        (
                            Alignment::Center,
                            AlignItems::Center,
                            JustifyContent::Center,
                        )
                    } else if marker.alignment == Alignment::Center {
                        (
                            Alignment::BottomRight,
                            AlignItems::FlexEnd,
                            JustifyContent::FlexEnd,
                        )
                    } else {
                        (
                            Alignment::TopLeft,
                            AlignItems::FlexStart,
                            JustifyContent::FlexStart,
                        )
                    };
                marker.alignment = alignment;
                node.align_items = align_items;
                node.justify_content = justify_content;
            }
        },
    );
}

/// Demonstrates `SizedBox`, which enforces a tight box size, cycling its dimensions.
pub(super) fn sample_sizedbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SizedBox",
        "SizedBox enforces a tight box size; click to cycle its dimensions.",
    );
    let holder = panel(cx, page, 320.0, 224.0);
    let frame = Container::new()
        .fluid_w(280.0)
        .h_px(112.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    // The label sits in a full-size centered wrapper: a bare UiText
    // child would be tight-forced to the whole box and paint its
    // glyphs at the top-left corner instead of staying centered.
    let sized = SizedBox::new()
        .size_px(160.0, 84.0)
        .rounded(10.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            Container::new()
                .w_full()
                .h_full()
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("SizedBox").size(13.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle size");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut SizedBoxNode>| {
            if let Ok(mut marker) = boxes.get_mut(sized) {
                let current_w = match marker.width {
                    Some(SizedBoxAxisExtent::Px(px)) => px,
                    _ => 0.0,
                };
                let (w, h) = if current_w > 180.0 {
                    (120.0, 84.0)
                } else if current_w > 140.0 {
                    (220.0, 54.0)
                } else {
                    (160.0, 84.0)
                };
                marker.width = Some(SizedBoxAxisExtent::Px(w));
                marker.height = Some(SizedBoxAxisExtent::Px(h));
            }
        },
    );
}

/// Demonstrates `ConstrainedBox` applying extra constraints, swinging between tight bounds.
pub(super) fn sample_constrainedbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ConstrainedBox",
        "ConstrainedBox applies additional constraints; click to swing tight bounds.",
    );
    let holder = panel(cx, page, 340.0, 210.0);
    let frame = Container::new()
        .fluid_w(300.0)
        .h_px(98.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    // Same wrapper pattern as SizedBox: the tight bounds fill the
    // wrapper, and the wrapper centers the label inside it.
    let constrained = ConstrainedBox::new(BoxConstraints::tight(150.0, 48.0))
        .rounded(8.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            Container::new()
                .w_full()
                .h_full()
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Constrained").size(12.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle constraints");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>,
              children: Query<&Children>,
              mut markers: Query<&mut ConstrainedBoxNode>| {
            if let Ok(kids) = children.get(constrained) {
                for inner in kids.iter() {
                    if let Ok(mut marker) = markers.get_mut(inner) {
                        let narrow = marker.min_width == Some(150.0);
                        let (w, h) = if narrow { (240.0, 58.0) } else { (150.0, 48.0) };
                        marker.min_width = Some(w);
                        marker.max_width = Some(w);
                        marker.min_height = Some(h);
                        marker.max_height = Some(h);
                    }
                }
            }
        },
    );
}

/// Demonstrates `LimitedBox` capping an unbounded axis inside a horizontal scroll view.
pub(super) fn sample_limitedbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "LimitedBox",
        "LimitedBox caps an unbounded axis; click to change its maximum width.",
    );
    let holder = panel(cx, page, 340.0, 210.0);
    let viewport = Container::new()
        .w_full()
        .h_px(76.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let scroll = ScrollView::horizontal()
        .w_full()
        .h_px(64.0)
        .show_scrollbar(false)
        .spawn_into(cx.commands, Some(viewport));
    let mut limited_builder = LimitedBox::new(140.0, 44.0)
        .padding(4.0)
        .rounded(8.0)
        .bg(ACCENT)
        .child(
            Container::new()
                .fluid_w(260.0)
                .h_px(36.0)
                .rounded(6.0)
                .bg(ACCENT2)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                // Dark text: white 12px on ACCENT2 only reaches ~3.5:1.
                .child(
                    UiText::new("260 px child")
                        .size(12.0)
                        .color(Color::srgb(0.14, 0.09, 0.07)),
                ),
        );
    // Keep the box at its shrink-wrapped 44px height: the horizontal
    // ScrollView's cross axis would otherwise stretch it to the
    // viewport height (the height cap is inert on a bounded axis).
    limited_builder.style_mut().align_self = AlignSelf::FlexStart;
    let limited = limited_builder.spawn_into(cx.commands, Some(scroll));
    let button = button(cx, holder, "Cycle max width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<(&mut LimitedBoxNode, &mut Node)>| {
            if let Ok((mut marker, mut node)) = boxes.get_mut(limited) {
                let next = if marker.max_width == Some(140.0) {
                    215.0
                } else {
                    140.0
                };
                marker.max_width = Some(next);
                node.max_width = Val::Px(next);
            }
        },
    );
}

/// Demonstrates `FractionallySizedBox` sizing its child as a fraction of its parent.
pub(super) fn sample_fractionallysizedbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FractionallySizedBox",
        "FractionallySizedBox sizes its child as a fraction of its parent; click to change factors.",
    );
    let holder = panel(cx, page, 340.0, 238.0);
    let frame = Container::new()
        .fluid_w(300.0)
        .h_px(122.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    let fractional = FractionallySizedBox::new()
        .width_factor(0.5)
        .height_factor(0.75)
        .alignment(Alignment::Center)
        .child(
            Container::new()
                .w_full()
                .h_full()
                .rounded(8.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Fraction").size(12.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle fractions");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut FractionalSizedBoxNode>| {
            if let Ok(mut marker) = boxes.get_mut(fractional) {
                let wide = marker.width_factor.unwrap_or(0.0) > 0.6;
                let (w, h) = if wide { (0.35, 0.9) } else { (0.8, 0.45) };
                marker.width_factor = Some(w);
                marker.height_factor = Some(h);
            }
        },
    );
}

/// Demonstrates `AspectRatio` preserving a width/height ratio that cycles on click.
pub(super) fn sample_aspectratio(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AspectRatio",
        "AspectRatio preserves a width/height ratio; click to cycle the ratio.",
    );
    let holder = panel(cx, page, 320.0, 224.0);
    let frame = Container::new()
        .fluid_w(280.0)
        .h_px(112.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    let aspect = AspectRatio::new(2.0)
        .rounded(8.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(frame));
    // The caption sits in a full-size centered wrapper: a bare
    // UiText child would be tight-forced to the whole ratio box and
    // paint its glyphs at the top-left corner.
    let wrapper = Container::new()
        .w_full()
        .h_full()
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(aspect));
    let label = UiText::new("2 : 1")
        .size(12.0)
        .color(Color::WHITE)
        .spawn_into(cx.commands, Some(wrapper));
    let button = button(cx, holder, "Cycle ratio");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>,
              mut ratios: Query<&mut AspectRatioNode>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut marker) = ratios.get_mut(aspect) {
                let (ratio, caption) = if (marker.ratio - 2.0).abs() < 0.1 {
                    (1.0, "1 : 1")
                } else if (marker.ratio - 1.0).abs() < 0.1 {
                    (0.5, "1 : 2")
                } else {
                    (2.0, "2 : 1")
                };
                marker.ratio = ratio;
                if let Ok(mut label) = texts.get_mut(label) {
                    label.0 = caption.to_owned();
                }
            }
        },
    );
}

/// Demonstrates `FittedBox` scaling its child into the box while cycling the fit policy.
pub(super) fn sample_fittedbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FittedBox",
        "FittedBox scales its child into the box; click to cycle the fit policy.",
    );
    let holder = panel(cx, page, 320.0, 220.0);
    let frame = Container::new()
        .fluid_w(280.0)
        .h_px(112.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .spawn_into(cx.commands, Some(holder));
    let fitted = FittedBox::new()
        .fit(FittedBoxFit::Contain)
        .w_px(180.0)
        .h_px(70.0)
        .rounded(8.0)
        .bg(ACCENT)
        .child(UiText::new("FITTED").size(44.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Cycle fit");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut FittedBoxNode>| {
            if let Ok(mut marker) = boxes.get_mut(fitted) {
                marker.fit = match marker.fit {
                    FittedBoxFit::Contain => FittedBoxFit::Cover,
                    FittedBoxFit::Cover => FittedBoxFit::FitWidth,
                    FittedBoxFit::FitWidth => FittedBoxFit::Fill,
                    _ => FittedBoxFit::Contain,
                };
            }
        },
    );
}

/// Demonstrates `IntrinsicWidth` snapping to its child's intrinsic width in steps.
pub(super) fn sample_intrinsicwidth(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "IntrinsicWidth",
        "IntrinsicWidth snaps to its child's intrinsic width; click to change the step.",
    );
    // Explicit holder height (not the panel helper's min-height):
    // a min-height ancestor would price the intrinsic box's height
    // interval from the panel minimum and inflate the box to it.
    let holder = Column::new()
        .fluid_w(320.0)
        .h_px(196.0)
        .padding(12.0)
        .gap(8.0)
        .rounded(12.0)
        .bg(PANEL)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(page));
    let intrinsic = IntrinsicWidth::new()
        .step_width(16.0)
        .padding(4.0)
        .rounded(8.0)
        .bg(ACCENT)
        .child(tile_rhombus())
        .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Cycle step width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut IntrinsicNode>| {
            if let Ok(mut marker) = boxes.get_mut(intrinsic) {
                marker.step_width = if marker.step_width == Some(16.0) {
                    Some(48.0)
                } else {
                    Some(16.0)
                };
            }
        },
    );
}

/// A fixed 120x36 child tile used by the intrinsic-width sample.
fn tile_rhombus() -> Container {
    Container::new()
        .size_px(120.0, 36.0)
        .rounded(6.0)
        .bg(ACCENT2)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("120 px child").size(12.0).color(Color::WHITE))
}

/// Demonstrates `IntrinsicHeight` tightening to its tallest child in height steps.
pub(super) fn sample_intrinsicheight(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "IntrinsicHeight",
        "IntrinsicHeight tightens to its tallest child; click to change the height step.",
    );
    // Explicit holder height for the same reason as IntrinsicWidth.
    let holder = Column::new()
        .fluid_w(320.0)
        .h_px(230.0)
        .padding(12.0)
        .gap(8.0)
        .rounded(12.0)
        .bg(PANEL)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(page));
    let intrinsic = IntrinsicHeight::new()
        .step_height(16.0)
        .padding(4.0)
        .rounded(8.0)
        .bg(ACCENT)
        .child(
            Row::new()
                .spacing(6.0)
                .child(tile_element(70.0, 40.0, "40", ACCENT2))
                .child(tile_element(70.0, 70.0, "70", ACCENT3))
                .child(tile_element(70.0, 54.0, "54", ACCENT4)),
        )
        .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Cycle step height");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut IntrinsicNode>| {
            if let Ok(mut marker) = boxes.get_mut(intrinsic) {
                marker.step_height = if marker.step_height == Some(16.0) {
                    Some(48.0)
                } else {
                    Some(16.0)
                };
            }
        },
    );
}

/// Demonstrates `Baseline` positioning its child by its text baseline.
pub(super) fn sample_baseline(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Baseline",
        "Baseline positions its child by its text baseline; click to move the baseline.",
    );
    let holder = panel(cx, page, 320.0, 212.0);
    let frame = Container::new()
        .fluid_w(280.0)
        .h_px(100.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .padding(8.0)
        .align_items(AlignItems::FlexStart)
        .justify_content(JustifyContent::FlexStart)
        .spawn_into(cx.commands, Some(holder));
    let baseline = Baseline::new(22.0, TextBaseline::Alphabetic)
        .rounded(8.0)
        .bg(ACCENT)
        .padding_xy(8.0, 4.0)
        .child(UiText::new("Baseline text").size(20.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(frame));
    let button = button(cx, holder, "Move baseline");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut boxes: Query<&mut BaselineNode>| {
            if let Ok(mut marker) = boxes.get_mut(baseline) {
                marker.baseline = if (marker.baseline - 22.0).abs() < 0.5 {
                    42.0
                } else {
                    22.0
                };
            }
        },
    );
}
