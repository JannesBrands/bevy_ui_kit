//! Material Design 3 menu samples (MD3-S09 through MD3-S12).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::selection::{
    Md3Menu, Md3MenuBar, Md3MenuBarSection, Md3MenuDensity, Md3MenuItem, Md3MenuState,
    Md3MenuStyle, Md3PopupMenuButton, Md3PopupMenuPosition, Md3SubmenuButton,
};
use bevy_ui_material::core::events::{Activate, Md3MenuCancelled};

use super::helpers;
use crate::runtime::SampleContext;

/// Pins an inline menu preview to a compact fixed width so it sits inside
/// the wrapping grid cell instead of stretching across it.
fn pin_menu_width(cx: &mut SampleContext<'_, '_, '_>, menu: Entity, width: f32) {
    cx.commands
        .entity(menu)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.width = Val::Px(width);
            node.align_self = AlignSelf::FlexStart;
        });
}

/// Attaches an `Activate` observer on a button that toggles an inline menu.
fn observe_menu_toggle(
    cx: &mut SampleContext<'_, '_, '_>,
    button: Entity,
    menu: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(button).observe(
        move |_: On<Activate>, mut menus: Query<&mut Md3MenuState>, mut texts: Query<&mut Text>| {
            let Ok(mut state) = menus.get_mut(menu) else {
                return;
            };
            if state.is_open() {
                state.close();
                helpers::update_status(&mut texts, status, format!("{label} menu closed"));
            } else {
                state.open();
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("{label} menu opened; choose an entry"),
                );
            }
        },
    );
}

/// MD3-S09: standard, vibrant, and expressive inline menus with icons,
/// shortcuts, dividers, disabled entries, and live selection.
pub(super) fn spawn_menu(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Menu",
        "Standard, vibrant, and expressive menus with icons, shortcuts, dividers, disabled entries, and live selection reporting.",
    );
    let status = helpers::status(
        cx,
        page,
        "Choose an entry in a menu to see it reported; use a toggle button to reopen or close a preview.",
    );
    helpers::observe_menu_selection(cx, status);
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Inline menu previews");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Standard");
    let toggle = helpers::action_button(cx, cell, "Toggle standard");
    let standard = Md3Menu::new()
        .opened()
        .items([
            Md3MenuItem::new("new", "New window")
                .leading_icon("add")
                .shortcut("Ctrl+N")
                .selected(),
            Md3MenuItem::new("open", "Open").leading_icon("search"),
            Md3MenuItem::new("save", "Save")
                .leading_icon("download")
                .shortcut("Ctrl+S")
                .divider_after(),
            Md3MenuItem::new("delete", "Delete")
                .leading_icon("delete")
                .disabled(),
        ])
        .spawn(cx.commands, cell, theme);
    pin_menu_width(cx, standard, 250.0);
    observe_menu_toggle(cx, toggle, standard, status, "Standard");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Vibrant");
    let toggle = helpers::action_button(cx, cell, "Toggle vibrant");
    let vibrant = Md3Menu::new()
        .opened()
        .style(Md3MenuStyle::Vibrant)
        .items([
            Md3MenuItem::new("cut", "Cut")
                .leading_icon("remove")
                .shortcut("Ctrl+X"),
            Md3MenuItem::new("copy", "Copy")
                .leading_icon("share")
                .shortcut("Ctrl+C"),
            Md3MenuItem::new("paste", "Paste")
                .leading_icon("add")
                .shortcut("Ctrl+V"),
        ])
        .spawn(cx.commands, cell, theme);
    pin_menu_width(cx, vibrant, 250.0);
    observe_menu_toggle(cx, toggle, vibrant, status, "Vibrant");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Expressive (vertical dense gap)");
    let toggle = helpers::action_button(cx, cell, "Toggle expressive");
    let expressive = Md3Menu::new()
        .opened()
        .density(Md3MenuDensity::VerticalExpressive)
        .items([
            Md3MenuItem::new("home", "Home").leading_icon("home"),
            Md3MenuItem::new("profile", "Profile").leading_icon("person"),
            Md3MenuItem::new("settings", "Settings").leading_icon("settings"),
        ])
        .spawn(cx.commands, cell, theme);
    pin_menu_width(cx, expressive, 250.0);
    observe_menu_toggle(cx, toggle, expressive, status, "Expressive");

    helpers::caption(
        cx,
        section,
        "Selecting an entry closes its menu; the toggle button or programmatic state reopens it.",
    );
}

