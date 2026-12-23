//! Sliver viewport samples FND-S13..FND-S20: CustomScrollView, SliverToBoxAdapter,
//! SliverPadding, SliverList, SliverFixedExtentList, SliverGrid,
//! SliverMeasuredList, and SliverPersistentHeader.

use std::sync::Arc;

use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::SliverMeasuredList;
use bevy_ui_foundation::{
    GestureActivated, ScrollTo, Sliver, SliverFixedExtentList, SliverGrid, SliverGridDelegate,
    SliverList, SliverPadding, SliverPersistentHeader, SliverSection, SliverToBoxAdapter,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

// ---------------------------------------------------------------------------
// Shared sliver section factories
// ---------------------------------------------------------------------------

/// Spawns a full-section box with a title and subtitle inside a sliver viewport.
fn spawn_sliver_box(
    commands: &mut Commands,
    parent: Entity,
    bg: Color,
    title: &str,
    subtitle: &str,
) -> Entity {
    Container::new()
        .w_full()
        .h_full()
        .bg(bg)
        .padding_xy(18.0, 0.0)
        .align_items(AlignItems::Center)
        .child(
            Column::new()
                .gap(2.0)
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .child(UiText::new(title).size(16.0).color(Color::WHITE))
                .child(
                    UiText::new(subtitle)
                        .size(11.0)
                        .color(Color::srgba(1.0, 1.0, 1.0, 0.82)),
                ),
        )
        .spawn_into(commands, Some(parent))
}

/// Spawns one fixed-height list row with a background colour and text.
fn spawn_sliver_item(
    commands: &mut Commands,
    parent: Entity,
    height: f32,
    text: impl Into<String>,
    bg: Color,
) -> Entity {
    let mut row = Container::new()
        .w_full()
        .h_px(height)
        .padding_xy(14.0, 0.0)
        .bg(bg)
        .align_items(AlignItems::Center);
    row.style_mut().flex_shrink = 0.0;
    row.child(UiText::new(text).size(12.0).color(TEXT))
        .spawn_into(commands, Some(parent))
}

/// Spawns a 48 px square grid tile with a centred label.
fn spawn_grid_tile(
    commands: &mut Commands,
    parent: Entity,
    text: impl Into<String>,
    bg: Color,
) -> Entity {
    Container::new()
        .size_px(48.0, 48.0)
        .bg(bg)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new(text).size(11.0).color(Color::WHITE))
        .spawn_into(commands, Some(parent))
}

/// Spawns an 80 px header band with left-aligned text.
fn spawn_sliver_header(commands: &mut Commands, parent: Entity, text: &str, bg: Color) -> Entity {
    Container::new()
        .w_full()
        .h_px(80.0)
        .bg(bg)
        .padding_xy(16.0, 0.0)
        .align_items(AlignItems::Center)
        .child(UiText::new(text).size(14.0).color(Color::WHITE))
        .spawn_into(commands, Some(parent))
}

/// Returns the height of variable-height row `index`, cycling through four values between 44 and
/// 86 px.
fn variable_list_extent(index: usize) -> f32 {
    match index % 4 {
        0 => 44.0,
        1 => 64.0,
        2 => 86.0,
        _ => 54.0,
    }
}

/// Returns a measured height between 42 and 90 px that depends on `index % 4`.
fn measured_item_extent(index: usize) -> f32 {
    42.0 + (index % 4) as f32 * 16.0
}

// ---------------------------------------------------------------------------
// FND-S13: CustomScrollView
// ---------------------------------------------------------------------------

