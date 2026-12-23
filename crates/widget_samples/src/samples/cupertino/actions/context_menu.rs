//! `CUP-A02`: `CupertinoContextMenu` (`cupertino-cupertinocontextmenu`).

use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight, TextFont};
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBgColor, CupertinoColors, CupertinoContextMenu,
    CupertinoContextMenuAction, CupertinoContextMenuTrigger, CupertinoIcon, CupertinoTextColor,
    CupertinoWidgetContent,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text,
    spawn_text_weighted,
};

/// Holds the selection count for the action log text in this sample.
#[derive(Component)]
struct ContextMenuLog {
    count: u32,
}

/// Builds the `CUP-A02` page with previewed context menus and an action
/// selection log.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoContextMenu",
        "Open a previewed context menu, choose an action, and dismiss with the scrim, swipe, or Escape.",
    );
    ensure_icon_font(cx);
    let _ = cx.commands.add_observer(on_context_action);

    let menus = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        menus,
        "Open a context menu on a card",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        menus,
        "The left card long-presses or right-clicks (trigger: Both) and builds a rich preview_builder; the right card opens on secondary click with preview_content text. Actions show default, destructive, disabled, and trailing-icon styling.",
    );
    let row = spawn_row(cx, menus, 18.0);

    let left_panel = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(260.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(6.0),
            ..default()
        },
    );
    let theme = cx.cupertino_theme;
    let indigo = theme.resolved_color(&CupertinoColors::SYSTEM_INDIGO);
    let white = theme.resolved_color(&CupertinoColors::WHITE);
    let title_size = theme.scaled_font_size(17.0);
    let subtitle_size = theme.scaled_font_size(13.0);
    let menu = CupertinoContextMenu::new([
        CupertinoContextMenuAction::new("Open boarding pass")
            .default_action()
            .trailing_icon(CupertinoIcon::ChevronForward),
        CupertinoContextMenuAction::new("Share").trailing_icon(CupertinoIcon::Share),
        CupertinoContextMenuAction::new("Delete")
            .destructive()
            .trailing_icon(CupertinoIcon::Delete),
        CupertinoContextMenuAction::new("Archived (disabled)").disabled(true),
    ])
    .trigger(CupertinoContextMenuTrigger::Both)
    .enable_haptic_feedback(true)
    .preview_builder(move |commands, parent, _progress| {
        let root = commands
            .spawn((
                Node {
                    width: Val::Px(220.0),
                    max_width: Val::Percent(100.0),
                    height: Val::Px(132.0),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    padding: UiRect::all(Val::Px(14.0)),
                    border_radius: BorderRadius::all(Val::Px(16.0)),
                    ..default()
                },
                BackgroundColor(indigo),
                ChildOf(parent),
            ))
            .id();
        commands.spawn((
            Text::new("Boarding Pass"),
            TextFont {
                font_size: FontSize::Px(title_size),
                weight: FontWeight(600),
                ..default()
            },
            TextColor(white),
            CupertinoTextColor(CupertinoColors::WHITE),
            Node::default(),
            ChildOf(root),
        ));
        commands.spawn((
            Text::new("SFO → JFK · Gate 12"),
            TextFont {
                font_size: FontSize::Px(subtitle_size),
                ..default()
            },
            TextColor(white),
            CupertinoTextColor(CupertinoColors::WHITE),
            Node::default(),
            ChildOf(root),
        ));
        root
    })
    .spawn(cx.commands, left_panel, cx.cupertino_theme);
    cx.commands
        .entity(menu)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(248.0);
            node.height = Val::Px(146.0);
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
        });
    spawn_caption(cx, left_panel, "preview_builder · trigger Both");

    let right_panel = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(260.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(6.0),
            ..default()
        },
    );
    let secondary_menu = CupertinoContextMenu::new([
        CupertinoContextMenuAction::new("Copy link").trailing_icon(CupertinoIcon::Copy),
        CupertinoContextMenuAction::new("Rename").trailing_icon(CupertinoIcon::Edit),
        CupertinoContextMenuAction::new("Remove").destructive(),
    ])
    .trigger(CupertinoContextMenuTrigger::SecondaryClick)
    .preview_content(CupertinoWidgetContent::text("Report.pdf"))
    .spawn(cx.commands, right_panel, cx.cupertino_theme);
    let grey = theme.resolved_color(&CupertinoColors::SYSTEM_GREY5);
    cx.commands
        .entity(secondary_menu)
        .insert((
            CupertinoBgColor(CupertinoColors::SYSTEM_GREY5),
            BackgroundColor(grey),
        ))
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(248.0);
            node.height = Val::Px(146.0);
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
            node.border_radius = BorderRadius::all(Val::Px(14.0));
        });
    spawn_caption(cx, right_panel, "preview_content · secondary click");

    spawn_caption(
        cx,
        menus,
        "The sheet stays open after an action (Flutter parity); dismiss it with a scrim tap, downward swipe, or Escape. The left menu opts into a Heavy haptic request on open and animates the preview from 1.0 toward 1.15 before the sheet scales in.",
    );

    let log_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        log_card,
        "Action selection log",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let log = spawn_text(
        cx,
        log_card,
        "Actions selected: 0 · last: none yet",
        13.0,
        CupertinoColors::LABEL,
    );
    cx.commands.entity(log).insert(ContextMenuLog { count: 0 });
    spawn_caption(
        cx,
        log_card,
        "Each activated CupertinoContextMenuAction emits CupertinoActivated on its action row; disabled actions emit nothing.",
    );
}

/// Updates the action log when a `CupertinoContextMenuAction` fires
/// `CupertinoActivated`.
fn on_context_action(
    event: On<CupertinoActivated>,
    actions: Query<&CupertinoContextMenuAction>,
    mut logs: Query<(&mut ContextMenuLog, &mut Text)>,
) {
    let Ok(action) = actions.get(event.entity) else {
        return;
    };
    let style = if action.is_default_action {
        "default"
    } else if action.is_destructive_action {
        "destructive"
    } else {
        "standard"
    };
    for (mut log, mut text) in logs.iter_mut() {
        log.count = log.count.saturating_add(1);
        text.0 = format!(
            "Actions selected: {} · last: {} ({style})",
            log.count, action.label
        );
    }
}
