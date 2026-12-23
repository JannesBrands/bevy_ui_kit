//! `CUP-N08`: CupertinoNavigator (`cupertino-cupertinonavigator`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoButton, CupertinoButtonSize, CupertinoColors,
    CupertinoNavigationBar, CupertinoNavigator, CupertinoNavigatorMarker, CupertinoNavigatorRoutes,
    CupertinoNavigatorState, CupertinoPageRoute, CupertinoPageScaffold, CupertinoRoutePopped,
    CupertinoRoutePushed, CupertinoRouteReplaced, CupertinoThemeData, maybe_pop_cupertino_route,
    pop_cupertino_route, pop_until_named_cupertino_route, push_cupertino_page_route,
    push_named_cupertino_route, push_replacement_cupertino_page_route,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, ensure_icon_font, nearest_navigator, route_kind_label, small_button,
    spawn_caption, spawn_caption_raw, spawn_card, spawn_row, spawn_scroll_body, spawn_stage,
    spawn_status_panel, spawn_text_raw, spawn_text_weighted,
};

/// Which home-page button opened a route, so `on_open_page` can dispatch it.
#[derive(Clone, Copy)]
enum NavigatorOpenKind {
    Details,
    Summary,
    About,
}

/// Marks a home-page button with the `NavigatorOpenKind` it should open.
#[derive(Component)]
struct NavigatorOpenButton(NavigatorOpenKind);

/// Action a button inside a pushed page should perform on the route stack.
#[derive(Clone, Copy)]
enum NavigatorPageAction {
    PushSummary,
    ReplaceSummary,
    Pop,
    PopUntilRoot,
}

/// Marks an in-page button with the `NavigatorPageAction` it should run.
#[derive(Component)]
struct NavigatorPageActionButton(NavigatorPageAction);

/// Operation requested by a button in the stack-controls card below the stage.
#[derive(Clone, Copy)]
enum NavigatorControl {
    PushDetails,
    PushNamed,
    PushReplacement,
    Pop,
    MaybePop,
    PopUntilRoot,
    Snapshot,
}

/// Marks a stack-controls button with the `NavigatorControl` it should run.
#[derive(Component)]
struct NavigatorControlButton(NavigatorControl);

/// Builds the three-page navigator demo with its live stack controls and status log.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoNavigator",
        "A small three-page app with a live route stack: push named and unnamed routes, replace the top route, pop, use pop-until, test the maybe-pop root guard, and inspect restoration snapshots.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_route_pushed);
    let _ = cx.commands.add_observer(on_route_popped);
    let _ = cx.commands.add_observer(on_route_replaced);

    let body = spawn_scroll_body(cx, page);
    let stage = spawn_stage(cx, body, 330.0);

    let home_content = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(16.0)),
                ..default()
            },
            ChildOf(stage),
        ))
        .id();
    spawn_text_weighted(
        cx,
        home_content,
        "Home · route \"/\"",
        20.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        home_content,
        "The initial route mounts settled at stack depth 1. Open another page to build a back stack and watch the controls below update.",
    );
    let home_buttons = spawn_row(cx, home_content, 8.0);
    for (label, kind) in [
        ("Open Details", NavigatorOpenKind::Details),
        ("Open Summary", NavigatorOpenKind::Summary),
        ("Open About (named)", NavigatorOpenKind::About),
    ] {
        let button = small_button(cx, home_buttons, label);
        cx.commands
            .entity(button)
            .insert(NavigatorOpenButton(kind))
            .observe(on_open_page);
    }
    let home_scaffold = CupertinoPageScaffold::new()
        .navigation_bar(CupertinoNavigationBar::new("Home").back_button(false))
        .child(home_content)
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let initial_route = CupertinoPageRoute::new()
        .child(home_scaffold)
        .title("Home")
        .name("/")
        .restoration_id("home-root");
    let about_route = CupertinoPageRoute::new()
        .content("About · named route \"about\"\nUse Pop, Maybe pop, or Pop until root to return.")
        .title("About")
        .name("about")
        .restoration_id("about-page");
    let _navigator = CupertinoNavigator::new()
        .initial_route(initial_route)
        .route("about", about_route)
        .restoration_scope_id("navigator-demo")
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Stack controls & live state",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_status_panel(
        cx,
        controls,
        SampleStatus::new("Stack depth: 1 · routes: /"),
    );
    let row = spawn_row(cx, controls, 8.0);
    for (label, control) in [
        ("Push Details", NavigatorControl::PushDetails),
        ("Push named About", NavigatorControl::PushNamed),
        ("Replace with Summary", NavigatorControl::PushReplacement),
        ("Pop", NavigatorControl::Pop),
        ("Maybe pop (root guard)", NavigatorControl::MaybePop),
        ("Pop until root", NavigatorControl::PopUntilRoot),
        ("Snapshot", NavigatorControl::Snapshot),
    ] {
        let button = small_button(cx, row, label);
        cx.commands
            .entity(button)
            .insert(NavigatorControlButton(control))
            .observe(on_control);
    }
    spawn_caption(
        cx,
        controls,
        "Pushed Details and Summary pages carry their own navigation bars and in-page navigation buttons. About is a text-only route resolved from the named routing table. maybe_pop honors the root guard (the bottom route never pops); pop_until_named_cupertino_route unwinds straight to \"/\". The Snapshot button logs the restoration snapshot identities (name, kind, restoration id) that restore_cupertino_routes replays through the named table.",
    );
}