/// Spawns the `CustomScrollView` sample: a box banner, a fixed-extent list, and a grid section in
/// one viewport.
pub(super) fn customscrollview(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "CustomScrollView",
        "One sliver viewport composes a box banner, a fixed-extent list, and a three-column grid section.",
    );
    let card = panel(cx, page, 840.0, 410.0);
    caption(
        cx,
        card,
        "CustomScrollView::new() · SliverSection::to_box + fixed_extent_list + grid · wheel/drag scroll",
    );
    let view = CustomScrollView::new()
        .fluid_w(760.0)
        .h_px(230.0)
        .show_scrollbar(true)
        .sliver(SliverSection::to_box(84.0, move |commands, parent| {
            spawn_sliver_box(
                commands,
                parent,
                ACCENT,
                "SliverToBoxAdapter banner",
                "84 px box section",
            )
        }))
        .sliver(SliverSection::fixed_extent_list(
            38.0,
            18,
            move |index, commands, parent| {
                spawn_sliver_item(
                    commands,
                    parent,
                    38.0,
                    format!("Fixed item {:02}", index + 1),
                    row_color(index),
                )
            },
        ))
        .sliver(SliverSection::grid(
            SliverGridDelegate::FixedCrossAxisCount {
                cross_axis_count: 3,
                main_axis_spacing_px: 4.0,
                cross_axis_spacing_px: 4.0,
                child_aspect_ratio: 1.0,
                main_axis_extent_px: Some(52.0),
            },
            30,
            move |index, commands, parent| {
                let color = if index % 2 == 0 { ACCENT3 } else { ACCENT4 };
                spawn_grid_tile(commands, parent, format!("{}", index + 1), color)
            },
        ))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );
    let grid = button(cx, controls, "Jump to grid section");
    cx.commands.entity(grid).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, 820.0),
                0.3,
                EasingCurve::EaseInOut,
            ));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S14: SliverToBoxAdapter
// ---------------------------------------------------------------------------

/// Spawns the `SliverToBoxAdapter` sample: four box sections of known extent inside a
/// `CustomScrollView`.
pub(super) fn slivertoboxadapter(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SliverToBoxAdapter",
        "Four box sections of known main-axis extent scroll inside a CustomScrollView.",
    );
    let intro = SliverToBoxAdapter::new(96.0);
    let intro_extent = intro.scroll_extent(760.0);
    let card = panel(cx, page, 840.0, 410.0);
    caption(
        cx,
        card,
        format!(
            "SliverToBoxAdapter::new(96 px).scroll_extent(760) = {intro_extent:.0} px · four box sections total 468 px"
        ),
    );
    let view = CustomScrollView::new()
        .fluid_w(760.0)
        .h_px(230.0)
        .show_scrollbar(true)
        .sliver(SliverSection::to_box(
            intro_extent,
            move |commands, parent| {
                spawn_sliver_box(
                    commands,
                    parent,
                    ACCENT,
                    "SliverToBoxAdapter banner",
                    "96 px main-axis extent",
                )
            },
        ))
        .sliver(SliverSection::to_box(72.0, move |commands, parent| {
            spawn_sliver_box(
                commands,
                parent,
                ACCENT3,
                "Second box section · 72 px",
                "A fixed-height info strip",
            )
        }))
        .sliver(SliverSection::to_box(160.0, move |commands, parent| {
            spawn_sliver_box(
                commands,
                parent,
                ACCENT4,
                "Tall box section · 160 px",
                "Box children stretch to the section cross extent",
            )
        }))
        .sliver(SliverSection::to_box(140.0, move |commands, parent| {
            spawn_sliver_box(
                commands,
                parent,
                ACCENT2,
                "Final box section · 140 px",
                "End of the box sequence",
            )
        }))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );
    let middle = button(cx, controls, "Jump to tall box");
    cx.commands.entity(middle).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, 180.0),
                0.25,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let end = button(cx, controls, "Jump to end");
    cx.commands.entity(end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::new(0.0, 238.0)));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S15: SliverPadding
// ---------------------------------------------------------------------------

