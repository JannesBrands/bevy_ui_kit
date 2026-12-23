//! Canonical object-snapshot parity diff for `parity.snapshot/v1` files.
//!
//! Diffs two snapshot trees (one Bevy, one Flutter) object-by-object:
//! files are paired by path relative to each root (or as a single pair),
//! phases by phase id, and nodes by an alignment id derived from the
//! optional stable `key` or, for anonymous nodes, from the parent
//! alignment plus normalized kind/text and a sibling ordinal. A rescue
//! pass pairs leftover nodes that share a parent alignment and unique
//! non-empty normalized text, reporting them as `kind` mismatches.
//! Matched nodes are compared field-by-field with per-field tolerances
//! (rect, colors, radius, opacity, values, callbacks).
//!
//! Documented choices where the schema leaves latitude:
//!
//! - `<nodes>` in the summary counts left-side nodes in matched phases
//!   of compared file pairs; `<files>` counts pairs present and
//!   parseable on both sides.
//! - A rescued pair always reports a `kind` mismatch; a key-matched
//!   pair reports one only when the normalized kinds differ.
//! - A phase present on one side only is a `missing_phase` mismatch,
//!   included in the total count but in none of the six summary buckets
//!   (the specified summary format has no bucket for it); it is counted
//!   separately as `missing_phases` in the `--json` summary.
//! - Load errors (read, JSON parse, schema, invalid parent index) are
//!   collected per file and the remaining pairs are still compared.
//!   They are reported as `parity-diff: FAILED: ...` on stderr; the
//!   exit code is 2 when no pair could be compared, otherwise 1.
//! - Text normalization trims and collapses whitespace (case
//!   preserved) and strips a leading `●`/`○`/`◐` indicator glyph (radio /
//!   segmented-button markers that only one backend's label carries); the
//!   ordinal counts earlier anonymous nodes only. It also strips Unicode
//!   Private Use Area codepoints (`U+E000..=U+F8FF`) on both sides: those
//!   are icon-font rendering artifacts, not content text (the Bevy leaf
//!   text of Cupertino text fields carries search/clear icon glyphs
//!   inline, e.g. `U+F47D`/`U+F404` around the placeholder, while the
//!   Flutter emitter already drops them and may carry the icon as its
//!   own node) — when both sides emit the icon as a node it is still
//!   compared as a node; only the inline copy in leaf text/labels is
//!   dropped.
//! - Nodes with `visible == false` (and their subtrees) are filtered out
//!   before alignment: a widget mounted-but-hidden on one side and not
//!   mounted at all on the other is not a parity difference.
//! - Alignment matching runs in phases: key matches first, then leaf
//!   nodes with a unique non-empty text identity (normalized text,
//!   falling back to the normalized a11y label) within the same parent
//!   alignment and normalized kind, then the ordinal fallback encoded
//!   in the alignment id, then the cross-kind rescue pass. Text-first
//!   pairing keeps empty (textless, label-less) phantom siblings — a
//!   widget one backend mounts without content ahead of its
//!   text-bearing siblings — from stealing ordinal pairings: the empty
//!   nodes pair only in the ordinal phase (if at all) and otherwise
//!   stay honestly `extra_node`/`missing_node`, while the text-bearing
//!   counterparts pair by content. Alignment ids themselves are
//!   unchanged; text-first pairs are same-kind, so they are not
//!   reported as rescued `kind` mismatches.
//! - Anonymous `scroll` and kind-less (`node`) containers are
//!   transparent for parent alignment: descendants align against the
//!   nearest non-transparent ancestor, because the two engines wrap
//!   content in different scroll/card internals. The transparent nodes
//!   themselves are still aligned and compared.
//! - `text` is not compared for container nodes (nodes with snapshot
//!   children on either side): their text is a descendant join whose
//!   truncation differs per emitter, while leaf text is compared exactly.
//! - Tier-2 fields (`bg`, `fg`, `radius`, `opacity`) and `a11y.toggled` /
//!   `a11y.expanded` are only compared when both sides report a value: the
//!   emitters extract them from different sources (own-widget styles vs
//!   computed styles, semantics flags vs meta components), so a one-sided
//!   null means "not extracted", not "absent".
//! - `kind` mismatches are reported and counted but do not fail the diff
//!   unless `--strict-kind` is passed: kind is the emitter's native type
//!   name (identity comes from the alignment), and native names differ
//!   legitimately (`FilledButton` vs `button`). Provably equivalent
//!   framework-family name pairs are folded in `normalize_kind` (see
//!   its doc); remaining pairs stay reported.
//! - `--keyed-only` counts and reports only mismatches belonging to
//!   key-matched nodes: a `missing_node` only when its left payload has
//!   a non-null `key`, an `extra_node` only when its right payload has a
//!   non-null `key`, and a `field`/`kind` mismatch only when its
//!   alignment node id starts with `key:`. Callback mismatches are
//!   phase-level (they carry no node alignment) and are kept unchanged,
//!   as are the likewise non-node `missing_file`/`missing_phase`
//!   mismatches. Without the flag, counts are unchanged. The JSON
//!   summary records the mode as `keyed_only`.
//! - `--budget <path>` turns the comparison into a ratchet gate (see
//!   the `budget` submodule): after the normal comparison, failing
//!   mismatches are aggregated per suite — the snapshot document's
//!   `suite` field when available (both emitters write it), else the
//!   first path component of the file identity — and checked against
//!   a flat TOML map of suite caps plus an optional reserved `total`
//!   cap. `kind` mismatches are excluded unless `--strict-kind` is
//!   passed; under `--keyed-only` the budget applies to the
//!   keyed-only counts instead of the default counts. Each violation
//!   is printed as `parity-diff: budget exceeded: suite <name>
//!   <actual> > <budget>` (or `total` for the sum cap) and fails the
//!   run with exit code 1; a suite encountered by the run but absent
//!   from the budget file is a violation listing the suite (the
//!   ratchet must be explicit), even at zero. Within budget, a
//!   `--budget` run passes (exit 0) despite the mismatches it allows.
//!   `--write-budget <path>` instead writes the current per-suite
//!   failing counts (plus `total`) to a budget file and passes;
//!   neither flag combines with the other, and a run with load errors
//!   never writes a budget.
//! - The JSON summary always carries cause-cluster counters computed
//!   over the reported mismatches (i.e. the post-filter set under
//!   `--keyed-only`): `scroll_value_mismatches` counts `field`
//!   mismatches with field `value` whose node id contains `|scroll|`;
//!   `one_side_null_values` counts `field` mismatches with field
//!   `value` where exactly one side is null; `callback_bevy_extra`
//!   counts `callback` mismatches where the left callback summary's
//!   `callback` is present (non-null) and the right side's is null;
//!   `callback_bevy_missing` is the reverse (left null, right
//!   present); `callback_duplicate_index` counts `callback` mismatches
//!   whose field is `callbacks[<n>]` with n >= 1. Clusters overlap: one
//!   mismatch may count toward several of them.
//! - Missing optional node fields deserialize to their null/false
//!   defaults; present-but-wrongly-typed fields are parse errors.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod budget;
mod diff;
mod report;
mod values;

use crate::relative_key;
use budget::{
    aggregate_failing_by_suite, budget_violations, format_budget, load_budget, suite_for_snapshots,
};
use diff::{compute_alignments, diff_snapshots};
#[cfg(test)]
use diff::{normalize_kind, normalize_text};
use report::{build_json_report, failing_count, format_mismatch, keyed_only_visible, summary_line};
use values::{
    callback_to_value, colors_equal, node_to_value, opt_bool_value, opt_string_value, radii_equal,
    rect_to_value, rects_equal, values_equal,
};

const SNAPSHOT_SCHEMA: &str = "parity.snapshot/v1";
const USAGE: &str = "Usage: cargo run --quiet -p xtask -- parity-diff <left-dir> <right-dir> \
                     [--rect-eps=<f>] [--json=<path>] [--max-report=<n>] [--strict-kind] [--keyed-only] \
                     [--budget <path>] [--write-budget <path>]";
const DEFAULT_RECT_EPS: f64 = 1.5;
const DEFAULT_MAX_REPORT: usize = 100;
const VALUE_TOL: f64 = 0.002;
const SCROLL_VALUE_TOL: f64 = 2.0;
const COLOR_CHANNEL_TOL: i32 = 2;
const COLOR_ALPHA_TOL: i32 = 4;
const RADIUS_TOL: f64 = 1.5;
const OPACITY_TOL: f64 = 0.02;

// ── CLI ─────────────────────────────────────────────────────────────────────

/// Parsed command-line options for one `parity-diff` run.
#[derive(Debug, Clone)]
struct Cli {
    left: String,
    right: String,
    rect_eps: f64,
    max_report: usize,
    json_path: Option<PathBuf>,
    strict_kind: bool,
    keyed_only: bool,
    budget_path: Option<PathBuf>,
    write_budget_path: Option<PathBuf>,
}