/// Formats the status headline as stack depth plus the route names, or `(empty)`.
fn format_headline(state: Option<&CupertinoNavigatorState>) -> String {
    let depth = state.map_or(0, CupertinoNavigatorState::depth);
    let routes = state.map_or_else(Vec::new, |state| {
        state
            .route_names()
            .into_iter()
            .map(|name| name.unwrap_or_else(|| "(unnamed)".to_owned()))
            .collect::<Vec<_>>()
    });
    let rendered = if routes.is_empty() {
        "(empty)".to_owned()
    } else {
        routes.join(" → ")
    };
    format!("Stack depth: {depth} · routes: {rendered}")
}

/// Spawns a small tinted `CupertinoButton` directly under `parent`, bypassing `SampleContext`.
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

/// Spawns a page scaffold with a titled bar and returns the scaffold and its content node.
fn spawn_titled_page(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    parent: Entity,
    title: &str,
    previous_title: &str,
) -> (Entity, Entity) {
    let content = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(16.0)),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let scaffold = CupertinoPageScaffold::new()
        .navigation_bar(CupertinoNavigationBar::new(title).previous_page_title(previous_title))
        .child(content)
        .spawn(commands, parent, theme);
    (scaffold, content)
}

/// Builds the `details` page content, including buttons to push, replace, or pop.
fn spawn_details_page(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    parent: Entity,
) -> Entity {
    let (scaffold, content) = spawn_titled_page(commands, theme, parent, "Details", "Home");
    let _ = spawn_text_raw(
        commands,
        content,
        theme,
        "Details · route \"details\"",
        18.0,
        600,
        CupertinoColors::LABEL,
    );
    let _ = spawn_caption_raw(
        commands,
        content,
        theme,
        "Push Summary to deepen the stack, replace the top with Summary, pop one route, or unwind to root. The navigation bar back chevron also pops this route.",
    );
    let row = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(content),
        ))
        .id();
    for (label, action) in [
        ("Push Summary", NavigatorPageAction::PushSummary),
        ("Replace Summary", NavigatorPageAction::ReplaceSummary),
        ("Pop", NavigatorPageAction::Pop),
        ("Pop until root", NavigatorPageAction::PopUntilRoot),
    ] {
        let button = raw_small_button(commands, row, theme, label);
        commands
            .entity(button)
            .insert(NavigatorPageActionButton(action))
            .observe(on_page_action);
    }
    scaffold
}

