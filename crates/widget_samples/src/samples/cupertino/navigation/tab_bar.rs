//! `CUP-N09`: CupertinoTabBar (`cupertino-cupertinotabbar`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoIcon, CupertinoSwitchChanged, CupertinoTabBar, CupertinoTabChanged,
    CupertinoTabItem, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, ensure_icon_font, on_off, spawn_caption, spawn_card, spawn_row,
    spawn_scroll_body, spawn_stage, spawn_status_panel, spawn_text_weighted, spawn_toggle,
};

const TAB_NAMES: [&str; 5] = ["Home", "Map", "Alerts", "Calendar", "Settings"];

/// Holds the preview tab bar's selection, switch settings, change count, and entity.
#[derive(Component)]
struct TabBarConfig {
    current_index: usize,
    disabled: bool,
    purple: bool,
    icon_only: bool,
    changes: u32,
    bar: Option<Entity>,
}

/// Which tab bar setting a configuration switch controls.
#[derive(Clone, Copy)]
enum TabBarToggleKind {
    Disabled,
    Purple,
    IconOnly,
}

/// Marks a switch with the `TabBarToggleKind` setting it changes.
#[derive(Component)]
struct TabBarToggle(TabBarToggleKind);

/// Builds the standalone tab bar demo with configuration switches and a live preview.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoTabBar",
        "A standalone 50 dp translucent tab bar with five items: click tabs or use arrow keys, Home/End, and Enter/Space while focused to switch selection and watch the tint, hairline, and event log update.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_tab_changed);

    let body = spawn_scroll_body(cx, page);
    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Tab bar configuration",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Selection runs on Bevy's TabList/Tab widgets with manual activation: pointer clicks, Enter, and Space select; arrow keys, Home, and End move focus. A disabled bar ignores input, and the purple tint overrides the theme primary colour.",
    );
    let switches = spawn_row(cx, controls, 18.0);
    for (label, value, kind) in [
        ("Disabled", false, TabBarToggleKind::Disabled),
        ("Purple tint", false, TabBarToggleKind::Purple),
        ("Icon-only items", false, TabBarToggleKind::IconOnly),
    ] {
        let switch = spawn_toggle(cx, switches, label, value);
        cx.commands
            .entity(switch)
            .insert(TabBarToggle(kind))
            .observe(on_toggle_changed);
    }

    let preview_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        preview_card,
        "Live tab bar",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_stage(cx, preview_card, 120.0);
    cx.commands
        .entity(stage)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.justify_content = JustifyContent::FlexEnd;
        });
    let bar = spawn_bar(
        cx.commands,
        cx.cupertino_theme,
        stage,
        0,
        false,
        false,
        false,
    );
    let config = TabBarConfig {
        current_index: 0,
        disabled: false,
        purple: false,
        icon_only: false,
        changes: 0,
        bar: Some(bar),
    };
    let status = SampleStatus::new(format_headline(&config));
    cx.commands.entity(stage).insert(config);
    spawn_status_panel(cx, controls, status);
    spawn_caption(
        cx,
        preview_card,
        "The bar paints the theme's translucent bar_background_color, a 0.5 dp top hairline (CupertinoTabBarHairline), and stamps a 10 dp backdrop-filter spec for a host backdrop pass; stock bevy_ui uses the translucent fill.",
    );
}

/// Formats the status headline from the active tab, change count, and switch states.
fn format_headline(config: &TabBarConfig) -> String {
    let index = config.current_index.min(TAB_NAMES.len() - 1);
    format!(
        "Active tab: {} ({index}) · items: {} · changes: {} · disabled: {} · purple tint: {} · icon-only: {}",
        TAB_NAMES[index],
        TAB_NAMES.len(),
        config.changes,
        on_off(config.disabled),
        on_off(config.purple),
        on_off(config.icon_only)
    )
}

