//! Accessibility foundation samples (FND-A01..FND-A05).

mod actions;
mod basic;
mod common;
mod wrappers;

use crate::runtime::SampleContext;

/// Dispatches an accessibility route to its sample, returning whether it matched.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "foundation-semantics" => basic::sample_semantics(cx),
        "foundation-mergesemantics" => wrappers::sample_mergesemantics(cx),
        "foundation-excludesemantics" => wrappers::sample_excludesemantics(cx),
        "foundation-blocksemantics" => wrappers::sample_blocksemantics(cx),
        "foundation-announcements-semantics-actions" => actions::sample_announcements_actions(cx),
        _ => return false,
    }
    true
}
