//! `CUP-F02`: Colors & `DynamicColor` (`cupertino-colors-dynamiccolor`).

use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBgColor, CupertinoBrightness, CupertinoColors,
    CupertinoDynamicColor, CupertinoInterfaceLevelScope, CupertinoThemeData, CupertinoThemeScope,
    CupertinoUserInterfaceLevel,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_column, spawn_row, spawn_text,
    spawn_text_weighted,
};

/// Marks the status text showing the live resolved brightness and contrast.
#[derive(Component)]
struct ColorsStatus;

const PALETTE: [(&str, CupertinoDynamicColor); 12] = [
    ("systemBlue", CupertinoColors::SYSTEM_BLUE),
    ("systemGreen", CupertinoColors::SYSTEM_GREEN),
    ("systemRed", CupertinoColors::SYSTEM_RED),
    ("systemOrange", CupertinoColors::SYSTEM_ORANGE),
    ("systemYellow", CupertinoColors::SYSTEM_YELLOW),
    ("systemMint", CupertinoColors::SYSTEM_MINT),
    ("systemTeal", CupertinoColors::SYSTEM_TEAL),
    ("systemIndigo", CupertinoColors::SYSTEM_INDIGO),
    ("systemPurple", CupertinoColors::SYSTEM_PURPLE),
    ("systemPink", CupertinoColors::SYSTEM_PINK),
    ("systemBrown", CupertinoColors::SYSTEM_BROWN),
    ("systemGrey", CupertinoColors::SYSTEM_GREY),
];

/// Builds the `CUP-F02` page showing dynamic colours under live theme changes.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Colors & DynamicColor",
        "CupertinoColors and eight-quadrant CupertinoDynamicColor values resolve against the live theme.",
    );
    let theme = cx.cupertino_theme;
    let probe = probe_color();

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Live resolution controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let status = spawn_text(
        cx,
        controls,
        format_status(theme),
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(ColorsStatus);
    let buttons = spawn_row(cx, controls, 8.0);
    let brightness = small_button(cx, buttons, "Toggle Brightness");
    cx.commands.entity(brightness).observe(on_toggle_brightness);
    let contrast = small_button(cx, buttons, "Toggle High Contrast");
    cx.commands.entity(contrast).observe(on_toggle_contrast);
    let level = small_button(cx, buttons, "Toggle Interface Level");
    cx.commands.entity(level).observe(on_toggle_level);
    spawn_caption(
        cx,
        controls,
        "Every chip below is a CupertinoBgColor binding and re-resolves when the theme changes.",
    );

    let palette = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        palette,
        "CupertinoColors palette",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let grid = spawn_row(cx, palette, 8.0);
    for (name, color) in PALETTE {
        let item = spawn_column(cx, grid, 3.0);
        cx.commands
            .entity(item)
            .entry::<Node>()
            .and_modify(|mut node| node.width = Val::Px(132.0));
        cx.commands.spawn((
            Node {
                width: Val::Px(118.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(28.0),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            CupertinoBgColor(color),
            BackgroundColor(theme.resolved_color(&color)),
            ChildOf(item),
        ));
        spawn_text(cx, item, name, 12.0, CupertinoColors::LABEL);
    }
    let semantic = spawn_row(cx, palette, 14.0);
    for (name, color) in [
        ("label", CupertinoColors::LABEL),
        ("secondaryLabel", CupertinoColors::SECONDARY_LABEL),
        ("tertiaryLabel", CupertinoColors::TERTIARY_LABEL),
        ("link", CupertinoColors::LINK),
        ("destructiveRed", CupertinoColors::DESTRUCTIVE_RED),
    ] {
        spawn_text(cx, semantic, name, 13.0, color);
    }

    let quadrants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        quadrants,
        "One CupertinoDynamicColor across brightness and contrast quadrants",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let quadrant_row = spawn_row(cx, quadrants, 10.0);
    for (label, brightness, high_contrast) in [
        ("Light · Normal", CupertinoBrightness::Light, false),
        ("Light · High contrast", CupertinoBrightness::Light, true),
        ("Dark · Normal", CupertinoBrightness::Dark, false),
        ("Dark · High contrast", CupertinoBrightness::Dark, true),
    ] {
        let snapshot = CupertinoThemeData::default()
            .with_brightness(brightness)
            .with_high_contrast(high_contrast);
        // The caption belongs to the light card, not to the scoped chip
        // panel: inside the dark scope its SECONDARY_LABEL binding would
        // re-resolve to light text over the light card (white-on-white).
        let item = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(196.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.0),
                    ..default()
                },
                ChildOf(quadrant_row),
            ))
            .id();
        let panel = cx
            .commands
            .spawn((
                CupertinoThemeScope::new(snapshot.clone()),
                Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                ChildOf(item),
            ))
            .id();
        cx.commands.spawn((
            Node {
                width: Val::Px(184.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(30.0),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            CupertinoBgColor(probe),
            BackgroundColor(snapshot.resolved_color(&probe)),
            ChildOf(panel),
        ));
        spawn_caption(cx, item, label);
    }

    let levels = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        levels,
        "Interface level scopes (base vs elevated quadrants)",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let level_row = spawn_row(cx, levels, 12.0);
    for (label, level) in [
        ("Base scope", CupertinoUserInterfaceLevel::Base),
        (
            "Elevated scope (CupertinoInterfaceLevelScope::elevated())",
            CupertinoUserInterfaceLevel::Elevated,
        ),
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
                    row_gap: Val::Px(3.0),
                    ..default()
                },
                ChildOf(level_row),
            ))
            .id();
        cx.commands.spawn((
            Node {
                width: Val::Px(314.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(26.0),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            CupertinoBgColor(probe),
            BackgroundColor(snapshot.resolved_color(&probe)),
            ChildOf(panel),
        ));
        spawn_caption(cx, panel, label);
    }
}