/// Spawns the five-item tab bar for the given selection and switch settings.
fn spawn_bar(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    host: Entity,
    current_index: usize,
    disabled: bool,
    purple: bool,
    icon_only: bool,
) -> Entity {
    let items: Vec<CupertinoTabItem> = if icon_only {
        // Audit 28-15: icon-only tabs carry screen-reader labels
        // matching the labelled mode's names without painting text.
        vec![
            CupertinoTabItem::icon_only(CupertinoIcon::Home)
                .active_icon(CupertinoIcon::HouseFill)
                .semantic_label("Home"),
            CupertinoTabItem::icon_only(CupertinoIcon::Map)
                .active_icon(CupertinoIcon::MapFill)
                .semantic_label("Map"),
            CupertinoTabItem::icon_only(CupertinoIcon::Bell)
                .active_icon(CupertinoIcon::BellFill)
                .semantic_label("Alerts"),
            CupertinoTabItem::icon_only(CupertinoIcon::Calendar).semantic_label("Calendar"),
            CupertinoTabItem::icon_only(CupertinoIcon::Settings)
                .active_icon(CupertinoIcon::SettingsFill)
                .semantic_label("Settings"),
        ]
    } else {
        vec![
            CupertinoTabItem::new(CupertinoIcon::Home, "Home")
                .active_icon(CupertinoIcon::HouseFill),
            CupertinoTabItem::new(CupertinoIcon::Map, "Map").active_icon(CupertinoIcon::MapFill),
            CupertinoTabItem::new(CupertinoIcon::Bell, "Alerts")
                .active_icon(CupertinoIcon::BellFill),
            CupertinoTabItem::new(CupertinoIcon::Calendar, "Calendar"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings")
                .active_icon(CupertinoIcon::SettingsFill),
        ]
    };
    let mut bar = CupertinoTabBar::new(items).current_index(current_index);
    if disabled {
        bar = bar.disabled();
    }
    if purple {
        bar = bar
            .active_color(CupertinoColors::SYSTEM_PURPLE)
            .inactive_color(CupertinoColors::SYSTEM_GREY);
    }
    bar.spawn(commands, host, theme)
}

/// Formats the status message recorded when a configuration switch changes.
fn toggle_description(kind: TabBarToggleKind, value: bool) -> String {
    match kind {
        TabBarToggleKind::Disabled => format!("Disabled set to {}", on_off(value)),
        TabBarToggleKind::Purple => format!("Purple tint set to {}", on_off(value)),
        TabBarToggleKind::IconOnly => format!("Icon-only items set to {}", on_off(value)),
    }
}

/// Applies a switch change, rebuilds the tab bar, and records it in the status panel.
fn on_toggle_changed(
    changed: On<CupertinoSwitchChanged>,
    toggles: Query<&TabBarToggle>,
    mut configs: Query<(Entity, &mut TabBarConfig)>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(toggle) = toggles.get(changed.entity) else {
        return;
    };
    for (host, mut config) in &mut configs {
        match toggle.0 {
            TabBarToggleKind::Disabled => config.disabled = changed.value,
            TabBarToggleKind::Purple => config.purple = changed.value,
            TabBarToggleKind::IconOnly => config.icon_only = changed.value,
        }
        if let Some(old) = config.bar.take() {
            commands.entity(old).despawn();
        }
        let bar = spawn_bar(
            &mut commands,
            &theme,
            host,
            config.current_index,
            config.disabled,
            config.purple,
            config.icon_only,
        );
        config.bar = Some(bar);
        let headline = format_headline(&config);
        let message = toggle_description(toggle.0, changed.value);
        for (mut status, mut text) in &mut statuses {
            status.headline = headline.clone();
            status.record(format!("{message} · tab bar rebuilt"));
            text.0 = status.render();
        }
    }
}

/// Updates the stored selection and change count from a `CupertinoTabChanged` event.
fn on_tab_changed(
    event: On<CupertinoTabChanged>,
    mut configs: Query<&mut TabBarConfig>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    for mut config in &mut configs {
        config.current_index = event.index.min(TAB_NAMES.len() - 1);
        config.changes = config.changes.saturating_add(1);
        let headline = format_headline(&config);
        let index = config.current_index;
        for (mut status, mut text) in &mut statuses {
            status.headline = headline.clone();
            status.record(format!(
                "CupertinoTabChanged → index {index} ({})",
                TAB_NAMES[index]
            ));
            text.0 = status.render();
        }
    }
}
