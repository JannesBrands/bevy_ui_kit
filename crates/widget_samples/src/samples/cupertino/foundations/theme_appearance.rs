//! `CUP-F01`: Theme & Appearance (`cupertino-theme-appearance`).

use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBgColor, CupertinoBrightness, CupertinoColors, CupertinoIcon,
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoTextDirection, CupertinoThemeData,
    CupertinoThemeScope,
};
use bevy_ui_foundation::date::Locale;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_icon, spawn_row, spawn_text,
    spawn_text_weighted,
};

/// Marks the status text so theme observers can find and refresh it.
#[derive(Component)]
struct AppearanceStatus;

/// Builds the sample page with live theme controls and a scoped panel.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Theme & Appearance",
        "CupertinoThemeData drives brightness, contrast, motion, direction, locale, and scoped snapshots.",
    );
    let theme = cx.cupertino_theme;
    ensure_icon_font(cx);

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Live theme controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let status = spawn_text(
        cx,
        controls,
        format_theme_status(theme),
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(AppearanceStatus);

    let buttons = spawn_row(cx, controls, 8.0);
    let brightness = small_button(cx, buttons, "Toggle Brightness");
    cx.commands.entity(brightness).observe(on_toggle_brightness);
    let motion = small_button(cx, buttons, "Toggle Reduced Motion");
    cx.commands.entity(motion).observe(on_toggle_reduced_motion);
    let direction = small_button(cx, buttons, "Toggle Direction");
    cx.commands.entity(direction).observe(on_toggle_direction);
    let locale = small_button(cx, buttons, "Cycle Locale");
    cx.commands.entity(locale).observe(on_cycle_locale);

    let contrast_row = spawn_row(cx, controls, 10.0);
    spawn_text(
        cx,
        contrast_row,
        "High contrast (CupertinoSwitch)",
        13.0,
        CupertinoColors::LABEL,
    );
    let contrast = CupertinoSwitch::new(theme.high_contrast).spawn(
        cx.commands,
        contrast_row,
        cx.cupertino_theme,
    );
    cx.commands
        .entity(contrast)
        .observe(on_high_contrast_switch);

    let direction_row = spawn_row(cx, controls, 10.0);
    spawn_text(
        cx,
        direction_row,
        "RTL mirrors directional glyphs:",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    spawn_icon(
        cx,
        direction_row,
        CupertinoIcon::Back,
        18.0,
        CupertinoColors::LABEL,
    );
    spawn_icon(
        cx,
        direction_row,
        CupertinoIcon::Forward,
        18.0,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        direction_row,
        "CupertinoIcon::Back / Forward follow the theme direction.",
    );

    let palette = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        palette,
        "Theme colour roles (bound to CupertinoBgColor)",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let swatches = spawn_row(cx, palette, 12.0);
    for (name, color) in [
        ("primary_color", theme.primary_color),
        ("scaffold_background", CupertinoColors::SYSTEM_BACKGROUND),
        (
            "grouped_background",
            CupertinoColors::SYSTEM_GROUPED_BACKGROUND,
        ),
        ("bar_background", theme.bar_background_color),
        ("label", CupertinoColors::LABEL),
        ("separator", CupertinoColors::SEPARATOR),
    ] {
        let item = super::common::spawn_column(cx, swatches, 3.0);
        cx.commands
            .entity(item)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.width = Val::Px(136.0);
            });
        cx.commands.spawn((
            Node {
                width: Val::Px(124.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(26.0),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            CupertinoBgColor(color),
            BackgroundColor(theme.resolved_color(&color)),
            ChildOf(item),
        ));
        spawn_caption(cx, item, name);
    }

    let scoped = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        scoped,
        "CupertinoThemeScope subtree",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_text(
        cx,
        scoped,
        "This sibling follows the global theme controls above.",
        13.0,
        CupertinoColors::LABEL,
    );

    let scoped_theme = CupertinoThemeData::default()
        .with_brightness(CupertinoBrightness::Dark)
        .with_high_contrast(true)
        .with_primary_color(CupertinoColors::SYSTEM_PURPLE);
    let scope_panel = cx
        .commands
        .spawn((
            CupertinoThemeScope::new(scoped_theme.clone()),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(10.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
            BackgroundColor(scoped_theme.resolved_color(&CupertinoColors::SYSTEM_BACKGROUND)),
            ChildOf(scoped),
        ))
        .id();
    spawn_text(
        cx,
        scope_panel,
        "Pinned dark + high contrast + purple primary",
        14.0,
        CupertinoColors::LABEL,
    );
    spawn_text(
        cx,
        scope_panel,
        "Bindings inside this panel resolve against the scope snapshot, ignoring the global controls.",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
}

/// Formats the status line summarizing the current `theme` settings.
fn format_theme_status(theme: &CupertinoThemeData) -> String {
    let brightness = match theme.resolved_brightness() {
        CupertinoBrightness::Dark => "Dark",
        _ => "Light",
    };
    let direction = if theme.direction.is_rtl() {
        "RTL"
    } else {
        "LTR"
    };
    format!(
        "Brightness: {brightness} · High contrast: {} · Reduced motion: {} · Direction: {direction} · Locale: {}",
        theme.high_contrast,
        theme.reduced_motion,
        theme.locale.as_str()
    )
}

/// Rewrites each `AppearanceStatus` text entity with the status for `theme`.
fn refresh_status(
    theme: &CupertinoThemeData,
    status: &mut Query<&mut Text, With<AppearanceStatus>>,
) {
    for mut text in status.iter_mut() {
        text.0 = format_theme_status(theme);
    }
}

/// Flips the resolved brightness in `CupertinoThemeData` and refreshes the status.
fn on_toggle_brightness(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<AppearanceStatus>>,
) {
    theme.brightness = Some(match theme.resolved_brightness() {
        CupertinoBrightness::Dark => CupertinoBrightness::Light,
        _ => CupertinoBrightness::Dark,
    });
    refresh_status(&theme, &mut status);
}

/// Flips `reduced_motion` in `CupertinoThemeData` and refreshes the status.
fn on_toggle_reduced_motion(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<AppearanceStatus>>,
) {
    theme.reduced_motion = !theme.reduced_motion;
    refresh_status(&theme, &mut status);
}

/// Moves `CupertinoThemeData::locale` to the next fixed tag, then refreshes.
fn on_cycle_locale(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<AppearanceStatus>>,
) {
    const TAGS: [&str; 4] = ["en-US", "fr-FR", "de-DE", "ja-JP"];
    let current = theme.locale.as_str().to_owned();
    let index = TAGS
        .iter()
        .position(|tag| tag.eq_ignore_ascii_case(&current))
        .map_or(0, |index| (index + 1) % TAGS.len());
    theme.locale = Locale::parse(TAGS[index]).unwrap_or_default();
    refresh_status(&theme, &mut status);
}

/// Flips `CupertinoThemeData::direction` between `Ltr` and `Rtl`, then refreshes.
fn on_toggle_direction(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<AppearanceStatus>>,
) {
    theme.direction = if theme.direction.is_rtl() {
        CupertinoTextDirection::Ltr
    } else {
        CupertinoTextDirection::Rtl
    };
    refresh_status(&theme, &mut status);
}

/// Copies the switch value into `CupertinoThemeData` and refreshes the status.
fn on_high_contrast_switch(
    changed: On<CupertinoSwitchChanged>,
    mut theme: ResMut<CupertinoThemeData>,
    mut status: Query<&mut Text, With<AppearanceStatus>>,
) {
    theme.high_contrast = changed.value;
    refresh_status(&theme, &mut status);
}
