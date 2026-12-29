//! Scaffold and scaffold messenger samples.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::actions::Md3Fab;
use bevy_ui_material::components::communication::{Md3Snackbar, Md3SnackbarShown};
use bevy_ui_material::components::navigation::{
    APP_BAR_SMALL_TOTAL_HEIGHT_DP, Md3AppBar, Md3FabLocation, Md3NavigationBar,
    Md3NavigationDestination, Md3Scaffold, Md3ScaffoldMessenger, Md3ScaffoldNoFabSlot,
    Md3ScaffoldState,
};
use bevy_ui_material::core::events::{Activate, Md3Dismissed};
use bevy_ui_material::{Md3IconId, Md3Theme};

use super::helpers;
use crate::runtime::SampleContext;

/// The three destinations shown in the scaffold's bottom navigation bar.
fn destinations() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Plan", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ]
}

/// Spawns the scaffold body slot content: a heading and supporting text.
fn scaffold_body(
    body: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    heading: &str,
    supporting: &str,
) {
    let scheme = theme.color_scheme();
    body.spawn(Node {
        width: Val::Percent(100.0),
        flex_grow: 1.0,
        min_height: Val::Px(0.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.0),
        padding: UiRect::all(Val::Px(16.0)),
        ..default()
    })
    .with_children(|content| {
        helpers::spawn_text(content, theme, heading, 18.0, scheme.on_surface);
        helpers::spawn_text(content, theme, supporting, 13.0, scheme.on_surface_variant);
    });
}

/// MD3-N03: a scaffold composing app bar, body, bottom navigation bar, and a
/// FAB overlay, with selection events and a live FAB location control.
pub(super) fn spawn_scaffold(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Scaffold",
        "A Material scaffold composing an app bar, flexible body, bottom navigation bar, and FAB overlay, with live navigation selection and FAB placement controls.",
    );
    let status = helpers::status(
        cx,
        page,
        "Pick a bottom destination or use Move FAB to reposition the FAB.",
    );

    let section = helpers::section(cx, page, "Scaffold");
    let stage = helpers::stage_full(cx, section, 380.0);
    let theme = cx.md3_theme;
    let mut scaffold = Entity::PLACEHOLDER;
    let mut bottom_bar = Entity::PLACEHOLDER;
    cx.commands.entity(stage).with_children(|spawner| {
        scaffold = Md3Scaffold::new()
            .fab_location(Md3FabLocation::EndFloat)
            .spawn(
                spawner,
                theme,
                |app_bar: &mut ChildSpawnerCommands<'_>| {
                    // 80 dp so the title+subtitle column fits (the
                    // stock 56 dp single-row height cannot hold it).
                    let _ = Md3AppBar::new("Workspace")
                        .subtitle("App bar slot")
                        .toolbar_height_dp(APP_BAR_SMALL_TOTAL_HEIGHT_DP)
                        .spawn(app_bar, theme);
                },
                |body: &mut ChildSpawnerCommands<'_>| {
                    scaffold_body(
                        body,
                        theme,
                        "Body slot",
                        "The scaffold composes the app bar, body, bottom bar, and overlay.",
                    );
                },
                |bottom: &mut ChildSpawnerCommands<'_>| {
                    bottom_bar = Md3NavigationBar::new(destinations())
                        .selected_index(0)
                        .spawn(bottom, theme);
                },
                Some(|fab_slot: &mut ChildSpawnerCommands<'_>| {
                    let fab_parent = fab_slot.target_entity();
                    let fab = Md3Fab::new(Md3IconId::Add)
                        .label("Create")
                        .tooltip("Create")
                        .spawn(&mut fab_slot.commands(), fab_parent, theme);
                    fab_slot.commands().entity(fab).observe(
                        move |_: On<Activate>, mut texts: Query<&mut Text>| {
                            helpers::update_status(&mut texts, status, "Scaffold FAB activated");
                        },
                    );
                }),
            );
    });
    helpers::observe_selection(cx, bottom_bar, status, "Scaffold navigation");

    let controls = helpers::section(cx, page, "Controls");
    let row = helpers::row(cx, controls);
    let move_fab = helpers::action_button(cx, row, "Move FAB");
    cx.commands.entity(move_fab).observe(
        move |_: On<Activate>,
              mut scaffolds: Query<&mut Md3ScaffoldState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = scaffolds.get_mut(scaffold) else {
                return;
            };
            let current = state.fab_location;
            let index = Md3FabLocation::ALL
                .iter()
                .position(|location| *location == current)
                .unwrap_or(0);
            let next = Md3FabLocation::ALL[(index + 1) % Md3FabLocation::ALL.len()];
            state.fab_location = next;
            helpers::update_status(&mut texts, status, format!("FAB location: {next:?}"));
        },
    );
}

