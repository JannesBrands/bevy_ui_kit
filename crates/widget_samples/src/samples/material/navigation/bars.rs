//! App bar and toolbar samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::actions::{Md3Fab, Md3IconButton};
use bevy_ui_material::components::navigation::{
    APP_BAR_SMALL_TOTAL_HEIGHT_DP, Md3AppBar, Md3AppBarState, Md3AppBarVariant, Md3Toolbar,
    Md3ToolbarOrientation, Md3ToolbarStyle, Md3ToolbarVariant,
};
use bevy_ui_material::core::events::Activate;

use super::helpers;
use crate::runtime::SampleContext;

/// Spawns a labelled icon button under `parent` and wires its activation to the status text.
fn icon_action(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    icon: Md3IconId,
    label: &'static str,
    status: Entity,
) -> Entity {
    let button = Md3IconButton::new(icon).label(label).tooltip(label).spawn(
        cx.commands,
        parent,
        cx.md3_theme,
    );
    helpers::observe_activate(cx, button, status, label);
    button
}

/// MD3-N01: small, medium/large flexible, center-aligned, and search app
/// bars with leading/trailing action slots and a live scrolled-state toggle.
pub(super) fn spawn_app_bar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3AppBar",
        "Small, medium and large flexible, center-aligned, and search app bars with leading and trailing action slots and a live scrolled-under toggle.",
    );
    let status = helpers::status(
        cx,
        page,
        "Activate an app bar action or toggle the medium bar's scrolled state.",
    );

    let section = helpers::section(cx, page, "App bar variants");
    let column = helpers::column(cx, section);
    let theme = cx.md3_theme;
    let mut medium_bar = Entity::PLACEHOLDER;
    let configs = [
        ("Small", Md3AppBarVariant::Small, true, true, false),
        (
            "Medium flexible",
            Md3AppBarVariant::MediumFlexible,
            false,
            true,
            false,
        ),
        (
            "Large flexible",
            Md3AppBarVariant::LargeFlexible,
            false,
            true,
            false,
        ),
        (
            "Center-aligned",
            Md3AppBarVariant::CenterAligned,
            true,
            true,
            false,
        ),
        ("Search", Md3AppBarVariant::SearchAppBar, false, false, true),
    ];
    for (label, variant, leading, trailing, search) in configs {
        helpers::caption(cx, column, label);
        let mut builder = Md3AppBar::new("Workspace").variant(variant);
        // The subtitle column (50 dp) does not fit the 56 dp stock
        // single-row height; the gallery's 80 dp total does.
        if matches!(
            variant,
            Md3AppBarVariant::Small | Md3AppBarVariant::CenterAligned
        ) {
            builder = builder.toolbar_height_dp(APP_BAR_SMALL_TOTAL_HEIGHT_DP);
        }
        if leading {
            let menu = icon_action(cx, column, Md3IconId::Menu, "Menu", status);
            builder = builder.leading(menu);
        }
        if trailing {
            let more = icon_action(cx, column, Md3IconId::MoreVert, "More actions", status);
            builder = builder.trailing(more);
        }
        if search {
            let search_icon = icon_action(cx, column, Md3IconId::Search, "Search", status);
            builder = builder
                .subtitle("Fields, orders, machines")
                .search_hint("Search workspace")
                .search_leading(search_icon);
        } else {
            builder = builder.subtitle("Material navigation");
        }
        let mut bar = Entity::PLACEHOLDER;
        cx.commands.entity(column).with_children(|spawner| {
            bar = builder.spawn(spawner, theme);
        });
        if variant == Md3AppBarVariant::MediumFlexible {
            medium_bar = bar;
        }
    }

    let controls = helpers::section(cx, page, "Scrolled state");
    let row = helpers::row(cx, controls);
    let toggle = helpers::action_button(cx, row, "Toggle medium bar scrolled");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              states: Query<&Md3AppBarState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(state) = states.get(medium_bar) else {
                return;
            };
            let scrolled = !state.scrolled;
            commands
                .entity(medium_bar)
                .insert(Md3AppBarState::new(state.variant).with_scrolled(scrolled));
            helpers::update_status(
                &mut texts,
                status,
                format!("Medium app bar scrolled under: {scrolled}"),
            );
        },
    );
}

