//! Cupertino Feedback category samples (CUP-B01..B05).

use crate::runtime::SampleContext;

mod activity_indicator;
mod common;
mod linear_indicator;
mod refresh_common;
mod refresh_indicator;
mod scrollbar;
mod sliver_refresh_control;

/// Dispatches `route` to the matching feedback sample and returns whether one matched.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-cupertinoactivityindicator" => {
            activity_indicator::spawn(cx);
            true
        }
        "cupertino-cupertinolinearactivityindicator" => {
            linear_indicator::spawn(cx);
            true
        }
        "cupertino-cupertinoscrollbar" => {
            scrollbar::spawn(cx);
            true
        }
        "cupertino-cupertinorefreshindicator" => {
            refresh_indicator::spawn(cx);
            true
        }
        "cupertino-cupertinosliverrefreshcontrol" => {
            sliver_refresh_control::spawn(cx);
            true
        }
        _ => false,
    }
}
