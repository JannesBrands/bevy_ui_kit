//! Material Design 3-family sample dispatch.

use crate::runtime::SampleContext;

#[cfg(feature = "cat-material-actions")]
pub mod actions;
#[cfg(feature = "cat-material-communication")]
pub mod communication;
#[cfg(feature = "cat-material-containment")]
pub mod containment;
#[cfg(feature = "cat-material-foundations")]
pub mod foundations;
#[cfg(feature = "cat-material-navigation")]
pub mod navigation;
#[cfg(feature = "cat-material-selection")]
pub mod selection;
mod shared;
#[cfg(feature = "cat-material-text_inputs")]
pub mod text_inputs;

/// Routes a sample path to the Material category that handles it, returning whether one matched.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    #[cfg(feature = "cat-material-foundations")]
    if foundations::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-material-actions")]
    if actions::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-material-communication")]
    if communication::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-material-containment")]
    if containment::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-material-navigation")]
    if navigation::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-material-selection")]
    if selection::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-material-text_inputs")]
    if text_inputs::spawn(route, cx) {
        return true;
    }
    false
}
