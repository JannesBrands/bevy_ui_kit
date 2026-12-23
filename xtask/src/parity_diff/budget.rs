//! Parity budget ratchet: per-suite caps on failing mismatches.
//!
//! A budget file is a flat TOML map from suite names to the maximum
//! number of allowed *failing* mismatches (see the parent module doc
//! for what counts as failing), plus an optional reserved `total` key
//! capping the sum over all suites (`total` is not a suite name):
//!
//! ```toml
//! actions = 120
//! base_primitives = 900
//! total = 1500
//! ```
//!
//! Suites absent from the budget file are a violation (the ratchet
//! must be explicit about every suite it encounters), even when their
//! actual count is zero. Entries for suites a run does not encounter
//! (for example a scoped run) are ignored, so one budget file serves
//! both full and scoped comparisons.

use super::TreeDiff;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// First path component of a snapshot identity, used as the suite name
/// when neither snapshot document carries a `suite` field.
pub(super) fn fallback_suite(identity: &str) -> String {
    identity
        .split('/')
        .next()
        .filter(|first| !first.is_empty())
        .map_or_else(|| identity.to_owned(), str::to_owned)
}

/// Resolves the suite for one compared file identity: the left
/// snapshot's `suite` field when present and non-blank, else the
/// right snapshot's, else the first path component of the identity.
pub(super) fn suite_for_snapshots(
    left_suite: Option<&str>,
    right_suite: Option<&str>,
    identity: &str,
) -> String {
    [left_suite, right_suite]
        .into_iter()
        .flatten()
        .find_map(|suite| {
            let trimmed = suite.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        })
        .unwrap_or_else(|| fallback_suite(identity))
}

/// Aggregates failing mismatches per suite.
///
/// Suites encountered during the comparison (recorded in
/// `TreeDiff::file_suites`) appear with a zero count when they have no
/// failing mismatches, so `--write-budget` pins them explicitly and
/// `--budget` reports them when their entry is missing.
///
/// A mismatch whose file has no recorded suite falls back to the first
/// path component of its file identity.
///
/// `kind` mismatches are excluded unless `strict_kind` is set — the same
/// definition of failing the summary line uses.
pub(super) fn aggregate_failing_by_suite(
    diff: &TreeDiff,
    strict_kind: bool,
) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for suite in diff.file_suites.values() {
        counts.entry(suite.clone()).or_insert(0);
    }
    for mismatch in &diff.mismatches {
        if !strict_kind && mismatch.category == "kind" {
            continue;
        }
        let suite = diff
            .file_suites
            .get(&mismatch.file)
            .cloned()
            .unwrap_or_else(|| fallback_suite(&mismatch.file));
        *counts.entry(suite).or_insert(0) += 1;
    }
    counts
}

/// Checks aggregated counts against a budget.
///
/// Returns one formatted violation line per exceeded cap, in suite order (the
/// optional `total` cap is reported last). A suite with no budget entry is a
/// violation listing the suite, whatever its count.
pub(super) fn budget_violations(
    counts: &BTreeMap<String, usize>,
    budget: &BTreeMap<String, usize>,
) -> Vec<String> {
    let mut violations = Vec::new();
    for (suite, actual) in counts {
        match budget.get(suite) {
            Some(cap) if actual <= cap => {}
            Some(cap) => violations.push(format!(
                "parity-diff: budget exceeded: suite {suite} {actual} > {cap}"
            )),
            None => violations.push(format!(
                "parity-diff: budget exceeded: suite {suite} {actual} > \
                 <missing suite entry in budget file>"
            )),
        }
    }
    let total: usize = counts.values().sum();
    if let Some(cap) = budget.get("total")
        && total > *cap
    {
        violations.push(format!(
            "parity-diff: budget exceeded: total {total} > {cap}"
        ));
    }
    violations
}

/// Parses a budget file's text: a flat TOML map of suite names (and
/// the optional reserved `total`) to non-negative integer caps.
pub(super) fn parse_budget_text(text: &str) -> Result<BTreeMap<String, usize>, String> {
    let entries: BTreeMap<String, usize> =
        toml::from_str(text).map_err(|error| format!("invalid budget file: {error}"))?;
    for suite in entries.keys() {
        if suite.trim().is_empty() {
            return Err("invalid budget file: suite names must not be empty".to_owned());
        }
    }
    Ok(entries)
}

/// Reads and parses the budget file at `path`.
pub(super) fn load_budget(path: &Path) -> Result<BTreeMap<String, usize>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("failed to read budget file {}: {error}", path.display()))?;
    parse_budget_text(&text).map_err(|error| format!("{}: {error}", path.display()))
}

