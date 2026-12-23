//! `CUP-X05`: `CupertinoListTile` (`cupertino-cupertinolisttile`).

use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBgColor, CupertinoColors, CupertinoIcon, CupertinoListSection,
    CupertinoListTile, CupertinoListTileActivated, CupertinoListTileTapCompleted,
    CupertinoListTileText, CupertinoListTileTextRole, CupertinoThemeData,
};
use bevy_ui_foundation::{IntoUiElement, UiText};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_dark_log_panel, spawn_row,
    spawn_scroll_body, spawn_text_weighted,
};

/// Tracks activation and completion counts for the list tile log panel.
#[derive(Component, Default)]
struct TileLog {
    activations: u32,
    completed: u32,
    last: String,
}

/// Marks a tile whose pressed state waits for the host to signal tap completion.
#[derive(Component)]
struct PendingTapCompletion;

/// Marks the button that completes every pending tile tap.
#[derive(Component)]
struct CompleteTapsButton;

/// Builds the `CUP-X05` page with tappable and plain list tile rows in two
/// sections.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoListTile",
        "Compare edge-to-edge and notched list tiles with leading icons, subtitles, trailing icons and chevrons, custom trailing entities, disabled rows, and held tap completion.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_tile_activated);
    let _ = cx.commands.add_observer(on_tile_tap_completed);

    let body = spawn_scroll_body(cx, page);
    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Interactive tile rows",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Only tiles with on_tap(true) become focusable Buttons. Activation emits CupertinoListTileActivated and keeps the activated background painted until the host triggers CupertinoListTileTapCompleted; non-tappable tiles stay plain rows.",
    );
    let buttons = spawn_row(cx, controls, 8.0);
    let complete = small_button(cx, buttons, "Complete pending taps");
    cx.commands
        .entity(complete)
        .insert(CompleteTapsButton)
        .observe(on_complete_taps);
    let log = spawn_dark_log_panel(cx, controls, format_log(&TileLog::default()));
    cx.commands.entity(log).insert(TileLog::default());

    let badge = spawn_badge(cx);
    let _base = CupertinoListSection::new()
        .header("Base · edge-to-edge")
        .footer("Rows use 44 dp (48 dp with subtitle) minimum height, 28 dp leading boxes, and 44 dp divider inset with leading content.")
        .row(
            CupertinoListTile::new("Wi-Fi")
                .leading(CupertinoIcon::Wifi.glyph())
                .additional_info("On")
                .trailing_chevron(true)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::new("Bluetooth")
                .leading(CupertinoIcon::Bluetooth.glyph())
                .additional_info("Off")
                .trailing_icon(CupertinoIcon::Checkmark),
        )
        .row(
            CupertinoListTile::new("Notifications")
                .leading(CupertinoIcon::Bell.glyph())
                .subtitle("Alerts, sounds, and badges")
                .trailing_chevron(true)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::new("Updates")
                .leading(CupertinoIcon::Refresh.glyph())
                .additional_info("3 new")
                .trailing_entity(badge)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::new("Airplane Mode")
                .leading(CupertinoIcon::Moon.glyph())
                .subtitle("Unavailable in this demo")
                .enabled(false),
        )
        .spawn(cx.commands, body, cx.cupertino_theme);

    let _notched = CupertinoListSection::inset_grouped()
        .header("Inset grouped · notched tiles")
        .footer("Notched tiles use 30 dp leading boxes, 54 dp minimum height (50 dp without leading), and 12 dp leading-to-title gap.")
        .row(
            CupertinoListTile::notched("General")
                .leading(CupertinoIcon::Settings.glyph())
                .subtitle("Software Update, Storage")
                .trailing_chevron(true)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::notched("Privacy & Security")
                .leading(CupertinoIcon::Lock.glyph())
                .subtitle("Location, Tracking")
                .trailing_chevron(true)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::notched("Focus")
                .leading(CupertinoIcon::Moon.glyph())
                .additional_info("Off")
                .trailing_chevron(true)
                .on_tap(true),
        )
        .row(
            CupertinoListTile::notched("Screen Time")
                .leading(CupertinoIcon::Calendar.glyph())
                .additional_info("2h 15m"),
        )
        .row(
            CupertinoListTile::notched("Restrictions")
                .leading(CupertinoIcon::Lock.glyph())
                .subtitle("Managed by profile")
                .enabled(false),
        )
        .spawn(cx.commands, body, cx.cupertino_theme);
}

