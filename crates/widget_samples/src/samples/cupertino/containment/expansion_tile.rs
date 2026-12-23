//! `CUP-X09`: `CupertinoExpansionTile` (`cupertino-cupertinoexpansiontile`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoExpansionChanged, CupertinoExpansionTile,
    CupertinoExpansionTileState, CupertinoExpansionTileTransitionMode, CupertinoListSection,
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_dark_log_panel, spawn_row,
    spawn_scroll_body, spawn_text, spawn_text_weighted,
};

/// Carries the display title of an expansion tile so the event log can name it.
#[derive(Component)]
struct ExpansionTitle(String);

/// Tracks the expansion event count and latest event for the log panel text.
#[derive(Component, Default)]
struct ExpansionLog {
    count: u32,
    last: String,
}

/// Marks the control button that expands every tile on the page.
#[derive(Component)]
struct ExpandAllButton;

/// Marks the control button that collapses every tile on the page.
#[derive(Component)]
struct CollapseAllButton;

/// Marks the switch that toggles reduced motion for the expansion transitions.
#[derive(Component)]
struct ReducedMotionSwitch;

/// Builds the `CUP-X09` page with fade and clip expansion tiles and
/// expand and collapse controls.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoExpansionTile",
        "Expand and collapse fade and clip transition tiles, compare collapsed and initially expanded states, and observe the expansion event log.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_expansion_changed);
    let body = spawn_scroll_body(cx, page);
    let theme = cx.cupertino_theme;

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Expansion controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Each header is a tappable Cupertino list-tile row with a rotating quarter-turn chevron. Fade mode extends the full body and fades its opacity; Clip mode reveals height while the body stays opaque. The step system snaps transitions under Reduced Motion.",
    );
    let buttons = spawn_row(cx, controls, 8.0);
    let expand_all = small_button(cx, buttons, "Expand all");
    cx.commands
        .entity(expand_all)
        .insert(ExpandAllButton)
        .observe(on_expand_all);
    let collapse_all = small_button(cx, buttons, "Collapse all");
    cx.commands
        .entity(collapse_all)
        .insert(CollapseAllButton)
        .observe(on_collapse_all);
    spawn_text(
        cx,
        buttons,
        "Reduced motion",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let reduced = CupertinoSwitch::new(theme.reduced_motion).spawn(cx.commands, buttons, theme);
    cx.commands
        .entity(reduced)
        .insert(ReducedMotionSwitch)
        .observe(on_reduced_motion_changed);

    let log = spawn_dark_log_panel(
        cx,
        controls,
        "Expansion events: 0 · last: none yet (CupertinoExpansionChanged)",
    );
    cx.commands.entity(log).insert(ExpansionLog::default());

    let _tiles = CupertinoListSection::inset_grouped()
        .header("Expansion tiles")
        .footer("Tap any header to toggle it independently. Expand all / Collapse all drive the same state transitions.")
        .spawn_with_content(cx.commands, body, theme, |commands, group, theme| {
            let fade = CupertinoExpansionTile::new("Fade transition")
                .children([
                    "Fade mode extends the body fully and fades its opacity while height eases.",
                    "Default duration is 250 ms.",
                ])
                .initially_expanded(false)
                .duration_ms(250)
                .spawn(commands, group, theme);
            commands
                .entity(fade)
                .insert(ExpansionTitle("Fade transition".to_owned()));

            let expanded = CupertinoExpansionTile::new("Initially expanded")
                .children([
                    "This tile starts expanded.",
                    "Its chevron begins rotated a quarter turn.",
                ])
                .initially_expanded(true)
                .duration_ms(250)
                .spawn(commands, group, theme);
            commands
                .entity(expanded)
                .insert(ExpansionTitle("Initially expanded".to_owned()));

            let clip = CupertinoExpansionTile::new("Clip transition · 400 ms")
                .children([
                    "Clip mode reveals height under the header while the body stays opaque.",
                    "A custom 400 ms duration slows the height transition.",
                    "Compare the chevron rotation with the fade tile.",
                ])
                .initially_expanded(false)
                .duration_ms(400)
                .transition_mode(CupertinoExpansionTileTransitionMode::Clip)
                .spawn(commands, group, theme);
            commands
                .entity(clip)
                .insert(ExpansionTitle("Clip transition".to_owned()));
        });
}

/// Updates the expansion log when a tile fires `CupertinoExpansionChanged`.
fn on_expansion_changed(
    event: On<CupertinoExpansionChanged>,
    titles: Query<&ExpansionTitle>,
    mut logs: Query<(&mut ExpansionLog, &mut Text)>,
) {
    let title = titles
        .get(event.entity)
        .map_or("Expansion tile", |title| title.0.as_str());
    for (mut log, mut text) in &mut logs {
        log.count = log.count.saturating_add(1);
        log.last = format!(
            "{title} {}",
            if event.expanded {
                "expanded"
            } else {
                "collapsed"
            }
        );
        text.0 = format!(
            "Expansion events: {} · last: {} (CupertinoExpansionChanged)",
            log.count, log.last
        );
    }
}

/// Expands every collapsed tile and emits `CupertinoExpansionChanged` for each one.
fn on_expand_all(
    event: On<CupertinoActivated>,
    buttons: Query<&ExpandAllButton>,
    mut tiles: Query<(Entity, &mut CupertinoExpansionTileState)>,
    mut commands: Commands,
) {
    if buttons.get(event.entity).is_err() {
        return;
    }
    for (entity, mut state) in &mut tiles {
        if !state.expanded {
            state.expand();
            commands.trigger(CupertinoExpansionChanged {
                entity,
                expanded: true,
            });
        }
    }
}

/// Collapses every expanded tile and emits `CupertinoExpansionChanged` for each one.
fn on_collapse_all(
    event: On<CupertinoActivated>,
    buttons: Query<&CollapseAllButton>,
    mut tiles: Query<(Entity, &mut CupertinoExpansionTileState)>,
    mut commands: Commands,
) {
    if buttons.get(event.entity).is_err() {
        return;
    }
    for (entity, mut state) in &mut tiles {
        if state.expanded {
            state.collapse();
            commands.trigger(CupertinoExpansionChanged {
                entity,
                expanded: false,
            });
        }
    }
}

/// Applies the reduced motion switch value to the shared Cupertino theme.
fn on_reduced_motion_changed(
    changed: On<CupertinoSwitchChanged>,
    switches: Query<&ReducedMotionSwitch>,
    mut theme: ResMut<CupertinoThemeData>,
) {
    if switches.get(changed.entity).is_err() {
        return;
    }
    theme.reduced_motion = changed.value;
}
