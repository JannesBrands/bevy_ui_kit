//! `CUP-F09`: Haptics (`cupertino-haptics`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoHapticKind, CupertinoHapticRequested,
    CupertinoSlider, CupertinoSwitch,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_row, spawn_text, spawn_text_weighted,
};

/// Counts requested haptics by kind for the host event log.
#[derive(Component, Clone, Copy)]
struct HapticLog {
    light: u32,
    selection: u32,
    medium: u32,
    heavy: u32,
}

/// Stores the haptic kind a demo button emits when activated.
#[derive(Component, Clone, Copy)]
struct HapticKindButton(CupertinoHapticKind);

/// Builds the `CUP-F09` page logging haptic requests from widgets and buttons.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Haptics",
        "CupertinoHapticRequested events report impact kinds from widgets and demo buttons.",
    );

    let _ = cx.commands.add_observer(on_haptic_requested);

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Request each haptic kind",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Each button emits CupertinoHapticRequested with one CupertinoHapticKind. Bevy/Winit exposes no vibration API, so the host decides whether to vibrate, play a tick, or ignore the request.",
    );
    let buttons = spawn_row(cx, controls, 8.0);
    for (label, kind) in [
        ("Light impact", CupertinoHapticKind::Light),
        ("Selection click", CupertinoHapticKind::Selection),
        ("Medium impact", CupertinoHapticKind::Medium),
        ("Heavy impact", CupertinoHapticKind::Heavy),
    ] {
        let button = small_button(cx, buttons, label);
        cx.commands
            .entity(button)
            .insert(HapticKindButton(kind))
            .observe(on_haptic_kind_button);
    }

    let widgets = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        widgets,
        "Real widgets that emit haptic requests",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let switch_row = spawn_row(cx, widgets, 10.0);
    spawn_caption(cx, switch_row, "CupertinoSwitch · Light impact on toggle");
    let switch = CupertinoSwitch::new(false).spawn(cx.commands, switch_row, cx.cupertino_theme);
    let _ = switch;
    let slider_row = spawn_row(cx, widgets, 10.0);
    spawn_caption(
        cx,
        slider_row,
        "CupertinoSlider divisions 5 · Selection on steps / Medium at speed",
    );
    let slider = CupertinoSlider::new(2.0)
        .range(0.0, 5.0)
        .divisions(5)
        .width(240.0)
        .label("Haptic slider")
        .spawn(cx.commands, slider_row, cx.cupertino_theme);
    let _ = slider;
    spawn_caption(
        cx,
        widgets,
        "Widgets emit only at Flutter's documented edge sites (never every frame), so a global observer can map every request to one physical tick safely.",
    );

    let log_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        log_card,
        "Host event log",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let log = spawn_text(
        cx,
        log_card,
        format_haptic_log(
            HapticLog {
                light: 0,
                selection: 0,
                medium: 0,
                heavy: 0,
            },
            None,
        ),
        13.0,
        CupertinoColors::LABEL,
    );
    cx.commands.entity(log).insert(HapticLog {
        light: 0,
        selection: 0,
        medium: 0,
        heavy: 0,
    });
    spawn_caption(
        cx,
        log_card,
        "Toggle the switch, step the slider, or press the kind buttons above to feed this log.",
    );
}

/// Formats per-kind counts, the total, and the last requested kind.
fn format_haptic_log(log: HapticLog, last: Option<CupertinoHapticKind>) -> String {
    let total = log.light + log.selection + log.medium + log.heavy;
    let last = last.map_or("none yet", |kind| match kind {
        CupertinoHapticKind::Light => "Light",
        CupertinoHapticKind::Selection => "Selection",
        CupertinoHapticKind::Medium => "Medium",
        CupertinoHapticKind::Heavy => "Heavy",
    });
    format!(
        "Requests — Light: {} · Selection: {} · Medium: {} · Heavy: {}  |  Total: {} · Last: {last}",
        log.light, log.selection, log.medium, log.heavy, total
    )
}

/// Emits a haptic request for the activated demo button's kind.
fn on_haptic_kind_button(
    event: On<CupertinoActivated>,
    buttons: Query<&HapticKindButton>,
    mut commands: Commands,
) {
    if let Ok(button) = buttons.get(event.entity) {
        commands.trigger(CupertinoHapticRequested::new(event.entity, button.0));
    }
}

/// Increments the log counter matching each incoming haptic request.
fn on_haptic_requested(
    event: On<CupertinoHapticRequested>,
    mut logs: Query<(&mut HapticLog, &mut Text)>,
) {
    for (mut log, mut text) in logs.iter_mut() {
        match event.kind {
            CupertinoHapticKind::Light => log.light = log.light.saturating_add(1),
            CupertinoHapticKind::Selection => log.selection = log.selection.saturating_add(1),
            CupertinoHapticKind::Medium => log.medium = log.medium.saturating_add(1),
            CupertinoHapticKind::Heavy => log.heavy = log.heavy.saturating_add(1),
        }
        text.0 = format_haptic_log(*log, Some(event.kind));
    }
}
