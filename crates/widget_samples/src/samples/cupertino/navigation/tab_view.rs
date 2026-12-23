//! `CUP-N11`: CupertinoTabView (`cupertino-cupertinotabview`).

use bevy::ecs::schedule::Schedules;
use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoButton, CupertinoButtonSize, CupertinoColors, CupertinoIcon,
    CupertinoNavigationBar, CupertinoNavigator, CupertinoNavigatorState, CupertinoPageRoute,
    CupertinoPageScaffold, CupertinoRoutePopped, CupertinoRoutePushed, CupertinoTabBar,
    CupertinoTabChanged, CupertinoTabContentMarker, CupertinoTabItem, CupertinoTabScaffold,
    CupertinoTabScaffoldState, CupertinoTabView, CupertinoThemeData, pop_cupertino_route,
    push_cupertino_page_route,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;
use bevy::ecs::world::World;

use super::common::{
    SampleStatus, ensure_icon_font, nearest_navigator, route_kind_label, spawn_caption,
    spawn_caption_raw, spawn_card, spawn_scroll_body, spawn_stage, spawn_status_panel, spawn_text,
    spawn_text_raw, spawn_text_weighted, wrap_text,
};

const TAB_NAMES: [&str; 2] = ["Home", "Map"];

/// Marks the button that pushes a details route on its tab's own navigator stack.
#[derive(Component)]
struct TabViewPushButton {
    tab_index: usize,
    tab_name: &'static str,
}

/// Marks the button that pops the details route from the nearest navigator.
#[derive(Component)]
struct TabViewPopButton;

/// Links the on-screen stack readout to the tab scaffold it reports on.
#[derive(Component)]
struct TabViewStatusText {
    scaffold: Entity,
}

/// Marker resource so the stack readout system is registered only once.
#[derive(Resource, Default)]
struct TabViewSampleSystems;

/// Builds the sample page with two tab views that each keep their own navigator stack.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTabView",
        "Two CupertinoTabViews with their own CupertinoNavigator stacks: push a details route in Home, switch to Map and push another, then switch back to see each stack persist independently.",
    );
    ensure_icon_font(cx);
    ensure_systems(cx);
    let _ = cx.commands.add_observer(on_route_pushed);
    let _ = cx.commands.add_observer(on_route_popped);
    let _ = cx.commands.add_observer(on_tab_changed);

    let body = spawn_scroll_body(cx, page);
    let stage = spawn_stage(cx, body, 360.0);
    let staging = cx
        .commands
        .spawn((
            Node {
                display: Display::None,
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(stage),
        ))
        .id();

    let home_root = spawn_tab_root_page(cx, staging, 0, "Home");
    let map_root = spawn_tab_root_page(cx, staging, 1, "Map");

    let home_navigator = CupertinoNavigator::new()
        .initial_route(
            CupertinoPageRoute::new()
                .child(home_root)
                .title("Home")
                .name("/")
                .restoration_id("home-tab-root"),
        )
        .restoration_scope_id("home-tab");
    let map_navigator = CupertinoNavigator::new()
        .initial_route(
            CupertinoPageRoute::new()
                .child(map_root)
                .title("Map")
                .name("/")
                .restoration_id("map-tab-root"),
        )
        .restoration_scope_id("map-tab");
    let bar = CupertinoTabBar::new([
        CupertinoTabItem::new(CupertinoIcon::Home, "Home").active_icon(CupertinoIcon::HouseFill),
        CupertinoTabItem::new(CupertinoIcon::Map, "Map").active_icon(CupertinoIcon::MapFill),
    ]);
    let scaffold = CupertinoTabScaffold::new(bar)
        .tab(CupertinoTabView::new().navigator(home_navigator))
        .tab(CupertinoTabView::new().navigator(map_navigator))
        .current_index(0)
        .lazy_tabs(true)
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Per-tab route stacks",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stack_status = spawn_text(
        cx,
        controls,
        "Loading stacks...",
        12.0,
        CupertinoColors::LABEL,
    );
    wrap_text(cx, stack_status);
    cx.commands
        .entity(stack_status)
        .insert(TabViewStatusText { scaffold });
    spawn_status_panel(
        cx,
        controls,
        SampleStatus::new("Each tab hosts its own CupertinoNavigator · lazy_tabs: true"),
    );
    spawn_caption(
        cx,
        controls,
        "Each tab's navigator owns its own route stack, named routing table, and restoration scope. The scaffold toggles each navigator's active flag on tab switches, so system back (back-swipe or navigation-bar back button) affects only the active tab; background stacks remain untouched.",
    );
}

/// Registers the per-frame stack readout system the first time the sample is shown.
fn ensure_systems(cx: &mut SampleContext<'_, '_, '_>) {
    cx.commands.queue(|world: &mut World| {
        if world.get_resource::<TabViewSampleSystems>().is_some() {
            return;
        }
        if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
            schedules.add_systems(Update, update_tab_view_stacks_system);
        }
        world.insert_resource(TabViewSampleSystems);
    });
}

/// Creates one tab's root page, shown as the initial route in that tab's navigator.
fn spawn_tab_root_page(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    tab_index: usize,
    tab_name: &'static str,
) -> Entity {
    let content = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(18.0)),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    spawn_text_weighted(
        cx,
        content,
        format!("{tab_name} · tab root"),
        20.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        content,
        "This root route lives in the tab's own navigator. Push a details route, switch tabs, and come back to confirm its stack persisted.",
    );
    let button = CupertinoButton::filled(format!("Push {tab_name} details"))
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, content, cx.cupertino_theme);
    cx.commands
        .entity(button)
        .insert(TabViewPushButton {
            tab_index,
            tab_name,
        })
        .observe(on_push_details);
    CupertinoPageScaffold::new()
        .navigation_bar(CupertinoNavigationBar::new(tab_name).back_button(false))
        .child(content)
        .spawn(cx.commands, parent, cx.cupertino_theme)
}

