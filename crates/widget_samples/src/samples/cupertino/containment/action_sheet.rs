//! `CUP-X02`: `CupertinoActionSheet` (`cupertino-cupertinoactionsheet`).

use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::{
    CupertinoActionSheetBarrier, CupertinoActionSheetState,
};
use bevy_ui_cupertino::{
    CupertinoActionSheet, CupertinoActionSheetAction, CupertinoActionSheetActionButton,
    CupertinoActionSheetDismissed, CupertinoActivated, CupertinoColors,
    CupertinoDialogActionActivated, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_dark_log_panel, spawn_row, spawn_text_weighted,
};

/// Selects which action sheet variant a control button presents.
#[derive(Component, Clone, Copy)]
enum ActionSheetOpenKind {
    Photo,
    ActionsOnly,
    Locked,
}

/// Tracks opened, activated, and dismissed counts for the action sheet log panel.
#[derive(Component, Default)]
struct ActionSheetLog {
    opened: u32,
    activations: u32,
    last_action: String,
    dismissed: u32,
}

/// Builds the `CUP-X02` page with buttons that present the three action
/// sheet variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoActionSheet",
        "Open bottom action sheets with title and message, actions-only content, disabled and destructive actions, a separated Cancel card, and a locked barrier.",
    );
    let _ = cx.commands.add_observer(on_sheet_action_activated);
    let _ = cx.commands.add_observer(on_action_sheet_dismissed);

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Present an action sheet",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "The main card clips at 12 dp, the separated Cancel card at 14 dp sits below an 8 dp gap, and actions are divided by 0.3 dp hairlines. Regular actions log activation and keep the sheet open; the Cancel card starts the slide-down dismissal.",
    );
    let buttons = spawn_row(cx, controls, 8.0);
    let overlay_parent = cx.parent;
    for (label, kind) in [
        ("Photo sheet", ActionSheetOpenKind::Photo),
        ("Actions only", ActionSheetOpenKind::ActionsOnly),
        ("Locked barrier", ActionSheetOpenKind::Locked),
    ] {
        let button = small_button(cx, buttons, label);
        cx.commands.entity(button).insert(kind).observe(
            move |_: On<CupertinoActivated>,
                  mut commands: Commands,
                  theme: Res<CupertinoThemeData>,
                  mut logs: Query<(&mut ActionSheetLog, &mut Text)>| {
                let sheet = match kind {
                    ActionSheetOpenKind::Photo => CupertinoActionSheet::new()
                        .title("Choose a photo")
                        .message("Select a source for this attachment.")
                        .action(CupertinoActionSheetAction::new("Take Photo"))
                        .action(CupertinoActionSheetAction::new("Photo Library"))
                        .action(
                            CupertinoActionSheetAction::new("Delete Photo")
                                .destructive(true),
                        )
                        .cancel(CupertinoActionSheetAction::new("Cancel"))
                        .barrier_dismissible(true),
                    ActionSheetOpenKind::ActionsOnly => CupertinoActionSheet::new()
                        .action(CupertinoActionSheetAction::new("Share"))
                        .action(CupertinoActionSheetAction::new("Copy Link"))
                        .action(CupertinoActionSheetAction::new("Print").enabled(false))
                        .action(
                            CupertinoActionSheetAction::new("Report").destructive(true),
                        )
                        .cancel(CupertinoActionSheetAction::new("Cancel"))
                        .barrier_dismissible(true),
                    ActionSheetOpenKind::Locked => CupertinoActionSheet::new()
                        .title("Sign out?")
                        .message("Barrier taps and Escape are ignored while barrier_dismissible is false; use the Cancel card.")
                        .action(
                            CupertinoActionSheetAction::new("Sign Out")
                                .destructive(true),
                        )
                        .action(
                            CupertinoActionSheetAction::new("Keep Me Signed In")
                                .default_action(true),
                        )
                        .cancel(CupertinoActionSheetAction::new("Cancel"))
                        .barrier_dismissible(false),
                };
                let _ = sheet.spawn(&mut commands, overlay_parent, &theme);
                for (mut log, mut text) in &mut logs {
                    log.opened = log.opened.saturating_add(1);
                    text.0 = format_log(&log);
                }
            },
        );
    }

    let log_text = spawn_dark_log_panel(cx, controls, format_log(&ActionSheetLog::default()));
    cx.commands
        .entity(log_text)
        .insert(ActionSheetLog::default());
    spawn_caption(
        cx,
        controls,
        "Tap the scrim or press Escape (when dismissible) or activate Cancel to slide the sheet down; CupertinoActionSheetDismissed fires once the exit settles.",
    );
}

/// Formats the action sheet counters as the single-line text shown in the
/// log panel.
fn format_log(log: &ActionSheetLog) -> String {
    let last = if log.last_action.is_empty() {
        "none yet"
    } else {
        log.last_action.as_str()
    };
    format!(
        "Opened: {} · Actions activated: {} · last: {last} · Dismissed: {}",
        log.opened, log.activations, log.dismissed
    )
}

/// Logs an activated action sheet action and starts dismissal when the
/// cancel card is used.
#[allow(
    clippy::too_many_arguments,
    reason = "observer reads label text and dismisses the owning sheet"
)]
fn on_sheet_action_activated(
    event: On<CupertinoDialogActionActivated>,
    buttons: Query<&CupertinoActionSheetActionButton>,
    children: Query<&Children>,
    texts: Query<&Text, Without<ActionSheetLog>>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoActionSheetState>,
    mut logs: Query<(&mut ActionSheetLog, &mut Text)>,
) {
    let Ok(button) = buttons.get(event.entity) else {
        return;
    };
    let label = children
        .get(event.entity)
        .ok()
        .and_then(|kids| kids.iter().find_map(|child| texts.get(child).ok()))
        .map_or_else(|| "Action".to_owned(), |text| text.0.clone());
    let style = if button.is_cancel {
        "cancel"
    } else if button.is_destructive_action {
        "destructive"
    } else if button.is_default_action {
        "default"
    } else {
        "standard"
    };
    for (mut log, mut text) in &mut logs {
        log.activations = log.activations.saturating_add(1);
        log.last_action = format!("{label} ({style})");
        text.0 = format_log(&log);
    }
    if button.is_cancel {
        let mut current = parents.get(event.entity).ok().map(ChildOf::parent);
        while let Some(entity) = current {
            if let Ok(mut state) = states.get_mut(entity) {
                state.dismiss();
                break;
            }
            current = parents.get(entity).ok().map(ChildOf::parent);
        }
    }
}

/// Increments the dismissed count and removes the barrier subtree after an
/// action sheet closes.
fn on_action_sheet_dismissed(
    event: On<CupertinoActionSheetDismissed>,
    parents: Query<&ChildOf>,
    barriers: Query<&CupertinoActionSheetBarrier>,
    mut logs: Query<(&mut ActionSheetLog, &mut Text)>,
    mut commands: Commands,
) {
    for (mut log, mut text) in &mut logs {
        log.dismissed = log.dismissed.saturating_add(1);
        text.0 = format_log(&log);
    }
    if let Ok(child_of) = parents.get(event.entity) {
        let parent = child_of.parent();
        if barriers.get(parent).is_ok() {
            commands.entity(parent).despawn();
        }
    }
}
