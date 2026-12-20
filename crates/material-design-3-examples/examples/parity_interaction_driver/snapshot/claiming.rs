//! Claiming and tooltip-resolution helpers for the snapshot
//! collector, split out of `mod.rs` to keep that file under the
//! LOC limit. Mirrors the Flutter emitter's claiming rule
//! (`_isClaimingRoot`) and tooltip-shown test.

use super::*;

/// Leaf widget kinds, mirroring the Flutter emitter's leaf allowlist
/// category (buttons, switches, sliders, text fields, tabs, chips,
/// progress indicators, ...). Leaf snapshot nodes *claim* their
/// subtree: text and internal duplicate descendants under them are
/// already carried by the leaf's own fields.
pub(super) fn is_leaf_kind(kind: &str) -> bool {
    matches!(
        kind,
        "button"
            | "switch"
            | "checkbox"
            | "radio"
            | "radiobutton"
            | "slider"
            | "range-slider"
            | "text-field"
            | "search"
            | "searchbox"
            | "tab"
            | "menuitembutton"
            | "listitem"
            | "listtile"
            | "switchlisttile"
            | "checkboxlisttile"
            | "radiolisttile"
            | "actionchip"
            | "filterchip"
            | "choicechip"
            | "inputchip"
            | "chip"
            | "progressbar"
            | "activity-indicator"
            | "refresh-control"
            | "link"
    )
}

/// Semantics-only kinds (a11y-role fallback kinds with no widget
/// family, plus `badge` whose label text stays carried by the badge
/// node exactly as it was under its former `status` kind): they
/// claim like the Flutter emitter's semantics-only nodes, whose
/// descendants would only re-announce the same node.
pub(super) fn is_semantics_only_kind(kind: &str) -> bool {
    matches!(
        kind,
        "generic" | "heading" | "region" | "status" | "image" | "badge"
    )
}

/// Unkeyed `button`/`generic`/`node` descendants of a claiming
/// ancestor are internal duplicates of that ancestor (nested button
/// surfaces, semantics wrappers, text already carried by the leaf):
/// suppressed unless keyed, mirroring the Flutter claiming rule.
/// Other kinds keep their own qualification under a claiming
/// ancestor, exactly as allowlist-qualified Flutter widgets do.
pub(super) fn is_suppressed_under_claim(kind: &str, keyed: bool, inside_claiming: bool) -> bool {
    !keyed && inside_claiming && matches!(kind, "button" | "generic" | "node")
}

/// Whether an emitted (or merely present) ancestor claims its
/// subtree for text-leaf purposes, mirroring the Flutter
/// type-based `_isClaimingRoot`: leaf and claiming-composite kinds
/// claim regardless of snapshot/key status, semantics-only kinds
/// claim only when they emitted unkeyed (a keyed semantics node
/// keeps its children's qualification, and a suppressed avatar
/// root below must not claim its initials).
pub(super) fn claims_subtree(kind: &str, is_node: bool, keyed: bool) -> bool {
    is_leaf_kind(kind)
        || is_claiming_composite_kind(kind)
        || (is_node && is_semantics_only_kind(kind) && !keyed)
}

/// Whether a tooltip state is currently painted (shown or fading;
/// the tooltip sync keeps the surface mounted through the exit fade,
/// so painted is the emitter's "actually shown" test).
pub(super) const fn tooltip_state_shown(state: &Md3TooltipState) -> bool {
    state.is_painted()
}

/// Resolves the tooltip state governing a surface entity: its own
/// state, else the nearest ancestor's (holder surfaces for action
/// tooltips carry no state of their own, mirroring the crate's sync
/// resolution). No state found means not shown.
pub(super) fn resolve_tooltip_shown(entity: Entity, queries: &SnapshotQueries) -> bool {
    let mut current = Some(entity);
    for _ in 0..8 {
        let Some(node) = current else { break };
        if let Ok(state) = queries.tooltip_states.get(node) {
            return tooltip_state_shown(state);
        }
        current = parent_of(node, queries);
    }
    false
}

/// Callback keys resolving only to the gallery root emit `null`: the
/// root key is gallery furniture every unkeyed entity falls back to,
/// not a widget identity, and null keys wildcard-match on the differ.
pub(super) fn callback_key_for_snapshot(key: Option<String>) -> Option<String> {
    key.filter(|key| key != GALLERY_ROOT_KEY)
}
