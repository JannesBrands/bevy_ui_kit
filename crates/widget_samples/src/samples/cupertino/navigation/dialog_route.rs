//! `CUP-N06`: CupertinoDialogRoute (`cupertino-cupertinodialogroute`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoAlertDialog, CupertinoAlertDialogDismissed, CupertinoColors,
    CupertinoDialogAction, CupertinoDialogActionActivated, CupertinoDialogActionButton,
    CupertinoDialogActionLabel, CupertinoDialogRoute, CupertinoNavigationBar, CupertinoNavigator,
    CupertinoNavigatorMarker, CupertinoNavigatorState, CupertinoPageRoute, CupertinoPageScaffold,
    CupertinoRoutePopped, CupertinoRoutePushed, CupertinoSwitchChanged, CupertinoThemeData,
    pop_cupertino_route, push_cupertino_dialog_route,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, center_text, ensure_icon_font, nearest_navigator, on_off, route_kind_label,
    small_button, spawn_caption, spawn_card, spawn_row, spawn_scroll_body, spawn_stage,
    spawn_status_panel, spawn_text, spawn_text_weighted, spawn_toggle,
};

/// Holds whether tapping the barrier may dismiss the dialog route.
#[derive(Component)]
struct DialogRouteConfig {
    /// Whether the barrier dismisses the route when tapped.
    barrier_dismissible: bool,
}

/// Marks the barrier switch so its observer can recognize its own events.
#[derive(Component)]
struct DialogBarrierSwitch;

/// Builds the sample page with a navigator stage and dialog controls.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoDialogRoute",
        "Push a CupertinoAlertDialog as a dialog route over a navigator, toggle barrier dismissal, choose an action, and watch the exit settle before the navigator despawns it.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_dialog_action_activated);
    let _ = cx.commands.add_observer(on_dialog_dismissed);
    let _ = cx.commands.add_observer(on_route_pushed);
    let _ = cx.commands.add_observer(on_route_popped);

    let body = spawn_scroll_body(cx, page);
    let stage = spawn_stage(cx, body, 330.0);
    let home_content = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(16.0)),
                ..default()
            },
            ChildOf(stage),
        ))
        .id();
    spawn_text_weighted(
        cx,
        home_content,
        "Home page",
        20.0,
        600,
        CupertinoColors::LABEL,
    );
    let caption = spawn_caption(
        cx,
        home_content,
        "The navigator's initial page stays beneath the dialog route's scrim. Open a dialog route from the controls below.",
    );
    center_text(cx, caption);
    let home_scaffold = CupertinoPageScaffold::new()
        .navigation_bar(CupertinoNavigationBar::new("Home").back_button(false))
        .child(home_content)
        .spawn(cx.commands, stage, cx.cupertino_theme);
    let _navigator = CupertinoNavigator::new()
        .initial_route(
            CupertinoPageRoute::new()
                .child(home_scaffold)
                .title("Home")
                .name("/"),
        )
        .restoration_scope_id("dialog-route-demo")
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Dialog route controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, controls, 12.0);
    let barrier_switch = spawn_toggle(cx, row, "Barrier dismissible", false);
    cx.commands
        .entity(barrier_switch)
        .insert(DialogBarrierSwitch)
        .observe(on_barrier_switch);
    let open = small_button(cx, row, "Open dialog route");
    cx.commands.entity(open).observe(on_open_dialog_route);
    cx.commands.entity(row).insert(DialogRouteConfig {
        barrier_dismissible: false,
    });
    spawn_status_panel(
        cx,
        controls,
        SampleStatus::new("Barrier dismissible: off · Dialog route transition: 250 ms fade/scale"),
    );
    spawn_caption(
        cx,
        controls,
        "CupertinoDialogRoute delegates to CupertinoAlertDialog's modal barrier and spring (250 ms fade/scale 1.3 -> 1.0). With barrier_dismissible off, scrim taps and Escape are ignored; choosing an action pops the route in this host. Dismissal is reported through CupertinoAlertDialogDismissed once the exit settles, then the navigator cleanup despawns the route.",
    );
}