/// Entry point for the `parity-diff` subcommand; `args` excludes the
/// subcommand name. Prints its own diagnostics and returns the exit code:
/// 0 clean, 1 mismatches (or collected load errors with at least one
/// compared pair), 2 usage/IO/load failure with nothing compared.
#[allow(
    clippy::redundant_pub_crate,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "unreachable_pub deny; CLI help/errors go to stdout/stderr"
)]
pub(super) fn run(args: &[String]) -> ExitCode {
    let cli = match parse_cli(args) {
        Ok(Some(cli)) => cli,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("parity-diff: {error}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run_with_cli(&cli) {
        Ok(code) => code,
        Err(error) => {
            print_failed(&error);
            ExitCode::from(2)
        }
    }
}

/// Prints a fatal error in the `parity-diff: FAILED: ...` form.
#[allow(clippy::print_stderr, reason = "CLI tool: fatal errors go to stderr")]
fn print_failed(message: &str) {
    eprintln!("parity-diff: FAILED: {message}");
}

/// Parses CLI arguments; `Ok(None)` means `--help` was requested.
fn parse_cli(args: &[String]) -> Result<Option<Cli>, String> {
    if args.len() == 1 && matches!(args[0].as_str(), "--help" | "-h" | "help") {
        return Ok(None);
    }
    let mut positionals: Vec<String> = Vec::new();
    let mut rect_eps = DEFAULT_RECT_EPS;
    let mut max_report = DEFAULT_MAX_REPORT;
    let mut json_path: Option<PathBuf> = None;
    let mut strict_kind = false;
    let mut keyed_only = false;
    let mut budget_path: Option<PathBuf> = None;
    let mut write_budget_path: Option<PathBuf> = None;
    let mut index = 0usize;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--strict-kind" {
            strict_kind = true;
        } else if arg == "--keyed-only" {
            keyed_only = true;
        } else if let Some(value) = arg.strip_prefix("--rect-eps=") {
            rect_eps = parse_rect_eps(value)?;
        } else if let Some(value) = arg.strip_prefix("--max-report=") {
            max_report = value
                .parse::<usize>()
                .map_err(|error| format!("invalid --max-report value `{value}`: {error}"))?;
        } else if let Some(value) = arg.strip_prefix("--json=") {
            if value.is_empty() {
                return Err("`--json` requires a non-empty path".to_owned());
            }
            json_path = Some(PathBuf::from(value));
        } else if arg == "--budget" || arg.starts_with("--budget=") {
            budget_path = Some(PathBuf::from(flag_value(args, &mut index, "--budget")?));
        } else if arg == "--write-budget" || arg.starts_with("--write-budget=") {
            write_budget_path = Some(PathBuf::from(flag_value(
                args,
                &mut index,
                "--write-budget",
            )?));
        } else if arg.starts_with('-') {
            return Err(format!("unknown flag `{arg}`"));
        } else {
            positionals.push(arg.clone());
        }
        index += 1;
    }
    if budget_path.is_some() && write_budget_path.is_some() {
        return Err("`--budget` and `--write-budget` cannot be combined".to_owned());
    }
    let [left, right] = positionals.as_slice() else {
        return Err(format!(
            "expected exactly 2 positional arguments, got {}",
            positionals.len()
        ));
    };
    let left = left.clone();
    let right = right.clone();
    Ok(Some(Cli {
        left,
        right,
        rect_eps,
        max_report,
        json_path,
        strict_kind,
        keyed_only,
        budget_path,
        write_budget_path,
    }))
}

/// Takes a flag's path value, either inline (`--flag=<path>`, already
/// stripped by the caller via `index` pointing at the flag) or as the
/// next argument (`--flag <path>`). Advances `index` past a separate
/// value token; the caller's loop increment moves past the flag.
fn flag_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    let current = &args[*index];
    if let Some(value) = current.strip_prefix(&format!("{flag}=")) {
        if value.is_empty() {
            return Err(format!("`{flag}` requires a non-empty path"));
        }
        return Ok(value.to_owned());
    }
    match args.get(*index + 1) {
        Some(value) if !value.starts_with('-') => {
            *index += 1;
            Ok(value.clone())
        }
        _ => Err(format!("`{flag}` requires a path")),
    }
}

/// Parses a `--rect-eps` value: a finite, non-negative tolerance.
fn parse_rect_eps(value: &str) -> Result<f64, String> {
    let parsed: f64 = value
        .parse()
        .map_err(|error| format!("invalid --rect-eps value `{value}`: {error}"))?;
    if !parsed.is_finite() || parsed < 0.0 {
        return Err(format!(
            "invalid --rect-eps value `{value}`: must be finite and >= 0"
        ));
    }
    Ok(parsed)
}

// ── Snapshot schema ─────────────────────────────────────────────────────────

// Only `schema`, `suite`, and `phases` are needed to diff: `suite`
// feeds the budget ratchet's per-suite aggregation (see the `budget`
// submodule). The remaining top-level metadata (backend/scenario/
// section/viewport/scroll_y) is ignored, so serde simply skips those
// JSON fields. An absent `suite` deserializes to the empty string and
// the budget falls back to the file identity's first path component.
/// One parsed `parity.snapshot/v1` document: its schema tag, suite name,
/// and the phases to diff.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Snapshot {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    suite: String,
    phases: Vec<Phase>,
}

/// One phase of a snapshot: its id, the action that produced it, the
/// node tree, and the callbacks recorded during it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_field_names, reason = "schema names this field `phase`")]
struct Phase {
    phase: String,
    action: String,
    nodes: Vec<Node>,
    callbacks: Vec<Callback>,
}

/// One widget node: identity (`key`, `kind`, `parent`), geometry, text,
/// accessibility and interaction state, plus the optional value and
/// tier-2 style fields that are compared with tolerances.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Node {
    key: Option<String>,
    kind: String,
    parent: Option<usize>,
    rect: Option<Rect>,
    visible: bool,
    text: Option<String>,
    a11y: A11y,
    interaction: Interaction,
    value: Option<Value>,
    bg: Option<String>,
    fg: Option<String>,
    radius: Option<Value>,
    opacity: Option<f64>,
}

/// A node's rectangle: position (`x`, `y`) and size (`w`, `h`).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Accessibility state of a node: its label, disabled/selected flags, and
/// the optional toggled/expanded values.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct A11y {
    label: Option<String>,
    disabled: bool,
    selected: bool,
    toggled: Option<bool>,
    expanded: Option<bool>,
}

/// Interaction state of a node; each flag is optional because an emitter
/// may not extract it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Interaction {
    hovered: Option<bool>,
    pressed: Option<bool>,
    focused: Option<bool>,
    dragged: Option<bool>,
}

/// One callback recorded in a phase: the event, the widget and key that
/// fired it, and its JSON value.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Callback {
    event: String,
    widget: Option<String>,
    key: Option<String>,
    value: Value,
}

// ── Mismatches & summary ────────────────────────────────────────────────────

/// One reported difference: its file/phase/node context, category,
/// optional field name, and the left/right JSON payloads.
#[derive(Debug, Clone, PartialEq)]
struct Mismatch {
    file: String,
    phase: Option<String>,
    node: Option<String>,
    category: String,
    field: Option<String>,
    left: Value,
    right: Value,
}

/// Result of comparing two snapshot trees: every mismatch, the compared
/// file and node counters, collected load errors, and the suite name per
/// file identity.
#[derive(Debug, Default)]
struct TreeDiff {
    mismatches: Vec<Mismatch>,
    files_compared: usize,
    nodes: usize,
    parse_errors: Vec<String>,
    /// Suite name per file identity encountered during the comparison
    /// (snapshot `suite` field, else first path component); feeds the
    /// budget ratchet's per-suite aggregation.
    file_suites: BTreeMap<String, String>,
}

/// Accumulates mismatches for one file, carrying the current
/// phase/node context so call sites stay one line each.
struct Reporter<'a> {
    file: &'a str,
    phase: Option<String>,
    node: Option<String>,
    out: &'a mut Vec<Mismatch>,
}

impl<'a> Reporter<'a> {
    /// Starts a reporter for `file` that appends mismatches to `out`.
    const fn new(file: &'a str, out: &'a mut Vec<Mismatch>) -> Self {
        Reporter {
            file,
            phase: None,
            node: None,
            out,
        }
    }

    /// Appends one mismatch carrying the current phase/node context.
    fn push(&mut self, category: &str, field: Option<String>, left: Value, right: Value) {
        self.out.push(Mismatch {
            file: self.file.to_owned(),
            phase: self.phase.clone(),
            node: self.node.clone(),
            category: category.to_owned(),
            field,
            left,
            right,
        });
    }

    /// Appends a `field` mismatch for a named field's left/right values.
    fn field(&mut self, field: &str, left: Value, right: Value) {
        self.push("field", Some(field.to_owned()), left, right);
    }
}

// ── Driving a comparison ────────────────────────────────────────────────────

