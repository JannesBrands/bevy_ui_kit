//! `CUP-F05`: Interface Level (`cupertino-interface-level`).

use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBgColor, CupertinoBrightness, CupertinoColors,
    CupertinoDynamicColor, CupertinoInterfaceLevelScope, CupertinoSegmentedChanged,
    CupertinoSegmentedControl, CupertinoThemeData, CupertinoUserInterfaceLevel,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_row, spawn_text, spawn_text_weighted,
};

/// Marks the status text so observers can find and refresh it.
#[derive(Component)]
struct LevelStatus;

/// Builds the sample page with global controls and scoped panels.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Interface Level",
        "Global and scoped CupertinoUserInterfaceLevel values select base or elevated dynamic colors.",
    );
    let theme = cx.cupertino_theme;
    let probe = probe_color();

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Global CupertinoInterfaceLevel",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let status = spawn_text(
        cx,
        controls,
        level_status(theme),
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(LevelStatus);
    let row = spawn_row(cx, controls, 10.0);
    let selected = match theme.interface_level {
        CupertinoUserInterfaceLevel::Elevated => 1_u32,
        _ => 0_u32,
    };
    let segmented = CupertinoSegmentedControl::new(
        [(0_u32, "Base"), (1, "Elevated")],
        Some(selected),
    )
    .spawn(cx.commands, row, cx.cupertino_theme);
    cx.commands.entity(segmented).observe(on_level_mode_changed);
    let brightness = small_button(cx, row, "Toggle Brightness");
    cx.commands.entity(brightness).observe(on_toggle_brightness);
    spawn_caption(
        cx,
        controls,
        "The segmented control writes CupertinoThemeData::interface_level; the theme plugin syncs CupertinoInterfaceLevel in both directions.",
    );

    let scopes = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        scopes,
        "Scoped CupertinoInterfaceLevelScope panels",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let scope_row = spawn_row(cx, scopes, 12.0);
    for (label, level) in [
        ("Base scope", CupertinoUserInterfaceLevel::Base),
        ("Elevated scope", CupertinoUserInterfaceLevel::Elevated),
    ] {
        let snapshot = CupertinoThemeData::default()
            .with_brightness(CupertinoBrightness::Light)
            .with_interface_level(level);
        let panel = cx
            .commands
            .spawn((
                CupertinoInterfaceLevelScope::new(level),
                Node {
                    width: Val::Px(330.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
                BackgroundColor(snapshot.resolved_color(&CupertinoColors::SYSTEM_BACKGROUND)),
                ChildOf(scope_row),
            ))
            .id();
        spawn_text_weighted(cx, panel, label, 13.0, 600, CupertinoColors::LABEL);
        cx.commands.spawn((
            Node {
                width: Val::Px(300.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(26.0),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            CupertinoBgColor(probe),
            BackgroundColor(snapshot.resolved_color(&probe)),
            ChildOf(panel),
        ));
        spawn_caption(
            cx,
            panel,
            match level {
                CupertinoUserInterfaceLevel::Elevated => "Nearest scope is Elevated",
                _ => "Nearest scope is Base",
            },
        );
    }
    spawn_caption(
        cx,
        scopes,
        "Scoped panels keep their own level; the global controls only steer bindings without a nearer scope.",
    );

    let global = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        global,
        "Global level surface",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let global_surface = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(10.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
            BackgroundColor(theme.resolved_color(&CupertinoColors::SYSTEM_BACKGROUND)),
            ChildOf(global),
        ))
        .id();
    spawn_text(
        cx,
        global_surface,
        "This surface and its accent chip resolve against the global level.",
        13.0,
        CupertinoColors::LABEL,
    );
    cx.commands.spawn((
        Node {
            width: Val::Px(160.0),
            max_width: Val::Percent(100.0),
            height: Val::Px(26.0),
            border_radius: BorderRadius::all(Val::Px(7.0)),
            flex_shrink: 0.0,
            ..default()
        },
        CupertinoBgColor(probe),
        BackgroundColor(theme.resolved_color(&probe)),
        ChildOf(global_surface),
    ));
}

/// Builds the probe colour whose `Base` and `Elevated` variants differ clearly.
fn probe_color() -> CupertinoDynamicColor {
    let mut color = CupertinoDynamicColor::new(Color::srgb_u8(0x00, 0x7A, 0x86));
    color.dark_color = Color::srgb_u8(0x5C, 0xD4, 0xDE);
    color.high_contrast_color = Color::srgb_u8(0x00, 0x4F, 0x59);
    color.dark_high_contrast_color = Color::srgb_u8(0x9B, 0xEA, 0xF0);
    // Clearly lighter than the base quadrant (0x007A86) so Base vs
    // Elevated is distinguishable at a glance in the scoped panels.
    color.elevated_color = Color::srgb_u8(0x35, 0xB6, 0xC9);
    color.dark_elevated_color = Color::srgb_u8(0x7C, 0xE3, 0xEB);
    color.high_contrast_elevated_color = Color::srgb_u8(0x00, 0x63, 0x6E);
    color.dark_high_contrast_elevated_color = Color::srgb_u8(0xB8, 0xF2, 0xF6);
    color
}

/// Returns the display name for a `CupertinoUserInterfaceLevel` value.
fn level_name(level: CupertinoUserInterfaceLevel) -> &'static str {
    if matches!(level, CupertinoUserInterfaceLevel::Elevated) {
        "Elevated"
    } else {
        "Base"
    }
}

/// Formats the status line for the global level and resolved brightness.
fn level_status(theme: &CupertinoThemeData) -> String {
    let brightness = if matches!(theme.resolved_brightness(), CupertinoBrightness::Dark) {
        "Dark"
    } else {
        "Light"
    };
    format!(
        "Global interface level: {} · Brightness: {brightness} · Scoped panels keep their own level",
        level_name(theme.interface_level)
    )
}

/// Rewrites each `LevelStatus` text entity with the status for `theme`.
fn refresh_status(theme: &CupertinoThemeData, status: &mut Query<&mut Text, With<LevelStatus>>) {
    for mut text in status.iter_mut() {
        text.0 = level_status(theme);
    }
}

/// Writes the segmented selection into `CupertinoThemeData` and refreshes the status.
fn on_level_mode_changed(
    changed: On<CupertinoSegmentedChanged>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<LevelStatus>>,
) {
    theme.interface_level = if changed.value == 1 {
        CupertinoUserInterfaceLevel::Elevated
    } else {
        CupertinoUserInterfaceLevel::Base
    };
    refresh_status(&theme, &mut status);
}

/// Flips the resolved brightness in `CupertinoThemeData` and refreshes the status.
fn on_toggle_brightness(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<LevelStatus>>,
) {
    theme.brightness = Some(
        if matches!(theme.resolved_brightness(), CupertinoBrightness::Dark) {
            CupertinoBrightness::Light
        } else {
            CupertinoBrightness::Dark
        },
    );
    refresh_status(&theme, &mut status);
}