/// Header written above every generated budget file, in the style of
/// `loc-limit.toml`.
const BUDGET_HEADER: &str = "\
# Maximum allowed failing parity-diff mismatches per suite, enforced by
# `cargo run --quiet -p xtask -- parity-diff <left-dir> <right-dir>
# --budget parity-budget.toml` (see the `xtask/src/parity_diff` module docs).
# Counts are failing mismatches only: `kind` mismatches are excluded
# unless `--strict-kind` is passed, and under `--keyed-only` the budget
# applies to the keyed-only counts instead of the default counts.
# `total` caps the sum over all suites; it is not a suite name.
# A suite encountered by a run but absent here fails the check: the
# ratchet must be explicit about every suite.
# Ratchet semantics: only ever lower these numbers. CI fails on any
# increase, so regenerate this file only to record a decrease, with
# `parity-diff ... --write-budget parity-budget.toml`.
";

/// Formats aggregated counts as a budget file: the ratchet header,
/// one entry per suite in name order, then the `total` entry.
pub(super) fn format_budget(counts: &BTreeMap<String, usize>) -> String {
    let mut text = String::from(BUDGET_HEADER);
    let mut total = 0usize;
    for (suite, count) in counts {
        total += count;
        if suite == "total" {
            // Reserved key: the summary line below carries the sum.
            continue;
        }
        let _ = writeln!(text, "{} = {count}", budget_key(suite));
    }
    let _ = writeln!(text, "{} = {total}", budget_key("total"));
    text
}

/// TOML key for a suite name: bare when it is a valid bare key,
/// otherwise a quoted basic string.
fn budget_key(suite: &str) -> String {
    let bare = !suite.is_empty()
        && suite
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'));
    if bare {
        suite.to_owned()
    } else {
        format!("\"{}\"", suite.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::similar_names,
    reason = "unit tests assert on budget lines; unwraps and assertion failures \
              are test failures, not production panics"
)]
mod tests {
    use super::{budget_violations, format_budget, parse_budget_text, suite_for_snapshots};
    use std::collections::BTreeMap;

    fn counts(entries: &[(&str, usize)]) -> BTreeMap<String, usize> {
        entries.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    }

    #[test]
    fn within_budget_passes() {
        let actual = counts(&[("actions", 3), ("containment", 0)]);
        let budget = counts(&[("actions", 3), ("containment", 5), ("total", 10)]);
        assert_eq!(budget_violations(&actual, &budget), Vec::<String>::new());
    }

    #[test]
    fn exceeded_suite_and_total_are_each_reported() {
        let actual = counts(&[("actions", 4), ("containment", 2)]);
        let budget = counts(&[("actions", 3), ("containment", 9), ("total", 5)]);
        assert_eq!(
            budget_violations(&actual, &budget),
            [
                "parity-diff: budget exceeded: suite actions 4 > 3",
                "parity-diff: budget exceeded: total 6 > 5",
            ]
        );
    }

    #[test]
    fn missing_suite_entry_is_an_error_even_at_zero() {
        let actual = counts(&[("actions", 1), ("navigation", 0)]);
        let budget = counts(&[("actions", 9)]);
        let violations = budget_violations(&actual, &budget);
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            violations[0].contains("suite navigation")
                && violations[0].contains("<missing suite entry in budget file>"),
            "{}",
            violations[0]
        );
        // A missing `total` entry is fine: the key is optional.
        assert!(!violations[0].contains("total"));
    }

    #[test]
    fn extra_budget_entries_for_unseen_suites_are_ignored() {
        let actual = counts(&[("actions", 1)]);
        let budget = counts(&[("actions", 1), ("cupertino", 0), ("total", 99)]);
        assert_eq!(budget_violations(&actual, &budget), Vec::<String>::new());
    }

    #[test]
    fn suite_resolution_prefers_document_fields_over_path() {
        // Both emitters write `suite`; the left document wins, then
        // the right, then the first path component of the identity.
        assert_eq!(
            suite_for_snapshots(Some("actions"), Some("other"), "zzz/snapshot.json"),
            "actions"
        );
        assert_eq!(
            suite_for_snapshots(Some("  "), Some("navigation"), "zzz/snapshot.json"),
            "navigation"
        );
        assert_eq!(
            suite_for_snapshots(None, None, "containment/dialog/snapshot.json"),
            "containment"
        );
        assert_eq!(suite_for_snapshots(None, None, "solo.json"), "solo.json");
    }

    #[test]
    fn write_then_read_round_trips() {
        let actual = counts(&[("actions", 12), ("base_primitives", 0), ("cupertino", 7)]);
        let text = format_budget(&actual);
        assert!(text.contains("only ever lower"), "{text}");
        assert!(text.contains("total = 19"), "{text}");
        let parsed = parse_budget_text(&text).unwrap();
        let mut expected = actual.clone();
        expected.insert("total".to_owned(), 19);
        assert_eq!(parsed, expected);
        assert_eq!(budget_violations(&actual, &parsed), Vec::<String>::new());
    }

    #[test]
    fn parse_rejects_non_integer_and_empty_names() {
        assert!(parse_budget_text("actions = \"many\"\n").is_err());
        assert!(parse_budget_text("actions = -1\n").is_err());
        assert!(parse_budget_text("\"\" = 1\n").is_err());
        assert_eq!(
            parse_budget_text("# only a comment\ntotal = 2\n").unwrap(),
            counts(&[("total", 2)])
        );
    }
}
