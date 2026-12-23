//! Navigation bar, rail, drawer, and drawer header samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::actions::Md3Fab;
use bevy_ui_material::components::navigation::{
    Md3DrawerEntry, Md3NavigationBar, Md3NavigationDestination, Md3NavigationDrawer,
    Md3NavigationDrawerDetailsPressed, Md3NavigationDrawerHeader, Md3NavigationDrawerVariant,
    Md3NavigationLabelBehavior, Md3NavigationRail, Md3NavigationRailLabelType,
    Md3NavigationRailMode, Md3NavigationState, Md3UserAccountsDrawerHeader,
};
use bevy_ui_material::core::events::{Activate, Md3Dismissed};
use bevy_ui_material::{Md3IconId, SemanticToken};

use super::helpers;
use crate::runtime::SampleContext;

/// The three-destination set (Home, Plan, Settings) shared by the bar and rail samples.
fn destinations_3() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Plan", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ]
}

/// The four-destination set (Home, Plan, Tasks, Settings) used by label variants.
fn destinations_4() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Plan", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check),
        Md3NavigationDestination::new(3, "Settings", Md3IconId::Settings),
    ]
}

/// The five-destination set (Home, Plan, Tasks, Reports, Settings) used by drawers.
fn destinations_5() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Plan", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check),
        Md3NavigationDestination::new(3, "Reports", Md3IconId::Star),
        Md3NavigationDestination::new(4, "Settings", Md3IconId::Settings),
    ]
}

/// MD3-N05: three- and five-destination navigation bars, badges, disabled
/// destination, hidden labels, and only-selected labels.
pub(super) fn spawn_navigation_bar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3NavigationBar",
        "Navigation bars with three and five destinations, badges, a disabled destination, hidden labels, and selected-only labels.",
    );
    let status = helpers::status(
        cx,
        page,
        "Select a destination to see its selection event and active pill move.",
    );

    let section = helpers::section(cx, page, "Navigation bars");
    let column = helpers::column(cx, section);
    let theme = cx.md3_theme;
    let variants = [
        (
            "3 destinations",
            Md3NavigationBar::new(destinations_3()).selected_index(1),
        ),
        (
            "5 destinations with badges and a disabled destination",
            Md3NavigationBar::new(vec![
                Md3NavigationDestination::new(0, "Documents", Md3IconId::Home).with_badge("3"),
                Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
                Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check).with_badge("12"),
                Md3NavigationDestination::new(3, "Reports", Md3IconId::Star).disabled(true),
                Md3NavigationDestination::new(4, "Settings", Md3IconId::Settings),
            ])
            .selected_index(0),
        ),
        (
            "Labels hidden",
            Md3NavigationBar::new(destinations_4())
                .selected_index(2)
                .labels(false),
        ),
        (
            "Only selected label shown",
            Md3NavigationBar::new(destinations_4())
                .selected_index(1)
                .label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected),
        ),
    ];
    for (label, builder) in variants {
        helpers::caption(cx, column, label);
        let mut bar = Entity::PLACEHOLDER;
        cx.commands.entity(column).with_children(|spawner| {
            bar = builder.spawn(spawner, theme);
        });
        helpers::observe_selection(cx, bar, status, label);
    }
}

/// Spawns one captioned rail preview in a fixed stage, observes its selection, and returns it.
fn spawn_rail_cell(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &'static str,
    stage_width: f32,
    stage_height: f32,
    builder: Md3NavigationRail,
    status: Entity,
) -> Entity {
    let cell = cx
        .commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    helpers::caption(cx, cell, label);
    let stage = helpers::stage(cx, cell, stage_width, stage_height);
    let theme = cx.md3_theme;
    let mut rail = Entity::PLACEHOLDER;
    cx.commands.entity(stage).with_children(|spawner| {
        rail = builder.spawn(spawner, theme);
    });
    helpers::observe_selection(cx, rail, status, label);
    rail
}

