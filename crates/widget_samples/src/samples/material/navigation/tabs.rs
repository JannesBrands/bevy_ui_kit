//! Tabs and tab bar view samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::navigation::destinations::Md3TabSpec;
use bevy_ui_material::components::navigation::{
    Md3TabAlignment, Md3TabBarView, Md3Tabs, Md3TabsState, Md3TabsVariant,
};
use bevy_ui_material::core::events::Activate;

use super::helpers;
use crate::runtime::SampleContext;

const SCROLLABLE_TABS: [&str; 8] = [
    "Overview",
    "Tokens",
    "Widgets",
    "Type",
    "Color",
    "Elevation",
    "Motion",
    "Layout",
];

/// MD3-N09: primary and secondary fixed and scrollable tabs, icon and
/// icon-plus-label tabs, selection events, and programmatic selection.
pub(super) fn spawn_tabs(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Tabs",
        "Primary and secondary fixed and scrollable tab strips, icon and icon-plus-label tabs, live selection events, and programmatic selection controls.",
    );
    let status = helpers::status(
        cx,
        page,
        "Select a tab or use the Next tab button to move the active indicator.",
    );

    let section = helpers::section(cx, page, "Tab strips");
    let column = helpers::column(cx, section);
    let theme = cx.md3_theme;
    let mut primary = Entity::PLACEHOLDER;
    let variants = [
        (
            "Primary – fixed",
            Md3Tabs::new(["Overview", "Tokens", "Widgets"])
                .variant(Md3TabsVariant::Primary)
                .selected_index(1),
        ),
        (
            "Primary – scrollable",
            Md3Tabs::new(SCROLLABLE_TABS)
                .variant(Md3TabsVariant::Primary)
                .scrollable(true)
                .tab_alignment(Md3TabAlignment::Start)
                .selected_index(1),
        ),
        (
            "Primary – icons",
            Md3Tabs::from_specs([
                Md3TabSpec::icon(Md3IconId::Home),
                Md3TabSpec::icon(Md3IconId::Star),
                Md3TabSpec::icon(Md3IconId::Settings),
            ])
            .variant(Md3TabsVariant::Primary)
            .selected_index(0),
        ),
        (
            "Primary – icon and label",
            Md3Tabs::from_specs([
                Md3TabSpec::icon_label(Md3IconId::Home, "Overview"),
                Md3TabSpec::icon_label(Md3IconId::Star, "Tokens"),
                Md3TabSpec::icon_label(Md3IconId::Settings, "Widgets"),
            ])
            .variant(Md3TabsVariant::Primary)
            .selected_index(1),
        ),
        (
            "Secondary – fixed",
            Md3Tabs::new(["Overview", "Tokens", "Widgets"])
                .variant(Md3TabsVariant::Secondary)
                .selected_index(2),
        ),
    ];
    for (index, (label, builder)) in variants.into_iter().enumerate() {
        helpers::caption(cx, column, label);
        let mut tabs = Entity::PLACEHOLDER;
        cx.commands.entity(column).with_children(|spawner| {
            tabs = builder.spawn(spawner, theme);
        });
        if index == 0 {
            primary = tabs;
        }
        helpers::observe_selection(cx, tabs, status, label);
    }

    let controls = helpers::row(cx, section);
    let next = helpers::action_button(cx, controls, "Next tab");
    cx.commands.entity(next).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3TabsState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(primary) else {
                return;
            };
            let count = state.count.unwrap_or(3).max(1);
            let next = (state.selected_index + 1) % count;
            state.select(next);
            helpers::update_status(
                &mut texts,
                status,
                format!("Primary tabs selected index {next}"),
            );
        },
    );
    let last = helpers::action_button(cx, controls, "Select last tab");
    cx.commands.entity(last).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3TabsState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(primary) else {
                return;
            };
            let count = state.count.unwrap_or(3).max(1);
            let last = count - 1;
            state.select(last);
            helpers::update_status(
                &mut texts,
                status,
                format!("Primary tabs selected index {last}"),
            );
        },
    );
}

/// MD3-N10: a tab strip linked to a swipeable TabBarView with three pages,
/// selection events, and previous/next controls driving both strip and pager.
pub(super) fn spawn_tab_bar_view(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3TabBarView",
        "A tab strip linked to a swipeable page view with three pages: tab clicks and button controls animate the pager, while swiping pages updates the selection.",
    );
    let status = helpers::status(
        cx,
        page,
        "Select a tab, swipe the pages, or use Previous/Next page.",
    );

    let section = helpers::section(cx, page, "Linked tabs and pager");
    let stage = helpers::stage_full(cx, section, 260.0);
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();

    let mut tabs = Entity::PLACEHOLDER;
    cx.commands.entity(stage).with_children(|spawner| {
        tabs = Md3Tabs::new(["Overview", "Details", "Activity"])
            .selected_index(0)
            .spawn(spawner, theme);
    });
    let host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(stage),
        ))
        .id();
    let page_specs = [
        (
            "Overview",
            "Swipe left or select another tab to page to the next screen.",
            scheme.surface_container_low,
        ),
        (
            "Details",
            "The pager stays synced with the linked tab strip selection.",
            scheme.surface_container,
        ),
        (
            "Activity",
            "Programmatic selection fades and slides the indicator.",
            scheme.surface_container_high,
        ),
    ];
    let pages: Vec<Entity> = page_specs
        .into_iter()
        .map(|(title, body, color)| {
            cx.commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::all(Val::Px(16.0)),
                        ..default()
                    },
                    BackgroundColor(color),
                    ChildOf(host),
                ))
                .with_children(|content| {
                    helpers::spawn_text(content, theme, title, 18.0, scheme.on_surface);
                    helpers::spawn_text(content, theme, body, 13.0, scheme.on_surface_variant);
                })
                .id()
        })
        .collect();
    cx.commands.entity(host).with_children(|spawner| {
        let _ = Md3TabBarView::new(pages)
            .link_tabs(tabs)
            .spawn(spawner, theme);
    });
    helpers::observe_selection(cx, tabs, status, "TabBarView");

    let controls = helpers::row(cx, section);
    let previous = helpers::action_button(cx, controls, "Previous page");
    cx.commands.entity(previous).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3TabsState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(tabs) else {
                return;
            };
            let count = state.count.unwrap_or(3).max(1);
            let previous = (state.selected_index + count - 1) % count;
            state.select(previous);
            helpers::update_status(&mut texts, status, format!("Page selected: {previous}"));
        },
    );
    let next = helpers::action_button(cx, controls, "Next page");
    cx.commands.entity(next).observe(
        move |_: On<Activate>,
              mut states: Query<&mut Md3TabsState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(tabs) else {
                return;
            };
            let count = state.count.unwrap_or(3).max(1);
            let next = (state.selected_index + 1) % count;
            state.select(next);
            helpers::update_status(&mut texts, status, format!("Page selected: {next}"));
        },
    );
}