/// Spawns a small tinted button directly from commands without a `SampleContext`.
fn raw_small_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    label: &str,
) -> Entity {
    CupertinoButton::tinted(label)
        .size(CupertinoButtonSize::Small)
        .spawn(commands, parent, theme)
}

/// Pushes a details page onto the navigator nearest the activated push button.
fn on_push_details(
    activated: On<CupertinoActivated>,
    buttons: Query<&TabViewPushButton>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(button) = buttons.get(activated.entity) else {
        return;
    };
    let Some(navigator) = nearest_navigator(activated.entity, &parents, &states) else {
        return;
    };
    let title = format!("{} Details", button.tab_name);
    let content = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(18.0)),
                ..default()
            },
            ChildOf(navigator),
        ))
        .id();
    let _ = spawn_text_raw(
        &mut commands,
        content,
        &theme,
        title.clone(),
        18.0,
        600,
        CupertinoColors::LABEL,
    );
    let _ = spawn_caption_raw(
        &mut commands,
        content,
        &theme,
        format!(
            "Details pushed on the {} tab's own stack. Switch tabs and push on the other tab without disturbing this route.",
            button.tab_name
        ),
    );
    let pop = raw_small_button(&mut commands, content, &theme, "Pop details");
    commands
        .entity(pop)
        .insert(TabViewPopButton)
        .observe(on_pop_details);
    let scaffold = CupertinoPageScaffold::new()
        .navigation_bar(
            CupertinoNavigationBar::new(title.clone()).previous_page_title(button.tab_name),
        )
        .child(content)
        .spawn(&mut commands, navigator, &theme);
    let route = CupertinoPageRoute::new()
        .child(scaffold)
        .title(title)
        .name("details")
        .restoration_id(format!("details-tab-{}", button.tab_index));
    let _ = push_cupertino_page_route(&mut commands, navigator, route, &theme);
}

/// Pops the top route from the navigator nearest the activated pop button.
fn on_pop_details(
    activated: On<CupertinoActivated>,
    buttons: Query<&TabViewPopButton>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    mut commands: Commands,
) {
    if buttons.get(activated.entity).is_err() {
        return;
    }
    if let Some(navigator) = nearest_navigator(activated.entity, &parents, &states) {
        pop_cupertino_route(&mut commands, navigator);
    }
}

/// Records a pushed route and the resulting navigator depth in the status panel.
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
            "Pushed {name} ({}) · tab navigator depth {depth}",
            route_kind_label(event.kind)
        ));
        text.0 = status.render();
    }
}

/// Records a popped route and the resulting navigator depth in the status panel.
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
            "Popped {name} ({}) · tab navigator depth {depth}",
            route_kind_label(event.kind)
        ));
        text.0 = status.render();
    }
}

/// Records the newly selected tab index and name in the status panel.
fn on_tab_changed(
    event: On<CupertinoTabChanged>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let name = TAB_NAMES.get(event.index).copied().unwrap_or("Tab");
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "CupertinoTabChanged → {name} (index {})",
            event.index
        ));
        text.0 = status.render();
    }
}

/// Refreshes the readout with each tab's route names, depth, and the active tab.
fn update_tab_view_stacks_system(
    statuses: Query<(&TabViewStatusText, &mut Text)>,
    navigators: Query<(Entity, &CupertinoNavigatorState)>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoTabContentMarker>,
    scaffolds: Query<&CupertinoTabScaffoldState>,
) {
    for (tracker, mut text) in statuses {
        let mut stacks: [Option<String>; TAB_NAMES.len()] = [None, None];
        for (navigator_entity, state) in &navigators {
            let mut cursor = Some(navigator_entity);
            let mut tab_index = None;
            while let Some(entity) = cursor {
                if let Ok(marker) = markers.get(entity)
                    && marker.scaffold == tracker.scaffold
                {
                    tab_index = Some(marker.index);
                    break;
                }
                cursor = parents.get(entity).ok().map(ChildOf::parent);
            }
            let Some(index) = tab_index else {
                continue;
            };
            let Some(slot) = stacks.get_mut(index) else {
                continue;
            };
            let names = state
                .route_names()
                .into_iter()
                .map(|name| name.unwrap_or_else(|| "(unnamed)".to_owned()))
                .collect::<Vec<_>>()
                .join(" → ");
            let names = if names.is_empty() {
                "(empty)".to_owned()
            } else {
                names
            };
            *slot = Some(format!("{names} (depth {})", state.depth()));
        }
        let active = scaffolds
            .get(tracker.scaffold)
            .map_or(0, |state| state.current_index);
        let active_name = TAB_NAMES.get(active).copied().unwrap_or("Tab");
        let home = stacks
            .first()
            .and_then(Clone::clone)
            .unwrap_or_else(|| "not built yet".to_owned());
        let map = stacks
            .get(1)
            .and_then(Clone::clone)
            .unwrap_or_else(|| "not built yet".to_owned());
        let rendered =
            format!("Active tab: {active_name} ({active})\nHome stack: {home}\nMap stack: {map}");
        if text.0 != rendered {
            text.0 = rendered;
        }
    }
}
