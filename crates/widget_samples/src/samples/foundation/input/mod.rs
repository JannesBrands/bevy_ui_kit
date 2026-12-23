//! Input, Focus, Forms & Overlays samples (FND-I01..FND-I16).

mod common;
mod focus;
mod forms;
mod gestures;
mod overlays;

use crate::runtime::SampleContext;

/// Dispatches a sample route to its handler, returning `false` when the route
/// is unknown.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "foundation-gesturedetector" => gestures::sample_gesturedetector(cx),
        "foundation-inkwell" => gestures::sample_inkwell(cx),
        "foundation-mouseregion" => gestures::sample_mouseregion(cx),
        "foundation-dismissible" => gestures::sample_dismissible(cx),
        "foundation-overlayportal" => overlays::sample_overlayportal(cx),
        "foundation-overlayhost-overlayentry" => overlays::sample_overlayhost(cx),
        "foundation-popscope" => overlays::sample_popscope(cx),
        "foundation-focussurface" => focus::sample_focussurface(cx),
        "foundation-focus-traversal-focuskeyhandler" => focus::sample_focus_traversal(cx),
        "foundation-shortcuts" => focus::sample_shortcuts(cx),
        "foundation-actions" => focus::sample_actions(cx),
        "foundation-formfield" => forms::sample_formfield(cx),
        "foundation-formgroup" => forms::sample_formgroup(cx),
        "foundation-texteditcore-formatters" => forms::sample_texteditcore_formatters(cx),
        "foundation-leaderlink-followerlink" => overlays::sample_leaderlink(cx),
        "foundation-feedbackrequested" => gestures::sample_feedbackrequested(cx),
        _ => return false,
    }
    true
}