/// Runs one comparison from parsed options: maps both sides, diffs the
/// trees, writes the optional JSON report, prints the summary and
/// mismatches, and applies the budget ratchet to pick the exit code.
#[allow(clippy::print_stdout, reason = "CLI tool: report is the stdout output")]
fn run_with_cli(cli: &Cli) -> Result<ExitCode, String> {
    let (left_map, left_kind) = side_map(&cli.left)?;
    let (right_map, right_kind) = side_map(&cli.right)?;
    let right_map = if left_kind == SideKind::File && right_kind == SideKind::File {
        pair_file_maps(&left_map, &right_map)?
    } else {
        right_map
    };
    let mut diff = compare_trees(&left_map, &right_map, cli.rect_eps);
    if cli.keyed_only {
        // Drop every mismatch that does not belong to a key-matched
        // node; callbacks (and missing files/phases) pass through.
        // The budget aggregation below then sees the keyed-only counts.
        diff.mismatches.retain(keyed_only_visible);
    }
    // Load the budget before reporting, so a missing/unreadable budget
    // file fails as a usage/IO error (exit 2 via the caller).
    let budget = cli
        .budget_path
        .as_ref()
        .map(|path| load_budget(path))
        .transpose()?;
    if let Some(json_path) = &cli.json_path {
        let report = build_json_report(&diff, cli.strict_kind, cli.keyed_only);
        let text = serde_json::to_string_pretty(&report)
            .map_err(|error| format!("failed to serialize JSON report: {error}"))?;
        fs::write(json_path, format!("{text}\n"))
            .map_err(|error| format!("failed to write {}: {error}", json_path.display()))?;
    }
    println!("{}", summary_line(&diff, cli.strict_kind, cli.keyed_only));
    for mismatch in diff.mismatches.iter().take(cli.max_report) {
        println!("  {}", format_mismatch(mismatch));
    }
    if diff.mismatches.len() > cli.max_report {
        println!("  ... and {} more", diff.mismatches.len() - cli.max_report);
    }
    for error in &diff.parse_errors {
        print_failed(error);
    }
    // Budget ratchet: `--write-budget` records the current per-suite
    // failing counts (never on a run with load errors, whose counts
    // would be incomplete); `--budget` checks them after the normal
    // reporting above. Both modes pass on the budget itself, so a
    // within-budget run exits 0 despite the mismatches it allows;
    // violations fail with the mismatch exit code (1).
    let mut violations: Vec<String> = Vec::new();
    if let Some(write_path) = &cli.write_budget_path {
        if diff.parse_errors.is_empty() {
            let counts = aggregate_failing_by_suite(&diff, cli.strict_kind);
            let text = format_budget(&counts);
            fs::write(write_path, text).map_err(|error| {
                format!(
                    "failed to write budget file {}: {error}",
                    write_path.display()
                )
            })?;
            println!("parity-diff: wrote budget to {}", write_path.display());
        }
    } else if let Some(budget) = &budget {
        let counts = aggregate_failing_by_suite(&diff, cli.strict_kind);
        violations = budget_violations(&counts, budget);
        for violation in &violations {
            println!("{violation}");
        }
    }
    if !diff.parse_errors.is_empty() && diff.files_compared == 0 {
        return Ok(ExitCode::from(2));
    }
    if !violations.is_empty() || !diff.parse_errors.is_empty() {
        return Ok(ExitCode::from(1));
    }
    if budget.is_some() || cli.write_budget_path.is_some() {
        return Ok(ExitCode::SUCCESS);
    }
    if failing_count(&diff.mismatches, cli.strict_kind) > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

/// Whether one CLI side is a single snapshot file or a directory of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SideKind {
    File,
    Dir,
}