/// MD3-N06: collapsed rails with hidden, selected-only and all labels, an
/// expanded rail with a FAB slot, and a modal rail with live expansion toggle.
pub(super) fn spawn_navigation_rail(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3NavigationRail",
        "Collapsed and expanded navigation rails with label visibility modes, a FAB slot, modal scrim expansion, and live selection and dismiss events.",
    );
    let status = helpers::status(
        cx,
        page,
        "Select a rail destination or toggle the modal rail.",
    );

    let section = helpers::section(cx, page, "Navigation rails");
    let row = helpers::row(cx, section);
    let theme = cx.md3_theme;
    let _ = spawn_rail_cell(
        cx,
        row,
        "Collapsed • labels hidden",
        80.0,
        230.0,
        Md3NavigationRail::new(destinations_3()).selected_index(0),
        status,
    );
    let _ = spawn_rail_cell(
        cx,
        row,
        "Collapsed • all labels",
        80.0,
        280.0,
        Md3NavigationRail::new(destinations_3())
            .selected_index(1)
            .label_type(Md3NavigationRailLabelType::All),
        status,
    );

    let expanded_cell = cx
        .commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(row),
        ))
        .id();
    helpers::caption(cx, expanded_cell, "Expanded with FAB");
    let expanded_stage = helpers::stage(cx, expanded_cell, 256.0, 290.0);
    let fab = Md3Fab::new(Md3IconId::Add)
        .label("Create")
        .tooltip("Create")
        .spawn(cx.commands, expanded_stage, theme);
    helpers::observe_activate(cx, fab, status, "Rail FAB");
    let mut expanded = Entity::PLACEHOLDER;
    cx.commands.entity(expanded_stage).with_children(|spawner| {
        expanded = Md3NavigationRail::new(destinations_4())
            .selected_index(2)
            .expanded(true)
            .fab(fab)
            .spawn(spawner, theme);
    });
    helpers::observe_selection(cx, expanded, status, "Expanded rail");

    let modal_cell = cx
        .commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(row),
        ))
        .id();
    helpers::caption(cx, modal_cell, "Modal expansion (closed — toggle below)");
    let modal_stage = helpers::stage(cx, modal_cell, 256.0, 230.0);
    let mut modal = Entity::PLACEHOLDER;
    cx.commands.entity(modal_stage).with_children(|spawner| {
        modal = Md3NavigationRail::new(destinations_3())
            .selected_index(2)
            .mode(Md3NavigationRailMode::Modal)
            .spawn(spawner, theme);
    });
    helpers::observe_selection(cx, modal, status, "Modal rail");
    cx.commands.entity(modal).observe(
        move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Modal rail dismissed via {}",
                    helpers::reason_label(event.reason)
                ),
            );
        },
    );

    let controls = helpers::row(cx, section);
    let toggle = helpers::action_button(cx, controls, "Toggle modal rail");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3NavigationState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(modal) else {
                return;
            };
            let open = !state.rail_expanded;
            state.set_rail_expanded(open);
            helpers::update_status(
                &mut texts,
                status,
                if open {
                    "Modal rail expanded"
                } else {
                    "Modal rail collapsed"
                },
            );
        },
    );
}

