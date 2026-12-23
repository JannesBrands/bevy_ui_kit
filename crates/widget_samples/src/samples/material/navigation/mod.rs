//! Material Design 3 Navigation sample routes (MD3-N01 through MD3-N11).

mod bars;
mod buttons;
mod destinations;
mod helpers;
mod scaffolds;
mod tabs;

use crate::runtime::SampleContext;

/// Spawns the navigation sample matching `route`.
///
/// Returns `false` when no sample handles the route, so the caller can try another section.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "material-md3appbar" => bars::spawn_app_bar(cx),
        "material-md3toolbar" => bars::spawn_toolbar(cx),
        "material-md3scaffold" => scaffolds::spawn_scaffold(cx),
        "material-md3scaffoldmessenger" => scaffolds::spawn_scaffold_messenger(cx),
        "material-md3navigationbar" => destinations::spawn_navigation_bar(cx),
        "material-md3navigationrail" => destinations::spawn_navigation_rail(cx),
        "material-md3navigationdrawer" => destinations::spawn_navigation_drawer(cx),
        "material-md3navigationdrawerheader" => destinations::spawn_navigation_drawer_header(cx),
        "material-md3tabs" => tabs::spawn_tabs(cx),
        "material-md3tabbarview" => tabs::spawn_tab_bar_view(cx),
        "material-back-close-drawer-buttons" => buttons::spawn_buttons(cx),
        _ => return false,
    }
    true
}
