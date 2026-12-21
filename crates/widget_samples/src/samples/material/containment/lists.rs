//! List container and list item samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::containment::{
    Md3List, Md3ListItem, Md3ListItemKind, Md3ListItemLines, Md3ListItemStyle, Md3ListState,
};
use bevy_ui_material::core::events::Md3SelectionChanged;

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-X08: baseline divider rows, expressive segmented rows, and a dense
/// virtualized list, all with live selection events.
pub(super) fn spawn_list(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3List",
        "Generated baseline and expressive segmented lists plus a dense virtualized list, with live single-selection events.",
    );
    let status = helpers::status(cx, page, "Click an item in any list to move its selection.");

    let section = helpers::section(cx, page, "Generated lists");
    let row = helpers::row(cx, section);
    let theme = cx.md3_theme;
    for (index, (label, builder)) in [
        (
            "Baseline one-line with dividers",
            Md3List::new()
                .lines(Md3ListItemLines::OneLine)
                .items(4)
                .selected_index(1)
                .divide_tiles(true)
                .viewport_height(190.0),
        ),
        (
            "Expressive segmented two-line",
            Md3List::new()
                .style(Md3ListItemStyle::Expressive)
                .kind(Md3ListItemKind::Segmented)
                .lines(Md3ListItemLines::TwoLine)
                .items(4)
                .gap(8.0)
                .selected_index(0)
                .viewport_height(190.0),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = helpers::cell(cx, row, 47.0);
        helpers::caption(cx, cell, label);
        let mut list = Entity::PLACEHOLDER;
        cx.commands.entity(cell).with_children(|spawner| {
            list = builder.spawn(spawner, theme);
        });
        cx.commands.entity(list).observe(
            move |event: On<Md3SelectionChanged>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("List {}: selected item #{}", index + 1, event.index),
                );
            },
        );
    }

    let virtualized = helpers::section(cx, page, "Virtualized dense list");
    helpers::caption(
        cx,
        virtualized,
        "1,000 logical one-line items; only the visible window is materialized. Scroll to browse.",
    );
    let mut dense_list = Entity::PLACEHOLDER;
    cx.commands.entity(virtualized).with_children(|spawner| {
        dense_list = Md3List::new()
            .lines(Md3ListItemLines::OneLine)
            .virtualized(1000, 48.0, 3)
            .dense(true)
            .selected_index(5)
            .viewport_height(150.0)
            .spawn(spawner, theme);
    });
    cx.commands.entity(dense_list).observe(
        move |event: On<Md3SelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Virtualized list: selected item #{}", event.index),
            );
        },
    );
}

/// MD3-X09: standalone list items with line tiers, leading/trailing icon and
/// text slots, a custom leading entity, expressive segmented style, dense,
/// selected, and disabled states.
pub(super) fn spawn_list_item(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ListItem",
        "List items across one-, two-, and three-line tiers with icon, text, and custom entity slots, expressive segmented, dense, selected, and disabled states.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click an item to move the list selection; disabled items stay inert.",
    );

    let section = helpers::section(cx, page, "Items");
    helpers::caption(
        cx,
        section,
        "Leading and trailing slots accept icons, text, or a pre-spawned entity.",
    );
    let list = helpers::column(cx, section);
    cx.commands
        .entity(list)
        .insert(Md3ListState::with_selected(0));
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let dot = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(24.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(24.0),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.primary),
            Pickable::IGNORE,
        ))
        .id();
    let items: Vec<Md3ListItem<()>> = vec![
        Md3ListItem::<()>::new()
            .headline("One-line item")
            .leading_icon(Md3IconId::Home)
            .trailing_icon(Md3IconId::ChevronRight)
            .selected(true)
            .index(0),
        Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::TwoLine)
            .headline("Two-line item")
            .supporting_text("Supporting text")
            .leading_icon(Md3IconId::Star)
            .trailing("05:30")
            .index(1),
        Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::ThreeLine)
            .headline("Three-line item")
            .supporting_text("Supporting text on the third line\nMore supporting detail")
            .leading_icon(Md3IconId::Favorite)
            .index(2),
        Md3ListItem::<()>::new()
            .style(Md3ListItemStyle::Expressive)
            .kind(Md3ListItemKind::Segmented)
            .lines(Md3ListItemLines::TwoLine)
            .headline("Expressive segmented item")
            .supporting_text("Rounded expressive list item")
            .leading_entity(dot)
            .index(3),
        Md3ListItem::<()>::new()
            .dense(true)
            .headline("Dense item")
            .supporting_text("Compact height tier")
            .leading_icon(Md3IconId::Info)
            .index(4),
        Md3ListItem::<()>::new()
            .headline("Disabled item")
            .supporting_text("Unavailable state")
            .leading_icon(Md3IconId::Delete)
            .disabled(true)
            .index(5),
    ];
    cx.commands.entity(list).with_children(|spawner| {
        for item in items {
            let _ = item.spawn(spawner, theme);
        }
    });
    cx.commands.entity(list).observe(
        move |event: On<Md3SelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Selected item index {}", event.index),
            );
        },
    );
}
