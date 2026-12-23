//! `CUP-N07`: CupertinoModalPopupRoute (`cupertino-cupertinomodalpopuproute`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActionSheet, CupertinoActionSheetAction, CupertinoActionSheetActionButton,
    CupertinoActionSheetDismissed, CupertinoActivated, CupertinoColors,
    CupertinoDialogActionActivated, CupertinoModalPopupRoute, CupertinoNavigationBar,
    CupertinoNavigator, CupertinoNavigatorMarker, CupertinoNavigatorState, CupertinoPageRoute,
    CupertinoPageScaffold, CupertinoRoutePopped, CupertinoRoutePushed, CupertinoSwitchChanged,
    CupertinoThemeData, pop_cupertino_route, push_cupertino_modal_popup_route,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, center_text, ensure_icon_font, nearest_navigator, on_off, route_kind_label,
    small_button, spawn_caption, spawn_card, spawn_row, spawn_scroll_body, spawn_stage,
    spawn_status_panel, spawn_text_weighted, spawn_toggle,
};

/// Holds the barrier and semantics dismissal settings for the popup route.
#[derive(Component, Clone, Copy)]
struct ModalRouteConfig {
    /// Whether tapping the barrier may dismiss the popup route.
    barrier_dismissible: bool,
    /// Whether semantics metadata marks the route as dismissible.
    semantics_dismissible: bool,
}

/// Identifies which control a `ModalRouteToggle` switch belongs to.
#[derive(Clone, Copy)]
enum ModalRouteToggleKind {
    /// The barrier dismissal switch.
    Barrier,
    /// The semantics dismissal switch.
    Semantics,
}

/// Marks a switch with the setting it controls, for the shared observer.
#[derive(Component)]
struct ModalRouteToggle(ModalRouteToggleKind);

/// Builds the sample page with a navigator stage and popup controls.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoModalPopupRoute",
        "Present a CupertinoActionSheet as a modal popup route, tune barrier dismissal and semantics metadata, choose an action, and watch the sheet slide away before the route is cleaned up.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_action_activated);
    let _ = cx.commands.add_observer(on_sheet_dismissed);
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
        "Open the modal popup route to slide an action sheet up from the bottom over this page.",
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
        .restoration_scope_id("modal-popup-route-demo")
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Modal popup route controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, controls, 12.0);
    let barrier_switch = spawn_toggle(cx, row, "Barrier dismissible", true);
    cx.commands
        .entity(barrier_switch)
        .insert(ModalRouteToggle(ModalRouteToggleKind::Barrier))
        .observe(on_toggle_changed);
    let semantics_switch = spawn_toggle(cx, row, "Semantics dismissible", false);
    cx.commands
        .entity(semantics_switch)
        .insert(ModalRouteToggle(ModalRouteToggleKind::Semantics))
        .observe(on_toggle_changed);
    let open = small_button(cx, row, "Open popup route");
    cx.commands.entity(open).observe(on_open_popup_route);
    cx.commands.entity(row).insert(ModalRouteConfig {
        barrier_dismissible: true,
        semantics_dismissible: false,
    });
    spawn_status_panel(
        cx,
        controls,
        SampleStatus::new(
            "Barrier dismissible: on · semantics_dismissible: off · Modal popup transition: 335 ms slide-up",
        ),
    );
    spawn_caption(
        cx,
        controls,
        "CupertinoModalPopupRoute wraps CupertinoActionSheet (335 ms bottom slide-up, barrier dismissible by default, semantics_dismissible false by default). Choosing any action pops the route in this host; dismissing through the scrim or Escape is reported through CupertinoActionSheetDismissed before the navigator cleanup despawns the route.",
    );
}

/// Formats the status headline summarizing `config` and the transition.
fn format_headline(config: &ModalRouteConfig) -> String {
    format!(
        "Barrier dismissible: {} · semantics_dismissible: {} · Modal popup transition: 335 ms slide-up",
        on_off(config.barrier_dismissible),
        on_off(config.semantics_dismissible)
    )
}

/// Stores the switch value in the setting it marks and updates the status.
fn on_toggle_changed(
    changed: On<CupertinoSwitchChanged>,
    toggles: Query<&ModalRouteToggle>,
    mut configs: Query<&mut ModalRouteConfig>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let Ok(toggle) = toggles.get(changed.entity) else {
        return;
    };
    for mut config in &mut configs {
        let message = match toggle.0 {
            ModalRouteToggleKind::Barrier => {
                config.barrier_dismissible = changed.value;
                format!("Barrier dismissible set to {}", on_off(changed.value))
            }
            ModalRouteToggleKind::Semantics => {
                config.semantics_dismissible = changed.value;
                format!("semantics_dismissible set to {}", on_off(changed.value))
            }
        };
        let headline = format_headline(&config);
        for (mut status, mut text) in &mut statuses {
            status.headline = headline.clone();
            status.record(message.clone());
            text.0 = status.render();
        }
    }
}

/// Pushes an action sheet as a modal popup route on the first navigator.
fn on_open_popup_route(
    _activated: On<CupertinoActivated>,
    configs: Query<&ModalRouteConfig>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let Some(navigator) = navigators.iter().next() else {
        return;
    };
    let config = configs.iter().next().copied().unwrap_or(ModalRouteConfig {
        barrier_dismissible: true,
        semantics_dismissible: false,
    });
    let sheet = CupertinoActionSheet::new()
        .title("Choose a photo")
        .message("Select a source for this attachment.")
        .action(CupertinoActionSheetAction::new("Camera"))
        .action(CupertinoActionSheetAction::new("Photo Library"))
        .action(CupertinoActionSheetAction::new("Delete Photo").destructive(true))
        .cancel(CupertinoActionSheetAction::new("Cancel"))
        .barrier_dismissible(config.barrier_dismissible);
    let route = CupertinoModalPopupRoute::new()
        .sheet(sheet)
        .barrier_dismissible(config.barrier_dismissible)
        .semantics_dismissible(config.semantics_dismissible)
        .barrier_label("Dismiss")
        .name("photo-actions")
        .restoration_id("photo-actions-popup");
    let _ = push_cupertino_modal_popup_route(&mut commands, navigator, route, &theme);
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "Pushed modal popup route · barrier dismissible: {} · semantics: {}",
            on_off(config.barrier_dismissible),
            on_off(config.semantics_dismissible)
        ));
        text.0 = status.render();
    }
}

/// Records the chosen sheet action and pops its route from the navigator.
fn on_action_activated(
    event: On<CupertinoDialogActionActivated>,
    buttons: Query<&CupertinoActionSheetActionButton>,
    children: Query<&Children>,
    texts: Query<&Text, Without<SampleStatus>>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    mut statuses: Query<(&mut SampleStatus, &mut Text), With<SampleStatus>>,
    mut commands: Commands,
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
    let navigator =
        nearest_navigator(event.entity, &parents, &states).or_else(|| navigators.iter().next());
    if let Some(navigator) = navigator {
        pop_cupertino_route(&mut commands, navigator);
    }
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "Action activated: {label} ({style}) · popping popup route"
        ));
        text.0 = status.render();
    }
}

/// Records that the sheet slide-down settled, for display in the status.
fn on_sheet_dismissed(
    _event: On<CupertinoActionSheetDismissed>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    for (mut status, mut text) in &mut statuses {
        status.record("CupertinoActionSheetDismissed · slide-down settled");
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
