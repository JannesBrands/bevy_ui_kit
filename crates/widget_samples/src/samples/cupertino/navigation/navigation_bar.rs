//! `CUP-N01`: CupertinoNavigationBar (`cupertino-cupertinonavigationbar`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBackRequested, CupertinoButton, CupertinoButtonSize,
    CupertinoColors, CupertinoIcon, CupertinoNavBarLeadingKind, CupertinoNavBarSearchToggled,
    CupertinoNavigationBar, CupertinoSearchTextField, CupertinoSwitchChanged, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, ensure_icon_font, on_off, spawn_caption, spawn_card, spawn_icon_button,
    spawn_row, spawn_scroll_body, spawn_stage, spawn_status_panel, spawn_text_weighted,
    spawn_toggle,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeadingMode {
    Back,
    Cancel,
    None,
    Custom,
}

impl LeadingMode {
    const fn label(self) -> &'static str {
        match self {
            Self::Back => "Back",
            Self::Cancel => "Cancel",
            Self::None => "None",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Component)]
struct NavBarConfig {
    leading: LeadingMode,
    trailing: bool,
    search: bool,
    bar: Option<Entity>,
    bar_height: f32,
}

#[derive(Component)]
struct NavBarLeadingChoice(LeadingMode);

#[derive(Component)]
struct NavBarTrailingSwitch;

#[derive(Component)]
struct NavBarSearchSwitch;

#[derive(Component)]
struct NavBarActionLabel(&'static str);

pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoNavigationBar",
        "A live 44 dp translucent top bar: switch the leading affordance, toggle trailing actions and the searchable section, and watch the height and search morph update.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_back_requested);
    let _ = cx.commands.add_observer(on_search_toggled);
    let body = spawn_scroll_body(cx, page);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Configure the bar",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "The bar emits CupertinoBackRequested for the implied Back or Cancel affordance and CupertinoNavBarSearchToggled when the searchable section opens or closes.",
    );

    let leading_row = spawn_row(cx, controls, 8.0);
    for mode in [
        LeadingMode::Back,
        LeadingMode::Cancel,
        LeadingMode::None,
        LeadingMode::Custom,
    ] {
        let button = CupertinoButton::tinted(mode.label())
            .size(CupertinoButtonSize::Small)
            .spawn(cx.commands, leading_row, cx.cupertino_theme);
        cx.commands
            .entity(button)
            .insert(NavBarLeadingChoice(mode))
            .observe(on_leading_choice);
    }

    let switch_row = spawn_row(cx, controls, 18.0);
    let trailing_switch = spawn_toggle(cx, switch_row, "Trailing slot", true);
    cx.commands
        .entity(trailing_switch)
        .insert(NavBarTrailingSwitch)
        .observe(on_config_switch);
    let search_switch = spawn_toggle(cx, switch_row, "Search section", false);
    cx.commands
        .entity(search_switch)
        .insert(NavBarSearchSwitch)
        .observe(on_config_switch);

    let preview_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        preview_card,
        "Live preview",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_stage(cx, preview_card, 200.0);
    let (bar, height) = spawn_bar(
        cx.commands,
        cx.cupertino_theme,
        stage,
        LeadingMode::Back,
        true,
        false,
    );
    let config = NavBarConfig {
        leading: LeadingMode::Back,
        trailing: true,
        search: false,
        bar: Some(bar),
        bar_height: height,
    };
    let status = SampleStatus::new(format_status(&config));
    cx.commands.entity(stage).insert(config);
    spawn_status_panel(cx, controls, status);
    spawn_caption(
        cx,
        preview_card,
        "The implied back button draws a 30 pt chevron with a previous-page label; the custom leading slot swaps to an interactive icon button. Search expands the bar with a 36 dp field and Cancel button.",
    );
}

fn format_status(config: &NavBarConfig) -> String {
    format!(
        "Leading: {} · Trailing: {} · Search: {} · Bar height: {:.0} dp",
        config.leading.label(),
        on_off(config.trailing),
        on_off(config.search),
        config.bar_height
    )
}

