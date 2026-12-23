//! `CUP-P01`: CupertinoPicker (`cupertino-cupertinopicker`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoChangeReportingBehavior, CupertinoColors, CupertinoPicker, CupertinoPickerChanged,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status,
};

const ITEMS: &[&str] = &["Item 1", "Item 2", "Item 3", "Item 4", "Item 5"];
const COLORS: &[&str] = &["Red", "Orange", "Yellow", "Green", "Blue", "Purple"];
const DAYS: &[&str] = &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const OVERLAY_OFF: &[&str] = &["Alpha", "Bravo", "Charlie", "Delta"];
const LOCKED: &[&str] = &["Locked A", "Locked B", "Locked C"];

/// Links a wheel picker to its labels and the texts updated on each selection.
#[derive(Component)]
struct WheelInfo {
    labels: &'static [&'static str],
    readout: Entity,
    status: Entity,
}

/// Updates the readout and status texts when a wheel picker reports a new selection.
fn on_picker_changed(
    changed: On<CupertinoPickerChanged>,
    infos: Query<&WheelInfo>,
    mut texts: Query<&mut Text>,
) {
    let Ok(info) = infos.get(changed.entity) else {
        return;
    };
    let label = info.labels.get(changed.index).copied().unwrap_or("item");
    update_status(
        &mut texts,
        info.readout,
        format!("Selected: {label} (index {})", changed.index),
    );
    update_status(
        &mut texts,
        info.status,
        format!("CupertinoPickerChanged: {label} (index {})", changed.index),
    );
}

/// Builds one titled cell containing a wheel picker and its change readout.
fn wheel_cell(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    title: &'static str,
    labels: &'static [&'static str],
    status: Entity,
    picker: CupertinoPicker,
    initial: &str,
) -> Entity {
    let cell = spawn_node(
        cx,
        parent,
        Node {
            width: Val::Px(220.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    spawn_caption(cx, cell, title);
    let entity = picker
        .items(labels.iter().copied())
        .spawn(cx.commands, cell, cx.cupertino_theme);
    let readout = spawn_text(cx, cell, initial, 13.0, CupertinoColors::SECONDARY_LABEL);
    cx.commands
        .entity(entity)
        .insert(WheelInfo {
            labels,
            readout,
            status,
        })
        .observe(on_picker_changed);
    entity
}

/// Builds the sample page with bounded, looping, magnifier, and disabled wheels.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoPicker",
        "iOS wheel drums with bounded and looping scrolling, momentum, tap-to-item, magnifier, overlay, and disabled variants.",
    );
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Drag, flick, tap, or keyboard-step a wheel; CupertinoPickerChanged reports the selected index.",
    );

    let main_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        main_card,
        "Bounded and looping wheels",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, main_card, 24.0);
    let _ = wheel_cell(
        cx,
        row,
        "Bounded · item_extent 32 · visible_items 3",
        ITEMS,
        status,
        CupertinoPicker::new()
            .item_extent(32.0)
            .visible_items(3)
            .initial_index(0)
            .width(210.0)
            .height(140.0),
        "Selected: Item 1 (index 0)",
    );
    let _ = wheel_cell(
        cx,
        row,
        "Looping colors · OnScrollEnd reporting",
        COLORS,
        status,
        CupertinoPicker::new()
            .item_extent(34.0)
            .visible_items(5)
            .initial_index(4)
            .looping(true)
            .selection_overlay(true)
            .overlay_color(CupertinoColors::SECONDARY_SYSTEM_FILL)
            .background_color(CupertinoColors::TERTIARY_SYSTEM_GROUPED_BACKGROUND)
            .change_reporting_behavior(CupertinoChangeReportingBehavior::OnScrollEnd)
            .width(210.0)
            .height(140.0),
        "Selected: Blue (index 4)",
    );
    spawn_caption(
        cx,
        main_card,
        "Drag or flick for momentum, tap a row to animate it into the selection band, or focus with Tab and step using Arrow/PageUp/PageDown/Home/End. Crossing a row requests Selection haptics; OnScrollEnd reports only after settling.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Magnifier, overlay, and disabled states",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 20.0);
    let _ = wheel_cell(
        cx,
        row,
        "Magnifier · overlay_height 34",
        DAYS,
        status,
        CupertinoPicker::new()
            .item_extent(30.0)
            .visible_items(5)
            .initial_index(2)
            .use_magnifier(true)
            .magnification(1.15)
            .overlay_height(34.0)
            .background_color(CupertinoColors::TERTIARY_SYSTEM_BACKGROUND)
            .width(195.0)
            .height(130.0),
        "Selected: Wed (index 2)",
    );
    let _ = wheel_cell(
        cx,
        row,
        "Selection overlay off",
        OVERLAY_OFF,
        status,
        CupertinoPicker::new()
            .item_extent(32.0)
            .visible_items(3)
            .initial_index(1)
            .selection_overlay(false)
            .width(180.0)
            .height(130.0),
        "Selected: Bravo (index 1)",
    );
    let disabled_cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(220.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    spawn_caption(cx, disabled_cell, "Disabled wheel · enabled(false)");
    let _ = CupertinoPicker::new()
        .items(LOCKED.iter().copied())
        .item_extent(32.0)
        .visible_items(3)
        .initial_index(1)
        .enabled(false)
        .width(190.0)
        .height(130.0)
        .spawn(cx.commands, disabled_cell, theme);
    spawn_caption(
        cx,
        disabled_cell,
        "Ignores pointer and keyboard; no tab stop.",
    );
}
