//! Material Design 3 Communication sample routes (MD3-C01 through MD3-C09).

mod feedback;
mod helpers;
mod indicators;
mod tooltips;

use crate::runtime::SampleContext;

/// Spawns the Communication sample for `route`, returning `false` when the route is unknown.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "material-md3badge" => indicators::spawn_badge(cx),
        "material-md3banner" => feedback::spawn_banner(cx),
        "material-md3circleavatar" => feedback::spawn_circle_avatar(cx),
        "material-md3progressindicator" => indicators::spawn_progress_indicator(cx),
        "material-md3loadingindicator" => indicators::spawn_loading_indicator(cx),
        "material-md3refreshindicator" => indicators::spawn_refresh_indicator(cx),
        "material-md3snackbar" => feedback::spawn_snackbar(cx),
        "material-md3snackbarqueue" => feedback::spawn_snackbar_queue(cx),
        "material-md3tooltip" => tooltips::spawn_tooltip(cx),
        _ => return false,
    }
    true
}
