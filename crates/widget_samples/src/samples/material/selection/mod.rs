//! Material Design 3 Selection sample routes (MD3-S01 through MD3-S19).

mod dropdowns;
mod helpers;
mod menus;
mod pickers;
mod sliders;
mod toggles;

use crate::runtime::SampleContext;

/// Spawns the selection sample matching `route`.
///
/// Returns `false` when no sample handles the route, so the caller can try another section.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "material-md3checkbox" => toggles::spawn_checkbox(cx),
        "material-md3checkboxlisttile" => toggles::spawn_checkbox_list_tile(cx),
        "material-md3radiobutton-group" => toggles::spawn_radio_group(cx),
        "material-md3radiolisttile" => toggles::spawn_radio_list_tile(cx),
        "material-md3switch" => toggles::spawn_switch(cx),
        "material-md3switchlisttile" => toggles::spawn_switch_list_tile(cx),
        "material-md3chip" => toggles::spawn_chip(cx),
        "material-md3slider" => sliders::spawn_slider(cx),
        "material-md3menu" => menus::spawn_menu(cx),
        "material-md3menubar" => menus::spawn_menu_bar(cx),
        "material-md3submenubutton" => menus::spawn_submenu_button(cx),
        "material-md3popupmenubutton" => menus::spawn_popup_menu_button(cx),
        "material-md3dropdownmenu" => dropdowns::spawn_dropdown_menu(cx),
        "material-md3dropdownmenuformfield" => dropdowns::spawn_dropdown_menu_form_field(cx),
        "material-md3dropdownbutton" => dropdowns::spawn_dropdown_button(cx),
        "material-md3dropdownbuttonformfield" => dropdowns::spawn_dropdown_button_form_field(cx),
        "material-md3datepicker" => pickers::spawn_date_picker(cx),
        "material-md3inputdatepickerformfield" => pickers::spawn_input_date_picker_form_field(cx),
        "material-md3timepicker" => pickers::spawn_time_picker(cx),
        _ => return false,
    }
    true
}
