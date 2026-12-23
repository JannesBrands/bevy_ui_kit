//! `CUP-N05`: CupertinoPageRoute (`cupertino-cupertinopageroute`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoButton, CupertinoButtonSize, CupertinoColors,
    CupertinoNavBarLeadingKind, CupertinoNavigationBar, CupertinoNavigator,
    CupertinoNavigatorMarker, CupertinoNavigatorRoutes, CupertinoNavigatorState,
    CupertinoPageRoute, CupertinoPageScaffold, CupertinoRoutePopped, CupertinoRoutePushed,
    CupertinoThemeData, pop_cupertino_route, push_cupertino_page_route, push_named_cupertino_route,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, ensure_icon_font, nearest_navigator, route_kind_label, small_button,
    spawn_caption, spawn_caption_raw, spawn_card, spawn_row, spawn_scroll_body, spawn_stage,
    spawn_status_panel, spawn_text, spawn_text_raw, spawn_text_weighted,
};

/// Which kind of page a home-page button should push onto the navigator.
#[derive(Clone, Copy)]
enum RoutePreset {
    Details,
    Fullscreen,
    Picker,
}

/// Marks a home-page button with the `RoutePreset` it should push.
#[derive(Component)]
struct PushRoutePreset(RoutePreset);

/// Marks a colour-picker button with the static value it records when chosen.
#[derive(Component)]
struct SelectValue(&'static str);

/// Stores the colour the host last recorded from the picker, shown in the status headline.
#[derive(Component)]
struct SelectedColor(&'static str);

/// Operation requested by a button in the navigator-controls card.
#[derive(Clone, Copy)]
enum PageRouteControl {
    PushNamed,
    PopTop,
    Inspect,
    Snapshot,
}

/// Marks a control button with the `PageRouteControl` it should run.
#[derive(Component)]
struct PageRouteControlButton(PageRouteControl);

/// Builds the page-route demo with slide, fullscreen-dialog, and colour-picker pushes.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoPageRoute",
        "Push standard slide routes, a fullscreen-dialog route, and a color picker whose choice is recorded by the host because pops report through CupertinoRoutePopped rather than a typed result.",
    );
    ensure_icon_font(cx);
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
        "Home route",
        20.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        home_content,
        "The initial route mounts settled. Push a page onto this navigator and watch CupertinoRoutePushed/CupertinoRoutePopped update the stack.",
    );
    let home_buttons = spawn_row(cx, home_content, 8.0);
    for (label, preset) in [
        ("Push Details", RoutePreset::Details),
        ("Push Fullscreen", RoutePreset::Fullscreen),
        ("Choose a color", RoutePreset::Picker),
    ] {
        let button = small_button(cx, home_buttons, label);
        cx.commands
            .entity(button)
            .insert(PushRoutePreset(preset))
            .observe(on_push_preset);
    }
    let home_scaffold = CupertinoPageScaffold::new()
        .navigation_bar(CupertinoNavigationBar::new("Home").back_button(false))
        .child(home_content)
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let initial_route = CupertinoPageRoute::new()
        .child(home_scaffold)
        .title("Home")
        .name("/")
        .restoration_id("home-root")
        .hero_tag("avatar");
    let named_route = CupertinoPageRoute::new()
        .content("Named route: details\nUse Pop top to return to the previous route.")
        .title("Details (named)")
        .name("details")
        .restoration_id("details-page")
        .hero_tag("avatar");
    let _navigator = CupertinoNavigator::new()
        .initial_route(initial_route)
        .route("details", named_route)
        .restoration_scope_id("cupertino-page-route")
        .hero_flights(true)
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Navigator controls & host state",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let status = spawn_status_panel(
        cx,
        controls,
        SampleStatus::new("Selected color: none · Stack depth: 1 · Current route: /"),
    );
    cx.commands.entity(status).insert(SelectedColor("none"));
    let buttons = spawn_row(cx, controls, 8.0);
    for (label, control) in [
        ("Push named route", PageRouteControl::PushNamed),
        ("Pop top", PageRouteControl::PopTop),
        ("Inspect stack", PageRouteControl::Inspect),
        ("Snapshot", PageRouteControl::Snapshot),
    ] {
        let button = small_button(cx, buttons, label);
        cx.commands
            .entity(button)
            .insert(PageRouteControlButton(control))
            .observe(on_control_activated);
    }
    spawn_caption(
        cx,
        controls,
        "Routes declare restoration_id and hero_tag metadata. There are no typed route-result futures: selecting a color stores it on the host and pops the picker, and pushes/pops are reported through the navigator events. Pop the named route with the controls because its text-only content has no navigation bar back button.",
    );
}