/// Spawns the `SliverPadding` sample: a fixed-extent list inset on both axes between a header
/// and a footer box.
pub(super) fn sliverpadding(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SliverPadding",
        "SliverPadding insets a fixed-extent list on the main and cross axes between a header and footer box.",
    );
    let leading = 22.0_f32;
    let trailing = 28.0_f32;
    let cross = 24.0_f32;
    let probe = SliverPadding {
        leading_px: leading,
        trailing_px: trailing,
        cross_leading_px: cross,
        cross_trailing_px: cross,
        inner: Arc::new(SliverToBoxAdapter::new(40.0)),
    };
    let main_padding = probe.main_axis_padding_px();
    let card = panel(cx, page, 840.0, 410.0);
    caption(
        cx,
        card,
        format!(
            "SliverPadding leading {leading:.0} / trailing {trailing:.0} / cross {cross:.0} px (main total {main_padding:.0} px) around 18 fixed rows"
        ),
    );
    let view = CustomScrollView::new()
        .fluid_w(760.0)
        .h_px(230.0)
        .show_scrollbar(true)
        .sliver(SliverSection::to_box(76.0, move |commands, parent| {
            spawn_sliver_box(
                commands,
                parent,
                PANEL_LIGHT,
                "Header box · 76 px",
                "Above the padded list section",
            )
        }))
        .sliver(SliverSection::padding(
            leading,
            trailing,
            cross,
            cross,
            SliverSection::fixed_extent_list(38.0, 18, move |index, commands, parent| {
                spawn_sliver_item(
                    commands,
                    parent,
                    38.0,
                    format!("Padded row {:02}", index + 1),
                    row_color(index),
                )
            }),
        ))
        .sliver(SliverSection::to_box(110.0, move |commands, parent| {
            spawn_sliver_box(
                commands,
                parent,
                ACCENT2,
                "Footer box · 110 px",
                "Below the padded list section",
            )
        }))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );
    let list = button(cx, controls, "Animate into padded list");
    cx.commands.entity(list).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, 400.0),
                0.3,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let footer = button(cx, controls, "Jump to footer");
    cx.commands.entity(footer).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::new(0.0, 690.0)));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S16: SliverList
// ---------------------------------------------------------------------------

/// Spawns the `SliverList` sample: 28 variable-height rows built from known per-item extents.
pub(super) fn sliverlist(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SliverList",
        "A SliverList of 28 variable-height items uses known per-item extents to lay out and materialize rows.",
    );
    let extents: Vec<f32> = (0..28).map(variable_list_extent).collect();
    let metadata = SliverList::new(extents.clone());
    let total_extent = metadata.scroll_extent(760.0);
    let half_offset: f32 = extents.iter().take(14).sum();
    let card = panel(cx, page, 840.0, 410.0);
    caption(
        cx,
        card,
        format!(
            "SliverList::new(known extents) · 28 variable-height rows (44–86 px) · total {total_extent:.0} px"
        ),
    );
    let view = CustomScrollView::new()
        .fluid_w(760.0)
        .h_px(230.0)
        .show_scrollbar(true)
        .sliver(SliverSection::list(
            extents,
            move |index, commands, parent| {
                let extent = variable_list_extent(index);
                spawn_sliver_item(
                    commands,
                    parent,
                    extent,
                    format!("Variable row {:02} · {extent:.0} px", index + 1),
                    row_color(index),
                )
            },
        ))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );
    let middle = button(cx, controls, "Jump to row 15");
    cx.commands.entity(middle).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, half_offset),
                0.3,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let end = button(cx, controls, "Jump to end");
    cx.commands.entity(end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(
                view,
                Vec2::new(0.0, (total_extent - 230.0).max(0.0)),
            ));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S17: SliverFixedExtentList
// ---------------------------------------------------------------------------

