//! `CUP-S06`: CupertinoSlidingSegmentedControl (`cupertino-cupertinoslidingsegmentedcontrol`).

use bevy::prelude::*;
use bevy_ui_cupertino::{CupertinoColors, CupertinoSlidingSegmentedControl};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SegmentReadout, on_segmented_changed, spawn_caption, spawn_card, spawn_node, spawn_row,
    spawn_text, spawn_text_weighted, status_pill,
};

/// Spawns one sliding segmented control with its readout and shared change handler.
fn spawn_control(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    title: &'static str,
    labels: &'static [&'static str],
    status: Entity,
    control: CupertinoSlidingSegmentedControl,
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

/// Builds the sample page with sliding-thumb, proportional, and momentary variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSlidingSegmentedControl",
        "Modern pill segmented controls with a spring-driven sliding thumb, drag tracking, proportional widths, momentary mode, and disabled children.",
    );
    let status = status_pill(
        cx,
        page,
        "Tap a segment or drag horizontally from the highlighted segment; CupertinoSegmentedChanged reports selection.",
    );

    let main_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        main_card,
        "Home · Map · Plan",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let _ = spawn_control(
        cx,
        main_card,
        "Navigation",
        &["Home", "Map", "Plan"],
        status,
        CupertinoSlidingSegmentedControl::new([(0_u32, "Home"), (1, "Map"), (2, "Plan")], Some(0))
            .height(32.0)
            .width(360.0),
        "Navigation: Home (value 0)",
    );
    spawn_caption(
        cx,
        main_card,
        "The thumb follows drags directly and commits on release; its critically damped spring retargets mid-flight without jumping, settling in about 412 ms. Separators fade beside the highlighted segment and the pressed content scales slightly.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Proportional, momentary, and custom-color variants",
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
    spawn_caption(cx, cell, "Proportional widths · Shared disabled");
    let _ = spawn_control(
        cx,
        cell,
        "Section",
        &["Photos", "Library", "Albums", "Shared"],
        status,
        CupertinoSlidingSegmentedControl::new(
            [
                (0_u32, "Photos"),
                (1, "Library"),
                (2, "Albums"),
                (3, "Shared"),
            ],
            Some(0),
        )
        .proportional_width(true)
        .disabled_child(3)
        .width(270.0)
        .height(32.0),
        "Section: Photos (value 0)",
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
    spawn_caption(cx, cell, "Momentary mode · no persistent thumb");
    let _ = spawn_control(
        cx,
        cell,
        "Momentary",
        &["Day", "Week", "Month"],
        status,
        CupertinoSlidingSegmentedControl::new([(0_u32, "Day"), (1, "Week"), (2, "Month")], None)
            .is_momentary(true)
            .width(250.0)
            .height(32.0),
        "Momentary: press a segment",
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
    spawn_caption(cx, cell, "Custom thumb and track colors");
    let _ = spawn_control(
        cx,
        cell,
        "Calls tab",
        &["Chats", "Calls", "Voicemail"],
        status,
        CupertinoSlidingSegmentedControl::new(
            [(0_u32, "Chats"), (1, "Calls"), (2, "Voicemail")],
            Some(1),
        )
        .thumb_color(CupertinoColors::SYSTEM_ORANGE)
        .background_color(Some(CupertinoColors::QUATERNARY_SYSTEM_FILL))
        .width(260.0)
        .height(32.0),
        "Calls tab: Calls (value 1)",
    );

    spawn_caption(
        cx,
        variants,
        "Disabled children ignore gestures but remain programmatically selectable. Momentary mode emits CupertinoSegmentedChanged on press without keeping a selection; the thumb springs and content opacity follow reduced-motion and RTL settings.",
    );
}