/// Builds the `summary` page content, including buttons to pop or unwind to the root.
fn spawn_summary_page(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    parent: Entity,
) -> Entity {
    let (scaffold, content) = spawn_titled_page(commands, theme, parent, "Summary", "Details");
    let _ = spawn_text_raw(
        commands,
        content,
        theme,
        "Summary · route \"summary\"",
        18.0,
        600,
        CupertinoColors::LABEL,
    );
    let _ = spawn_caption_raw(
        commands,
        content,
        theme,
        "This page can be pushed on top of Details or pushed as a replacement. Return to Details or unwind all the way to \"/\".",
    );
    let row = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(content),
        ))
        .id();
    for (label, action) in [
        ("Pop", NavigatorPageAction::Pop),
        ("Pop until root", NavigatorPageAction::PopUntilRoot),
    ] {
        let button = raw_small_button(commands, row, theme, label);
        commands
            .entity(button)
            .insert(NavigatorPageActionButton(action))
            .observe(on_page_action);
    }
    scaffold
}

/// Pushes a newly built `details` page route onto `navigator`.
fn push_details(commands: &mut Commands, theme: &CupertinoThemeData, navigator: Entity) {
    let scaffold = spawn_details_page(commands, theme, navigator);
    let route = CupertinoPageRoute::new()
        .child(scaffold)
        .title("Details")
        .name("details")
        .restoration_id("details-page");
    let _ = push_cupertino_page_route(commands, navigator, route, theme);
}

/// Pushes a newly built `summary` page route onto `navigator`.
fn push_summary(commands: &mut Commands, theme: &CupertinoThemeData, navigator: Entity) {
    let scaffold = spawn_summary_page(commands, theme, navigator);
    let route = CupertinoPageRoute::new()
        .child(scaffold)
        .title("Summary")
        .name("summary")
        .restoration_id("summary-page");
    let _ = push_cupertino_page_route(commands, navigator, route, theme);
}

/// Replaces the top route on `navigator` with a newly built `summary` page.
fn replace_with_summary(commands: &mut Commands, theme: &CupertinoThemeData, navigator: Entity) {
    let scaffold = spawn_summary_page(commands, theme, navigator);
    let route = CupertinoPageRoute::new()
        .child(scaffold)
        .title("Summary")
        .name("summary")
        .restoration_id("summary-page");
    let _ = push_replacement_cupertino_page_route(commands, navigator, route, theme);
}

/// Handles a home-page button activation by pushing the matching page or named route.
fn on_open_page(
    activated: On<CupertinoActivated>,
    buttons: Query<&NavigatorOpenButton>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    routes: Query<&CupertinoNavigatorRoutes>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(button) = buttons.get(activated.entity) else {
        return;
    };
    let Some(navigator) =
        nearest_navigator(activated.entity, &parents, &states).or_else(|| navigators.iter().next())
    else {
        return;
    };
    match button.0 {
        NavigatorOpenKind::Details => push_details(&mut commands, &theme, navigator),
        NavigatorOpenKind::Summary => push_summary(&mut commands, &theme, navigator),
        NavigatorOpenKind::About => {
            if let Ok(routes) = routes.get(navigator) {
                let _ =
                    push_named_cupertino_route(&mut commands, navigator, routes, "about", &theme);
            }
        }
    }
}

/// Handles an in-page button activation in the nearest navigator's route stack.
fn on_page_action(
    activated: On<CupertinoActivated>,
    buttons: Query<&NavigatorPageActionButton>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(button) = buttons.get(activated.entity) else {
        return;
    };
    let Some(navigator) =
        nearest_navigator(activated.entity, &parents, &states).or_else(|| navigators.iter().next())
    else {
        return;
    };
    match button.0 {
        NavigatorPageAction::PushSummary => push_summary(&mut commands, &theme, navigator),
        NavigatorPageAction::ReplaceSummary => {
            replace_with_summary(&mut commands, &theme, navigator);
        }
        NavigatorPageAction::Pop => pop_cupertino_route(&mut commands, navigator),
        NavigatorPageAction::PopUntilRoot => {
            pop_until_named_cupertino_route(&mut commands, navigator, "/");
        }
    }
}

