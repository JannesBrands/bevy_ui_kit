//! `CUP-S03`: CupertinoSwitch (`cupertino-cupertinoswitch`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoHapticKind, CupertinoHapticRequested, CupertinoSwitch,
    CupertinoSwitchChanged,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status,
};

/// Marks an interactive switch with the label shown in status messages.
#[derive(Component)]
struct SwitchLabel(&'static str);

/// Counts light haptic requests so the sample can show a running total.
#[derive(Component)]
struct HapticTicks(u32);

/// Updates the haptic counter text whenever a light haptic is requested.
fn on_switch_haptic(
    haptic: On<CupertinoHapticRequested>,
    mut counters: Query<(&mut HapticTicks, &mut Text)>,
) {
    if haptic.kind != CupertinoHapticKind::Light {
        return;
    }
    for (mut ticks, mut text) in &mut counters {
        ticks.0 = ticks.0.saturating_add(1);
        text.0 = format!("Haptic requests (Light): {}", ticks.0);
    }
}

/// Spawns one labelled switch cell, wiring change events when `interactive`.
fn spawn_switch_cell(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &'static str,
    switch: CupertinoSwitch,
    interactive: bool,
    status: Entity,
) -> Entity {
    let cell = spawn_node(
        cx,
        parent,
        Node {
            width: Val::Px(156.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    let entity = switch.spawn(cx.commands, cell, cx.cupertino_theme);
    spawn_text(cx, cell, label, 13.0, CupertinoColors::LABEL);
    if interactive {
        cx.commands
            .entity(entity)
            .insert(SwitchLabel(label))
            .observe(
                move |changed: On<CupertinoSwitchChanged>,
                      labels: Query<&SwitchLabel>,
                      mut texts: Query<&mut Text>| {
                    let label = labels.get(changed.entity).map_or("Switch", |label| label.0);
                    let state = if changed.value { "ON" } else { "OFF" };
                    update_status(
                        &mut texts,
                        status,
                        format!("{label}: {state} (CupertinoSwitchChanged)"),
                    );
                },
            );
    }
    entity
}

/// Spawns the `CupertinoSwitch` sample page.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSwitch",
        "On, off, disabled, and custom-colored iOS switches with tap, drag, and keyboard toggling.",
    );
    let status = status_pill(
        cx,
        page,
        "Tap or drag a switch; CupertinoSwitchChanged reports each committed value.",
    );
    let _ = cx.commands.add_observer(on_switch_haptic);

    let states = spawn_card(cx, page);
    spawn_text_weighted(cx, states, "States", 14.0, 600, CupertinoColors::LABEL);
    let row = spawn_row(cx, states, 16.0);
    let _ = spawn_switch_cell(cx, row, "On", CupertinoSwitch::checked(), true, status);
    let _ = spawn_switch_cell(cx, row, "Off", CupertinoSwitch::new(false), true, status);
    let _ = spawn_switch_cell(
        cx,
        row,
        "Disabled on",
        CupertinoSwitch::checked().disabled(),
        false,
        status,
    );
    let _ = spawn_switch_cell(
        cx,
        row,
        "Disabled off",
        CupertinoSwitch::new(false).disabled(),
        false,
        status,
    );
    spawn_caption(
        cx,
        states,
        "Tap toggles, horizontal drag commits past 70% of the track and reverses below 20%, and focused Space/Enter flips it. Disabled switches reject input and leave the tab order.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Color and theme options",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 16.0);
    let _ = spawn_switch_cell(
        cx,
        row,
        "Theme primary",
        CupertinoSwitch::checked().apply_theme(Some(true)),
        true,
        status,
    );
    let _ = spawn_switch_cell(
        cx,
        row,
        "System green",
        CupertinoSwitch::checked().apply_theme(Some(false)),
        true,
        status,
    );
    let _ = spawn_switch_cell(
        cx,
        row,
        "Purple track",
        CupertinoSwitch::checked().active_track_color(CupertinoColors::SYSTEM_PURPLE),
        true,
        status,
    );
    let _ = spawn_switch_cell(
        cx,
        row,
        "Orange off track",
        CupertinoSwitch::new(false)
            .inactive_track_color(CupertinoColors::SYSTEM_ORANGE)
            .inactive_thumb_color(CupertinoColors::SYSTEM_YELLOW),
        true,
        status,
    );
    let haptics = spawn_text(
        cx,
        variants,
        "Haptic requests (Light): 0",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(haptics).insert(HapticTicks(0));
    spawn_caption(
        cx,
        variants,
        "apply_theme(Some(true)) follows the theme primary color, Some(false) keeps systemGreen, and active_track_color always wins. Each flip requests Light haptic feedback and animates the 200 ms thumb run plus the 300 ms press stretch.",
    );
}