/// Stores the switch value as the barrier setting and updates the status.
fn on_barrier_switch(
    changed: On<CupertinoSwitchChanged>,
    switches: Query<&DialogBarrierSwitch>,
    mut configs: Query<&mut DialogRouteConfig>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    if switches.get(changed.entity).is_err() {
        return;
    }
    for mut config in &mut configs {
        config.barrier_dismissible = changed.value;
    }
    for (mut status, mut text) in &mut statuses {
        status.headline = format!(
            "Barrier dismissible: {} · Dialog route transition: 250 ms fade/scale",
            on_off(changed.value)
        );
        status.record(format!(
            "Barrier dismissible set to {}",
            on_off(changed.value)
        ));
        text.0 = status.render();
    }
}

/// Pushes an alert dialog as a dialog route on the first navigator found.
fn on_open_dialog_route(
    _activated: On<CupertinoActivated>,
    configs: Query<&DialogRouteConfig>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let Some(navigator) = navigators.iter().next() else {
        return;
    };
    let barrier_dismissible = configs
        .iter()
        .next()
        .is_some_and(|config| config.barrier_dismissible);
    let dialog = CupertinoAlertDialog::new()
        .title("Allow notifications?")
        .content("Notifications may include alerts, sounds, and icon badges.")
        .action(CupertinoDialogAction::new("Don't Allow"))
        .action(CupertinoDialogAction::new("Allow").default_action(true))
        .barrier_dismissible(barrier_dismissible);
    let route = CupertinoDialogRoute::new()
        .dialog(dialog)
        .barrier_dismissible(barrier_dismissible)
        .barrier_label("Dismiss")
        .name("notifications")
        .restoration_id("notifications-dialog");
    let _ = push_cupertino_dialog_route(&mut commands, navigator, route, &theme);
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "Pushed dialog route · barrier dismissible: {}",
            on_off(barrier_dismissible)
        ));
        text.0 = status.render();
    }
}

/// Records the chosen dialog action and pops its route from the navigator.
fn on_dialog_action_activated(
    event: On<CupertinoDialogActionActivated>,
    buttons: Query<&CupertinoDialogActionButton>,
    children: Query<&Children>,
    labels: Query<&Text, (With<CupertinoDialogActionLabel>, Without<SampleStatus>)>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    mut statuses: Query<(&mut SampleStatus, &mut Text), Without<CupertinoDialogActionLabel>>,
    mut commands: Commands,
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
    let navigator =
        nearest_navigator(event.entity, &parents, &states).or_else(|| navigators.iter().next());
    if let Some(navigator) = navigator {
        pop_cupertino_route(&mut commands, navigator);
    }
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "Action activated: {label} ({style}) · popping dialog route"
        ));
        text.0 = status.render();
    }
}

/// Records that the dialog exit settled, for display in the status panel.
fn on_dialog_dismissed(
    _event: On<CupertinoAlertDialogDismissed>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    for (mut status, mut text) in &mut statuses {
        status.record("CupertinoAlertDialogDismissed · exit settled");
        text.0 = status.render();
    }
}

/// Records a pushed route and the resulting navigator depth in the status.
fn on_route_pushed(
    event: On<CupertinoRoutePushed>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let depth = states
        .get(event.entity)
        .map_or(0, CupertinoNavigatorState::depth);
    let name = event.name.as_deref().unwrap_or("(unnamed)");
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "Pushed {name} ({}) · depth {depth}",
            route_kind_label(event.kind)
        ));
        text.0 = status.render();
    }
}

/// Records a popped route and the resulting navigator depth in the status.
fn on_route_popped(
    event: On<CupertinoRoutePopped>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let depth = states
        .get(event.entity)
        .map_or(0, CupertinoNavigatorState::depth);
    let name = event.name.as_deref().unwrap_or("(unnamed)");
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "CupertinoRoutePopped · {name} ({}) · depth {depth}",
            route_kind_label(event.kind)
        ));
        text.0 = status.render();
    }
}
