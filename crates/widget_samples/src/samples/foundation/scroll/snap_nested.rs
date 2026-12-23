//! Snapping, nested, 2D, and virtualized scroll samples FND-S07..FND-S12:
//! PageSnap, FixedExtentSnap, NestedScrollCoordinator | TwoDimensionalScrollView,
//! VirtualListView, and VirtualGridView.

use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent, Val};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{FixedExtentSnap, GestureActivated, ScrollTo, ScrollViewState};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

// ---------------------------------------------------------------------------
// FND-S07: PageSnap (PageView pattern)
// ---------------------------------------------------------------------------

/// Spawns the `PageSnap` sample: a horizontal pager with previous, next, and jump-to-page
/// buttons.
pub(super) fn pagesnap_pageview_pattern(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "PageSnap (PageView pattern)",
        "Drag horizontally or use the buttons: PageSnap springs to the velocity-biased nearest page like PageView.",
    );
    let card = panel(cx, page, 840.0, 390.0);
    caption(
        cx,
        card,
        "ScrollView::horizontal().page_view(0.0, 1.0) · four full-width 280 × 210 pages · ScrollToPage buttons",
    );
    let view = ScrollView::horizontal()
        .fluid_w(280.0)
        .h_px(210.0)
        .show_scrollbar(false)
        .extents(Vec2::new(280.0, 210.0), Vec2::new(280.0 * 4.0, 210.0))
        .page_view(0.0, 1.0)
        .children([
            page_element(280.0, 210.0, "Page 1 · Sky", ACCENT),
            page_element(280.0, 210.0, "Page 2 · Amber", ACCENT2),
            page_element(280.0, 210.0, "Page 3 · Mint", ACCENT3),
            page_element(280.0, 210.0, "Page 4 · Violet", ACCENT4),
        ])
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let prev = button(cx, controls, "Previous page");
    cx.commands.entity(prev).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollToPage>| {
            writer.write(ScrollToPage::previous(view, 0.25, EasingCurve::EaseInOut));
        },
    );
    let next = button(cx, controls, "Next page");
    cx.commands.entity(next).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollToPage>| {
            writer.write(ScrollToPage::next(view, 0.25, EasingCurve::EaseInOut));
        },
    );
    let page3 = button(cx, controls, "Animate to page 3");
    cx.commands.entity(page3).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollToPage>| {
            writer.write(ScrollToPage::animate(view, 2.0, 0.3, EasingCurve::EaseOut));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S08: FixedExtentSnap
// ---------------------------------------------------------------------------

/// Spawns the `FixedExtentSnap` sample: a 36 px row lattice that settles on the nearest item,
/// with previous and next buttons.
pub(super) fn fixedextentsnap(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FixedExtentSnap",
        "Release a wheel step or drag fling: FixedExtentSnap projects it and settles on the nearest fixed-extent item.",
    );
    let card = panel(cx, page, 520.0, 400.0);
    caption(
        cx,
        card,
        "FixedExtentSnap::bounded(36 px, 20 items) · 36 px row lattice · nearest item snap",
    );
    let view = ScrollView::vertical()
        .w_full()
        .h_px(216.0)
        .show_scrollbar(true)
        .extents(Vec2::new(496.0, 216.0), Vec2::new(496.0, 20.0 * 36.0))
        .fixed_extent_snap(FixedExtentSnap::bounded(36.0, 20))
        .children(numbered_rows(20, 36.0, "Snap item"))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let prev = button(cx, controls, "Previous item");
    cx.commands.entity(prev).observe(
        move |_: On<GestureActivated>,
              mut states: Query<(&mut ScrollViewState, &FixedExtentSnap)>| {
            let Ok((mut state, snap)) = states.get_mut(view) else {
                return;
            };
            let extent = snap.item_extent_px.max(1.0);
            let max_index = (state.finite_max_offset().y / extent).floor() as i64;
            let current = snap.selected_item(&state).unwrap_or(0).clamp(0, max_index);
            let target = (current - 1).clamp(0, max_index);
            let _ = snap.animate_to_item(&mut state, target, 0.18, EasingCurve::EaseOutCubic);
        },
    );
    let next = button(cx, controls, "Next item");
    cx.commands.entity(next).observe(
        move |_: On<GestureActivated>,
              mut states: Query<(&mut ScrollViewState, &FixedExtentSnap)>| {
            let Ok((mut state, snap)) = states.get_mut(view) else {
                return;
            };
            let extent = snap.item_extent_px.max(1.0);
            let max_index = (state.finite_max_offset().y / extent).floor() as i64;
            let current = snap.selected_item(&state).unwrap_or(0).clamp(0, max_index);
            let target = (current + 1).clamp(0, max_index);
            let _ = snap.animate_to_item(&mut state, target, 0.18, EasingCurve::EaseOutCubic);
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S09: NestedScrollCoordinator
// ---------------------------------------------------------------------------

/// Spawns the `NestedScrollCoordinator` sample: the outer header collapses before the inner
/// list scrolls.
pub(super) fn nestedscrollcoordinator(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "NestedScrollCoordinator",
        "Wheel or drag inside the inner list: the coordinator collapses the 120 px outer header first, then scrolls the inner list.",
    );
    let card = panel(cx, page, 620.0, 400.0);
    caption(
        cx,
        card,
        "NestedScrollCoordinator::new(outer, [inner]).with_header_extent_px(120.0)",
    );
    let outer = ScrollView::vertical()
        .fluid_w(576.0)
        .h_px(260.0)
        .show_scrollbar(true)
        .extents(Vec2::new(576.0, 260.0), Vec2::new(576.0, 120.0 + 260.0))
        .spawn_into(cx.commands, Some(card));

    // The header and the inner view are flex children of the outer
    // view's 260 px viewport column (380 px of content). Without
    // shrink protection both compress proportionally to 82 px / 178 px
    // instead of painting at their declared 120 px / 260 px and being
    // clipped by the outer viewport.
    let mut header = Container::new()
        .fluid_w(576.0)
        .h_px(120.0)
        .bg(ACCENT)
        .padding_xy(16.0, 0.0)
        .align_items(AlignItems::Center)
        .child(
            UiText::new("Outer collapsible header · 120 px")
                .size(15.0)
                .color(Color::WHITE),
        );
    header.style_mut().flex_shrink = 0.0;
    header.style_mut().min_height = Val::Px(120.0);
    header.spawn_into(cx.commands, Some(outer));

    let mut inner_builder = ScrollView::vertical()
        .fluid_w(576.0)
        .h_px(260.0)
        .show_scrollbar(true)
        .extents(Vec2::new(576.0, 260.0), Vec2::new(576.0, 20.0 * 30.0))
        .children(numbered_rows(20, 30.0, "Inner row"));
    inner_builder.style_mut().flex_shrink = 0.0;
    inner_builder.style_mut().min_height = Val::Px(260.0);
    let inner = inner_builder.spawn_into(cx.commands, Some(outer));

    cx.commands
        .entity(outer)
        .insert(NestedScrollCoordinator::new(outer, [inner]).with_header_extent_px(120.0));

    let controls = flow_row(cx, card);
    let inner_end = button(cx, controls, "Inner to end");
    cx.commands.entity(inner_end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(inner, Vec2::new(0.0, 20.0 * 30.0 - 260.0)));
        },
    );
    let reset = button(cx, controls, "Reset both");
    cx.commands.entity(reset).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(outer, Vec2::ZERO));
            writer.write(ScrollTo::jump(inner, Vec2::ZERO));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S10: TwoDimensionalScrollView
