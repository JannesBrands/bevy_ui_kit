//! `CUP-X03`: `CupertinoSheet` (`cupertino-cupertinosheet`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoSegmentedChanged, CupertinoSegmentedControl,
    CupertinoSheet, CupertinoSheetDismissReason, CupertinoSheetDismissed, CupertinoSwitch,
    CupertinoSwitchChanged, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_column, spawn_dark_log_panel, spawn_row,
    spawn_text, spawn_text_weighted,
};

/// Stores the current sheet options that the control switches and gap
/// selector edit.
#[derive(Component, Clone, Copy)]
struct SheetConfig {
    show_handle: bool,
    enable_drag: bool,
    dismissible: bool,
    gap: u32,
}

impl Default for SheetConfig {
    fn default() -> Self {
        Self {
            show_handle: true,
            enable_drag: true,
            dismissible: true,
            gap: 0,
        }
    }
}

/// Identifies which sheet option a toggle switch controls.
#[derive(Component, Clone, Copy)]
enum SheetToggle {
    Handle,
    Drag,
    Dismissible,
}

/// Selects whether a present button shows one sheet or a stacked pair.
#[derive(Component, Clone, Copy)]
enum SheetOpenKind {
    Single,
    Stacked,
}

/// Tracks presented and dismissed counts plus the last dismissal reason for
/// the log panel.
#[derive(Component, Default)]
struct SheetLog {
    opened: u32,
    dismissed: u32,
    last_reason: String,
}

/// Builds the `CUP-X03` page for presenting single and stacked sheets with
/// live options.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSheet",
        "Present a drag-to-dismiss sheet or a stacked pair, then tune the drag handle, drag enablement, barrier dismissal, and top gap.",
    );
    let _ = cx.commands.add_observer(on_sheet_dismissed);

    let controls = spawn_card(cx, page);
    cx.commands.entity(controls).insert(SheetConfig::default());
    spawn_text_weighted(
        cx,
        controls,
        "Sheet configuration",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "The sheet is an elevated modal container with a 12 dp top corner radius and a standard-spring 500 ms route. Dragging down past 52% remaining or flinging faster than 2 heights/s dismisses with reason Drag; a stacked sheet auto-links the sheet below, scaling it toward 0.9165.",
    );
    let switches = spawn_row(cx, controls, 18.0);
    let theme = cx.cupertino_theme;
    for (label, value, toggle) in [
        ("Show drag handle", true, SheetToggle::Handle),
        ("Enable drag", true, SheetToggle::Drag),
        ("Barrier dismissible", true, SheetToggle::Dismissible),
    ] {
        let item = spawn_column(cx, switches, 4.0);
        spawn_text(cx, item, label, 12.0, CupertinoColors::SECONDARY_LABEL);
        let switch = CupertinoSwitch::new(value).spawn(cx.commands, item, theme);
        cx.commands
            .entity(switch)
            .insert(toggle)
            .observe(on_sheet_toggle_changed);
    }

    let gap_row = spawn_row(cx, controls, 10.0);
    spawn_text(
        cx,
        gap_row,
        "Top gap ratio",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let gap = CupertinoSegmentedControl::new([(0_u32, "8%"), (1, "20%"), (2, "40%")], Some(0))
        .spawn(cx.commands, gap_row, theme);
    cx.commands.entity(gap).observe(on_sheet_gap_changed);

    let buttons = spawn_row(cx, controls, 8.0);
    let overlay_parent = cx.parent;
    for (label, kind) in [
        ("Present sheet", SheetOpenKind::Single),
        ("Present stacked sheets", SheetOpenKind::Stacked),
    ] {
        let button = small_button(cx, buttons, label);
        cx.commands.entity(button).insert(kind).observe(
            move |_: On<CupertinoActivated>,
                  mut commands: Commands,
                  theme: Res<CupertinoThemeData>,
                  configs: Query<&SheetConfig>,
                  mut logs: Query<(&mut SheetLog, &mut Text)>| {
                let config = configs.iter().next().copied().unwrap_or_default();
                match kind {
                    SheetOpenKind::Single => {
                        let sheet = sheet_for(
                            config,
                            "Filters",
                            &["Recent", "Favorites", "Shared with You", "Archived"],
                        );
                        let _ = sheet.spawn(&mut commands, overlay_parent, &theme);
                    }
                    SheetOpenKind::Stacked => {
                        let base = sheet_for(
                            config,
                            "Filters",
                            &["Recent", "Favorites", "Shared with You"],
                        );
                        let _ = base.spawn(&mut commands, overlay_parent, &theme);
                        let top = sheet_for(config, "Sort By", &["Name", "Date", "Kind", "Size"]);
                        let _ = top.spawn(&mut commands, overlay_parent, &theme);
                    }
                }
                for (mut log, mut text) in &mut logs {
                    log.opened = log.opened.saturating_add(1);
                    text.0 = format_log(&log);
                }
            },
        );
    }

    let log_text = spawn_dark_log_panel(cx, controls, format_log(&SheetLog::default()));
    cx.commands.entity(log_text).insert(SheetLog::default());
    spawn_caption(
        cx,
        controls,
        "Drag the sheet or handle down. Re-present to reset; Escape or the scrim dismisses only when barrier_dismissible is enabled.",
    );
}

