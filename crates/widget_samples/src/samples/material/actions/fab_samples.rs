//! FAB, extended FAB, and FAB menu samples (MD3-A03, MD3-A04, MD3-A05).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::actions::{
    Md3ExtendedFab, Md3ExtendedFabSize, Md3Fab, Md3FabColor, Md3FabMenu, Md3FabSize,
};
use bevy_ui_material::core::events::Md3Toggled;

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-A03: standard FABs across sizes, colour roles, lowered elevation, and
/// disabled states.
pub(super) fn spawn_fab(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Fab",
        "Floating action buttons in four sizes and four colour roles, with lowered and disabled states.",
    );
    let status = helpers::status(cx, page, "Click a FAB to see its activation event here.");

    let sizes = helpers::section(cx, page, "Sizes");
    let row = helpers::row(cx, sizes);
    for (label, size) in [
        ("Small", Md3FabSize::Small),
        ("Standard", Md3FabSize::Standard),
        ("Medium", Md3FabSize::Medium),
        ("Large", Md3FabSize::Large),
    ] {
        let fab = Md3Fab::new(Md3IconId::Add)
            .size(size)
            .label(label)
            .tooltip(label)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, fab, status, label);
    }

    let colors = helpers::section(cx, page, "Colour roles");
    let row = helpers::row(cx, colors);
    for (label, color) in [
        ("Primary", Md3FabColor::Primary),
        ("Secondary", Md3FabColor::Secondary),
        ("Tertiary", Md3FabColor::Tertiary),
        ("Surface", Md3FabColor::Surface),
    ] {
        let fab = Md3Fab::new(Md3IconId::Star)
            .color(color)
            .label(label)
            .tooltip(label)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, fab, status, label);
    }

    let states = helpers::section(cx, page, "States");
    let row = helpers::row(cx, states);
    let lowered = Md3Fab::new(Md3IconId::Edit)
        .lowered(true)
        .label("Lowered")
        .tooltip("Lowered")
        .spawn(cx.commands, row, cx.md3_theme);
    helpers::observe_activate(cx, lowered, status, "Lowered FAB");
    let _disabled = Md3Fab::new(Md3IconId::Delete)
        .disabled(true)
        .label("Disabled")
        .tooltip("Disabled")
        .spawn(cx.commands, row, cx.md3_theme);
    helpers::caption(
        cx,
        states,
        "The disabled FAB paints like an enabled one (Flutter parity) and stays inert.",
    );
}

/// MD3-A04: extended FABs across sizes, colour roles, disabled, text-only,
/// and collapsible states.
pub(super) fn spawn_extended_fab(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ExtendedFab",
        "Extended FABs with leading icons, sizes, colour roles, text-only content, and collapsible expand/collapse interaction.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click an extended FAB; collapsible ones expand and collapse.",
    );

    let sizes = helpers::section(cx, page, "Sizes");
    let row = helpers::row(cx, sizes);
    for (label, size) in [
        ("Small", Md3ExtendedFabSize::Small),
        ("Medium", Md3ExtendedFabSize::Medium),
        ("Large", Md3ExtendedFabSize::Large),
    ] {
        let fab = Md3ExtendedFab::new(Md3IconId::Edit, label)
            .size(size)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, fab, status, label);
    }

    let colors = helpers::section(cx, page, "Colour roles");
    let row = helpers::row(cx, colors);
    for (label, color) in [
        ("Primary", Md3FabColor::Primary),
        ("Secondary", Md3FabColor::Secondary),
        ("Tertiary", Md3FabColor::Tertiary),
        ("Surface", Md3FabColor::Surface),
    ] {
        let fab = Md3ExtendedFab::new(Md3IconId::Share, label)
            .color(color)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_activate(cx, fab, status, label);
    }

    let states = helpers::section(cx, page, "States and collapse");
    let row = helpers::row(cx, states);
    let text_only = Md3ExtendedFab::text_only("Compose").spawn(cx.commands, row, cx.md3_theme);
    helpers::observe_activate(cx, text_only, status, "Text-only extended FAB");
    for (label, expanded) in [("Expanded", true), ("Collapsed", false)] {
        let fab = Md3ExtendedFab::new(Md3IconId::Favorite, label)
            .collapsible(true)
            .expanded(expanded)
            .spawn(cx.commands, row, cx.md3_theme);
        helpers::observe_toggled(cx, fab, status, label);
    }
    let _disabled = Md3ExtendedFab::new(Md3IconId::Edit, "Disabled")
        .disabled(true)
        .spawn(cx.commands, row, cx.md3_theme);
    helpers::caption(
        cx,
        states,
        "The collapsed FAB shows its icon only; the disabled FAB paints like an enabled one and stays inert.",
    );
}

/// MD3-A05: FAB menus in closed, initially open, and disabled states.
pub(super) fn spawn_fab_menu(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3FabMenu",
        "Expandable FAB menus with a trigger FAB, dedicated close button, labelled action FABs, and disabled state.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click the trigger to open a menu, then pick an action or close it.",
    );

    for (title, open, disabled) in [
        ("Closed", false, false),
        ("Open", true, false),
        ("Disabled", false, true),
    ] {
        let label = match title {
            "Closed" => "Closed menu",
            "Open" => "Open menu",
            _ => "Disabled menu",
        };
        let section = helpers::section(cx, page, title);
        let row = helpers::row(cx, section);
        // Action labels hang to the left of their FAB; right-align the menu
        // row so the pills stay inside the page instead of clipping at the
        // left edge.
        cx.commands
            .entity(row)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.justify_content = JustifyContent::FlexEnd;
            });
        let menu = Md3FabMenu::new()
            .size(Md3FabSize::Small)
            .trigger_icon(Md3IconId::Add)
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Share, "Share")
            .open(open)
            .disabled(disabled)
            .spawn(cx.commands, row, cx.md3_theme);
        if !disabled {
            cx.commands.entity(menu).observe(
                move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
                    helpers::update_status(
                        &mut texts,
                        status,
                        format!(
                            "{label}: {}",
                            if event.selected {
                                "menu open"
                            } else {
                                "menu closed"
                            }
                        ),
                    );
                },
            );
        }
    }
}