fn spawn_bar(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    host: Entity,
    leading: LeadingMode,
    trailing: bool,
    search: bool,
) -> (Entity, f32) {
    let mut bar = CupertinoNavigationBar::new("Settings").previous_page_title("Home");
    match leading {
        LeadingMode::Back => {
            bar = bar
                .leading_kind(CupertinoNavBarLeadingKind::Back)
                .back_button(true);
        }
        LeadingMode::Cancel => {
            bar = bar.leading_kind(CupertinoNavBarLeadingKind::Cancel);
        }
        LeadingMode::None => {
            bar = bar.leading_kind(CupertinoNavBarLeadingKind::None);
        }
        LeadingMode::Custom => {
            let bell = spawn_icon_button(
                commands,
                host,
                theme,
                CupertinoIcon::Bell,
                "Custom leading icon",
            );
            commands
                .entity(bell)
                .insert(NavBarActionLabel("Custom leading icon"))
                .observe(on_trailing_action);
            bar = bar.leading(bell);
        }
    }
    if trailing {
        let share = spawn_icon_button(commands, host, theme, CupertinoIcon::Share, "Share");
        commands
            .entity(share)
            .insert(NavBarActionLabel("Share"))
            .observe(on_trailing_action);
        let more = spawn_icon_button(commands, host, theme, CupertinoIcon::More, "More");
        commands
            .entity(more)
            .insert(NavBarActionLabel("More"))
            .observe(on_trailing_action);
        bar = bar.trailing(share).trailing(more);
    }
    if search {
        bar = bar.search_field(CupertinoSearchTextField::new().placeholder("Search settings"));
    }
    let height = bar.height_dp();
    let entity = bar.spawn(commands, host, theme);
    (entity, height)
}

fn rebuild_bar(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    host: Entity,
    config: &mut NavBarConfig,
    statuses: &mut Query<(&mut SampleStatus, &mut Text)>,
) {
    if let Some(old) = config.bar.take() {
        commands.entity(old).despawn();
    }
    let (bar, height) = spawn_bar(
        commands,
        theme,
        host,
        config.leading,
        config.trailing,
        config.search,
    );
    config.bar = Some(bar);
    config.bar_height = height;
    for (mut status, mut text) in statuses.iter_mut() {
        status.headline = format_status(config);
        text.0 = status.render();
    }
}

fn on_leading_choice(
    activated: On<CupertinoActivated>,
    choices: Query<&NavBarLeadingChoice>,
    mut configs: Query<(Entity, &mut NavBarConfig)>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let Ok(choice) = choices.get(activated.entity) else {
        return;
    };
    for (host, mut config) in &mut configs {
        config.leading = choice.0;
        rebuild_bar(&mut commands, &theme, host, &mut config, &mut statuses);
    }
}

fn on_config_switch(
    changed: On<CupertinoSwitchChanged>,
    trailing: Query<&NavBarTrailingSwitch>,
    search: Query<&NavBarSearchSwitch>,
    mut configs: Query<(Entity, &mut NavBarConfig)>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
) {
    let is_trailing = trailing.get(changed.entity).is_ok();
    let is_search = search.get(changed.entity).is_ok();
    if !is_trailing && !is_search {
        return;
    }
    for (host, mut config) in &mut configs {
        if is_trailing {
            config.trailing = changed.value;
        }
        if is_search {
            config.search = changed.value;
        }
        rebuild_bar(&mut commands, &theme, host, &mut config, &mut statuses);
    }
}

fn on_trailing_action(
    activated: On<CupertinoActivated>,
    labels: Query<&NavBarActionLabel>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let Ok(label) = labels.get(activated.entity) else {
        return;
    };
    for (mut status, mut text) in &mut statuses {
        status.record(format!("{} activated", label.0));
        text.0 = status.render();
    }
}

fn on_back_requested(
    event: On<CupertinoBackRequested>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let kind = match event.kind {
        CupertinoNavBarLeadingKind::Back => "Back",
        CupertinoNavBarLeadingKind::Cancel => "Cancel",
        CupertinoNavBarLeadingKind::None => "None",
        _ => "Other",
    };
    for (mut status, mut text) in &mut statuses {
        status.record(format!("CupertinoBackRequested · {kind}"));
        text.0 = status.render();
    }
}

fn on_search_toggled(
    event: On<CupertinoNavBarSearchToggled>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    for (mut status, mut text) in &mut statuses {
        status.record(format!(
            "Search {}",
            if event.active {
                "activated"
            } else {
                "cancelled"
            }
        ));
        text.0 = status.render();
    }
}
