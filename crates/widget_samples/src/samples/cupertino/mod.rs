//! Cupertino-family sample dispatch.

use crate::runtime::SampleContext;

#[cfg(feature = "cat-cupertino-actions")]
pub mod actions;
#[cfg(feature = "cat-cupertino-containment")]
pub mod containment;
#[cfg(feature = "cat-cupertino-feedback")]
pub mod feedback;
#[cfg(feature = "cat-cupertino-foundations")]
pub mod foundations;
#[cfg(feature = "cat-cupertino-navigation")]
pub mod navigation;
#[cfg(feature = "cat-cupertino-pickers")]
pub mod pickers;
#[cfg(feature = "cat-cupertino-selection")]
pub mod selection;
mod shared;
#[cfg(feature = "cat-cupertino-text_inputs")]
pub mod text_inputs;

/// Dispatches `route` to the enabled categories in turn, if any handles it.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    #[cfg(feature = "cat-cupertino-foundations")]
    if foundations::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-cupertino-actions")]
    if actions::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-cupertino-containment")]
    if containment::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-cupertino-feedback")]
    if feedback::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-cupertino-navigation")]
    if navigation::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-cupertino-selection")]
    if selection::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-cupertino-pickers")]
    if pickers::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-cupertino-text_inputs")]
    if text_inputs::spawn(route, cx) {
        return true;
    }
    false
}
