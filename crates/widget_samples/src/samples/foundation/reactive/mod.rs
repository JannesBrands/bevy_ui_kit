//! Reactive & Controlled foundation samples (FND-R01..FND-R08).

mod bindings;
mod common;
mod controlled;
mod effects;
mod notify;

use crate::runtime::SampleContext;

/// Runs the sample registered for `route`, returning false for unknown routes.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "foundation-valuenotifier" => notify::sample_valuenotifier(cx),
        "foundation-reactivetext" => notify::sample_reactivetext(cx),
        "foundation-reactivebuilder" => effects::sample_reactivebuilder(cx),
        "foundation-reactiveeffect" => effects::sample_reactiveeffect(cx),
        "foundation-reactivevisible" => bindings::sample_reactivevisible(cx),
        "foundation-reactiveprogress" => bindings::sample_reactiveprogress(cx),
        "foundation-keyedlist" => bindings::sample_keyedlist(cx),
        "foundation-controlledsync" => controlled::sample_controlledsync(cx),
        _ => return false,
    }
    true
}
