//! Material Design 3 Actions sample routes (MD3-A01 through MD3-A09).

mod common_buttons;
mod fab_samples;
mod group_samples;
mod helpers;

use crate::runtime::SampleContext;

/// Spawns the Actions sample for `route`, returning `false` when the route is unknown.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "material-md3commonbutton" => common_buttons::spawn_common_button(cx),
        "material-md3iconbutton" => common_buttons::spawn_icon_button(cx),
        "material-md3fab" => fab_samples::spawn_fab(cx),
        "material-md3extendedfab" => fab_samples::spawn_extended_fab(cx),
        "material-md3fabmenu" => fab_samples::spawn_fab_menu(cx),
        "material-md3buttongroup" => group_samples::spawn_button_group(cx),
        "material-md3segmentedbutton" => group_samples::spawn_segmented_button(cx),
        "material-md3splitbutton" => group_samples::spawn_split_button(cx),
        "material-md3togglebuttons" => group_samples::spawn_toggle_buttons(cx),
        _ => return false,
    }
    true
}