/// Spawns one icon button per icon/label pair and returns their entities in order.
fn toolbar_items(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    status: Entity,
    icons: &[(Md3IconId, &'static str)],
) -> Vec<Entity> {
    icons
        .iter()
        .map(|(icon, label)| {
            let item = Md3IconButton::new(icon.clone())
                .label(*label)
                .tooltip(*label)
                .spawn(cx.commands, parent, cx.md3_theme);
            helpers::observe_activate(cx, item, status, label);
            item
        })
        .collect()
}

/// Builds a toolbar from the given options and spawns it as a child of `parent`.
fn spawn_toolbar_with(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    variant: Md3ToolbarVariant,
    style: Md3ToolbarStyle,
    orientation: Md3ToolbarOrientation,
    items: Vec<Entity>,
    fab: Option<Entity>,
) {
    let theme = cx.md3_theme;
    let mut builder = Md3Toolbar::new()
        .variant(variant)
        .style(style)
        .orientation(orientation);
    for item in items {
        builder = builder.item(item);
    }
    if let Some(fab) = fab {
        builder = builder.fab(fab);
    }
    cx.commands.entity(parent).with_children(|spawner| {
        let _ = builder.spawn(spawner, theme);
    });
}

/// MD3-N02: docked and floating expressive toolbars in standard and vibrant
/// styles, horizontal and vertical orientations, and a docked FAB slot.
pub(super) fn spawn_toolbar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Toolbar",
        "Docked and floating expressive toolbars in standard and vibrant colour treatments, horizontal and vertical orientations, and with a docked FAB.",
    );
    let status = helpers::status(
        cx,
        page,
        "Activate a toolbar action or FAB to see its event here.",
    );

    let docked = helpers::section(cx, page, "Docked toolbars");
    let column = helpers::column(cx, docked);
    for (label, style) in [
        ("Docked standard", Md3ToolbarStyle::Standard),
        ("Docked vibrant", Md3ToolbarStyle::Vibrant),
    ] {
        helpers::caption(cx, column, label);
        let items = toolbar_items(
            cx,
            column,
            status,
            &[
                (Md3IconId::Menu, "Menu"),
                (Md3IconId::Search, "Search"),
                (Md3IconId::Edit, "Edit"),
                (Md3IconId::Share, "Share"),
            ],
        );
        spawn_toolbar_with(
            cx,
            column,
            Md3ToolbarVariant::Docked,
            style,
            Md3ToolbarOrientation::Horizontal,
            items,
            None,
        );
    }

    helpers::caption(cx, column, "Docked vibrant with FAB");
    let items = toolbar_items(
        cx,
        column,
        status,
        &[
            (Md3IconId::Menu, "Menu"),
            (Md3IconId::Search, "Search"),
            (Md3IconId::Share, "Share"),
        ],
    );
    let fab = Md3Fab::new(Md3IconId::Edit)
        .label("Compose")
        .tooltip("Compose")
        .spawn(cx.commands, column, cx.md3_theme);
    helpers::observe_activate(cx, fab, status, "Compose FAB");
    spawn_toolbar_with(
        cx,
        column,
        Md3ToolbarVariant::Docked,
        Md3ToolbarStyle::Vibrant,
        Md3ToolbarOrientation::Horizontal,
        items,
        Some(fab),
    );

    let floating = helpers::section(cx, page, "Floating toolbars");
    let row = helpers::row(cx, floating);
    for (label, style, orientation) in [
        (
            "Floating horizontal standard",
            Md3ToolbarStyle::Standard,
            Md3ToolbarOrientation::Horizontal,
        ),
        (
            "Floating vertical vibrant",
            Md3ToolbarStyle::Vibrant,
            Md3ToolbarOrientation::Vertical,
        ),
    ] {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Percent(46.0),
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(8.0),
                    ..default()
                },
                ChildOf(row),
            ))
            .id();
        helpers::caption(cx, cell, label);
        let icons: &[(Md3IconId, &'static str)] = if orientation.is_vertical() {
            &[
                (Md3IconId::Menu, "Menu"),
                (Md3IconId::Edit, "Edit"),
                (Md3IconId::Share, "Share"),
            ]
        } else {
            &[
                (Md3IconId::Menu, "Menu"),
                (Md3IconId::Search, "Search"),
                (Md3IconId::Edit, "Edit"),
                (Md3IconId::Share, "Share"),
            ]
        };
        let items = toolbar_items(cx, cell, status, icons);
        if orientation.is_vertical() {
            for item in &items {
                cx.commands
                    .entity(*item)
                    .entry::<Node>()
                    .and_modify(|mut node| node.height = Val::Px(56.0));
            }
        }
        spawn_toolbar_with(
            cx,
            cell,
            Md3ToolbarVariant::Floating,
            style,
            orientation,
            items,
            None,
        );
    }
}