/// MD3-S10: a horizontal menu bar with File, Edit, View, and a disabled
/// section; triggers toggle and hover switches while a section is open.
pub(super) fn spawn_menu_bar(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3MenuBar",
        "A horizontal menu bar with File, Edit, View, and disabled sections, anchored panels, sibling hover switching, and selection events.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click File, Edit, or View to open its panel, then choose an entry.",
    );
    helpers::observe_menu_selection(cx, status);
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Menu bar");
    let bar_row = helpers::row(cx, section);
    let (_bar, _sections) = Md3MenuBar::new()
        .labeled_section(
            "File",
            [
                Md3MenuItem::new("new", "New")
                    .leading_icon("add")
                    .shortcut("Ctrl+N"),
                Md3MenuItem::new("open", "Open").leading_icon("search"),
                Md3MenuItem::new("save", "Save")
                    .leading_icon("download")
                    .shortcut("Ctrl+S")
                    .divider_after(),
                Md3MenuItem::new("exit", "Exit").disabled(),
            ],
        )
        .labeled_section(
            "Edit",
            [
                Md3MenuItem::new("undo", "Undo").shortcut("Ctrl+Z"),
                Md3MenuItem::new("redo", "Redo").shortcut("Ctrl+Y"),
                Md3MenuItem::new("cut", "Cut").divider_after(),
                Md3MenuItem::new("copy", "Copy"),
                Md3MenuItem::new("paste", "Paste"),
            ],
        )
        .section(Md3MenuBarSection::new("View").items([
            Md3MenuItem::new("compact", "Compact"),
            Md3MenuItem::new("comfortable", "Comfortable").selected(),
            Md3MenuItem::new("fullscreen", "Full screen"),
        ]))
        .section(
            Md3MenuBarSection::new("Disabled")
                .disabled(true)
                .items([Md3MenuItem::new("locked", "Unavailable")]),
        )
        .spawn(cx.commands, bar_row, theme);

    helpers::caption(
        cx,
        section,
        "With a section open, hovering another enabled trigger switches panels; Disabled ignores activation.",
    );
}

/// MD3-S11: standalone submenu buttons with nested submenu entries,
/// tooltips, a disabled trigger, and live selection.
pub(super) fn spawn_submenu_button(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3SubmenuButton",
        "Submenu buttons that open anchored panels with nested submenus, tooltips, disabled entries, and live selection reporting.",
    );
    let status = helpers::status(
        cx,
        page,
        "Activate a submenu button, then choose an entry or open its nested submenu.",
    );
    helpers::observe_menu_selection(cx, status);
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Submenu buttons");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "File (with nested Export submenu)");
    let _ = Md3SubmenuButton::new("File")
        .tooltip("Open the File menu")
        .items([
            Md3MenuItem::new("new", "New"),
            Md3MenuItem::new("open", "Open"),
            Md3MenuItem::new("export", "Export").submenu_items([
                Md3MenuItem::new("pdf", "PDF"),
                Md3MenuItem::new("png", "PNG").disabled(),
                Md3MenuItem::new("svg", "SVG"),
            ]),
            Md3MenuItem::new("save", "Save").divider_after(),
            Md3MenuItem::new("close", "Close").disabled(),
        ])
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Edit");
    let _ = Md3SubmenuButton::new("Edit")
        .tooltip("Open the Edit menu")
        .items([
            Md3MenuItem::new("undo", "Undo"),
            Md3MenuItem::new("redo", "Redo"),
            Md3MenuItem::new("cut", "Cut"),
            Md3MenuItem::new("copy", "Copy"),
            Md3MenuItem::new("paste", "Paste"),
        ])
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = Md3SubmenuButton::new("Unavailable")
        .disabled(true)
        .items([Md3MenuItem::new("locked", "Locked entry")])
        .spawn(cx.commands, cell, theme);

    helpers::caption(
        cx,
        section,
        "Nested entries open beside their parent panel; selecting a leaf entry closes the chain.",
    );
}

/// MD3-S12: popup menu buttons with default and custom icons, nested
/// entries, panel placement, a disabled trigger, and dismissal reporting.
pub(super) fn spawn_popup_menu_button(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3PopupMenuButton",
        "Popup menu buttons with default and custom icons, nested submenus, over/under placement, and disabled state.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a popup button, then choose an entry or open a nested submenu.",
    );
    helpers::observe_menu_selection(cx, status);
    let _ = cx.commands.add_observer(
        move |_: On<Md3MenuCancelled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                "Popup menu dismissed without a selection",
            );
        },
    );
    let theme = cx.md3_theme;

    let section = helpers::section(cx, page, "Popup menu buttons");
    let row = helpers::row(cx, section);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Default MoreVert trigger");
    let _ = Md3PopupMenuButton::new()
        .tooltip("More actions")
        .items([
            Md3MenuItem::new("share", "Share").submenu_items([
                Md3MenuItem::new("link", "Copy link"),
                Md3MenuItem::new("code", "Copy code"),
            ]),
            Md3MenuItem::new("edit", "Edit").leading_icon("edit"),
            Md3MenuItem::new("delete", "Delete")
                .leading_icon("delete")
                .disabled(),
        ])
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Settings icon, opens under the button");
    let _ = Md3PopupMenuButton::new()
        .icon(Md3IconId::Settings)
        .tooltip("Settings menu")
        .position(Md3PopupMenuPosition::Under)
        .items([
            Md3MenuItem::new("account", "Account").leading_icon("person"),
            Md3MenuItem::new("notifications", "Notifications").leading_icon("info"),
            Md3MenuItem::new("privacy", "Privacy").leading_icon("visibility_off"),
        ])
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = Md3PopupMenuButton::new()
        .tooltip("Disabled popup")
        .disabled(true)
        .items([Md3MenuItem::new("unavailable", "Unavailable")])
        .spawn(cx.commands, cell, theme);

    helpers::caption(
        cx,
        section,
        "Activating the trigger toggles its popup; dismissing without a choice reports cancellation.",
    );
}
