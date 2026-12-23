//! `CUP-S07`: CupertinoMenuAnchor (`cupertino-cupertinomenuanchor`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoMenuAnchor, CupertinoMenuOwner, CupertinoMenuSelected,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status,
};

/// Links a menu anchor to its name, item labels, and the texts updated on selection.
#[derive(Component)]
struct MenuInfo {
    name: &'static str,
    labels: &'static [&'static str],
    readout: Entity,
    status: Entity,
}

/// Updates the readout and status texts when a menu item is selected.
fn on_menu_selected(
    changed: On<CupertinoMenuSelected>,
    owners: Query<&CupertinoMenuOwner>,
    infos: Query<&MenuInfo>,
    mut texts: Query<&mut Text>,
) {
    let Ok(owner) = owners.get(changed.entity) else {
        return;
    };
    let Ok(info) = infos.get(owner.0) else {
        return;
    };
    let label = info.labels.get(changed.index).copied().unwrap_or("item");
    update_status(
        &mut texts,
        info.readout,
        format!("{}: {label} (index {})", info.name, changed.index),
    );
    update_status(
        &mut texts,
        info.status,
        format!(
            "CupertinoMenuSelected: {} selected {label} (index {})",
            info.name, changed.index
        ),
    );
}

/// Creates the fixed-width column that holds one menu variant.
fn menu_cell(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            width: Val::Px(230.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(4.0),
            ..default()
        },
    )
}

/// Builds the sample page with anchored menu and width, tap, and disabled variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoMenuAnchor",
        "Anchored iOS popover menus with checkmarks, spring open/close, keyboard navigation, type-ahead, and live CupertinoMenuSelected events.",
    );
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Open a menu and choose an item; CupertinoMenuSelected reports the selection.",
    );
    let _ = cx.commands.add_observer(on_menu_selected);

    let main_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        main_card,
        "Anchored menu with initial selection",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let readout = spawn_text(
        cx,
        main_card,
        "Actions: Archive (index 0)",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let menu = CupertinoMenuAnchor::new("Menu Anchor")
        .items(["Archive", "Duplicate", "Flag"])
        .selected(0)
        .consume_outside_taps(false)
        .spawn(cx.commands, main_card, theme);
    cx.commands.entity(menu).insert(MenuInfo {
        name: "Actions",
        labels: &["Archive", "Duplicate", "Flag"],
        readout,
        status,
    });
    spawn_caption(
        cx,
        main_card,
        "Click the trigger or press Enter/Space to open. Arrows and Home/End move the active row, Enter/Space selects, typed letters jump by prefix, and Escape or a scrim click dismisses. Selecting requests a Selection haptic and moves the checkmark.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Width, outside-tap, and disabled variants",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 22.0);

    let cell = menu_cell(cx, row);
    spawn_caption(cx, cell, "Fixed panel width 200 dp");
    let readout = spawn_text(
        cx,
        cell,
        "Sort: Date (index 1)",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let sort_menu = CupertinoMenuAnchor::new("Sort By")
        .items(["Name", "Date", "Size", "Kind"])
        .selected(1)
        .width(200.0)
        .spawn(cx.commands, cell, theme);
    cx.commands.entity(sort_menu).insert(MenuInfo {
        name: "Sort",
        labels: &["Name", "Date", "Size", "Kind"],
        readout,
        status,
    });

    let cell = menu_cell(cx, row);
    spawn_caption(cx, cell, "Padding 16 dp · consumes outside taps");
    let readout = spawn_text(
        cx,
        cell,
        "Document: no selection yet",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let document_menu = CupertinoMenuAnchor::new("Document")
        .items(["Copy", "Share", "Delete"])
        .overlay_padding(16.0)
        .consume_outside_taps(true)
        .spawn(cx.commands, cell, theme);
    cx.commands.entity(document_menu).insert(MenuInfo {
        name: "Document",
        labels: &["Copy", "Share", "Delete"],
        readout,
        status,
    });

    let cell = menu_cell(cx, row);
    spawn_caption(cx, cell, "Disabled anchor");
    let _ = CupertinoMenuAnchor::new("Unavailable")
        .items(["Option A", "Option B"])
        .disabled()
        .width(180.0)
        .spawn(cx.commands, cell, theme);
    spawn_caption(cx, cell, "Dimmed trigger, no tab stop, and no panel opens.");

    spawn_caption(
        cx,
        variants,
        "Open/close runs 337 ms forward and 409 ms reverse springs; the panel width follows the adaptive phone/tablet and large-text table unless width(dp) overrides it. consume_outside_taps(true) swallows the dismissing outside tap instead of forwarding it.",
    );
}
