//! `CUP-X06`: `CupertinoListSection` (`cupertino-cupertinolistsection`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoBrightness, CupertinoColors, CupertinoIcon, CupertinoListSection, CupertinoListTile,
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, spawn_caption, spawn_card, spawn_column, spawn_node, spawn_row,
    spawn_scroll_body, spawn_text, spawn_text_weighted,
};

/// Stores which section features the demo toggles currently show or hide.
#[derive(Component, Clone, Copy)]
struct SectionDemoState {
    leading_icons: bool,
    labels: bool,
    wide_inset: bool,
}

impl Default for SectionDemoState {
    fn default() -> Self {
        Self {
            leading_icons: true,
            labels: true,
            wide_inset: false,
        }
    }
}

/// Identifies which section feature a toggle switch controls.
#[derive(Component, Clone, Copy)]
enum SectionToggle {
    LeadingIcons,
    Labels,
    WideInset,
}

/// Marks the switch that flips the global appearance between light and dark.
#[derive(Component)]
struct DarkAppearanceSwitch;

/// Marks the container rebuilt with fresh sections whenever a toggle changes.
#[derive(Component)]
struct SectionHolder;

/// Builds the `CUP-X06` page with toggleable base and inset-grouped list
/// sections.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoListSection",
        "Compare base and inset-grouped list sections, then toggle leading icons, header and footer labels, divider insets, and appearance.",
    );
    ensure_icon_font(cx);
    let body = spawn_scroll_body(cx, page);
    let controls = spawn_card(cx, body);
    cx.commands
        .entity(controls)
        .insert(SectionDemoState::default());
    spawn_text_weighted(
        cx,
        controls,
        "Section controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Base sections are edge-to-edge with 22 dp top margin, full-width borders above and below, and 44 dp divider inset with leading content. Inset-grouped sections add 20 dp horizontal margins, a 10 dp corner radius, and hard-edge clipping.",
    );
    let switches = spawn_row(cx, controls, 18.0);
    let theme = cx.cupertino_theme;
    for (label, value, toggle) in [
        ("Leading icons", true, SectionToggle::LeadingIcons),
        ("Header & footer labels", true, SectionToggle::Labels),
        (
            "Wider divider inset (+14 dp)",
            false,
            SectionToggle::WideInset,
        ),
    ] {
        let item = spawn_column(cx, switches, 4.0);
        spawn_text(cx, item, label, 12.0, CupertinoColors::SECONDARY_LABEL);
        let switch = CupertinoSwitch::new(value).spawn(cx.commands, item, theme);
        cx.commands
            .entity(switch)
            .insert(toggle)
            .observe(on_section_toggle_changed);
    }
    let dark_item = spawn_column(cx, switches, 4.0);
    spawn_text(
        cx,
        dark_item,
        "Dark appearance",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let dark_switch = CupertinoSwitch::new(matches!(
        theme.resolved_brightness(),
        CupertinoBrightness::Dark
    ))
    .spawn(cx.commands, dark_item, theme);
    cx.commands
        .entity(dark_switch)
        .insert(DarkAppearanceSwitch)
        .observe(on_dark_switch_changed);

    let holder = spawn_node(
        cx,
        body,
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(12.0),
            ..default()
        },
    );
    cx.commands.entity(holder).insert(SectionHolder);
    spawn_demo_sections(cx.commands, holder, theme, SectionDemoState::default());
}