/// Builds the eight-quadrant probe colour used across all resolution panels.
fn probe_color() -> CupertinoDynamicColor {
    let mut color = CupertinoDynamicColor::new(Color::srgb_u8(0x1D, 0x4E, 0xD8));
    color.dark_color = Color::srgb_u8(0x64, 0x9D, 0xFF);
    color.high_contrast_color = Color::srgb_u8(0x00, 0x35, 0xA8);
    color.dark_high_contrast_color = Color::srgb_u8(0xA8, 0xC7, 0xFF);
    color.elevated_color = Color::srgb_u8(0x3B, 0x63, 0xE0);
    color.dark_elevated_color = Color::srgb_u8(0x82, 0xB0, 0xFF);
    color.high_contrast_elevated_color = Color::srgb_u8(0x1B, 0x45, 0xC0);
    color.dark_high_contrast_elevated_color = Color::srgb_u8(0xC2, 0xDA, 0xFF);
    color
}

/// Returns the display name for an interface level, treating other values as base.
fn level_name(level: CupertinoUserInterfaceLevel) -> &'static str {
    match level {
        CupertinoUserInterfaceLevel::Elevated => "Elevated",
        _ => "Base",
    }
}

/// Formats the resolved brightness, contrast, level, and probe colour as hex.
fn format_status(theme: &CupertinoThemeData) -> String {
    let brightness = match theme.resolved_brightness() {
        CupertinoBrightness::Dark => "Dark",
        _ => "Light",
    };
    let resolved = theme.resolved_color(&probe_color()).to_srgba();
    let hex = format!(
        "#{:02X}{:02X}{:02X}",
        (resolved.red * 255.0).round() as u8,
        (resolved.green * 255.0).round() as u8,
        (resolved.blue * 255.0).round() as u8
    );
    format!(
        "Brightness: {brightness} · Contrast: {} · Interface level: {} · Custom probe resolves to {hex}",
        if theme.high_contrast {
            "High"
        } else {
            "Normal"
        },
        level_name(theme.interface_level)
    )
}

/// Rewrites the status text from the current theme settings.
fn refresh_status(theme: &CupertinoThemeData, status: &mut Query<&mut Text, With<ColorsStatus>>) {
    for mut text in status.iter_mut() {
        text.0 = format_status(theme);
    }
}

/// Flips the theme brightness and refreshes the status text.
fn on_toggle_brightness(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<ColorsStatus>>,
) {
    theme.brightness = Some(match theme.resolved_brightness() {
        CupertinoBrightness::Dark => CupertinoBrightness::Light,
        _ => CupertinoBrightness::Dark,
    });
    refresh_status(&theme, &mut status);
}

/// Flips the high-contrast setting and refreshes the status text.
fn on_toggle_contrast(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<ColorsStatus>>,
) {
    theme.high_contrast = !theme.high_contrast;
    refresh_status(&theme, &mut status);
}

/// Switches the theme between base and elevated level and refreshes the status.
fn on_toggle_level(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<ColorsStatus>>,
) {
    theme.interface_level =
        if matches!(theme.interface_level, CupertinoUserInterfaceLevel::Elevated) {
            CupertinoUserInterfaceLevel::Base
        } else {
            CupertinoUserInterfaceLevel::Elevated
        };
    refresh_status(&theme, &mut status);
}
