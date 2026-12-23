//! `CUP-S05`: CupertinoSegmentedControl (`cupertino-cupertinosegmentedcontrol`).

use bevy::prelude::*;
use bevy_ui_cupertino::{CupertinoColors, CupertinoSegmentedControl};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SegmentReadout, on_segmented_changed, spawn_caption, spawn_card, spawn_node, spawn_row,
    spawn_text, spawn_text_weighted, status_pill,
};

/// Spawns one segmented control with its readout and shared change handler.
fn spawn_control(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    title: &'static str,
    labels: &'static [&'static str],
    status: Entity,
    control: CupertinoSegmentedControl,
    initial: &str,
) -> Entity {
    let entity = control.spawn(cx.commands, parent, cx.cupertino_theme);
    crate::ui::cap_width(cx.commands, entity);
    let readout = spawn_text(cx, parent, initial, 13.0, CupertinoColors::SECONDARY_LABEL);
    cx.commands
        .entity(entity)
        .insert(SegmentReadout {
            title,
            labels,
            readout,
            status,
        })
        .observe(on_segmented_changed);
    entity
}

/// Builds the sample page with classic segmented controls and disabled variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSegmentedControl",
        "Classic bordered iOS segmented controls with color fades, disabled segments, custom colors, and live selection events.",
    );
    let status = status_pill(
        cx,
        page,
        "Click a segment or use arrow keys and Home/End; CupertinoSegmentedChanged reports the selected value.",
    );

    let main_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        main_card,
        "One · Two · Three",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let _ = spawn_control(
        cx,
        main_card,
        "One/Two/Three",
        &["One", "Two", "Three"],
        status,
        CupertinoSegmentedControl::new([(0_u32, "One"), (1, "Two"), (2, "Three")], Some(0)),
        "One/Two/Three: One (value 0)",
    );
    spawn_caption(
        cx,
        main_card,
        "Activating a segment emits CupertinoSegmentedChanged on the control root and cross-fades selected/unselected colors over 165 ms.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Disabled segment, custom colors, and disabled control",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 14.0);

    let cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(270.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(6.0),
            ..default()
        },
    );
    spawn_caption(cx, cell, "Disabled segment: Photos");
    let _ = spawn_control(
        cx,
        cell,
        "Tabs",
        &["News", "Maps", "Photos", "Saved"],
        status,
        CupertinoSegmentedControl::new(
            [(0_u32, "News"), (1, "Maps"), (2, "Photos"), (3, "Saved")],
            Some(1),
        )
        .disabled_segment(2)
        .height(32.0),
        "Tabs: Maps (value 1)",
    );

    let cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(270.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(6.0),
            ..default()
        },
    );
    spawn_caption(cx, cell, "Custom purple palette");
    let _ = spawn_control(
        cx,
        cell,
        "Priority",
        &["Low", "Medium", "High"],
        status,
        CupertinoSegmentedControl::new([(0_u32, "Low"), (1, "Medium"), (2, "High")], Some(2))
            .selected_color(CupertinoColors::SYSTEM_PURPLE)
            .unselected_color(CupertinoColors::WHITE)
            .border_color(CupertinoColors::SYSTEM_PURPLE)
            .height(32.0),
        "Priority: High (value 2)",
    );

    let cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(270.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(6.0),
            ..default()
        },
    );
    spawn_caption(cx, cell, "Whole control disabled");
    let _ = CupertinoSegmentedControl::new([(0_u32, "Auto"), (1, "Light"), (2, "Dark")], Some(1))
        .disabled()
        .height(32.0)
        .spawn(cx.commands, cell, cx.cupertino_theme);
    spawn_text(
        cx,
        cell,
        "No pointer focus, keyboard navigation, or events.",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );

    spawn_caption(
        cx,
        variants,
        "Disabled segments are greyed out and skipped by pointer and keyboard navigation. state().select_value / select_index / clear_selection are available for programmatic control.",
    );
}
