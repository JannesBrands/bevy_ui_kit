//! Material Design 3 Containment sample routes (MD3-X01 through MD3-X13).

mod expansion;
mod helpers;
mod lists;
mod sheets;
mod surfaces;
mod table_stepper;

use crate::runtime::SampleContext;

/// Spawns the Containment sample for `route`, returning `false` when the route is unknown.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "material-md3card" => surfaces::spawn_card(cx),
        "material-md3divider" => surfaces::spawn_divider(cx),
        "material-md3dialog" => surfaces::spawn_dialog(cx),
        "material-md3simpledialog" => surfaces::spawn_simple_dialog(cx),
        "material-md3bottomsheet" => sheets::spawn_bottom_sheet(cx),
        "material-md3sidesheet" => sheets::spawn_side_sheet(cx),
        "material-md3carousel" => sheets::spawn_carousel(cx),
        "material-md3list" => lists::spawn_list(cx),
        "material-md3listitem" => lists::spawn_list_item(cx),
        "material-md3expansiontile" => expansion::spawn_expansion_tile(cx),
        "material-md3expansionpanellist" => expansion::spawn_expansion_panel_list(cx),
        "material-md3datatable" => table_stepper::spawn_data_table(cx),
        "material-md3stepper" => table_stepper::spawn_stepper(cx),
        _ => return false,
    }
    true
}
