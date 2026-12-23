//! Cupertino Pickers category samples (CUP-P01..P03).

use crate::runtime::SampleContext;

mod common;
mod date_picker;
mod picker;
mod timer_picker;

/// Spawns the sample for `route`, returning `false` if the route is unknown.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-cupertinopicker" => {
            picker::spawn(cx);
            true
        }
        "cupertino-cupertinodatepicker" => {
            date_picker::spawn(cx);
            true
        }
        "cupertino-cupertinotimerpicker" => {
            timer_picker::spawn(cx);
            true
        }
        _ => false,
    }
}
