//! Back, close, drawer, and end-drawer button samples.

use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::navigation::{
    Md3BackButton, Md3CloseButton, Md3DrawerButton, Md3EndDrawerButton,
};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-N11: back, close, drawer, and end-drawer icon buttons with default
/// localized tooltips, custom glyphs and labels, and disabled states.
pub(super) fn spawn_buttons(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Back, Close & Drawer Buttons",
        "Back, close, drawer, and end-drawer icon buttons with localized defaults, custom icons and labels, observed activations, and disabled states.",
    );
    let status = helpers::status(
        cx,
        page,
        "Activate a button to see its activation event here.",
    );
    let theme = cx.md3_theme;

    let standard = helpers::section(cx, page, "Standard buttons");
    helpers::caption(
        cx,
        standard,
        "Default localized Back, Close, Drawer, and EndDrawer tooltips.",
    );
    let row = helpers::row(cx, standard);
    let back = Md3BackButton::new().spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, back, status, "Back button");
    let close = Md3CloseButton::new().spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, close, status, "Close button");
    let drawer = Md3DrawerButton::new().spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, drawer, status, "Drawer button");
    let end_drawer = Md3EndDrawerButton::new().spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, end_drawer, status, "End drawer button");

    let custom = helpers::section(cx, page, "Custom glyphs and labels");
    helpers::caption(
        cx,
        custom,
        "Override the icon and accessible name while keeping the icon-button surface.",
    );
    let row = helpers::row(cx, custom);
    let back = Md3BackButton::new()
        .icon(Md3IconId::ChevronLeft)
        .label("Previous step")
        .spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, back, status, "Previous step button");
    let close = Md3CloseButton::new()
        .icon(Md3IconId::Done)
        .label("Finish")
        .spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, close, status, "Finish button");
    let drawer = Md3DrawerButton::new()
        .icon(Md3IconId::Menu)
        .label("Open navigation")
        .spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, drawer, status, "Open navigation button");
    let end_drawer = Md3EndDrawerButton::new()
        .icon(Md3IconId::FilterList)
        .label("Open filters")
        .spawn(cx.commands, row, theme);
    helpers::observe_activate(cx, end_drawer, status, "Open filters button");

    let disabled = helpers::section(cx, page, "Disabled states");
    helpers::caption(
        cx,
        disabled,
        "Disabled buttons dim to the M3 disabled content opacity and ignore activation.",
    );
    let row = helpers::row(cx, disabled);
    let _ = Md3BackButton::new()
        .disabled(true)
        .spawn(cx.commands, row, theme);
    let _ = Md3CloseButton::new()
        .disabled(true)
        .spawn(cx.commands, row, theme);
    let _ = Md3DrawerButton::new()
        .disabled(true)
        .spawn(cx.commands, row, theme);
    let _ = Md3EndDrawerButton::new()
        .disabled(true)
        .spawn(cx.commands, row, theme);
}