/// Spawns the current base and inset-grouped demo sections under the holder node.
fn spawn_demo_sections(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    state: SectionDemoState,
) {
    let mut base = CupertinoListSection::new().has_leading(state.leading_icons);
    if state.labels {
        base = base.header("Base section · edge-to-edge").footer(
            "Full-width top and bottom hairlines; row dividers inset from the leading edge.",
        );
    }
    if state.wide_inset {
        base = base.divider_margin(34.0);
    }
    let mut wifi = CupertinoListTile::new("Wi-Fi")
        .additional_info("On")
        .trailing_chevron(true)
        .on_tap(true);
    if state.leading_icons {
        wifi = wifi.leading(CupertinoIcon::Wifi.glyph());
    }
    let mut bluetooth = CupertinoListTile::new("Bluetooth").additional_info("Off");
    if state.leading_icons {
        bluetooth = bluetooth.leading(CupertinoIcon::Bluetooth.glyph());
    }
    let mut notifications = CupertinoListTile::new("Notifications")
        .subtitle("Alerts, sounds, and badges")
        .trailing_chevron(true)
        .on_tap(true);
    if state.leading_icons {
        notifications = notifications.leading(CupertinoIcon::Bell.glyph());
    }
    let mut focus = CupertinoListTile::new("Focus")
        .subtitle("Do Not Disturb")
        .additional_info("Off");
    if state.leading_icons {
        focus = focus.leading(CupertinoIcon::Moon.glyph());
    }
    let _base = base
        .row(wifi)
        .row(bluetooth)
        .row(notifications)
        .row(focus)
        .spawn(commands, parent, theme);

    let mut inset = CupertinoListSection::inset_grouped().has_leading(state.leading_icons);
    if state.labels {
        inset = inset
            .header("Inset grouped · rounded section")
            .footer("20 dp horizontal margins, 10 dp radius, clipped rows, and hairline dividers.");
    }
    if state.wide_inset {
        inset = inset.divider_margin(28.0);
    }
    let mut general = CupertinoListTile::notched("General")
        .subtitle("Software Update, Storage")
        .trailing_chevron(true)
        .on_tap(true);
    if state.leading_icons {
        general = general.leading(CupertinoIcon::Settings.glyph());
    }
    let mut privacy = CupertinoListTile::notched("Privacy & Security")
        .subtitle("Location, Tracking")
        .trailing_chevron(true)
        .on_tap(true);
    if state.leading_icons {
        privacy = privacy.leading(CupertinoIcon::Lock.glyph());
    }
    let mut icloud = CupertinoListTile::notched("iCloud").additional_info("50 GB available");
    if state.leading_icons {
        icloud = icloud.leading(CupertinoIcon::Folder.glyph());
    }
    let mut screen_time = CupertinoListTile::notched("Screen Time").additional_info("2h 15m");
    if state.leading_icons {
        screen_time = screen_time.leading(CupertinoIcon::Calendar.glyph());
    }
    let _inset = inset
        .row(general)
        .row(privacy)
        .row(icloud)
        .row(screen_time)
        .spawn(commands, parent, theme);
}

/// Updates the demo state from a toggle switch and rebuilds the demo sections.
fn on_section_toggle_changed(
    changed: On<CupertinoSwitchChanged>,
    toggles: Query<&SectionToggle>,
    mut states: Query<&mut SectionDemoState>,
    holders: Query<Entity, With<SectionHolder>>,
    theme: Res<CupertinoThemeData>,
    mut commands: Commands,
) {
    let Ok(toggle) = toggles.get(changed.entity) else {
        return;
    };
    let mut snapshot = None;
    for mut state in &mut states {
        match toggle {
            SectionToggle::LeadingIcons => state.leading_icons = changed.value,
            SectionToggle::Labels => state.labels = changed.value,
            SectionToggle::WideInset => state.wide_inset = changed.value,
        }
        snapshot = Some(*state);
    }
    let Some(state) = snapshot else {
        return;
    };
    for holder in &holders {
        commands.entity(holder).despawn_children();
        spawn_demo_sections(&mut commands, holder, &theme, state);
    }
}

/// Flips the global theme brightness from the dark appearance switch.
fn on_dark_switch_changed(
    changed: On<CupertinoSwitchChanged>,
    switches: Query<&DarkAppearanceSwitch>,
    mut theme: ResMut<CupertinoThemeData>,
) {
    if switches.get(changed.entity).is_err() {
        return;
    }
    theme.brightness = Some(if changed.value {
        CupertinoBrightness::Dark
    } else {
        CupertinoBrightness::Light
    });
}