/// Runs the selected stack-control operation and records the outcome in the status panel.
fn on_control(
    activated: On<CupertinoActivated>,
    buttons: Query<&NavigatorControlButton>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    routes: Query<&CupertinoNavigatorRoutes>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(button) = buttons.get(activated.entity) else {
        return;
    };
    let Some(navigator) = navigators.iter().next() else {
        return;
    };
    let mut message = None;
    match button.0 {
        NavigatorControl::PushDetails => push_details(&mut commands, &theme, navigator),
        NavigatorControl::PushNamed => {
            if let Ok(routes) = routes.get(navigator) {
                let _ =
                    push_named_cupertino_route(&mut commands, navigator, routes, "about", &theme);
            }
        }
        NavigatorControl::PushReplacement => {
            replace_with_summary(&mut commands, &theme, navigator);
        }
        NavigatorControl::Pop => pop_cupertino_route(&mut commands, navigator),
        NavigatorControl::MaybePop => {
            let depth = states
                .get(navigator)
                .map_or(0, CupertinoNavigatorState::depth);
            if depth <= 1 {
                message = Some(
                    "maybe_pop stayed at root: root guard prevented popping the bottom route"
                        .to_owned(),
                );
            } else {
                maybe_pop_cupertino_route(&mut commands, navigator);
                message = Some(format!("maybe_pop requested at depth {depth}"));
            }
        }
        NavigatorControl::PopUntilRoot => {
            pop_until_named_cupertino_route(&mut commands, navigator, "/");
        }
        NavigatorControl::Snapshot => {
            if let Ok(state) = states.get(navigator) {
                let snapshot = state.restoration_snapshot();
                let entries = snapshot
                    .iter()
                    .map(|entry| {
                        let name = entry.name.as_deref().unwrap_or("(unnamed)");
                        let restoration = entry
                            .restoration_id
                            .as_deref()
                            .map_or_else(String::new, |id| format!("@{id}"));
                        format!("{name}{restoration} ({})", route_kind_label(entry.kind))
                    })
                    .collect::<Vec<_>>()
                    .join(" → ");
                let scope = state.restoration_scope_id().unwrap_or("(none)");
                message = Some(format!(
                    "Restoration snapshot ({}, scope {scope}): {entries}",
                    snapshot.len()
                ));
            }
        }
    }
    if let Some(message) = message {
        for (mut status, mut text) in &mut statuses {
            status.headline = format_headline(states.get(navigator).ok());
            status.record(message.clone());
            text.0 = status.render();
        }
    }
}

/// Records a `CupertinoRoutePushed` event, with route kind and stack depth, in the status panel.
fn on_route_pushed(
    event: On<CupertinoRoutePushed>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let state = states.get(event.entity).ok();
    let depth = state.map_or(0, CupertinoNavigatorState::depth);
    let name = event.name.as_deref().unwrap_or("(unnamed)");
    for (mut status, mut text) in &mut statuses {
        status.headline = format_headline(state);
        status.record(format!(
            "CupertinoRoutePushed · {name} ({}) · depth {depth}",
            route_kind_label(event.kind)
        ));
        text.0 = status.render();
    }
}

/// Records a `CupertinoRoutePopped` event, with route kind and stack depth, in the status panel.
fn on_route_popped(
    event: On<CupertinoRoutePopped>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let state = states.get(event.entity).ok();
    let depth = state.map_or(0, CupertinoNavigatorState::depth);
    let name = event.name.as_deref().unwrap_or("(unnamed)");
    for (mut status, mut text) in &mut statuses {
        status.headline = format_headline(state);
        status.record(format!(
            "CupertinoRoutePopped · {name} ({}) · depth {depth}",
            route_kind_label(event.kind)
        ));
        text.0 = status.render();
    }
}

/// Records a `CupertinoRouteReplaced` event, with route kind and depth, in the status panel.
fn on_route_replaced(
    event: On<CupertinoRouteReplaced>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let state = states.get(event.entity).ok();
    let depth = state.map_or(0, CupertinoNavigatorState::depth);
    let name = event.name.as_deref().unwrap_or("(unnamed)");
    for (mut status, mut text) in &mut statuses {
        status.headline = format_headline(state);
        status.record(format!(
            "CupertinoRouteReplaced · {name} ({}) · depth {depth}",
            route_kind_label(event.kind)
        ));
        text.0 = status.render();
    }
}