/// Spawns the `SliverFixedExtentList` sample: 60 uniform rows that skip variable-height layout
/// work.
pub(super) fn sliverfixedextentlist(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SliverFixedExtentList",
        "Sixty uniform 34 px items scroll without variable-height layout work; only the cache window materializes.",
    );
    let metadata = SliverFixedExtentList::new(34.0, 60);
    let total_extent = metadata.scroll_extent(760.0);
    let card = panel(cx, page, 840.0, 410.0);
    caption(
        cx,
        card,
        format!(
            "SliverFixedExtentList::new(34 px, 60 items) · item_offset(30) = {:.0} px · total {total_extent:.0} px",
            metadata.item_offset(30)
        ),
    );
    let view = CustomScrollView::new()
        .fluid_w(760.0)
        .h_px(230.0)
        .show_scrollbar(true)
        .sliver(SliverSection::fixed_extent_list(
            34.0,
            60,
            move |index, commands, parent| {
                spawn_sliver_item(
                    commands,
                    parent,
                    34.0,
                    format!("Fixed item {:02}", index + 1),
                    row_color(index),
                )
            },
        ))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );
    let mid = button(cx, controls, "Animate to item 30");
    cx.commands.entity(mid).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, 1020.0),
                0.3,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let end = button(cx, controls, "Jump to end");
    cx.commands.entity(end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(
                view,
                Vec2::new(0.0, (total_extent - 230.0).max(0.0)),
            ));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S18: SliverGrid
// ---------------------------------------------------------------------------

/// Spawns the `SliverGrid` sample: 72 tiles in four columns, virtualized by row.
pub(super) fn slivergrid(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SliverGrid",
        "A four-column regular-tile SliverGrid virtualizes 72 rectangular tiles (58 px tall) by row.",
    );
    let delegate = SliverGridDelegate::FixedCrossAxisCount {
        cross_axis_count: 4,
        main_axis_spacing_px: 6.0,
        cross_axis_spacing_px: 6.0,
        child_aspect_ratio: 1.0,
        main_axis_extent_px: Some(58.0),
    };
    let metadata = SliverGrid::new(delegate, 72);
    let rows = metadata.row_count(760.0);
    let total_extent = metadata.scroll_extent(760.0);
    let card = panel(cx, page, 840.0, 410.0);
    caption(
        cx,
        card,
        format!(
            "SliverGrid · FixedCrossAxisCount(4, 58 px tiles, 6 px spacing) · {rows} rows · {total_extent:.0} px"
        ),
    );
    let view = CustomScrollView::new()
        .fluid_w(760.0)
        .h_px(230.0)
        .show_scrollbar(true)
        .sliver(SliverSection::grid(
            delegate,
            72,
            move |index, commands, parent| {
                let color = if index % 3 == 0 {
                    ACCENT3
                } else if index % 3 == 1 {
                    ACCENT4
                } else {
                    ACCENT
                };
                spawn_grid_tile(commands, parent, format!("{:02}", index + 1), color)
            },
        ))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );
    let mid = button(cx, controls, "Animate to middle rows");
    cx.commands.entity(mid).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, total_extent * 0.5),
                0.3,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let end = button(cx, controls, "Jump to end");
    cx.commands.entity(end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(
                view,
                Vec2::new(0.0, (total_extent - 230.0).max(0.0)),
            ));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S19: SliverMeasuredList
// ---------------------------------------------------------------------------

/// Spawns the `SliverMeasuredList` sample: rows start from an estimate and are corrected as
/// their real heights are measured.
pub(super) fn slivermeasuredlist(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SliverMeasuredList",
        "A measured list dead-reckons unmeasured rows from an estimate, then harvests laid-out heights and corrects the offset.",
    );
    let estimated = 48.0_f32;
    let initial_total = SliverMeasuredList::new(24, estimated).estimated_scroll_extent();
    let measured_total: f32 = (0..24).map(measured_item_extent).sum();
    let card = panel(cx, page, 840.0, 410.0);
    caption(
        cx,
        card,
        format!(
            "24 rows dead-reckoned at {estimated:.0} px (initial {initial_total:.0} px) · laid-out heights 42–90 px ({measured_total:.0} px)"
        ),
    );
    let view = CustomScrollView::new()
        .fluid_w(760.0)
        .h_px(230.0)
        .show_scrollbar(true)
        .sliver(SliverSection::measured_list(
            24,
            estimated,
            move |index, commands, parent| {
                let height = measured_item_extent(index);
                spawn_sliver_item(
                    commands,
                    parent,
                    height,
                    format!("Measured row {:02} · {height:.0} px", index + 1),
                    row_color(index),
                )
            },
        ))
        .spawn_into(cx.commands, Some(card));

    let controls = flow_row(cx, card);
    let top = button(cx, controls, "Top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );
    let mid = button(cx, controls, "Animate to lower rows");
    cx.commands.entity(mid).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, 760.0),
                0.3,
                EasingCurve::EaseInOut,
            ));
        },
    );
    let end = button(cx, controls, "Jump to end");
    cx.commands.entity(end).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(
                view,
                Vec2::new(0.0, (measured_total - 230.0).max(0.0)),
            ));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S20: SliverPersistentHeader
