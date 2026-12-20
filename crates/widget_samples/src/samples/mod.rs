//! Sample dispatch across the enabled design-system families.

use crate::runtime::SampleContext;

#[cfg(any(
    feature = "cat-foundation-layout",
    feature = "cat-foundation-display",
    feature = "cat-foundation-input",
    feature = "cat-foundation-scroll",
    feature = "cat-foundation-motion",
    feature = "cat-foundation-reactive",
    feature = "cat-foundation-a11y",
))]
pub mod foundation;

#[cfg(any(
    feature = "cat-cupertino-foundations",
    feature = "cat-cupertino-actions",
    feature = "cat-cupertino-containment",
    feature = "cat-cupertino-feedback",
    feature = "cat-cupertino-navigation",
    feature = "cat-cupertino-selection",
    feature = "cat-cupertino-pickers",
    feature = "cat-cupertino-text_inputs",
))]
pub mod cupertino;

#[cfg(any(
    feature = "cat-material-foundations",
    feature = "cat-material-actions",
    feature = "cat-material-communication",
    feature = "cat-material-containment",
    feature = "cat-material-navigation",
    feature = "cat-material-selection",
    feature = "cat-material-text_inputs",
))]
pub mod material;

/// Dispatches a sample route to its spawn function.
///
/// Returns `true` when the route belongs to an enabled family and spawned.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    #[cfg(any(
        feature = "cat-foundation-layout",
        feature = "cat-foundation-display",
        feature = "cat-foundation-input",
        feature = "cat-foundation-scroll",
        feature = "cat-foundation-motion",
        feature = "cat-foundation-reactive",
        feature = "cat-foundation-a11y",
    ))]
    if foundation::spawn(route, cx) {
        return true;
    }
    #[cfg(any(
        feature = "cat-material-foundations",
        feature = "cat-material-actions",
        feature = "cat-material-communication",
        feature = "cat-material-containment",
        feature = "cat-material-navigation",
        feature = "cat-material-selection",
        feature = "cat-material-text_inputs",
    ))]
    if material::spawn(route, cx) {
        return true;
    }
    #[cfg(any(
        feature = "cat-cupertino-foundations",
        feature = "cat-cupertino-actions",
        feature = "cat-cupertino-containment",
        feature = "cat-cupertino-feedback",
        feature = "cat-cupertino-navigation",
        feature = "cat-cupertino-selection",
        feature = "cat-cupertino-pickers",
        feature = "cat-cupertino-text_inputs",
    ))]
    if cupertino::spawn(route, cx) {
        return true;
    }
    false
}
