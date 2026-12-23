//! `CUP-N10`: CupertinoTabScaffold (`cupertino-cupertinotabscaffold`).

use bevy::ecs::schedule::Schedules;
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoButton, CupertinoButtonSize, CupertinoColors, CupertinoIcon,
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoTabBar, CupertinoTabChanged,
    CupertinoTabContentMarker, CupertinoTabItem, CupertinoTabScaffold,
    CupertinoTabScaffoldPendingTabs, CupertinoTabScaffoldState, CupertinoTabView,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, ensure_icon_font, spawn_caption, spawn_card, spawn_scroll_body, spawn_stage,
    spawn_status_panel, spawn_text, spawn_text_weighted, wrap_text,
};

const TAB_NAMES: [&str; 3] = ["Home", "Map", "Settings"];

/// Counts taps on a tab pane's button and points at the label that shows the count.
#[derive(Component)]
struct TabTapCounter {
    label: Entity,
    count: u32,
    name: &'static str,
}

/// Links a pane's switch to its label and the on/off texts that label should show.
#[derive(Component)]
struct TabSwitchStatus {
    label: Entity,
    on_text: &'static str,
    off_text: &'static str,
}

/// Points at the scaffold whose built-tab count the status system reports.
#[derive(Component)]
struct BuiltTabsStatus {
    scaffold: Entity,
    total: usize,
}

/// Marker resource ensuring this sample's update system is registered only once.
#[derive(Resource, Default)]
struct TabScaffoldSampleSystems;

/// Builds the lazy tab scaffold demo with three independent content panes.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTabScaffold",
        "A tab bar plus three independent content panes with lazy activation. Switch tabs to see each pane's own state persist and watch the built-tab counter update as unvisited tabs spawn on first activation.",
    );
    ensure_icon_font(cx);
    ensure_systems(cx);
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

    let home_content = spawn_home_content(cx, staging);
    let map_content = spawn_map_content(cx, staging);
    let settings_content = spawn_settings_content(cx, staging);

    let bar = CupertinoTabBar::new([
        CupertinoTabItem::new(CupertinoIcon::Home, "Home").active_icon(CupertinoIcon::HouseFill),
        CupertinoTabItem::new(CupertinoIcon::Map, "Map").active_icon(CupertinoIcon::MapFill),
        CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
    ]);
    let scaffold = CupertinoTabScaffold::new(bar)
        .tab(CupertinoTabView::new().child(home_content))
        .tab(CupertinoTabView::new().child(map_content))
        .tab(CupertinoTabView::new().child(settings_content))
        .current_index(0)
        .lazy_tabs(true)
        .spawn(cx.commands, stage, cx.cupertino_theme);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Tab scaffold state",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let built = spawn_text(
        cx,
        controls,
        "Active tab index: 0 · lazy tab views built: 1 / 3",
        12.0,
        CupertinoColors::LABEL,
    );
    wrap_text(cx, built);
    cx.commands.entity(built).insert(BuiltTabsStatus {
        scaffold,
        total: TAB_NAMES.len(),
    });
    spawn_status_panel(
        cx,
        controls,
        SampleStatus::new("Current tab: Home (0) · lazy_tabs: true"),
    );
    spawn_caption(
        cx,
        controls,
        "Inactive tabs are not spawned until first activation (Flutter's shouldBuildTab latch); eager tabs are available with .lazy_tabs(false). The scaffold observes CupertinoTabChanged, swaps the visible view instantly without an invented fade, and keeps each pane's ECS state alive while hidden.",
    );
}

/// Registers the built-tabs status system once, guarded by a marker resource.
fn ensure_systems(cx: &mut SampleContext<'_, '_, '_>) {
    cx.commands.queue(|world: &mut World| {
        if world.get_resource::<TabScaffoldSampleSystems>().is_some() {
            return;
        }
        if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
            schedules.add_systems(Update, update_built_tabs_status_system);
        }
        world.insert_resource(TabScaffoldSampleSystems);
    });
}

/// Spawns the shared full-size column layout at the root of each tab pane.
fn spawn_tab_root(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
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
        .id()
}

/// Builds the Home pane, whose tap counter persists while the pane is hidden.
fn spawn_home_content(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    let root = spawn_tab_root(cx, parent);
    spawn_text_weighted(cx, root, "Home", 20.0, 600, CupertinoColors::LABEL);
    spawn_caption(
        cx,
        root,
        "Home pane · built lazily on first activation. Its tap counter keeps its value when you switch away and back.",
    );
    let counter = spawn_text(cx, root, "Home taps: 0", 14.0, CupertinoColors::LABEL);
    let button = CupertinoButton::filled("Add one tap")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, root, cx.cupertino_theme);
    cx.commands.entity(button).insert(TabTapCounter {
        label: counter,
        count: 0,
        name: "Home",
    });
    cx.commands.entity(button).observe(on_tap);
    root
}