/// MD3-N07: a standard drawer and a modal drawer with divider/custom entries,
/// open toggle, scrim/escape dismissal, and selection observers.
pub(super) fn spawn_navigation_drawer(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3NavigationDrawer",
        "Standard and modal navigation drawers with destination lists, a divider entry, open/close controls, dismiss events, and selection observers.",
    );
    let status = helpers::status(
        cx,
        page,
        "Select a drawer destination, or open the modal drawer and dismiss it.",
    );

    let section = helpers::section(cx, page, "Navigation drawers");
    let row = helpers::row(cx, section);
    let theme = cx.md3_theme;

    let standard_cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, standard_cell, "Standard drawer");
    let standard_stage = helpers::stage(cx, standard_cell, 304.0, 360.0);
    let mut standard = Entity::PLACEHOLDER;
    cx.commands.entity(standard_stage).with_children(|spawner| {
        standard = Md3NavigationDrawer::new(destinations_5())
            .selected_index(1)
            .variant(Md3NavigationDrawerVariant::Standard)
            .spawn(spawner, theme);
    });
    helpers::observe_selection(cx, standard, status, "Standard drawer");

    let modal_cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, modal_cell, "Modal drawer with divider entry (closed)");
    let modal_stage = helpers::stage(cx, modal_cell, 280.0, 360.0);
    let mut modal = Entity::PLACEHOLDER;
    cx.commands.entity(modal_stage).with_children(|spawner| {
        modal = Md3NavigationDrawer::new(Vec::new())
            .entries(vec![
                Md3DrawerEntry::Destination(Md3NavigationDestination::new(
                    0,
                    "Inbox",
                    Md3IconId::Home,
                )),
                Md3DrawerEntry::Destination(
                    Md3NavigationDestination::new(1, "Updates", Md3IconId::Star).with_badge("4"),
                ),
                Md3DrawerEntry::Divider,
                Md3DrawerEntry::Destination(Md3NavigationDestination::new(
                    2,
                    "Settings",
                    Md3IconId::Settings,
                )),
                Md3DrawerEntry::Destination(
                    Md3NavigationDestination::new(3, "Help", Md3IconId::Info).disabled(true),
                ),
            ])
            .selected_index(0)
            .variant(Md3NavigationDrawerVariant::Modal)
            .width_dp(280.0)
            .open(false)
            .spawn(spawner, theme);
    });
    helpers::observe_selection(cx, modal, status, "Modal drawer");
    cx.commands.entity(modal).observe(
        move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Modal drawer dismissed via {}",
                    helpers::reason_label(event.reason)
                ),
            );
        },
    );

    let controls = helpers::row(cx, section);
    let toggle = helpers::action_button(cx, controls, "Toggle modal drawer");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3NavigationState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(modal) else {
                return;
            };
            let open = !state.drawer_open;
            state.set_drawer_open(open);
            helpers::update_status(
                &mut texts,
                status,
                if open {
                    "Modal drawer opening"
                } else {
                    "Modal drawer closing"
                },
            );
        },
    );
}

/// MD3-N08: generic drawer headers with leading icons and account headers
/// with pictures, decoration, and a live details-pressed event.
pub(super) fn spawn_navigation_drawer_header(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3NavigationDrawerHeader",
        "Generic drawer headers with leading icons and subtitles, plus account headers with pictures, overlaid decoration, and a live account-details event.",
    );
    let status = helpers::status(
        cx,
        page,
        "Activate the details arrow on either header to see its event.",
    );

    let section = helpers::section(cx, page, "Drawer headers");
    let row = helpers::row(cx, section);
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();

    let basic_cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, basic_cell, "Generic header with leading icon");
    let basic_stage = helpers::stage(cx, basic_cell, 320.0, 169.0);
    let mut basic = Entity::PLACEHOLDER;
    cx.commands.entity(basic_stage).with_children(|spawner| {
        basic = Md3NavigationDrawerHeader::new()
            .leading(Md3IconId::Home)
            .title("Field Planner")
            .subtitle("Field planning")
            .details(true)
            .spawn(spawner, theme);
    });
    cx.commands.entity(basic).observe(
        move |_: On<Md3NavigationDrawerDetailsPressed>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, "Generic header details pressed");
        },
    );

    let account_cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, account_cell, "Account header with pictures");
    let account_stage = helpers::stage(cx, account_cell, 320.0, 169.0);
    let picture = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                border_radius: BorderRadius::all(Val::Percent(50.0)),
                ..default()
            },
            BackgroundColor(scheme.primary),
        ))
        .id();
    let other_pictures: Vec<Entity> = [scheme.tertiary, scheme.secondary]
        .into_iter()
        .map(|color| {
            cx.commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        border_radius: BorderRadius::all(Val::Percent(50.0)),
                        ..default()
                    },
                    BackgroundColor(color),
                ))
                .id()
        })
        .collect();
    let decoration = cx
        .commands
        .spawn(BackgroundColor(scheme.surface_container_low))
        .id();
    let mut account = Entity::PLACEHOLDER;
    cx.commands.entity(account_stage).with_children(|spawner| {
        account = Md3UserAccountsDrawerHeader::new()
            .account_name("Ada Lovelace")
            .account_email("ada@example.com")
            .picture(picture)
            .other_pictures(other_pictures)
            .details(true)
            .arrow_color(SemanticToken::Primary)
            .decoration(decoration)
            .spawn(spawner, theme);
    });
    cx.commands.entity(account).observe(
        move |_: On<Md3NavigationDrawerDetailsPressed>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, "Account header details pressed");
        },
    );
}