// ---------------------------------------------------------------------------

/// Builds the 8 × 8 chequered block that the 2D scroll view pans over.
fn two_dimensional_block() -> Column {
    let mut block = Column::new()
        .size_px(880.0, 640.0)
        .gap(0.0)
        .cross_axis_alignment(CrossAxisAlignment::Start);
    for row in 0..8_usize {
        let mut line = Row::new().spacing(0.0).main_axis_size(MainAxisSize::Min);
        for column in 0..8_usize {
            let color = if (row + column) % 2 == 0 {
                ACCENT
            } else {
                PANEL_LIGHT
            };
            line = line.child(
                Container::new()
                    .size_px(110.0, 80.0)
                    .bg(color)
                    .align_items(AlignItems::Center)
                    .justify_content(JustifyContent::Center)
                    .child(
                        UiText::new(format!("{},{}", row + 1, column + 1))
                            .size(11.0)
                            .color(Color::WHITE),
                    ),
            );
        }
        block = block.child(line);
    }
    block
}

/// Spawns the `TwoDimensionalScrollView` sample: vertical and horizontal axes scroll
/// independently over one large block.
pub(super) fn twodimensionalscrollview(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "TwoDimensionalScrollView",
        "An outer vertical ScrollView nests an inner horizontal ScrollView around an 880 × 640 grid block.",
    );
    let card = panel(cx, page, 840.0, 420.0);
    caption(
        cx,
        card,
        "TwoDimensionalScrollView · vertical and horizontal axes scroll independently · TwoDimensionalHandles drives both",
    );
    let view = TwoDimensionalScrollView::new()
        .fluid_w(760.0)
        .h_px(220.0)
        .show_scrollbar(true)
        .child(two_dimensional_block())
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let corner = button(cx, controls, "Animate to far corner");
    cx.commands.entity(corner).observe(
        move |_: On<GestureActivated>,
              mut writer: MessageWriter<ScrollTo>,
              handles: Query<&TwoDimensionalHandles>| {
            let Ok(handles) = handles.get(view) else {
                return;
            };
            writer.write(ScrollTo::animate(
                handles.horizontal,
                Vec2::new(120.0, 0.0),
                0.35,
                EasingCurve::EaseInOut,
            ));
            writer.write(ScrollTo::animate(
                handles.vertical,
                Vec2::new(0.0, 420.0),
                0.35,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let origin = button(cx, controls, "Back to origin");
    cx.commands.entity(origin).observe(
        move |_: On<GestureActivated>,
              mut writer: MessageWriter<ScrollTo>,
              handles: Query<&TwoDimensionalHandles>| {
            let Ok(handles) = handles.get(view) else {
                return;
            };
            writer.write(ScrollTo::jump(handles.horizontal, Vec2::ZERO));
            writer.write(ScrollTo::jump(handles.vertical, Vec2::ZERO));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S11: VirtualListView
// ---------------------------------------------------------------------------

/// Spawns the `VirtualListView` sample: 1,000 logical rows of which only the visible window is
/// materialized.
pub(super) fn virtuallistview(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "VirtualListView",
        "One thousand logical rows are described, but only the visible and cached window is materialized.",
    );
    let card = panel(cx, page, 840.0, 400.0);
    caption(
        cx,
        card,
        "VirtualListView::new(1_000, 32 px, 220 px) · thumb_visibility(true) · 1,000 logical rows",
    );
    let list = VirtualListView::new(1_000, 32.0, 220.0, |index, commands, parent| {
        Container::new()
            .w_full()
            .h_px(32.0)
            .padding_xy(12.0, 0.0)
            .bg(row_color(index))
            .align_items(AlignItems::Center)
            .child(
                UiText::new(format!("Virtual item {:04}", index + 1))
                    .size(12.0)
                    .color(TEXT),
            )
            .spawn_into(commands, Some(parent))
    })
    .fluid_w(760.0)
    .h_px(220.0)
    .show_scrollbar(true)
    .thumb_visibility(true)
    .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(list, Vec2::ZERO));
        },
    );
    let middle = button(cx, controls, "Animate to item 500");
    cx.commands.entity(middle).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                list,
                Vec2::new(0.0, 16_000.0),
                0.4,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let end = button(cx, controls, "Jump to end");
    cx.commands.entity(end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(list, Vec2::new(0.0, 1_000.0 * 32.0 - 220.0)));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S12: VirtualGridView
// ---------------------------------------------------------------------------

/// Spawns the `VirtualGridView` sample: a four-column grid that materializes only the rows
/// intersecting the viewport.
pub(super) fn virtualgridview(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "VirtualGridView",
        "A four-column virtual grid materializes only the rows that intersect the viewport plus the pixel cache.",
    );
    let card = panel(cx, page, 840.0, 400.0);
    caption(
        cx,
        card,
        "VirtualGridView::new(600 items, 4 columns, 68 × 72 px cells, 220 px viewport) · fixed-extent rows",
    );
    let grid = VirtualGridView::new(600, 4, 72.0, 68.0, 220.0, |index, commands, parent| {
        let color = if index % 2 == 0 { ACCENT3 } else { ACCENT4 };
        Container::new()
            .size_px(68.0, 72.0)
            .padding(3.0)
            .child(
                Container::new()
                    .w_full()
                    .h_full()
                    .rounded(8.0)
                    .bg(color)
                    .align_items(AlignItems::Center)
                    .justify_content(JustifyContent::Center)
                    .child(
                        UiText::new(format!("{}", index + 1))
                            .size(12.0)
                            .color(Color::WHITE),
                    ),
            )
            .spawn_into(commands, Some(parent))
    })
    .fluid_w(400.0)
    .h_px(220.0)
    .show_scrollbar(true)
    .track_visibility(true)
    .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(grid, Vec2::ZERO));
        },
    );
    let middle = button(cx, controls, "Animate to middle");
    cx.commands.entity(middle).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                grid,
                Vec2::new(0.0, 5_400.0),
                0.4,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let end = button(cx, controls, "Jump to end");
    cx.commands.entity(end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(grid, Vec2::new(0.0, 150.0 * 72.0 - 220.0)));
        },
    );
}