/// MD3-N04: scaffold messenger snackbars delivered into a scaffold host with
/// show, queue, hide, remove, and clear controls.
pub(super) fn spawn_scaffold_messenger(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ScaffoldMessenger",
        "A scaffold messenger delivering queued snackbars into a scaffold's snackbar host, with show, action, floating, hide, remove, and clear controls.",
    );
    let status = helpers::status(
        cx,
        page,
        "Use the messenger controls to queue, hide, or clear snackbars.",
    );
    let _ = cx.commands.add_observer(
        move |_: On<Md3SnackbarShown>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, "Snackbar shown by messenger");
        },
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Snackbar dismissed via {}",
                    helpers::reason_label(event.reason)
                ),
            );
        },
    );

    let section = helpers::section(cx, page, "Host scaffold");
    let stage = helpers::stage_full(cx, section, 300.0);
    let theme = cx.md3_theme;
    cx.commands.entity(stage).with_children(|spawner| {
        let _ = Md3Scaffold::new().spawn(
            spawner,
            theme,
            |app_bar: &mut ChildSpawnerCommands<'_>| {
                let _ = Md3AppBar::new("Messenger")
                    .subtitle("Scaffold snackbar host")
                    .toolbar_height_dp(APP_BAR_SMALL_TOTAL_HEIGHT_DP)
                    .spawn(app_bar, theme);
            },
            |body: &mut ChildSpawnerCommands<'_>| {
                scaffold_body(
                    body,
                    theme,
                    "Scaffold body",
                    "Snackbars appear at the bottom edge of this scaffold host.",
                );
            },
            |_| {},
            None::<Md3ScaffoldNoFabSlot>,
        );
    });

    let controls = helpers::section(cx, page, "Messenger controls");
    let row = helpers::row(cx, controls);
    let show = helpers::action_button(cx, row, "Show snackbar");
    cx.commands.entity(show).observe(
        move |_: On<Activate>,
              mut messenger: ResMut<Md3ScaffoldMessenger>,
              mut texts: Query<&mut Text>| {
            let id = messenger.show(
                Md3Snackbar::new("Draft saved")
                    .with_action("Undo")
                    .with_duration(4.0),
            );
            let queued = messenger.queued_len();
            helpers::update_status(
                &mut texts,
                status,
                format!("Queued snackbar #{id} · queued: {queued}"),
            );
        },
    );
    let floating = helpers::action_button(cx, row, "Show floating with action and close");
    cx.commands.entity(floating).observe(
        move |_: On<Activate>,
              mut messenger: ResMut<Md3ScaffoldMessenger>,
              mut texts: Query<&mut Text>| {
            let id = messenger.show(
                Md3Snackbar::new("Message archived")
                    .floating()
                    .with_action("View")
                    .with_close_icon()
                    .with_duration(4.0),
            );
            let queued = messenger.queued_len();
            helpers::update_status(
                &mut texts,
                status,
                format!("Queued floating snackbar #{id} · queued: {queued}"),
            );
        },
    );
    let queue = helpers::action_button(cx, row, "Queue another");
    cx.commands.entity(queue).observe(
        move |_: On<Activate>,
              mut messenger: ResMut<Md3ScaffoldMessenger>,
              mut texts: Query<&mut Text>| {
            let id = messenger.show(
                Md3Snackbar::new("Another update")
                    .with_close_icon()
                    .with_duration(4.0),
            );
            let queued = messenger.queued_len();
            helpers::update_status(
                &mut texts,
                status,
                format!("Queued snackbar #{id} · queued: {queued}"),
            );
        },
    );
    let hide = helpers::action_button(cx, row, "Hide current");
    cx.commands.entity(hide).observe(
        move |_: On<Activate>,
              mut messenger: ResMut<Md3ScaffoldMessenger>,
              mut texts: Query<&mut Text>| {
            let hid = messenger.hide_current();
            helpers::update_status(
                &mut texts,
                status,
                if hid {
                    "Hiding current snackbar"
                } else {
                    "No snackbar to hide"
                },
            );
        },
    );
    let remove = helpers::action_button(cx, row, "Remove current");
    cx.commands.entity(remove).observe(
        move |_: On<Activate>,
              mut messenger: ResMut<Md3ScaffoldMessenger>,
              mut texts: Query<&mut Text>| {
            let removed = messenger.remove_current();
            helpers::update_status(
                &mut texts,
                status,
                if removed {
                    "Removed current snackbar immediately"
                } else {
                    "No snackbar to remove"
                },
            );
        },
    );
    let clear = helpers::action_button(cx, row, "Clear queue");
    cx.commands.entity(clear).observe(
        move |_: On<Activate>,
              mut messenger: ResMut<Md3ScaffoldMessenger>,
              mut texts: Query<&mut Text>| {
            messenger.clear();
            helpers::update_status(&mut texts, status, "Cleared snackbar queue");
        },
    );
}