/// Builds the Map pane, with its own location-sharing switch and label.
fn spawn_map_content(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    let root = spawn_tab_root(cx, parent);
    spawn_text_weighted(cx, root, "Map", 20.0, 600, CupertinoColors::LABEL);
    spawn_caption(
        cx,
        root,
        "Map pane · its own content and switch state. It is not built until the Map tab is first activated.",
    );
    let label = spawn_text(
        cx,
        root,
        "Location sharing: off",
        14.0,
        CupertinoColors::LABEL,
    );
    let switch = CupertinoSwitch::new(false).spawn(cx.commands, root, cx.cupertino_theme);
    cx.commands
        .entity(switch)
        .insert(TabSwitchStatus {
            label,
            on_text: "Location sharing: on",
            off_text: "Location sharing: off",
        })
        .observe(on_switch_changed);
    root
}

/// Builds the Settings pane, with its own notifications switch and label.
fn spawn_settings_content(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    let root = spawn_tab_root(cx, parent);
    spawn_text_weighted(cx, root, "Settings", 20.0, 600, CupertinoColors::LABEL);
    spawn_caption(
        cx,
        root,
        "Settings pane · another independent view; switching tabs hides it with Display::None without rebuilding it.",
    );
    let label = spawn_text(cx, root, "Notifications: off", 14.0, CupertinoColors::LABEL);
    let switch = CupertinoSwitch::new(false).spawn(cx.commands, root, cx.cupertino_theme);
    cx.commands
        .entity(switch)
        .insert(TabSwitchStatus {
            label,
            on_text: "Notifications: on",
            off_text: "Notifications: off",
        })
        .observe(on_switch_changed);
    root
}

/// Increments a pane's tap counter and rewrites its label with the new count.
fn on_tap(
    activated: On<CupertinoActivated>,
    mut counters: Query<&mut TabTapCounter>,
    mut texts: Query<&mut Text>,
) {
    let Ok(mut counter) = counters.get_mut(activated.entity) else {
        return;
    };
    counter.count = counter.count.saturating_add(1);
    if let Ok(mut text) = texts.get_mut(counter.label) {
        text.0 = format!("{} taps: {}", counter.name, counter.count);
    }
}

/// Updates a pane's status label to the on or off text for its switch value.
fn on_switch_changed(
    changed: On<CupertinoSwitchChanged>,
    statuses: Query<&TabSwitchStatus>,
    mut texts: Query<&mut Text>,
) {
    let Ok(status) = statuses.get(changed.entity) else {
        return;
    };
    if let Ok(mut text) = texts.get_mut(status.label) {
        text.0 = if changed.value {
            status.on_text
        } else {
            status.off_text
        }
        .to_owned();
    }
}

/// Records a `CupertinoTabChanged` event in the status panel headline and log.
fn on_tab_changed(
    event: On<CupertinoTabChanged>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let name = TAB_NAMES.get(event.index).copied().unwrap_or("Tab");
    for (mut status, mut text) in &mut statuses {
        status.headline = format!("Current tab: {name} ({}) · lazy_tabs: true", event.index);
        status.record(format!(
            "CupertinoTabChanged → {name} (index {})",
            event.index
        ));
        text.0 = status.render();
    }
}

/// Rewrites the built-tabs label with the active index and how many panes exist.
fn update_built_tabs_status_system(
    statuses: Query<(&BuiltTabsStatus, &mut Text)>,
    markers: Query<&CupertinoTabContentMarker>,
    pending: Query<&CupertinoTabScaffoldPendingTabs>,
    scaffolds: Query<&CupertinoTabScaffoldState>,
) {
    for (tracker, mut text) in statuses {
        let built = markers
            .iter()
            .filter(|marker| marker.scaffold == tracker.scaffold)
            .count();
        let total = pending
            .get(tracker.scaffold)
            .map_or(tracker.total, |pending| pending.tabs.len());
        let active = scaffolds
            .get(tracker.scaffold)
            .map_or(0, |state| state.current_index);
        let rendered =
            format!("Active tab index: {active} · lazy tab views built: {built} / {total}");
        if text.0 != rendered {
            text.0 = rendered;
        }
    }
}