// ---------------------------------------------------------------------------

/// Spawns the `SliverPersistentHeader` sample: a pinned header and a floating one side by side
/// over matching lists.
pub(super) fn sliverpersistentheader(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SliverPersistentHeader",
        "Compare a pinned persistent header with a floating one: the pinned header shrinks from 96 to 44 px and sticks, while the floating one scrolls off and reveals on reverse scroll.",
    );
    let pinned_spec = SliverPersistentHeader::pinned(44.0, 96.0);
    let floating_spec = SliverPersistentHeader::floating(44.0, 96.0);
    let columns = flow_row(cx, page);

    let pinned_panel = panel(cx, columns, 410.0, 380.0);
    heading(cx, pinned_panel, "Pinned persistent header");
    caption(cx, pinned_panel, "Shrinks to 44 px and sticks at the top.");
    let pinned_view = CustomScrollView::new()
        .fluid_w(382.0)
        .h_px(220.0)
        .show_scrollbar(true)
        .sliver(SliverSection::pinned_header(
            pinned_spec.min_extent(),
            pinned_spec.max_extent(),
            move |_shrink, _overlap, commands, parent| {
                spawn_sliver_header(commands, parent, "Pinned header · 96 → 44 px", ACCENT)
            },
        ))
        .sliver(SliverSection::fixed_extent_list(
            38.0,
            20,
            move |index, commands, parent| {
                spawn_sliver_item(
                    commands,
                    parent,
                    38.0,
                    format!("Pinned list row {:02}", index + 1),
                    row_color(index),
                )
            },
        ))
        .spawn_into(cx.commands, Some(pinned_panel));

    let floating_panel = panel(cx, columns, 410.0, 380.0);
    heading(cx, floating_panel, "Floating persistent header");
    caption(
        cx,
        floating_panel,
        "Scrolls off, then reveals on reverse scroll.",
    );
    let floating_view = CustomScrollView::new()
        .fluid_w(382.0)
        .h_px(220.0)
        .show_scrollbar(true)
        .sliver(SliverSection::floating_header(
            floating_spec.min_extent(),
            floating_spec.max_extent(),
            move |_shrink, _overlap, commands, parent| {
                spawn_sliver_header(
                    commands,
                    parent,
                    "Floating header · 96 px → scrolls off",
                    ACCENT2,
                )
            },
        ))
        .sliver(SliverSection::fixed_extent_list(
            38.0,
            20,
            move |index, commands, parent| {
                spawn_sliver_item(
                    commands,
                    parent,
                    38.0,
                    format!("Floating list row {:02}", index + 1),
                    row_color(index),
                )
            },
        ))
        .spawn_into(cx.commands, Some(floating_panel));

    let controls = flow_row(cx, page);
    let down = button(cx, controls, "Jump both to 320 px");
    cx.commands.entity(down).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(pinned_view, Vec2::new(0.0, 320.0)));
            writer.write(ScrollTo::jump(floating_view, Vec2::new(0.0, 320.0)));
        },
    );
    let top = button(cx, controls, "Both to top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(pinned_view, Vec2::ZERO));
            writer.write(ScrollTo::jump(floating_view, Vec2::ZERO));
        },
    );
}
