//! `CUP-X01`: `CupertinoAlertDialog` + `DialogAction`
//! (`cupertino-cupertinoalertdialog-dialogaction`).

use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::CupertinoAlertDialogBarrier;
use bevy_ui_cupertino::components::containment::CupertinoAlertDialogState;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoAlertDialog, CupertinoAlertDialogDismissed, CupertinoColors,
    CupertinoDialogAction, CupertinoDialogActionActivated, CupertinoDialogActionButton,
    CupertinoDialogActionLabel, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_dark_log_panel, spawn_row, spawn_text,
    spawn_text_weighted,
};

/// Selects which alert dialog variant a control button presents.
#[derive(Component, Clone, Copy)]
enum DialogOpenKind {
    Two,
    Three,
    Locked,
}

/// Tracks opened, activated, and dismissed counts for the alert dialog log panel.
#[derive(Component, Default)]
struct DialogLog {
    opened: u32,
    activations: u32,
    last_action: String,
    dismissed: u32,
}

/// Builds the `CUP-X01` page with buttons that present the three alert
/// dialog variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoAlertDialog + DialogAction",
        "Open alert dialogs with two horizontal actions, three vertical actions, and a locked barrier; read activation and dismissal events.",
    );
    let _ = cx.commands.add_observer(on_dialog_action_activated);
    let _ = cx.commands.add_observer(on_dialog_dismissed);

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Present an alert dialog",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Two actions lay out horizontally, three actions stack vertically, and the default action is semibold while destructive actions are red. Barrier tap and Escape dismiss only when barrier_dismissible is true.",
    );
    let buttons = spawn_row(cx, controls, 8.0);
    let overlay_parent = cx.parent;
    for (label, kind) in [
        ("Two actions", DialogOpenKind::Two),
        ("Three actions", DialogOpenKind::Three),
        ("Locked barrier", DialogOpenKind::Locked),
    ] {
        let button = small_button(cx, buttons, label);
        cx.commands.entity(button).insert(kind).observe(
            move |_: On<CupertinoActivated>,
                  mut commands: Commands,
                  theme: Res<CupertinoThemeData>,
                  mut logs: Query<(&mut DialogLog, &mut Text)>| {
                let dialog = match kind {
                    DialogOpenKind::Two => CupertinoAlertDialog::new()
                        .title("Allow notifications?")
                        .content("Notifications may include alerts, sounds, and icon badges.")
                        .action(CupertinoDialogAction::new("Don't Allow"))
                        .action(CupertinoDialogAction::new("Allow").default_action(true))
                        .barrier_dismissible(true),
                    DialogOpenKind::Three => CupertinoAlertDialog::new()
                        .title("Storage almost full")
                        .content("Manage your backups to free up space on this device.")
                        .action(
                            CupertinoDialogAction::new("Remind Me Later").enabled(false),
                        )
                        .action(
                            CupertinoDialogAction::new("Delete Old Backups")
                                .destructive(true),
                        )
                        .action(CupertinoDialogAction::new("Manage Storage").default_action(true))
                        .barrier_dismissible(true),
                    DialogOpenKind::Locked => CupertinoAlertDialog::new()
                        .title("Terms updated")
                        .content("Barrier taps and Escape are ignored while barrier_dismissible is false; choose OK to dismiss.")
                        .action(CupertinoDialogAction::new("OK").default_action(true))
                        .barrier_dismissible(false),
                };
                let _ = dialog.spawn(&mut commands, overlay_parent, &theme);
                for (mut log, mut text) in &mut logs {
                    log.opened = log.opened.saturating_add(1);
                    text.0 = format_log(&log);
                }
            },
        );
    }

    let log_text = spawn_dark_log_panel(cx, controls, format_log(&DialogLog::default()));
    cx.commands.entity(log_text).insert(DialogLog::default());
    spawn_caption(
        cx,
        controls,
        "Dismissible dialogs stay presented after an action activates; dismiss through the barrier or Escape to observe CupertinoAlertDialogDismissed. The locked dialog ignores barrier and Escape, so its OK action dismisses it instead (X01-F1).",
    );
}

/// Formats the dialog counters as the single-line text shown in the log panel.
fn format_log(log: &DialogLog) -> String {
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

/// Logs an activated dialog action and dismisses locked dialogs whose
/// barrier cannot close them.
#[allow(
    clippy::too_many_arguments,
    reason = "observer walks to the owning dialog state to dismiss a locked dialog"
)]
fn on_dialog_action_activated(
    event: On<CupertinoDialogActionActivated>,
    buttons: Query<&CupertinoDialogActionButton>,
    children: Query<&Children>,
    labels: Query<&Text, (With<CupertinoDialogActionLabel>, Without<DialogLog>)>,
    parents: Query<&ChildOf>,
    barriers: Query<&CupertinoAlertDialogBarrier>,
    mut states: Query<&mut CupertinoAlertDialogState>,
    mut logs: Query<(&mut DialogLog, &mut Text)>,
) {
    let Ok(button) = buttons.get(event.entity) else {
        return;
    };
    let label = children
        .get(event.entity)
        .ok()
        .and_then(|kids| kids.iter().find_map(|child| labels.get(child).ok()))
        .map_or_else(|| "Action".to_owned(), |text| text.0.clone());
    let style = if button.is_default_action {
        "default"
    } else if button.is_destructive_action {
        "destructive"
    } else {
        "standard"
    };
    for (mut log, mut text) in &mut logs {
        log.activations = log.activations.saturating_add(1);
        log.last_action = format!("{label} ({style})");
        text.0 = format_log(&log);
    }
    // X01-F1: a locked-barrier dialog (`barrier_dismissible(false)`) blocks
    // both library close paths (barrier tap / Escape raise `RequestClose`,
    // which the locked barrier ignores), so without this the sample would
    // trap the user in a dialog that can never close. When the owning
    // barrier is non-dismissible, start the exit directly; the dismissed
    // observer above despawns the dialog once the exit settles.
    let mut current = Some(event.entity);
    let mut barrier_dismissible = true;
    let mut state_entity = None;
    for _ in 0..16 {
        let Some(entity) = current else { break };
        if let Ok(barrier) = barriers.get(entity) {
            barrier_dismissible = barrier.dismissible;
        }
        if states.get(entity).is_ok() {
            state_entity = Some(entity);
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    if !barrier_dismissible
        && let Some(entity) = state_entity
        && let Ok(mut state) = states.get_mut(entity)
    {
        state.dismiss();
    }
}

/// Increments the dismissed count and removes the barrier subtree after a
/// dialog closes.
fn on_dialog_dismissed(
    event: On<CupertinoAlertDialogDismissed>,
    parents: Query<&ChildOf>,
    barriers: Query<&CupertinoAlertDialogBarrier>,
    mut logs: Query<(&mut DialogLog, &mut Text)>,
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