/// Builds a sheet with the current demo options and the given title and
/// row labels.
fn sheet_for(config: SheetConfig, title: &str, rows: &[&str]) -> CupertinoSheet {
    let gap = match config.gap {
        0 => 0.08,
        1 => 0.20,
        _ => 0.40,
    };
    CupertinoSheet::new()
        .top_gap_ratio(gap)
        .enable_drag(config.enable_drag)
        .show_drag_handle(config.show_handle)
        .barrier_dismissible(config.dismissible)
        .barrier_color(Color::srgba_u8(0x00, 0x00, 0x00, 0x33))
        .title(title)
        .rows(rows.iter().copied())
}

/// Formats the sheet counters and last dismissal reason as log panel text.
fn format_log(log: &SheetLog) -> String {
    let reason = if log.last_reason.is_empty() {
        "none yet"
    } else {
        log.last_reason.as_str()
    };
    format!(
        "Presented: {} sheet request(s) · Dismissed: {} · last reason: {reason}",
        log.opened, log.dismissed
    )
}

/// Returns the short display name used to report a sheet dismissal reason
/// in the log.
fn reason_name(reason: CupertinoSheetDismissReason) -> &'static str {
    match reason {
        CupertinoSheetDismissReason::Escape => "Escape",
        CupertinoSheetDismissReason::Scrim => "Scrim",
        CupertinoSheetDismissReason::Drag => "Drag",
        CupertinoSheetDismissReason::Programmatic => "Programmatic",
        _ => "Other",
    }
}

/// Writes a toggle switch value into the sheet options shared by the present
/// buttons.
fn on_sheet_toggle_changed(
    changed: On<CupertinoSwitchChanged>,
    toggles: Query<&SheetToggle>,
    mut configs: Query<&mut SheetConfig>,
) {
    let Ok(toggle) = toggles.get(changed.entity) else {
        return;
    };
    for mut config in &mut configs {
        match toggle {
            SheetToggle::Handle => config.show_handle = changed.value,
            SheetToggle::Drag => config.enable_drag = changed.value,
            SheetToggle::Dismissible => config.dismissible = changed.value,
        }
    }
}

/// Stores the selected top gap ratio index in the sheet options.
fn on_sheet_gap_changed(
    changed: On<CupertinoSegmentedChanged>,
    mut configs: Query<&mut SheetConfig>,
) {
    for mut config in &mut configs {
        config.gap = changed.value;
    }
}

/// Logs the dismissal reason and removes the sheet subtree from its overlay
/// parent.
fn on_sheet_dismissed(
    event: On<CupertinoSheetDismissed>,
    parents: Query<&ChildOf>,
    mut logs: Query<(&mut SheetLog, &mut Text)>,
    mut commands: Commands,
) {
    for (mut log, mut text) in &mut logs {
        log.dismissed = log.dismissed.saturating_add(1);
        log.last_reason = reason_name(event.reason).to_owned();
        text.0 = format_log(&log);
    }
    if let Ok(child_of) = parents.get(event.entity) {
        commands.entity(child_of.parent()).despawn();
    }
}
