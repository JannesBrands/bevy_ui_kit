//! Foundation-family sample dispatch.

use crate::runtime::SampleContext;

#[cfg(feature = "cat-foundation-a11y")]
pub mod a11y;
#[cfg(feature = "cat-foundation-display")]
pub mod display;
#[cfg(feature = "cat-foundation-input")]
pub mod input;
#[cfg(feature = "cat-foundation-layout")]
pub mod layout;
#[cfg(feature = "cat-foundation-motion")]
pub mod motion;
#[cfg(feature = "cat-foundation-reactive")]
pub mod reactive;
#[cfg(feature = "cat-foundation-scroll")]
pub mod scroll;
mod shared;

/// Dispatches a route to the matching foundation sample family.
///
/// Families are tried in a fixed order, and each is only present when its
/// cargo feature is enabled. Returns whether a family handled the route.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    #[cfg(feature = "cat-foundation-layout")]
    if layout::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-foundation-display")]
    if display::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-foundation-input")]
    if input::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-foundation-scroll")]
    if scroll::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-foundation-motion")]
    if motion::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-foundation-reactive")]
    if reactive::spawn(route, cx) {
        return true;
    }
    #[cfg(feature = "cat-foundation-a11y")]
    if a11y::spawn(route, cx) {
        return true;
    }
    false
}