/// Formats the status headline from the selected colour, stack depth, and current route name.
fn format_headline(color: &SelectedColor, state: Option<&CupertinoNavigatorState>) -> String {
    let depth = state.map_or(0, CupertinoNavigatorState::depth);
    let current = state
        .and_then(CupertinoNavigatorState::current)
        .and_then(|entry| entry.name.clone())
        .unwrap_or_else(|| "(none)".to_owned());
    format!(
        "Selected color: {} · Stack depth: {} · Current route: {}",
        color.0, depth, current
    )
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

/// Spawns a titled page scaffold and returns its scaffold and content entities.
///
/// Uses a cancel leading affordance when `cancel_leading` is set, otherwise a
/// back affordance labelled with `previous_title`.
fn spawn_titled_page(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    parent: Entity,
    title: &str,
    previous_title: &str,
    cancel_leading: bool,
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
    let bar = if cancel_leading {
        CupertinoNavigationBar::new(title).leading_kind(CupertinoNavBarLeadingKind::Cancel)
    } else {
        CupertinoNavigationBar::new(title).previous_page_title(previous_title)
    };
    let scaffold = CupertinoPageScaffold::new()
        .navigation_bar(bar)
        .child(content)
        .spawn(commands, parent, theme);
    (scaffold, content)
}

/// Pushes the page chosen by a home-page preset button, with its route metadata.
fn on_push_preset(
    activated: On<CupertinoActivated>,
    presets: Query<&PushRoutePreset>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(preset) = presets.get(activated.entity) else {
        return;
    };
    let Some(navigator) = navigators.iter().next() else {
        return;
    };
    match preset.0 {
        RoutePreset::Details => {
            let (scaffold, content) =
                spawn_titled_page(&mut commands, &theme, navigator, "Details", "Home", false);
            let _ = spawn_text_raw(
                &mut commands,
                content,
                &theme,
                "Standard CupertinoPageRoute",
                18.0,
                600,
                CupertinoColors::LABEL,
            );
            let _ = spawn_caption_raw(
                &mut commands,
                content,
                &theme,
                "500 ms slide transition, maintainState: true, restoration_id: details-page, hero tag: avatar. Swipe from the left edge or tap Back to pop.",
            );
            let pop = raw_small_button(&mut commands, content, &theme, "Pop this route");
            commands
                .entity(pop)
                .insert(PageRouteControlButton(PageRouteControl::PopTop))
                .observe(on_control_activated);
            let route = CupertinoPageRoute::new()
                .child(scaffold)
                .title("Details")
                .name("details")
                .restoration_id("details-page")
                .hero_tag("avatar");
            let _ = push_cupertino_page_route(&mut commands, navigator, route, &theme);
        }
        RoutePreset::Fullscreen => {
            let (scaffold, content) =
                spawn_titled_page(&mut commands, &theme, navigator, "Compose", "Home", true);
            let _ = spawn_text_raw(
                &mut commands,
                content,
                &theme,
                "Fullscreen dialog route",
                18.0,
                600,
                CupertinoColors::LABEL,
            );
            let _ = spawn_caption_raw(
                &mut commands,
                content,
                &theme,
                "Rises from the bottom, leaves the outgoing page still, disables the edge back-swipe, and shows the Cancel leading affordance. Cancel pops the route.",
            );
            let route = CupertinoPageRoute::new()
                .child(scaffold)
                .title("Compose")
                .name("compose")
                .fullscreen_dialog(true)
                .restoration_id("compose-page")
                .hero_tag("avatar");
            let _ = push_cupertino_page_route(&mut commands, navigator, route, &theme);
        }
        RoutePreset::Picker => {
            let (scaffold, content) = spawn_titled_page(
                &mut commands,
                &theme,
                navigator,
                "Pick a color",
                "Home",
                false,
            );
            let _ = spawn_text_raw(
                &mut commands,
                content,
                &theme,
                "Choose a value to return",
                18.0,
                600,
                CupertinoColors::LABEL,
            );
            let _ = spawn_caption_raw(
                &mut commands,
                content,
                &theme,
                "The host stores the choice in shared state because pops expose CupertinoRoutePopped instead of a typed result future.",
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
            for color in ["Red", "Green", "Blue"] {
                let button = raw_small_button(&mut commands, row, &theme, color);
                commands
                    .entity(button)
                    .insert(SelectValue(color))
                    .observe(on_select_value);
            }
            let route = CupertinoPageRoute::new()
                .child(scaffold)
                .title("Pick a color")
                .name("picker")
                .restoration_id("color-picker")
                .hero_tag("avatar");
            let _ = push_cupertino_page_route(&mut commands, navigator, route, &theme);
        }
    }
}

/// Records the chosen colour on the host status panel, then pops the picker route.
fn on_select_value(
    activated: On<CupertinoActivated>,
    choices: Query<&SelectValue>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    mut statuses: Query<(&mut SampleStatus, &mut SelectedColor, &mut Text)>,
    mut commands: Commands,
) {
    let Ok(choice) = choices.get(activated.entity) else {
        return;
    };
    let nav =
        nearest_navigator(activated.entity, &parents, &states).or_else(|| navigators.iter().next());
    for (mut status, mut color, mut text) in &mut statuses {
        color.0 = choice.0;
        status.headline = format_headline(&color, nav.and_then(|nav| states.get(nav).ok()));
        status.record(format!(
            "Selected {} · host stores value, no typed pop result",
            choice.0
        ));
        text.0 = status.render();
    }
    if let Some(nav) = nav {
        pop_cupertino_route(&mut commands, nav);
    }
}

/// Runs a navigator control such as pushing the named route or inspecting the stack.
fn on_control_activated(
    activated: On<CupertinoActivated>,
    controls: Query<&PageRouteControlButton>,
    navigators: Query<Entity, With<CupertinoNavigatorMarker>>,
    routes: Query<&CupertinoNavigatorRoutes>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &mut SelectedColor, &mut Text)>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(control) = controls.get(activated.entity) else {
        return;
    };
    let navigator = navigators.iter().next();
    let mut message: Option<String> = None;
    match control.0 {
        PageRouteControl::PushNamed => {
            if let Some(navigator) = navigator
                && let Ok(routes) = routes.get(navigator)
            {
                let _ =
                    push_named_cupertino_route(&mut commands, navigator, routes, "details", &theme);
                message = Some("Push named route 'details' requested".to_owned());
            }
        }
        PageRouteControl::PopTop => {
            if let Some(navigator) = navigator {
                pop_cupertino_route(&mut commands, navigator);
                message = Some("Pop top requested".to_owned());
            }
        }
        PageRouteControl::Inspect => {
            if let Some(navigator) = navigator
                && let Ok(state) = states.get(navigator)
            {
                let entries = state
                    .entries()
                    .iter()
                    .map(|entry| {
                        let name = entry.name.as_deref().unwrap_or("(unnamed)");
                        let heroes = if entry.hero_tags.is_empty() {
                            String::new()
                        } else {
                            format!(" · hero tags: {}", entry.hero_tags.len())
                        };
                        let restoration = entry
                            .restoration_id
                            .as_deref()
                            .map_or_else(String::new, |id| format!(" · restoration_id: {id}"));
                        format!(
                            "{name} ({}{heroes}{restoration})",
                            route_kind_label(entry.kind)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" → ");
                message = Some(format!("Stack depth {} · {entries}", state.depth()));
            }
        }
        PageRouteControl::Snapshot => {
            if let Some(navigator) = navigator
                && let Ok(state) = states.get(navigator)
            {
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
                    "Restoration snapshot ({} routes, scope {scope}): {entries}",
                    snapshot.len()
                ));
            }
        }
    }
    if let Some(message) = message {
        for (mut status, color, mut text) in &mut statuses {
            status.headline =
                format_headline(&color, navigator.and_then(|nav| states.get(nav).ok()));
            status.record(message.clone());
            text.0 = status.render();
        }
    }
}

/// Records a `CupertinoRoutePushed` event, with route kind and depth, in the status panel.
fn on_route_pushed(
    event: On<CupertinoRoutePushed>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &SelectedColor, &mut Text)>,
) {
    let state = states.get(event.entity).ok();
    let name = event.name.as_deref().unwrap_or("(unnamed)");
    for (mut status, color, mut text) in &mut statuses {
        status.headline = format_headline(&color, state);
        status.record(format!(
            "Pushed {name} ({}) · depth {}",
            route_kind_label(event.kind),
            state.map_or(0, CupertinoNavigatorState::depth)
        ));
        text.0 = status.render();
    }
}

/// Records a `CupertinoRoutePopped` event, with route kind and depth, in the status panel.
fn on_route_popped(
    event: On<CupertinoRoutePopped>,
    states: Query<&CupertinoNavigatorState>,
    mut statuses: Query<(&mut SampleStatus, &SelectedColor, &mut Text)>,
) {
    let state = states.get(event.entity).ok();
    let name = event.name.as_deref().unwrap_or("(unnamed)");
    for (mut status, color, mut text) in &mut statuses {
        status.headline = format_headline(&color, state);
        status.record(format!(
            "CupertinoRoutePopped · {name} ({}) · depth {}",
            route_kind_label(event.kind),
            state.map_or(0, CupertinoNavigatorState::depth)
        ));
        text.0 = status.render();
    }
}
