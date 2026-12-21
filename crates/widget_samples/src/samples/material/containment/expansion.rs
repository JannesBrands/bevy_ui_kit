//! Expansion tile and expansion panel list samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::containment::{
    Md3ExpansionChanged, Md3ExpansionPanel, Md3ExpansionPanelList, Md3ExpansionTile,
};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-X10: collapsed, initially expanded, leading-icon, and disabled
/// expansion tiles with expansion-change observers.
pub(super) fn spawn_expansion_tile(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ExpansionTile",
        "Expansion tiles in collapsed, initially expanded, leading-icon, and disabled states with animated body rows.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a tile header or chevron to expand or collapse it.",
    );

    let section = helpers::section(cx, page, "Tiles");
    let column = helpers::column(cx, section);
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    // Icon-sized leading slot for the "Leading icon" tile (24dp entity,
    // matching the chevron/icon slots instead of a text bullet glyph).
    let leading_dot = cx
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
    let tiles = [
        (
            "Collapsed tile",
            Md3ExpansionTile::new("Collapsed tile")
                .subtitle("Tap the header to open")
                .child("Collapsed row one")
                .child("Collapsed row two"),
        ),
        (
            "Initially expanded",
            Md3ExpansionTile::new("Initially expanded")
                .subtitle("Open on first frame")
                .initially_expanded(true)
                .child("Expanded row one")
                .child("Expanded row two"),
        ),
        (
            "Leading icon",
            Md3ExpansionTile::new("Leading icon")
                .subtitle("Supporting text")
                .leading_entity(leading_dot)
                .child("Leading row one"),
        ),
        (
            "Disabled tile",
            Md3ExpansionTile::new("Disabled tile")
                .subtitle("Unavailable state")
                .disabled(true)
                .child("Disabled row"),
        ),
    ];
    for (label, tile) in tiles {
        let mut tile_entity = Entity::PLACEHOLDER;
        cx.commands.entity(column).with_children(|spawner| {
            tile_entity = tile.spawn(spawner, theme);
        });
        cx.commands.entity(tile_entity).observe(
            move |event: On<Md3ExpansionChanged>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!(
                        "{label} {}",
                        if event.expanded {
                            "expanded"
                        } else {
                            "collapsed"
                        }
                    ),
                );
            },
        );
    }
}

/// MD3-X11: standard multi-open panels with per-panel colours and a radio
/// single-open panel list with value identities.
pub(super) fn spawn_expansion_panel_list(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ExpansionPanelList",
        "Expansion panel lists in standard multi-open and radio single-open modes with per-panel colours, header tap control, and value identities.",
    );
    let status = helpers::status(
        cx,
        page,
        "Expand or collapse panels to see the list maintain its open state.",
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3ExpansionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Expansion panel {}",
                    if event.expanded {
                        "expanded"
                    } else {
                        "collapsed"
                    }
                ),
            );
        },
    );

    let theme = cx.md3_theme;
    let standard_section = helpers::section(cx, page, "Standard (multi-open)");
    let standard_column = helpers::column(cx, standard_section);
    cx.commands
        .entity(standard_column)
        .with_children(|spawner| {
            let _ = Md3ExpansionPanelList::new()
                .label("Shipping and payment panels")
                .panel(
                    Md3ExpansionPanel::new("Shipping")
                        .can_tap_on_header(true)
                        .expanded(true)
                        .row("Main Street 1")
                        .row("Springfield"),
                )
                .panel(
                    Md3ExpansionPanel::new("Payment")
                        .can_tap_on_header(true)
                        .row("Visa ending in 1234")
                        .background_color(SemanticToken::SurfaceContainerLow),
                )
                .panel(Md3ExpansionPanel::new("Review").rows(["Priority shipping", "Gift wrap"]))
                .spawn(spawner, theme);
        });

    let radio_section = helpers::section(cx, page, "Radio (single-open)");
    helpers::caption(
        cx,
        radio_section,
        "Only one panel opens at a time; account starts open by value.",
    );
    let radio_column = helpers::column(cx, radio_section);
    cx.commands.entity(radio_column).with_children(|spawner| {
        let _ = Md3ExpansionPanelList::new()
            .radio(true)
            .label("Account settings")
            .panel(
                Md3ExpansionPanel::new("Account")
                    .value("account")
                    .can_tap_on_header(true)
                    .row("Profile settings")
                    .row("Password"),
            )
            .panel(
                Md3ExpansionPanel::new("Notifications")
                    .value("notifications")
                    .can_tap_on_header(true)
                    .row("Email alerts"),
            )
            .panel(
                Md3ExpansionPanel::new("Privacy")
                    .value("privacy")
                    .can_tap_on_header(true)
                    .row("Visibility"),
            )
            // `initial_open_value` resolves against the panels registered
            // so far, so it must be chained after the panels it names.
            .initial_open_value("account")
            .spawn(spawner, theme);
    });
}