/// Spawns the small blue count badge used as custom trailing content for one tile.
fn spawn_badge(cx: &mut SampleContext<'_, '_, '_>) -> Entity {
    let theme = cx.cupertino_theme;
    let badge = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(24.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(24.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SYSTEM_BLUE),
            BackgroundColor(theme.resolved_color(&CupertinoColors::SYSTEM_BLUE)),
        ))
        .id();
    let _ = UiText::new("3")
        .size(theme.scaled_font_size(12.0))
        .color(Color::WHITE)
        .spawn_into(cx.commands, Some(badge));
    badge
}

/// Formats the tile activation and completion counters as log panel text.
fn format_log(log: &TileLog) -> String {
    let last = if log.last.is_empty() {
        "none yet"
    } else {
        log.last.as_str()
    };
    format!(
        "Activations: {} · Completed: {} · last: {last}",
        log.activations, log.completed
    )
}

/// Searches a tile subtree for its title text so log lines can name the tile.
fn find_tile_title(
    root: Entity,
    children: &Query<&Children>,
    texts: &Query<(&CupertinoListTileText, &Text), Without<TileLog>>,
) -> Option<String> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Ok((marker, text)) = texts.get(entity)
            && marker.role == CupertinoListTileTextRole::Title
        {
            return Some(text.0.clone());
        }
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter());
        }
    }
    None
}

/// Logs a tile activation and marks the tile as awaiting tap completion.
fn on_tile_activated(
    event: On<CupertinoListTileActivated>,
    children: Query<&Children>,
    texts: Query<(&CupertinoListTileText, &Text), Without<TileLog>>,
    mut logs: Query<(&mut TileLog, &mut Text)>,
    mut commands: Commands,
) {
    let title =
        find_tile_title(event.entity, &children, &texts).unwrap_or_else(|| "List tile".to_owned());
    for (mut log, mut text) in &mut logs {
        log.activations = log.activations.saturating_add(1);
        log.last = format!("{title} activated (pressed until completion)");
        text.0 = format_log(&log);
    }
    commands.entity(event.entity).insert(PendingTapCompletion);
}

/// Records a completed tile tap in the log panel counters.
fn on_tile_tap_completed(
    event: On<CupertinoListTileTapCompleted>,
    children: Query<&Children>,
    texts: Query<(&CupertinoListTileText, &Text), Without<TileLog>>,
    mut logs: Query<(&mut TileLog, &mut Text)>,
) {
    let title =
        find_tile_title(event.entity, &children, &texts).unwrap_or_else(|| "List tile".to_owned());
    for (mut log, mut text) in &mut logs {
        log.completed = log.completed.saturating_add(1);
        log.last = format!("{title} tap completed");
        text.0 = format_log(&log);
    }
}

/// Completes every pending tile tap by emitting `CupertinoListTileTapCompleted`
/// for each one.
fn on_complete_taps(
    event: On<CupertinoActivated>,
    buttons: Query<&CompleteTapsButton>,
    pending: Query<Entity, With<PendingTapCompletion>>,
    mut commands: Commands,
) {
    if buttons.get(event.entity).is_err() {
        return;
    }
    for entity in &pending {
        commands.trigger(CupertinoListTileTapCompleted { entity });
        commands.entity(entity).remove::<PendingTapCompletion>();
    }
}
