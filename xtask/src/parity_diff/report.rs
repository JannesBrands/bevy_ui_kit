//! Reporting for the parity diff: `--keyed-only` visibility, the JSON
//! report (including the cause-cluster counters), and the text summary
//! line. Cluster definitions are documented in the parent module's
//! module doc.

use super::{Mismatch, TreeDiff};
use serde_json::{Value, json};
use std::fmt::Write as _;

/// Counts the mismatches in one category.
fn count_category(mismatches: &[Mismatch], category: &str) -> usize {
    mismatches
        .iter()
        .filter(|mismatch| mismatch.category == category)
        .count()
}

/// Whether a mismatch is counted/reported under `--keyed-only`: only
/// mismatches belonging to key-matched nodes survive. A `missing_node`
/// counts only when its left payload has a non-null `key`, an
/// `extra_node` only when its right payload has a non-null `key`, and
/// a `field`/`kind` mismatch only when its alignment node id starts
/// with `key:`. Callback mismatches are phase-level (they carry no
/// node alignment) and pass through unchanged, as do the likewise
/// non-node `missing_file`/`missing_phase` mismatches.
pub(super) fn keyed_only_visible(mismatch: &Mismatch) -> bool {
    match mismatch.category.as_str() {
        "missing_node" => payload_has_key(&mismatch.left),
        "extra_node" => payload_has_key(&mismatch.right),
        "field" | "kind" => mismatch
            .node
            .as_deref()
            .is_some_and(|node| node.starts_with("key:")),
        _ => true,
    }
}

/// Whether a node payload carries a non-null `key`.
fn payload_has_key(payload: &Value) -> bool {
    payload.get("key").is_some_and(|key| !key.is_null())
}

/// Cause clusters over the reported mismatches; see the parent module
/// doc for the exact definitions. Clusters overlap: one mismatch may
/// count toward several of them.
#[derive(Debug, Default)]
struct CauseClusters {
    scroll_value_mismatches: usize,
    one_side_null_values: usize,
    callback_bevy_extra: usize,
    callback_bevy_missing: usize,
    callback_duplicate_index: usize,
}

impl CauseClusters {
    /// Computes the cluster counters over one mismatch list.
    fn from_mismatches(mismatches: &[Mismatch]) -> Self {
        let mut clusters = Self::default();
        for mismatch in mismatches {
            match mismatch.category.as_str() {
                "field" if mismatch.field.as_deref() == Some("value") => {
                    if mismatch
                        .node
                        .as_deref()
                        .is_some_and(|node| node.contains("|scroll|"))
                    {
                        clusters.scroll_value_mismatches += 1;
                    }
                    if mismatch.left.is_null() != mismatch.right.is_null() {
                        clusters.one_side_null_values += 1;
                    }
                }
                "callback" => {
                    let left_present = callback_present(&mismatch.left);
                    let right_present = callback_present(&mismatch.right);
                    if left_present && !right_present {
                        clusters.callback_bevy_extra += 1;
                    }
                    if !left_present && right_present {
                        clusters.callback_bevy_missing += 1;
                    }
                    if callback_index(mismatch.field.as_deref()).is_some_and(|index| index > 0) {
                        clusters.callback_duplicate_index += 1;
                    }
                }
                _ => {}
            }
        }
        clusters
    }
}

/// A callback summary payload (`{"index": …, "count": …, "callback":
/// …}`) counts as present when its `callback` member exists and is
/// non-null.
fn callback_present(summary: &Value) -> bool {
    summary
        .get("callback")
        .is_some_and(|callback| !callback.is_null())
}

/// Parses a `callbacks[<n>]` field name into its index.
fn callback_index(field: Option<&str>) -> Option<usize> {
    field?
        .strip_prefix("callbacks[")?
        .strip_suffix(']')?
        .parse()
        .ok()
}

/// Formats one mismatch as a single line: location, category, field, and
/// the left/right payloads.
pub(super) fn format_mismatch(mismatch: &Mismatch) -> String {
    let mut line = mismatch.file.clone();
    if let Some(phase) = &mismatch.phase {
        let _ = write!(line, " [{phase}]");
    }
    if let Some(node) = &mismatch.node {
        let _ = write!(line, " <{node}>");
    }
    let _ = write!(line, " {}", mismatch.category);
    if let Some(field) = &mismatch.field {
        let _ = write!(line, " {field}");
    }
    let _ = write!(line, ": left={} right={}", mismatch.left, mismatch.right);
    line
}

/// Builds the `--json` report: a summary object with all counters and one
/// entry per mismatch.
pub(super) fn build_json_report(diff: &TreeDiff, strict_kind: bool, keyed_only: bool) -> Value {
    let mismatches = &diff.mismatches;
    let clusters = CauseClusters::from_mismatches(mismatches);
    json!({
        "summary": {
            "files_compared": diff.files_compared,
            "nodes": diff.nodes,
            "mismatches": mismatches.len(),
            "failing_mismatches": failing_count(mismatches, strict_kind),
            "strict_kind": strict_kind,
            "keyed_only": keyed_only,
            "missing_nodes": count_category(mismatches, "missing_node"),
            "extra_nodes": count_category(mismatches, "extra_node"),
            "missing_files": count_category(mismatches, "missing_file"),
            "field_mismatches": count_category(mismatches, "field"),
            "callback_mismatches": count_category(mismatches, "callback"),
            "kind_mismatches": count_category(mismatches, "kind"),
            "missing_phases": count_category(mismatches, "missing_phase"),
            "scroll_value_mismatches": clusters.scroll_value_mismatches,
            "one_side_null_values": clusters.one_side_null_values,
            "callback_bevy_extra": clusters.callback_bevy_extra,
            "callback_bevy_missing": clusters.callback_bevy_missing,
            "callback_duplicate_index": clusters.callback_duplicate_index,
            "parse_errors": diff.parse_errors.len(),
        },
        "mismatches": mismatches
            .iter()
            .map(|mismatch| json!({
                "file": mismatch.file, "phase": mismatch.phase, "node": mismatch.node,
                "category": mismatch.category, "field": mismatch.field,
                "left": mismatch.left.clone(), "right": mismatch.right.clone(),
            }))
            .collect::<Vec<_>>(),
    })
}

/// Mismatches that fail the diff: everything except `kind` mismatches,
/// unless `--strict-kind` was passed.
pub(super) fn failing_count(mismatches: &[Mismatch], strict_kind: bool) -> usize {
    if strict_kind {
        mismatches.len()
    } else {
        mismatches.len() - count_category(mismatches, "kind")
    }
}

/// Formats the one-line text summary printed on stdout.
pub(super) fn summary_line(diff: &TreeDiff, strict_kind: bool, keyed_only: bool) -> String {
    let mismatches = &diff.mismatches;
    let mut line = format!(
        "parity-diff: {} file(s) compared, {} node(s), {} mismatch(es) \
         [missing_nodes={} extra_nodes={} missing_files={} field_mismatches={} \
         callback_mismatches={} kind_mismatches={}]",
        diff.files_compared,
        diff.nodes,
        failing_count(mismatches, strict_kind),
        count_category(mismatches, "missing_node"),
        count_category(mismatches, "extra_node"),
        count_category(mismatches, "missing_file"),
        count_category(mismatches, "field"),
        count_category(mismatches, "callback"),
        count_category(mismatches, "kind"),
    );
    if keyed_only {
        line.push_str(" (keyed-only)");
    }
    line
}