/// Resolves one CLI side to an identity → path map: a single file maps
/// under its file name, a directory under paths relative to it (with
/// `/` separators) for every `snapshot.json` found recursively.
fn side_map(input: &str) -> Result<(BTreeMap<String, PathBuf>, SideKind), String> {
    let path = Path::new(input);
    if path.is_file() {
        let identity = path.file_name().map_or_else(
            || input.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        return Ok((
            BTreeMap::from([(identity, path.to_path_buf())]),
            SideKind::File,
        ));
    }
    if path.is_dir() {
        let mut map = BTreeMap::new();
        collect_snapshot_files(path, path, &mut map)?;
        return Ok((map, SideKind::Dir));
    }
    Err(format!(
        "input `{input}` does not exist or is neither a file nor a directory"
    ))
}

/// Two single-file sides pair-compare regardless of file name, under the
/// left file's name as the report identity.
fn pair_file_maps(
    left: &BTreeMap<String, PathBuf>,
    right: &BTreeMap<String, PathBuf>,
) -> Result<BTreeMap<String, PathBuf>, String> {
    match (left.first_key_value(), right.first_key_value()) {
        (Some((identity, _)), Some((_, path))) => {
            Ok(BTreeMap::from([(identity.clone(), path.clone())]))
        }
        _ => Err("snapshot file has no file name".to_owned()),
    }
}

/// Recursively collects every `*snapshot.json` below `dir` into `out`,
/// keyed by its identity relative to `root`.
fn collect_snapshot_files(
    root: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, PathBuf>,
) -> Result<(), String> {
    let read_dir = fs::read_dir(dir)
        .map_err(|error| format!("failed to read directory {}: {error}", dir.display()))?;
    for entry in read_dir {
        let entry = entry.map_err(|error| format!("failed to read {}: {error}", dir.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("stat {}: {error}", path.display()))?;
        if file_type.is_dir() {
            collect_snapshot_files(root, &path, out)?;
        } else if file_type.is_file()
            && entry
                .file_name()
                .to_string_lossy()
                .ends_with("snapshot.json")
        {
            out.insert(relative_key(root, &path), path);
        }
    }
    Ok(())
}

/// Compares two identity → path maps; files present on one side only are
/// `missing_file` mismatches, unloadable pairs contribute parse errors.
/// Every identity encountered records its suite for the budget
/// ratchet: from the snapshot documents' `suite` fields when they
/// load (left preferred over right), else the identity's first path
/// component. A one-sided file loads just its present side for this.
fn compare_trees(
    left: &BTreeMap<String, PathBuf>,
    right: &BTreeMap<String, PathBuf>,
    rect_eps: f64,
) -> TreeDiff {
    /// Records the budget suite for one file identity: the snapshot
    /// documents' `suite` field when available, else the path fallback.
    fn record_suite(
        diff: &mut TreeDiff,
        identity: &str,
        left_snap: Option<&Snapshot>,
        right_snap: Option<&Snapshot>,
    ) {
        let suite = suite_for_snapshots(
            left_snap.map(|snap| snap.suite.as_str()),
            right_snap.map(|snap| snap.suite.as_str()),
            identity,
        );
        diff.file_suites.insert(identity.to_owned(), suite);
    }

    let mut diff = TreeDiff::default();
    let identities: BTreeSet<String> = left.keys().chain(right.keys()).cloned().collect();
    for identity in &identities {
        match (left.get(identity), right.get(identity)) {
            (Some(left_path), None) => {
                record_suite(
                    &mut diff,
                    identity,
                    load_snapshot(left_path).ok().as_ref(),
                    None,
                );
                let mut reporter = Reporter::new(identity, &mut diff.mismatches);
                let value = Value::String(left_path.to_string_lossy().into_owned());
                reporter.push("missing_file", None, value, Value::Null);
            }
            (None, Some(right_path)) => {
                record_suite(
                    &mut diff,
                    identity,
                    None,
                    load_snapshot(right_path).ok().as_ref(),
                );
                let mut reporter = Reporter::new(identity, &mut diff.mismatches);
                let value = Value::String(right_path.to_string_lossy().into_owned());
                reporter.push("missing_file", None, Value::Null, value);
            }
            (Some(left_path), Some(right_path)) => {
                match (load_snapshot(left_path), load_snapshot(right_path)) {
                    (Ok(left_snap), Ok(right_snap)) => {
                        record_suite(&mut diff, identity, Some(&left_snap), Some(&right_snap));
                        match diff_snapshots(identity, &left_snap, &right_snap, rect_eps) {
                            Ok((new_mismatches, new_nodes)) => {
                                diff.files_compared += 1;
                                diff.nodes += new_nodes;
                                diff.mismatches.extend(new_mismatches);
                            }
                            Err(error) => {
                                diff.parse_errors.push(format!("{identity}: {error}"));
                            }
                        }
                    }
                    (Err(error), Ok(right_snap)) => {
                        record_suite(&mut diff, identity, None, Some(&right_snap));
                        diff.parse_errors.push(error);
                    }
                    (Ok(left_snap), Err(error)) => {
                        record_suite(&mut diff, identity, Some(&left_snap), None);
                        diff.parse_errors.push(error);
                    }
                    (Err(left_error), Err(right_error)) => {
                        record_suite(&mut diff, identity, None, None);
                        diff.parse_errors.push(left_error);
                        diff.parse_errors.push(right_error);
                    }
                }
            }
            (None, None) => {}
        }
    }
    diff
}

/// Reads and parses one snapshot file, prefixing errors with its path.
fn load_snapshot(path: &Path) -> Result<Snapshot, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    parse_snapshot_text(&text).map_err(|error| format!("{}: {error}", path.display()))
}

/// Parses snapshot JSON, checks the schema tag, validates each phase's
/// parent graph, and drops invisible nodes.
fn parse_snapshot_text(text: &str) -> Result<Snapshot, String> {
    let mut snapshot: Snapshot = serde_json::from_str(text)
        .map_err(|error| format!("failed to parse snapshot JSON: {error}"))?;
    if !snapshot.schema.is_empty() && snapshot.schema != SNAPSHOT_SCHEMA {
        return Err(format!(
            "unsupported snapshot schema `{}` (expected {SNAPSHOT_SCHEMA})",
            snapshot.schema
        ));
    }
    for phase in &mut snapshot.phases {
        // Validate the raw parent graph first (index range + cycles),
        // then drop invisible subtrees and remap parent indexes onto the
        // nearest surviving ancestor.
        compute_alignments(&phase.nodes)
            .map_err(|error| format!("phase `{}`: {error}", phase.phase))?;
        phase.nodes = filter_invisible(std::mem::take(&mut phase.nodes));
    }
    Ok(snapshot)
}

/// Drops nodes with `visible == false`, reparenting kept nodes to their
/// nearest kept ancestor. Emitters report effective visibility (including
/// ancestors), so a hidden subtree drops out entirely.
fn filter_invisible(nodes: Vec<Node>) -> Vec<Node> {
    let parents: Vec<Option<usize>> = nodes.iter().map(|node| node.parent).collect();
    let mut remapped: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut kept: Vec<Node> = Vec::with_capacity(nodes.len());
    for (index, mut node) in nodes.into_iter().enumerate() {
        if !node.visible {
            continue;
        }
        // Walk the original parent chain to the nearest kept ancestor.
        // Parent indexes were validated (in range, acyclic) beforehand.
        let mut ancestor = parents[index];
        while let Some(p) = ancestor {
            if remapped[p].is_some() {
                break;
            }
            ancestor = parents[p];
        }
        node.parent = ancestor.and_then(|p| remapped[p]);
        remapped[index] = Some(kept.len());
        kept.push(node);
    }
    kept
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::similar_names,
    reason = "unit tests build fixture snapshots and assert on diffs; unwraps and \
              assertion failures are test failures, not production panics"
)]
mod tests {
    use super::{
        TreeDiff, compare_trees, diff_snapshots, normalize_kind, normalize_text, parse_cli,
        parse_snapshot_text,
    };
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(tag: &str) -> Self {
            loop {
                let sequence = TEMP_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
                let path = std::env::temp_dir().join(format!(
                    "bevy-ui-kit-parity-diff-{tag}-{}-{sequence}",
                    std::process::id()
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self { path },
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("failed to create temp dir {}: {error}", path.display()),
                }
            }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn node_value(
        key: Option<&str>,
        kind: &str,
        parent: Option<usize>,
        text: Option<&str>,
    ) -> Value {
        json!({
            "key": key,
            "kind": kind,
            "parent": parent,
            "rect": {"x": 0, "y": 0, "w": 10, "h": 10},
            "visible": true,
            "text": text,
            "a11y": {"label": null, "disabled": false, "selected": false,
                     "toggled": null, "expanded": null},
            "interaction": {"hovered": null, "pressed": null,
                            "focused": null, "dragged": null},
            "value": null,
            "bg": null,
            "fg": null,
            "radius": null,
            "opacity": null,
        })
    }

    fn snapshot_value(nodes: Vec<Value>, callbacks: Vec<Value>) -> Value {
        json!({
            "schema": "parity.snapshot/v1",
            "backend": "bevy",
            "suite": "suite",
            "scenario": "scenario",
            "section": null,
            "viewport": {"width": 1280, "height": 900, "device_pixel_ratio": 1},
            "scroll_y": 0,
            "phases": [{
                "phase": "initial",
                "action": "mount",
                "nodes": nodes,
                "callbacks": callbacks,
            }],
        })
    }

    fn diff_values(left: &Value, right: &Value) -> Vec<super::Mismatch> {
        let left_snap = parse_snapshot_text(&serde_json::to_string(left).unwrap()).unwrap();
        let right_snap = parse_snapshot_text(&serde_json::to_string(right).unwrap()).unwrap();
        diff_snapshots("test.snapshot.json", &left_snap, &right_snap, 1.5)
            .unwrap()
            .0
    }

    fn categories(mismatches: &[super::Mismatch]) -> Vec<&str> {
        mismatches
            .iter()
            .map(|mismatch| mismatch.category.as_str())
            .collect()
    }

    /// Anonymous button leaf under the keyed root at index 0, at rect x.
    fn button_at(kind: &str, text: Option<&str>, x: i32) -> Value {
        let mut node = node_value(None, kind, Some(0), text);
        node["rect"]["x"] = json!(x);
        node
    }

    #[test]
    fn identical_snapshots_have_no_mismatches() {
        let nodes = vec![
            node_value(Some("root"), "Md3RootWidget", None, None),
            node_value(None, "Md3ButtonWidget", Some(0), Some("Save")),
        ];
        let callbacks = vec![json!({
            "event": "tap", "widget": "save_button", "key": "save", "value": 1,
        })];
        let left = snapshot_value(nodes.clone(), callbacks.clone());
        let right = snapshot_value(nodes, callbacks);
        assert_eq!(diff_values(&left, &right), Vec::new());
    }

    #[test]
    fn key_matched_rect_within_and_over_tolerance() {
        let mut left_node = node_value(Some("box"), "Box", None, None);
        left_node["rect"]["x"] = json!(0.0);
        let mut within = node_value(Some("box"), "Box", None, None);
        within["rect"]["x"] = json!(1.0);
        let left = snapshot_value(vec![left_node.clone()], vec![]);
        let right_within = snapshot_value(vec![within], vec![]);
        assert!(
            diff_values(&left, &right_within).is_empty(),
            "within rectEps"
        );

        let mut over = node_value(Some("box"), "Box", None, None);
        over["rect"]["x"] = json!(2.0);
        let right_over = snapshot_value(vec![over], vec![]);
        let mismatches = diff_values(&left, &right_over);
        assert_eq!(categories(&mismatches), ["field"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("rect"));
        assert_eq!(mismatches[0].node.as_deref(), Some("key:box"));
    }

    #[test]
    fn missing_and_extra_nodes_are_reported() {
        let present = node_value(Some("only"), "Box", None, None);
        let left = snapshot_value(vec![present.clone()], vec![]);
        let right = snapshot_value(vec![], vec![]);
        let mismatches = diff_values(&left, &right);
        assert_eq!(categories(&mismatches), ["missing_node"]);
        assert_eq!(mismatches[0].node.as_deref(), Some("key:only"));

        let left_empty = snapshot_value(vec![], vec![]);
        let right_present = snapshot_value(vec![present], vec![]);
        let mismatches = diff_values(&left_empty, &right_present);
        assert_eq!(categories(&mismatches), ["extra_node"]);
    }

    #[test]
    fn anon_fallback_alignment_uses_parent_kind_and_ordinal() {
        let root = node_value(Some("root"), "Md3RootWidget", None, None);
        let mut first_left = node_value(None, "Md3ButtonWidget", Some(0), Some("OK"));
        let mut second_left = node_value(None, "Md3ButtonWidget", Some(0), Some("OK"));
        first_left["rect"]["x"] = json!(0.0);
        second_left["rect"]["x"] = json!(20.0);
        let mut first_right = node_value(None, "button", Some(0), Some("OK"));
        let mut second_right = node_value(None, "button", Some(0), Some("OK"));
        first_right["rect"]["x"] = json!(0.5);
        second_right["rect"]["x"] = json!(40.0);
        let left = snapshot_value(vec![root.clone(), first_left, second_left], vec![]);
        let right = snapshot_value(vec![root, first_right, second_right], vec![]);
        let mismatches = diff_values(&left, &right);
        assert_eq!(categories(&mismatches), ["field"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("rect"));
        assert_eq!(
            mismatches[0].node.as_deref(),
            Some("anon:key:root|button|1"),
            "the second anonymous sibling aligns by ordinal"
        );
    }

    #[test]
    fn rescue_pass_reports_kind_mismatch_instead_of_missing_and_extra() {
        let left = snapshot_value(
            vec![node_value(
                None,
                "Md3FilledButtonWidget",
                None,
                Some("Save"),
            )],
            vec![],
        );
        let right = snapshot_value(
            vec![node_value(None, "CupertinoSwitch", None, Some("Save"))],
            vec![],
        );
        let mismatches = diff_values(&left, &right);
        assert_eq!(categories(&mismatches), ["kind"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("kind"));
        assert_eq!(
            mismatches[0].left,
            json!("Md3FilledButtonWidget"),
            "left kind from the rescue pair"
        );
    }

    #[test]
    fn phantom_empty_buttons_do_not_steal_text_pairings() {
        // The Flutter snapshot of `cupertino_text_field_entry` mounts
        // two empty CupertinoButton phantoms (44x46, no text/label)
        // ahead of the real Cut/Copy/Paste toolbar buttons. With the
        // same normalized kind on both sides, ordinal pairing alone
        // would pair Cut/Copy with the phantoms and Paste with Cut.
        let root = node_value(Some("root"), "Md3RootWidget", None, None);
        let left = snapshot_value(
            vec![
                root.clone(),
                button_at("cupertino_button", Some("Cut"), 100),
                button_at("cupertino_button", Some("Copy"), 200),
                button_at("cupertino_button", Some("Paste"), 300),
            ],
            vec![],
        );
        let right = snapshot_value(
            vec![
                root,
                button_at("CupertinoButton", None, 0),
                button_at("CupertinoButton", None, 0),
                button_at("CupertinoButton", Some("Cut"), 100),
                button_at("CupertinoButton", Some("Copy"), 200),
                button_at("CupertinoButton", Some("Paste"), 300),
            ],
            vec![],
        );
        let mismatches = diff_values(&left, &right);
        assert_eq!(
            categories(&mismatches),
            ["extra_node", "extra_node"],
            "real buttons pair by text (no field/kind mismatches); \
             only the phantoms are extra"
        );
        assert_eq!(
            mismatches[0].node.as_deref(),
            Some("anon:key:root|button|0"),
            "first phantom keeps its right-side ordinal"
        );
        assert_eq!(
            mismatches[1].node.as_deref(),
            Some("anon:key:root|button|1"),
            "second phantom keeps its right-side ordinal"
        );
    }

    #[test]
    fn phantom_empty_left_buttons_do_not_steal_text_pairings() {
        // Mirror image: phantoms on the left stay `missing_node` and
        // the text-bearing buttons still pair by content.
        let root = node_value(Some("root"), "Md3RootWidget", None, None);
        let left = snapshot_value(
            vec![
                root.clone(),
                button_at("cupertino_button", None, 0),
                button_at("cupertino_button", None, 0),
                button_at("cupertino_button", Some("Cut"), 100),
                button_at("cupertino_button", Some("Copy"), 200),
                button_at("cupertino_button", Some("Paste"), 300),
            ],
            vec![],
        );
        let right = snapshot_value(
            vec![
                root,
                button_at("CupertinoButton", Some("Cut"), 100),
                button_at("CupertinoButton", Some("Copy"), 200),
                button_at("CupertinoButton", Some("Paste"), 300),
            ],
            vec![],
        );
        let mismatches = diff_values(&left, &right);
        assert_eq!(
            categories(&mismatches),
            ["missing_node", "missing_node"],
            "real buttons pair by text; only the phantoms are missing"
        );
        assert_eq!(
            mismatches[0].node.as_deref(),
            Some("anon:key:root|button|0")
        );
        assert_eq!(
            mismatches[1].node.as_deref(),
            Some("anon:key:root|button|1")
        );
    }

    #[test]
    fn text_first_pairing_needs_a_unique_identity() {
        // Duplicate identity text on one side makes the text-first
        // pairing ambiguous, so the ordinal fallback applies unchanged:
        // the first OK still pairs with the empty sibling.
        let root = node_value(Some("root"), "Md3RootWidget", None, None);
        let left = snapshot_value(
            vec![
                root.clone(),
                button_at("Md3ButtonWidget", Some("OK"), 0),
                button_at("Md3ButtonWidget", Some("OK"), 20),
            ],
            vec![],
        );
        let right = snapshot_value(
            vec![
                root,
                button_at("button", None, 0),
                button_at("button", Some("OK"), 20),
            ],
            vec![],
        );
        let mismatches = diff_values(&left, &right);
        assert_eq!(categories(&mismatches), ["field", "field"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("text"));
        assert_eq!(mismatches[1].field.as_deref(), Some("a11y.label"));
        for mismatch in &mismatches {
            assert_eq!(
                mismatch.node.as_deref(),
                Some("anon:key:root|button|0"),
                "duplicate texts keep ordinal pairing"
            );
        }
    }

    #[test]
    fn swapped_text_bearing_siblings_pair_by_text() {
        // Content identity beats document order for unique leaf texts:
        // rects follow the text, so a correct pairing is mismatch-free.
        let root = node_value(Some("root"), "Md3RootWidget", None, None);
        let left = snapshot_value(
            vec![
                root.clone(),
                button_at("Md3ButtonWidget", Some("Alpha"), 0),
                button_at("Md3ButtonWidget", Some("Beta"), 100),
            ],
            vec![],
        );
        let right = snapshot_value(
            vec![
                root,
                button_at("button", Some("Beta"), 100),
                button_at("button", Some("Alpha"), 0),
            ],
            vec![],
        );
        assert_eq!(diff_values(&left, &right), Vec::new());
    }

    #[test]
    fn label_only_leaf_pairs_by_label_identity() {
        // A leaf with no text but an a11y label carries identity via
        // the label: it pairs with the text-bearing counterpart ahead
        // of the phantom, leaving only the honest text-field diff
        // (label-only vs text-only) and the phantom extra node.
        let root = node_value(Some("root"), "Md3RootWidget", None, None);
        let mut labelled = button_at("Md3ButtonWidget", None, 10);
        labelled["a11y"]["label"] = json!("Search");
        let left = snapshot_value(vec![root.clone(), labelled], vec![]);
        let right = snapshot_value(
            vec![
                root,
                button_at("button", None, 0),
                button_at("button", Some("Search"), 10),
            ],
            vec![],
        );
        let mismatches = diff_values(&left, &right);
        assert_eq!(categories(&mismatches), ["field", "extra_node"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("text"));
        assert_eq!(
            mismatches[0].node.as_deref(),
            Some("anon:key:root|button|0"),
            "the label-bearing leaf pairs with the Search counterpart"
        );
        assert_eq!(
            mismatches[1].node.as_deref(),
            Some("anon:key:root|button|0"),
            "the phantom is the right-side ordinal-0 button"
        );
    }

    #[test]
    fn private_use_glyphs_normalize_away() {
        // Cupertino text-field leaf text carries icon-font glyphs
        // inline on the Bevy side only; both sides normalize equally.
        assert_eq!(
            normalize_text(Some("\u{f47d} Type something \u{f404}")),
            "Type something"
        );
        assert_eq!(normalize_text(Some("Type something")), "Type something");
        // Attached and boundary codepoints drop too; PUA-only is empty.
        assert_eq!(normalize_text(Some("\u{e000}Search\u{f8ff}")), "Search");
        assert_eq!(normalize_text(Some("\u{f53d}")), "");
        assert_eq!(normalize_text(Some("\u{f4c4} \u{f53d}")), "");
        // Diff level: a keyed leaf whose texts differ only by PUA
        // glyphs produces neither a text nor an a11y.label mismatch.
        let left = snapshot_value(
            vec![node_value(
                Some("cupertino.textField"),
                "text-field",
                None,
                Some("\u{f47d} Type something \u{f404} "),
            )],
            vec![],
        );
        let right = snapshot_value(
            vec![node_value(
                Some("cupertino.textField"),
                "text-field",
                None,
                Some("Type something"),
            )],
            vec![],
        );
        assert_eq!(diff_values(&left, &right), Vec::new());
    }

    #[test]
    fn private_use_stripping_leaves_other_text_unchanged() {
        // Codepoints just outside the BMP Private Use Area survive.
        assert_eq!(
            normalize_text(Some("a\u{d7ff}b\u{f900}c")),
            "a\u{d7ff}b\u{f900}c"
        );
        // Ordinary text is untouched apart from whitespace collapsing.
        assert_eq!(
            normalize_text(Some("  Type   something\there ")),
            "Type something here"
        );
        // The pre-existing leading status-glyph stripping still applies,
        // alone and combined with PUA glyphs.
        assert_eq!(normalize_text(Some("● Leading icon")), "Leading icon");
        assert_eq!(normalize_text(Some("○Checked")), "Checked");
        assert_eq!(
            normalize_text(Some("\u{f47d}● Leading icon")),
            "Leading icon"
        );
        assert_eq!(normalize_text(None), "");
    }

    #[test]
    fn documented_kind_name_aliases_normalize_together() {
        // Bevy `dropdown` (Md3DropdownMenuState) vs Flutter
        // `DropdownMenu<String>` widget type name.
        assert_eq!(normalize_kind("DropdownMenu<String>"), "dropdown");
        assert_eq!(
            normalize_kind("DropdownMenu<String>"),
            normalize_kind("dropdown")
        );
        // Bevy Cupertino search field reports `text-field` (its state
        // is CupertinoTextFieldState); Flutter reports the
        // CupertinoSearchTextField widget type name.
        assert_eq!(
            normalize_kind("CupertinoSearchTextField"),
            normalize_kind("text-field")
        );
        // The Flutter gallery root's RepaintBoundary joins the
        // wildcard wrapper group of Bevy's `node` root container.
        assert_eq!(normalize_kind("RepaintBoundary"), normalize_kind("node"));
        // WP-J specific-name aliases: Flutter `TabBar` folds to the
        // Bevy tab strip's `tabs` kind (both spellings, so an emitter
        // rename to `tabbar` stays aliased), while individual `Tab`
        // nodes keep their own `tab` kind.
        assert_eq!(normalize_kind("TabBar"), "tabs");
        assert_eq!(normalize_kind("TabBar"), normalize_kind("tabs"));
        assert_eq!(normalize_kind("tabbar"), normalize_kind("tabs"));
        assert_eq!(normalize_kind("Tab"), "tab");
        assert_ne!(normalize_kind("Tab"), normalize_kind("tabs"));
        // The Flutter gallery-private `_ContainmentStage` wrapper
        // joins the wildcard group of Bevy's plain stage `node`.
        assert_eq!(normalize_kind("_ContainmentStage"), normalize_kind("node"));
        assert_eq!(normalize_kind("_ContainmentStage"), "");
        // Everything else from the A2 list stays unaliased.
        assert_ne!(normalize_kind("node"), normalize_kind("Text"));
        assert_ne!(normalize_kind("carousel"), normalize_kind("SizedBox"));
        assert_ne!(normalize_kind("stepper"), normalize_kind("KeyedSubtree"));
        assert_ne!(normalize_kind("node"), normalize_kind("GestureDetector"));
        // Diff level: each alias pair key-matched on one parity key
        // reports no kind mismatch.
        for (left_kind, right_kind) in [
            ("dropdown", "DropdownMenu<String>"),
            ("text-field", "CupertinoSearchTextField"),
            ("node", "RepaintBoundary"),
            ("tabs", "TabBar"),
            ("tabbar", "TabBar"),
            ("node", "_ContainmentStage"),
        ] {
            let left = snapshot_value(
                vec![node_value(Some("w"), left_kind, None, Some("Same"))],
                vec![],
            );
            let right = snapshot_value(
                vec![node_value(Some("w"), right_kind, None, Some("Same"))],
                vec![],
            );
            assert!(
                diff_values(&left, &right).is_empty(),
                "{left_kind} vs {right_kind} must not report a kind mismatch"
            );
        }
    }

    #[test]
    fn color_tolerance_allows_small_channel_differences() {
        let mut left_node = node_value(Some("box"), "Box", None, None);
        left_node["bg"] = json!("#102030FF");
        let mut within = node_value(Some("box"), "Box", None, None);
        within["bg"] = json!("#112030FF");
        let left = snapshot_value(vec![left_node.clone()], vec![]);
        let right_within = snapshot_value(vec![within], vec![]);
        assert!(
            diff_values(&left, &right_within).is_empty(),
            "channel diff 1 <= tol 2"
        );

        let mut over = node_value(Some("box"), "Box", None, None);
        over["bg"] = json!("#132030FF");
        let right_over = snapshot_value(vec![over], vec![]);
        let mismatches = diff_values(&left, &right_over);
        assert_eq!(categories(&mismatches), ["field"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("bg"));
    }

    #[test]
    fn callback_sequence_divergence_is_reported_once() {
        let tap = json!({"event": "tap", "widget": "save_button", "key": null, "value": 1});
        let tap_changed = json!({"event": "tap", "widget": "save_button", "key": null, "value": 2});
        let left = snapshot_value(vec![], vec![tap.clone(), tap.clone()]);
        let right = snapshot_value(vec![], vec![tap.clone()]);
        let mismatches = diff_values(&left, &right);
        assert_eq!(categories(&mismatches), ["callback"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("callbacks[1]"));

        let right_changed = snapshot_value(vec![], vec![tap_changed]);
        let left_alone = snapshot_value(vec![], vec![tap]);
        let mismatches = diff_values(&left_alone, &right_changed);
        assert_eq!(categories(&mismatches), ["callback"]);
        assert_eq!(mismatches[0].field.as_deref(), Some("callbacks[0]"));
    }

    #[test]
    fn missing_file_is_a_mismatch_not_a_parse_error() {
        let left_dir = TempDirGuard::new("left");
        let snapshot = snapshot_value(vec![], vec![]);
        let left_file = left_dir.path.join("only.snapshot.json");
        fs::write(&left_file, serde_json::to_string(&snapshot).unwrap()).unwrap();
        let left_map = BTreeMap::from([("only.snapshot.json".to_owned(), left_file)]);
        let right_map: BTreeMap<String, PathBuf> = BTreeMap::new();
        let diff: TreeDiff = compare_trees(&left_map, &right_map, 1.5);
        assert_eq!(diff.files_compared, 0);
        assert!(diff.parse_errors.is_empty(), "{:?}", diff.parse_errors);
        assert_eq!(categories(&diff.mismatches), ["missing_file"]);
        assert_eq!(diff.mismatches[0].file, "only.snapshot.json");
    }

    #[test]
    fn cli_rejects_unknown_flags_and_bad_arity() {
        let args: Vec<String> = vec!["left".to_owned(), "right".to_owned(), "--bogus".to_owned()];
        assert!(parse_cli(&args).is_err());
        let args: Vec<String> = vec!["only-one".to_owned()];
        assert!(parse_cli(&args).is_err());
        let args: Vec<String> = vec!["--help".to_owned()];
        assert!(parse_cli(&args).unwrap().is_none());
    }

    fn keyed_filtered(mismatches: Vec<super::Mismatch>) -> Vec<super::Mismatch> {
        let mut mismatches = mismatches;
        mismatches.retain(super::report::keyed_only_visible);
        mismatches
    }

    fn literal_mismatch(
        category: &str,
        node: Option<&str>,
        field: Option<&str>,
        left: Value,
        right: Value,
    ) -> super::Mismatch {
        super::Mismatch {
            file: "test.snapshot.json".to_owned(),
            phase: Some("initial".to_owned()),
            node: node.map(str::to_owned),
            category: category.to_owned(),
            field: field.map(str::to_owned),
            left,
            right,
        }
    }

    fn tree_diff(mismatches: Vec<super::Mismatch>) -> TreeDiff {
        TreeDiff {
            mismatches,
            files_compared: 1,
            nodes: 1,
            parse_errors: Vec::new(),
            file_suites: BTreeMap::new(),
        }
    }

    #[test]
    fn cli_keyed_only_defaults_off_and_parses() {
        let args: Vec<String> = vec!["left".to_owned(), "right".to_owned()];
        let cli_default = parse_cli(&args).unwrap().unwrap();
        assert!(!cli_default.keyed_only);
        let args: Vec<String> = vec![
            "left".to_owned(),
            "--keyed-only".to_owned(),
            "right".to_owned(),
        ];
        let cli_keyed = parse_cli(&args).unwrap().unwrap();
        assert!(cli_keyed.keyed_only);
    }

    fn budget_cli(left: &std::path::Path, right: &std::path::Path) -> super::Cli {
        super::Cli {
            left: left.to_string_lossy().into_owned(),
            right: right.to_string_lossy().into_owned(),
            rect_eps: 1.5,
            max_report: 0,
            json_path: None,
            strict_kind: false,
            keyed_only: false,
            budget_path: None,
            write_budget_path: None,
        }
    }

    #[test]
    fn cli_budget_flags_parse_space_and_equals_forms() {
        let parse = |extra: &[&str]| {
            let mut args: Vec<String> = vec!["left".to_owned(), "right".to_owned()];
            args.extend(extra.iter().map(|arg| (*arg).to_owned()));
            parse_cli(&args).unwrap().unwrap()
        };
        let cli = parse(&[]);
        assert!(cli.budget_path.is_none() && cli.write_budget_path.is_none());
        let cli = parse(&["--budget", "parity-budget.toml"]);
        assert_eq!(cli.budget_path, Some(PathBuf::from("parity-budget.toml")));
        let cli = parse(&["--budget=parity-budget.toml"]);
        assert_eq!(cli.budget_path, Some(PathBuf::from("parity-budget.toml")));
        let cli = parse(&["--write-budget", "parity-budget.toml"]);
        assert_eq!(
            cli.write_budget_path,
            Some(PathBuf::from("parity-budget.toml"))
        );
        // Missing values and combining the two modes are usage errors.
        let args: Vec<String> = vec!["left".to_owned(), "right".to_owned(), "--budget".to_owned()];
        assert!(parse_cli(&args).is_err());
        let args: Vec<String> = vec![
            "left".to_owned(),
            "right".to_owned(),
            "--budget".to_owned(),
            "a.toml".to_owned(),
            "--write-budget".to_owned(),
            "b.toml".to_owned(),
        ];
        assert!(parse_cli(&args).is_err());
    }

    #[test]
    fn budget_aggregation_uses_document_suite_then_path_fallback() {
        fn write_snapshot(guard: &TempDirGuard, rel: &str, snapshot: &Value) -> PathBuf {
            let dest = guard.path.join(rel);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(&dest, serde_json::to_string(snapshot).unwrap()).unwrap();
            dest
        }
        fn rect_mismatch(x_left: f64, x_right: f64) -> (Value, Value) {
            let mut left_node = node_value(Some("box"), "Box", None, None);
            left_node["rect"]["x"] = json!(x_left);
            let mut right_node = node_value(Some("box"), "Box", None, None);
            right_node["rect"]["x"] = json!(x_right);
            (
                snapshot_value(vec![left_node], vec![]),
                snapshot_value(vec![right_node], vec![]),
            )
        }

        let left_dir = TempDirGuard::new("budget-left");
        let right_dir = TempDirGuard::new("budget-right");

        // Document `suite` wins over the identity's first component
        // (`zzz_path`); the keyed kind pair below is non-failing by
        // default and failing under `--strict-kind`.
        let (mut left_doc, mut right_doc) = rect_mismatch(0.0, 99.0);
        left_doc["suite"] = json!("actions");
        right_doc["suite"] = json!("actions");
        let left_w = node_value(Some("w"), "Box", None, None);
        let right_w = node_value(Some("w"), "OtherKind", None, None);
        left_doc["phases"][0]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(left_w);
        right_doc["phases"][0]["nodes"]
            .as_array_mut()
            .unwrap()
            .push(right_w);

        // No `suite` field at all: fall back to the first component.
        let (mut left_fallback, mut right_fallback) = rect_mismatch(0.0, 99.0);
        left_fallback.as_object_mut().unwrap().remove("suite");
        right_fallback.as_object_mut().unwrap().remove("suite");

        // Identical snapshots in a third suite: zero, but present.
        let clean = node_value(Some("box"), "Box", None, None);
        let mut left_clean = snapshot_value(vec![clean.clone()], vec![]);
        left_clean["suite"] = json!("navigation");
        let mut right_clean = snapshot_value(vec![clean], vec![]);
        right_clean["suite"] = json!("navigation");

        let left_map = BTreeMap::from([
            (
                "zzz_path/doc.snapshot.json".to_owned(),
                write_snapshot(&left_dir, "zzz_path/doc.snapshot.json", &left_doc),
            ),
            (
                "containment/fallback.snapshot.json".to_owned(),
                write_snapshot(
                    &left_dir,
                    "containment/fallback.snapshot.json",
                    &left_fallback,
                ),
            ),
            (
                "aaa_path/clean.snapshot.json".to_owned(),
                write_snapshot(&left_dir, "aaa_path/clean.snapshot.json", &left_clean),
            ),
        ]);
        let right_map = BTreeMap::from([
            (
                "zzz_path/doc.snapshot.json".to_owned(),
                write_snapshot(&right_dir, "zzz_path/doc.snapshot.json", &right_doc),
            ),
            (
                "containment/fallback.snapshot.json".to_owned(),
                write_snapshot(
                    &right_dir,
                    "containment/fallback.snapshot.json",
                    &right_fallback,
                ),
            ),
            (
                "aaa_path/clean.snapshot.json".to_owned(),
                write_snapshot(&right_dir, "aaa_path/clean.snapshot.json", &right_clean),
            ),
        ]);
        let diff = compare_trees(&left_map, &right_map, 1.5);
        assert!(diff.parse_errors.is_empty(), "{:?}", diff.parse_errors);
        assert_eq!(
            super::budget::aggregate_failing_by_suite(&diff, false),
            BTreeMap::from([
                ("actions".to_owned(), 1),
                ("containment".to_owned(), 1),
                ("navigation".to_owned(), 0),
            ])
        );
        assert_eq!(
            super::budget::aggregate_failing_by_suite(&diff, true),
            BTreeMap::from([
                ("actions".to_owned(), 2),
                ("containment".to_owned(), 1),
                ("navigation".to_owned(), 0),
            ])
        );
    }

    #[test]
    fn budget_write_then_read_passes_and_tampering_fails() {
        let left_dir = TempDirGuard::new("budget-cli-left");
        let right_dir = TempDirGuard::new("budget-cli-right");
        let budget_dir = TempDirGuard::new("budget-cli-file");
        let mut left_node = node_value(Some("box"), "Box", None, None);
        left_node["rect"]["x"] = json!(0.0);
        let mut right_node = node_value(Some("box"), "Box", None, None);
        right_node["rect"]["x"] = json!(99.0);
        for (guard, snap) in [
            (&left_dir, snapshot_value(vec![left_node], vec![])),
            (&right_dir, snapshot_value(vec![right_node], vec![])),
        ] {
            let scenario = guard.path.join("scenario");
            fs::create_dir_all(&scenario).unwrap();
            fs::write(
                scenario.join("snapshot.json"),
                serde_json::to_string(&snap).unwrap(),
            )
            .unwrap();
        }
        let budget_file = budget_dir.path.join("parity-budget.toml");
        let mut cli = budget_cli(&left_dir.path, &right_dir.path);

        // --write-budget records the one failing field mismatch in
        // the document suite (`suite` from the fixtures) and passes.
        cli.write_budget_path = Some(budget_file.clone());
        assert_eq!(
            super::run_with_cli(&cli).unwrap(),
            std::process::ExitCode::SUCCESS
        );
        let written = fs::read_to_string(&budget_file).unwrap();
        assert_eq!(
            super::budget::parse_budget_text(&written).unwrap(),
            BTreeMap::from([("suite".to_owned(), 1), ("total".to_owned(), 1)])
        );

        // Reading the written budget back passes (exit 0) even though
        // the mismatch itself remains: the budget is the gate.
        cli.write_budget_path = None;
        cli.budget_path = Some(budget_file.clone());
        assert_eq!(
            super::run_with_cli(&cli).unwrap(),
            std::process::ExitCode::SUCCESS
        );

        // Tampered down: the same mismatch now exceeds the budget and
        // fails with the mismatch exit code.
        fs::write(&budget_file, "suite = 0\ntotal = 1\n").unwrap();
        assert_eq!(
            super::run_with_cli(&cli).unwrap(),
            std::process::ExitCode::FAILURE
        );
        // A budget missing the suite entry entirely also fails.
        fs::write(&budget_file, "total = 99\n").unwrap();
        assert_eq!(
            super::run_with_cli(&cli).unwrap(),
            std::process::ExitCode::FAILURE
        );
        // And a `total` cap below the actual sum fails too.
        fs::write(&budget_file, "suite = 9\ntotal = 0\n").unwrap();
        assert_eq!(
            super::run_with_cli(&cli).unwrap(),
            std::process::ExitCode::FAILURE
        );
    }

    #[test]
    fn keyed_only_missing_and_extra_require_a_payload_key() {
        let root = node_value(Some("root"), "Md3RootWidget", None, None);

        // Keyed missing node: kept.
        let gone = node_value(Some("gone"), "Box", Some(0), None);
        let left = snapshot_value(vec![root.clone(), gone], vec![]);
        let right = snapshot_value(vec![root.clone()], vec![]);
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["missing_node"]);
        assert_eq!(categories(&keyed_filtered(all)), ["missing_node"]);

        // Anonymous missing node (payload key is null): dropped.
        let anon_left = node_value(None, "Md3ButtonWidget", Some(0), Some("Only left"));
        let left = snapshot_value(vec![root.clone(), anon_left], vec![]);
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["missing_node"]);
        assert_eq!(all[0].left["key"], Value::Null);
        assert!(
            keyed_filtered(all).is_empty(),
            "anonymous missing node dropped"
        );

        // Keyed extra node: kept.
        let left_empty = snapshot_value(vec![root.clone()], vec![]);
        let extra = node_value(Some("surprise"), "Box", Some(0), None);
        let right_extra = snapshot_value(vec![root.clone(), extra], vec![]);
        let all = diff_values(&left_empty, &right_extra);
        assert_eq!(categories(&all), ["extra_node"]);
        assert_eq!(categories(&keyed_filtered(all)), ["extra_node"]);

        // Anonymous extra node: dropped.
        let anon_right = node_value(None, "Md3ButtonWidget", Some(0), Some("Only right"));
        let right_extra = snapshot_value(vec![root, anon_right], vec![]);
        let all = diff_values(&left_empty, &right_extra);
        assert_eq!(categories(&all), ["extra_node"]);
        assert!(
            keyed_filtered(all).is_empty(),
            "anonymous extra node dropped"
        );
    }

    #[test]
    fn keyed_only_field_and_kind_require_key_alignment() {
        let root = node_value(Some("root"), "Md3RootWidget", None, None);

        // Keyed field mismatch: kept.
        let mut left_box = node_value(Some("box"), "Box", None, None);
        left_box["rect"]["x"] = json!(0.0);
        let mut right_box = node_value(Some("box"), "Box", None, None);
        right_box["rect"]["x"] = json!(99.0);
        let left = snapshot_value(vec![left_box], vec![]);
        let right = snapshot_value(vec![right_box], vec![]);
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["field"]);
        assert_eq!(categories(&keyed_filtered(all)), ["field"]);

        // Anonymous field mismatch: dropped.
        let mut left_button = node_value(None, "Md3ButtonWidget", Some(0), Some("OK"));
        left_button["rect"]["x"] = json!(0.0);
        let mut right_button = node_value(None, "button", Some(0), Some("OK"));
        right_button["rect"]["x"] = json!(99.0);
        let left = snapshot_value(vec![root.clone(), left_button], vec![]);
        let right = snapshot_value(vec![root.clone(), right_button], vec![]);
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["field"]);
        assert_eq!(all[0].node.as_deref(), Some("anon:key:root|button|0"));
        assert!(keyed_filtered(all).is_empty(), "anonymous field dropped");

        // Keyed kind mismatch: kept.
        let left = snapshot_value(
            vec![node_value(Some("w"), "Md3FilledButtonWidget", None, None)],
            vec![],
        );
        let right = snapshot_value(
            vec![node_value(Some("w"), "CupertinoSwitch", None, None)],
            vec![],
        );
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["kind"]);
        assert_eq!(all[0].node.as_deref(), Some("key:w"));
        assert_eq!(categories(&keyed_filtered(all)), ["kind"]);

        // Anonymous (rescued) kind mismatch: dropped.
        let left = snapshot_value(
            vec![
                root.clone(),
                node_value(None, "Md3FilledButtonWidget", Some(0), Some("Save")),
            ],
            vec![],
        );
        let right = snapshot_value(
            vec![
                root,
                node_value(None, "CupertinoSwitch", Some(0), Some("Save")),
            ],
            vec![],
        );
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["kind"]);
        assert!(keyed_filtered(all).is_empty(), "anonymous kind dropped");
    }

    #[test]
    fn keyed_only_keeps_callback_mismatches() {
        let tap = json!({"event": "tap", "widget": "save_button", "key": null, "value": 1});
        let tap_changed = json!({"event": "tap", "widget": "save_button", "key": null, "value": 2});
        let left = snapshot_value(vec![], vec![tap]);
        let right = snapshot_value(vec![], vec![tap_changed]);
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["callback"]);
        assert_eq!(categories(&keyed_filtered(all)), ["callback"]);
    }

    #[test]
    fn keyed_only_visible_keeps_non_node_categories() {
        let visible = super::report::keyed_only_visible;
        // `missing_file`/`missing_phase` are file/phase-level, like
        // callbacks, and pass through unchanged.
        assert!(visible(&literal_mismatch(
            "missing_file",
            None,
            None,
            json!("left.snapshot.json"),
            Value::Null,
        )));
        assert!(visible(&literal_mismatch(
            "missing_phase",
            None,
            Some("phase"),
            json!("rest"),
            Value::Null,
        )));
        assert!(visible(&literal_mismatch(
            "callback",
            None,
            Some("callbacks[0]"),
            json!({"callback": null}),
            json!({"callback": null}),
        )));
        // A missing node whose payload carries no key is dropped.
        assert!(!visible(&literal_mismatch(
            "missing_node",
            Some("anon:key:root|button|0"),
            None,
            Value::Null,
            Value::Null,
        )));
        assert!(visible(&literal_mismatch(
            "missing_node",
            Some("key:gone"),
            None,
            json!({"key": "gone"}),
            Value::Null,
        )));
        assert!(!visible(&literal_mismatch(
            "extra_node",
            Some("anon:key:root|button|0"),
            None,
            Value::Null,
            json!({"key": null}),
        )));
        // A field mismatch without a key alignment is dropped.
        assert!(!visible(&literal_mismatch(
            "field",
            None,
            Some("rect"),
            json!(1),
            json!(2),
        )));
    }

    #[test]
    fn cause_clusters_count_scroll_and_one_side_null_values() {
        let root = node_value(Some("root"), "Md3RootWidget", None, None);
        let mut left_scroll = node_value(None, "scroll", Some(0), None);
        left_scroll["value"] = json!(0.0);
        let mut right_scroll = node_value(None, "scroll", Some(0), None);
        right_scroll["value"] = json!(97.5);
        let left_seg = node_value(Some("seg"), "Segmented", Some(0), None);
        let mut right_seg = node_value(Some("seg"), "Segmented", Some(0), None);
        right_seg["value"] = json!(["a"]);
        let mut left_box = node_value(Some("box"), "Box", Some(0), None);
        left_box["value"] = json!(1);
        let mut right_box = node_value(Some("box"), "Box", Some(0), None);
        right_box["value"] = json!(2);
        let mut left_button = node_value(None, "Md3ButtonWidget", Some(0), Some("OK"));
        left_button["value"] = json!(1);
        let mut right_button = node_value(None, "button", Some(0), Some("OK"));
        right_button["value"] = json!(2);
        let left = snapshot_value(
            vec![root.clone(), left_scroll, left_seg, left_box, left_button],
            vec![],
        );
        let right = snapshot_value(
            vec![root, right_scroll, right_seg, right_box, right_button],
            vec![],
        );
        let all = diff_values(&left, &right);
        assert_eq!(categories(&all), ["field", "field", "field", "field"]);
        assert_eq!(
            all[0].node.as_deref(),
            Some("anon:key:root|scroll|0"),
            "the scroll value mismatch carries the scroll alignment"
        );

        let report = super::report::build_json_report(&tree_diff(all.clone()), false, false);
        let summary = &report["summary"];
        assert_eq!(summary["field_mismatches"], json!(4));
        assert_eq!(summary["scroll_value_mismatches"], json!(1));
        assert_eq!(summary["one_side_null_values"], json!(1));
        assert_eq!(summary["callback_bevy_extra"], json!(0));
        assert_eq!(summary["keyed_only"], json!(false));

        // Clusters describe the reported set: under `--keyed-only` the
        // anonymous scroll/button fields drop out; the keyed
        // one-side-null value remains.
        let keyed = keyed_filtered(all);
        assert_eq!(categories(&keyed), ["field", "field"]);
        let report = super::report::build_json_report(&tree_diff(keyed), false, true);
        assert_eq!(report["summary"]["scroll_value_mismatches"], json!(0));
        assert_eq!(report["summary"]["one_side_null_values"], json!(1));
        assert_eq!(report["summary"]["keyed_only"], json!(true));
    }

    #[test]
    fn cause_clusters_count_callback_classes() {
        let tap = json!({"event": "tap", "widget": "save_button", "key": null, "value": 1});
        let tap_changed = json!({"event": "tap", "widget": "save_button", "key": null, "value": 2});

        // Bevy extra: left callback present at callbacks[0], right none.
        let tap_only = snapshot_value(vec![], vec![tap.clone()]);
        let empty = snapshot_value(vec![], vec![]);
        let bevy_extra = diff_values(&tap_only, &empty);
        assert_eq!(categories(&bevy_extra), ["callback"]);
        assert_eq!(bevy_extra[0].field.as_deref(), Some("callbacks[0]"));

        // Bevy missing: the mirror image.
        let bevy_missing = diff_values(&empty, &tap_only);
        assert_eq!(categories(&bevy_missing), ["callback"]);

        // Duplicate index: both present at callbacks[1], values differ.
        let left_dup = snapshot_value(vec![], vec![tap.clone(), tap.clone()]);
        let right_dup = snapshot_value(vec![], vec![tap, tap_changed]);
        let duplicate = diff_values(&left_dup, &right_dup);
        assert_eq!(categories(&duplicate), ["callback"]);
        assert_eq!(duplicate[0].field.as_deref(), Some("callbacks[1]"));

        let mut mismatches = bevy_extra;
        mismatches.extend(bevy_missing);
        mismatches.extend(duplicate);
        let report = super::report::build_json_report(&tree_diff(mismatches), false, false);
        let summary = &report["summary"];
        assert_eq!(summary["callback_mismatches"], json!(3));
        assert_eq!(summary["callback_bevy_extra"], json!(1));
        assert_eq!(summary["callback_bevy_missing"], json!(1));
        assert_eq!(summary["callback_duplicate_index"], json!(1));
        // Callback clusters never leak into the value clusters.
        assert_eq!(summary["scroll_value_mismatches"], json!(0));
        assert_eq!(summary["one_side_null_values"], json!(0));
    }

    #[test]
    fn default_mode_counts_and_summary_line_are_unchanged() {
        // The cluster counters and `keyed_only` are always present,
        // even for an empty diff.
        let empty = super::report::build_json_report(&tree_diff(vec![]), false, false);
        for key in [
            "scroll_value_mismatches",
            "one_side_null_values",
            "callback_bevy_extra",
            "callback_bevy_missing",
            "callback_duplicate_index",
        ] {
            assert_eq!(empty["summary"][key], json!(0), "{key} present by default");
        }
        assert_eq!(empty["summary"]["keyed_only"], json!(false));

        let mismatches = vec![
            literal_mismatch(
                "missing_node",
                Some("key:gone"),
                None,
                json!({"key": "gone"}),
                Value::Null,
            ),
            literal_mismatch(
                "extra_node",
                Some("anon:key:root|button|0"),
                None,
                Value::Null,
                json!({"key": null}),
            ),
            literal_mismatch("field", Some("key:box"), Some("rect"), json!(0), json!(9)),
            literal_mismatch(
                "callback",
                None,
                Some("callbacks[2]"),
                json!({"index": 2, "count": 3, "callback": {"event": "tap"}}),
                json!({"index": 2, "count": 2, "callback": null}),
            ),
            literal_mismatch("kind", Some("key:w"), Some("kind"), json!("A"), json!("B")),
        ];
        let diff = tree_diff(mismatches);
        let expected = "parity-diff: 1 file(s) compared, 1 node(s), 4 mismatch(es) \
                        [missing_nodes=1 extra_nodes=1 missing_files=0 field_mismatches=1 \
                        callback_mismatches=1 kind_mismatches=1]";
        assert_eq!(super::report::summary_line(&diff, false, false), expected);
        assert_eq!(
            super::report::summary_line(&diff, false, true),
            format!("{expected} (keyed-only)")
        );

        let report = super::report::build_json_report(&diff, false, false);
        let summary = &report["summary"];
        assert_eq!(summary["mismatches"], json!(5));
        assert_eq!(summary["failing_mismatches"], json!(4));
        assert_eq!(summary["missing_nodes"], json!(1));
        assert_eq!(summary["extra_nodes"], json!(1));
        assert_eq!(summary["missing_files"], json!(0));
        assert_eq!(summary["field_mismatches"], json!(1));
        assert_eq!(summary["callback_mismatches"], json!(1));
        assert_eq!(summary["kind_mismatches"], json!(1));
        // callbacks[2] with a left-only callback: extra + duplicate.
        assert_eq!(summary["callback_bevy_extra"], json!(1));
        assert_eq!(summary["callback_bevy_missing"], json!(0));
        assert_eq!(summary["callback_duplicate_index"], json!(1));
    }
}
