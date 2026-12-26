//! Native Rust workspace tooling for `bevy_ui_kit`.
//!
//! Provides five commands:
//!
//! ```text
//! cargo run --quiet -p xtask -- loc-check [--summary]
//! cargo run --quiet -p xtask -- parity-diff <left-dir> <right-dir> [--rect-eps=<f>] [--json=<path>] [--max-report=<n>] [--strict-kind] [--keyed-only] [--budget <path>] [--write-budget <path>]
//! cargo run --quiet -p xtask -- samples-check [--list-missing]
//! cargo run --quiet -p xtask -- samples-build (--family <foundation|material|cupertino> [--public-url <url>] [--release] [--dist <dir>] | --all)
//! cargo run --quiet -p xtask -- widget-parity <kit-dir> [--report <file.html>]
//! ```
//!
//! - `widget-parity` (see `widget_parity`) compares pictures of kit widgets
//!   with the Flutter pictures in `tools/widget_parity/reference`.
//! - `parity-diff` (see `parity_diff`) diffs two trees of
//!   `parity.snapshot/v1` JSON snapshots object-by-object: files by
//!   relative path, phases by id, and nodes by key or anonymous
//!   alignment. It works from any working directory.
//! - `samples-check` (see `samples_check`) reads `samples/manifest.toml`
//!   at the workspace root and verifies unique IDs, routes, docs paths
//!   and `(family, slug)` pairs, docs-page headings and prose before the
//!   iframe, the exact `../../demo/<family>/?sample=<route>` iframe
//!   target, and quoted route literals in the family's Rust sample
//!   sources. `--list-missing` prints the missing docs/routes report and
//!   exits success for incremental work.
//! - `samples-build` (see `samples_build`) runs `trunk build` for
//!   `crates/widget_samples` with `--no-default-features --features
//!   family-<family>`, defaulting to `dist/demo/<family>` and public URL
//!   `/demo/<family>/`; `--all` builds all three families sequentially.
//! - `loc-check` reads `loc-limit.toml` at the workspace root, strips
//!   inline `#[cfg(test)]` items from every included `.rs` file by parsing
//!   it with `syn` and blanking the annotated items in the original text,
//!   counts the remaining code lines with a small built-in Rust line
//!   counter (matching the `tokei` library's Rust semantics), and enforces
//!   a per-file non-test code-line limit (with ratcheted, reasoned
//!   exceptions). The limit applies to every `.rs` file under the
//!   configured include roots (currently `crates/`), including `tests/`
//!   and `examples/` directories; `loc-limit.toml` excludes only
//!   `benches/` and `target/`.
//!
//! All tooling in this repository is native Rust or Bash; there is no
//! Python anywhere in the workspace.

use proc_macro2::{Delimiter, LineColumn, TokenTree};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(test)]
use std::time::{SystemTime, UNIX_EPOCH};
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Attribute, Field, ForeignItem, ImplItem, Item, Local, Meta, TraitItem, Variant};

mod loc;
mod parity_diff;
mod samples_build;
mod samples_check;
mod widget_parity;

use loc::{count_rust_code_lines, is_ascii_whitespace};

const USAGE: &str = "Usage: cargo run --quiet -p xtask -- loc-check [--summary]\n\
                     cargo run --quiet -p xtask -- parity-diff <left-dir> <right-dir> \
                     [--rect-eps=<f>] [--json=<path>] [--max-report=<n>] [--strict-kind] [--keyed-only] \
                     [--budget <path>] [--write-budget <path>]\n\
                     cargo run --quiet -p xtask -- samples-check [--list-missing]\n\
                     cargo run --quiet -p xtask -- samples-build \
                     (--family <foundation|material|cupertino> [--public-url <url>] \
                     [--release] [--dist <dir>] | --all)\n\
                     cargo run --quiet -p xtask -- widget-parity <kit-dir> \
                     [--report <file.html>]";

#[cfg(test)]
static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Configuration parsed from `loc-limit.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LocConfig {
    max_lines: usize,
    include_roots: Vec<String>,
    exclude_dirs: Vec<String>,
    #[serde(default)]
    exceptions: BTreeMap<String, ExceptionConfig>,
}

/// One `[exceptions."path/to/file.rs"]` entry.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExceptionConfig {
    max_lines: Option<usize>,
    reason: Option<String>,
}

/// Result of a full `loc-check` run.
#[derive(Debug)]
struct CheckOutcome {
    config: LocConfig,
    counts: BTreeMap<String, usize>,
    errors: Vec<String>,
}

/// Runs the `xtask` CLI, turning a top-level error into a failure exit code.
fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            report_error(&message);
            ExitCode::FAILURE
        }
    }
}

#[allow(
    clippy::print_stderr,
    reason = "CLI tool: errors are the primary output of the xtask binary"
)]
/// Prints an error message to stderr with the `xtask:` prefix.
fn report_error(message: &str) {
    eprintln!("xtask: {message}");
}

#[allow(
    clippy::print_stdout,
    reason = "CLI tool: --help text is printed to stdout by the xtask binary"
)]
/// Prints the command usage text to stdout.
fn print_usage() {
    println!("{USAGE}");
}

/// Dispatches the command-line arguments to the matching subcommand.
fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    // `parity-diff` takes explicit relative/absolute paths and must work
    // from any cwd, so it dispatches before the loc-check workspace-root
    // lookup (and before the strict loc-check argument match).
    if args.first().is_some_and(|first| first == "parity-diff") {
        return Ok(parity_diff::run(args.get(1..).unwrap_or_default()));
    }
    if args.first().is_some_and(|first| first == "widget-parity") {
        return Ok(widget_parity::run(args.get(1..).unwrap_or_default()));
    }
    if args.first().is_some_and(|first| first == "samples-check") {
        return Ok(samples_check::run(args.get(1..).unwrap_or_default()));
    }
    if args.first().is_some_and(|first| first == "samples-build") {
        return Ok(samples_build::run(args.get(1..).unwrap_or_default()));
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let summary = match arg_refs.as_slice() {
        ["loc-check"] => false,
        ["loc-check", "--summary"] => true,
        ["--help" | "-h" | "help"] => {
            print_usage();
            return Ok(ExitCode::SUCCESS);
        }
        _ => {
            return Err(format!(
                "unknown arguments{}\n{USAGE}",
                if args.is_empty() {
                    String::new()
                } else {
                    format!(": {}", args.join(" "))
                }
            ));
        }
    };
    let current_dir = env::current_dir()
        .map_err(|error| format!("failed to determine current directory: {error}"))?;
    let Some(root) = find_workspace_root(&current_dir) else {
        return Err(format!(
            "could not find `loc-limit.toml` at or above {}; run xtask from the workspace root",
            current_dir.display()
        ));
    };
    let outcome = run_loc_check(&root)?;
    report_outcome(&outcome, summary);
    Ok(if outcome.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "CLI tool: loc-check reports its summary on stdout and violations on stderr"
)]
/// Prints the `loc-check` summary and every accumulated error.
fn report_outcome(outcome: &CheckOutcome, summary: bool) {
    if summary {
        println!(
            "loc-check: checked {} Rust files (limit {} non-test code lines per file, {} exception(s))",
            outcome.counts.len(),
            outcome.config.max_lines,
            outcome.config.exceptions.len()
        );
        let mut oversized: Vec<(&String, &usize)> = outcome
            .counts
            .iter()
            .filter(|(path, code)| {
                **code > outcome.config.max_lines || outcome.config.exceptions.contains_key(*path)
            })
            .collect();
        oversized.sort_by(|left, right| right.1.cmp(left.1).then_with(|| left.0.cmp(right.0)));
        for (path, code) in oversized {
            match outcome
                .config
                .exceptions
                .get(path)
                .and_then(|entry| entry.max_lines)
            {
                Some(cap) => {
                    println!("  {path}: {code} (ratcheted exception limit {cap})");
                }
                None => {
                    println!("  {path}: {code}");
                }
            }
        }
    }
    for error in &outcome.errors {
        eprintln!("loc-check: FAILED: {error}");
    }
    if outcome.errors.is_empty() {
        if summary {
            println!("loc-check: ok");
        } else {
            println!("loc-check: ok ({} files checked)", outcome.counts.len());
        }
    } else {
        eprintln!(
            "loc-check: FAILED with {} error(s) (see loc-limit.toml)",
            outcome.errors.len()
        );
    }
}

/// Walks up from `start` to the first directory containing `loc-limit.toml`.
fn find_workspace_root(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start);
    while let Some(dir) = current {
        if dir.join("loc-limit.toml").is_file() {
            return Some(dir.to_path_buf());
        }
        current = dir.parent();
    }
    None
}

/// Finds the workspace root for the samples commands, accepting either
/// `samples/manifest.toml` or `loc-limit.toml` as the root marker.
fn find_samples_root(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start);
    while let Some(dir) = current {
        if dir.join("samples/manifest.toml").is_file() || dir.join("loc-limit.toml").is_file() {
            return Some(dir.to_path_buf());
        }
        current = dir.parent();
    }
    None
}

// ── loc-check core ──────────────────────────────────────────────────────────

/// Reads the config, counts every included Rust file, and checks the counts.
fn run_loc_check(root: &Path) -> Result<CheckOutcome, String> {
    let config_path = root.join("loc-limit.toml");
    let config_text = fs::read_to_string(&config_path)
        .map_err(|error| format!("failed to read {}: {error}", config_path.display()))?;
    let config = parse_loc_config(&config_text)?;
    let files = collect_rs_files(root, &config)?;

    let mut counts = BTreeMap::new();
    for path in &files {
        let source = fs::read_to_string(path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        let stripped = strip_cfg_test_items(&source)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        counts.insert(relative_key(root, path), count_rust_code_lines(&stripped));
    }
    let errors = check_counts(&config, &counts);
    Ok(CheckOutcome {
        config,
        counts,
        errors,
    })
}

/// Validates exception entries and returns one error per limit violation.
fn check_counts(config: &LocConfig, counts: &BTreeMap<String, usize>) -> Vec<String> {
    let mut errors = Vec::new();
    for (path, exception) in &config.exceptions {
        match exception.reason.as_deref() {
            None => errors.push(format!(
                "{path}: [exceptions] entry is missing a `reason`; add a non-empty reason \
                 explaining why this oversized file is ratcheted"
            )),
            Some(reason) if reason.trim().is_empty() => errors.push(format!(
                "{path}: [exceptions] entry has an empty `reason`; add a non-empty reason \
                 explaining why this oversized file is ratcheted"
            )),
            Some(_) => {}
        }
        match exception.max_lines {
            None => errors.push(format!(
                "{path}: [exceptions] entry is missing `max_lines`; set it to the file's \
                 current non-test code-line count (ratchet, zero slack)"
            )),
            Some(cap) if cap <= config.max_lines => errors.push(format!(
                "{path}: [exceptions] `max_lines = {cap}` must exceed the global limit {}; \
                 remove the stale exception or fix the ratchet",
                config.max_lines
            )),
            Some(_) => {}
        }
        if !counts.contains_key(path) {
            errors.push(format!(
                "{path}: [exceptions] entry refers to a missing file; remove the stale exception"
            ));
        }
    }
    for (path, code) in counts {
        match config.exceptions.get(path) {
            Some(exception)
                if let Some(cap) = exception.max_lines
                    && *code > cap =>
            {
                errors.push(format!(
                    "{path}: {code} non-test code lines exceeds its ratcheted exception \
                     limit of {cap}; split the file into submodules/subfolders or \
                     deduplicate (exceptions must not grow)"
                ));
            }
            Some(exception)
                if let Some(cap) = exception.max_lines
                    && *code <= cap
                    && *code <= config.max_lines =>
            {
                errors.push(format!(
                    "{path}: stale [exceptions] entry: {code} non-test code lines is at \
                     or below the global limit {}; remove the exception from loc-limit.toml",
                    config.max_lines
                ));
            }
            None if *code > config.max_lines => {
                errors.push(format!(
                    "{path}: {code} non-test code lines exceeds the limit of {} lines; split \
                     the file into submodules/subfolders, deduplicate, or add a reasoned \
                     [exceptions] entry in loc-limit.toml ratcheted to the current count",
                    config.max_lines
                ));
            }
            Some(_) | None => {}
        }
    }
    errors.sort();
    errors
}

/// Collects all `.rs` files under the configured include roots, skipping
/// excluded directories.
fn collect_rs_files(root: &Path, config: &LocConfig) -> Result<Vec<PathBuf>, String> {
    let exclude_dirs: BTreeSet<&str> = config.exclude_dirs.iter().map(String::as_str).collect();
    let mut files = Vec::new();
    for include_root in &config.include_roots {
        let base = root.join(include_root);
        if !base.is_dir() {
            return Err(format!(
                "loc-limit.toml: include root `{include_root}` does not exist at {}",
                base.display()
            ));
        }
        collect_recursive(&base, &exclude_dirs, &mut files)?;
    }
    files.sort();
    Ok(files)
}

/// Recursively appends `.rs` files below `dir` to `files`, skipping excluded
/// directory names.
fn collect_recursive(
    dir: &Path,
    exclude_dirs: &BTreeSet<&str>,
    files: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let mut entries: Vec<_> = Vec::new();
    let read_dir = fs::read_dir(dir)
        .map_err(|error| format!("failed to read directory {}: {error}", dir.display()))?;
    for entry in read_dir {
        let entry = entry
            .map_err(|error| format!("failed to read directory {}: {error}", dir.display()))?;
        entries.push(entry);
    }
    entries.sort_by_key(fs::DirEntry::path);
    for entry in entries {
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("failed to stat {}: {error}", path.display()))?;
        if file_type.is_dir() {
            let dir_name = entry.file_name();
            if !exclude_dirs.contains(dir_name.to_string_lossy().as_ref()) {
                collect_recursive(&path, exclude_dirs, files)?;
            }
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

/// Builds the `/`-separated path key used to report and configure a file.
fn relative_key(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            Component::CurDir => None,
            other => Some(other.as_os_str().to_string_lossy().into_owned()),
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// RAII temp directory for test fixtures: created under
/// `std::env::temp_dir()`, removed on drop. Only the unit tests build
/// fixture workspaces on disk; production counting is in-memory.
#[cfg(test)]
struct TempDirGuard {
    path: PathBuf,
}

#[cfg(test)]
impl TempDirGuard {
    fn new() -> Result<Self, String> {
        loop {
            let sequence = TEMP_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or_default(|duration| duration.as_nanos());
            let path = env::temp_dir().join(format!(
                "bevy-ui-kit-loc-check-{}-{nanos}-{sequence}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(format!(
                        "failed to create temp directory {}: {error}",
                        path.display()
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

// ── loc-limit.toml parsing (via the `toml` crate) ───────────────────────────

/// Parses `loc-limit.toml` text into a [`LocConfig`].
fn parse_loc_config(text: &str) -> Result<LocConfig, String> {
    toml::from_str(text).map_err(|error| format!("loc-limit.toml: {error}"))
}

// ── Rust AST stripping of `#[cfg(test)]` items (via `syn`) ──────────────────

/// Collects the byte ranges of items whose attributes require `cfg(test)`.
///
/// Locations come from `proc-macro2` spans (line + UTF-8 character column),
/// translated back into byte offsets of the original source.
struct CfgTestCollector<'a> {
    source: &'a str,
    line_starts: Vec<usize>,
    ranges: Vec<Range<usize>>,
}

impl<'a> CfgTestCollector<'a> {
    /// Builds a collector for `source`, precomputing its line start offsets.
    fn new(source: &'a str) -> Self {
        let mut line_starts = vec![0];
        for (index, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        Self {
            source,
            line_starts,
            ranges: Vec::new(),
        }
    }

    /// Converts a `proc-macro2` line/column position into a byte offset.
    fn byte_offset(&self, position: LineColumn) -> usize {
        let Some(&line_start) = position
            .line
            .checked_sub(1)
            .and_then(|index| self.line_starts.get(index))
        else {
            return self.source.len();
        };
        let line_end = self
            .line_starts
            .get(position.line)
            .copied()
            .unwrap_or(self.source.len());
        let line_text = &self.source[line_start..line_end];
        let within: usize = line_text
            .chars()
            .take(position.column)
            .map(char::len_utf8)
            .sum();
        line_start.saturating_add(within).min(line_end)
    }

    /// If any attribute requires `cfg(test)`, records the range from the
    /// first attribute through the end of the annotated node and returns
    /// `true` so the caller does not descend into the removed subtree.
    fn record_if_test(&mut self, attrs: &[Attribute], span: proc_macro2::Span) -> bool {
        self.record_if_test_inner(attrs, span, false)
    }

    /// Like [`Self::record_if_test`], but also extends the range over a
    /// trailing comma.
    ///
    /// The `syn` span of a struct field / enum variant ends before its
    /// separating comma; leaving that comma behind would leak one counted line
    /// (a lone `,` on the blanked line) per removed item.
    fn record_if_test_including_trailing_comma(
        &mut self,
        attrs: &[Attribute],
        span: proc_macro2::Span,
    ) -> bool {
        self.record_if_test_inner(attrs, span, true)
    }

    /// Shared implementation of the `record_if_test` helpers; optionally
    /// extends the recorded range over a trailing comma.
    fn record_if_test_inner(
        &mut self,
        attrs: &[Attribute],
        span: proc_macro2::Span,
        include_trailing_comma: bool,
    ) -> bool {
        if attrs.iter().any(is_cfg_test_attribute)
            && let Some(first) = attrs.first()
        {
            let start = self.byte_offset(first.span().start());
            let mut end = self.byte_offset(span.end());
            if include_trailing_comma {
                let bytes = self.source.as_bytes();
                let mut probe = end;
                while probe < bytes.len() && is_ascii_whitespace(bytes[probe]) {
                    probe += 1;
                }
                if bytes.get(probe) == Some(&b',') {
                    end = probe + 1;
                }
            }
            if end > start {
                self.ranges.push(start..end);
            }
            return true;
        }
        false
    }

    /// Scans a macro token stream for `#[cfg(test)]` items the AST visitor
    /// cannot otherwise see (`syn` does not descend into macro tokens).
    ///
    /// Deliberately conservative: a stream (or a delimited group inside it)
    /// is only visited when it parses cleanly as a sequence of items, so
    /// item boundaries always come from `syn`, never from a token heuristic
    /// that could strip production tokens. Token streams that do not parse
    /// as items — expressions, patterns, `$`-repetitions, statement
    /// fragments — are left alone and their lines keep counting as code.
    /// That is the documented limitation of (d): it can only over-count
    /// test code inside macros, never hide production code, so it cannot
    /// open a loophole around the LOC limit.
    fn scan_macro_tokens(&mut self, tokens: &proc_macro2::TokenStream) {
        if let Ok(file) = syn::parse2::<syn::File>(tokens.clone()) {
            self.visit_file(&file);
            return;
        }
        for token in tokens.clone() {
            if let TokenTree::Group(group) = token {
                self.scan_macro_tokens(&group.stream());
            }
        }
    }
}

impl Visit<'_> for CfgTestCollector<'_> {
    fn visit_item(&mut self, node: &Item) {
        if self.record_if_test(item_attrs(node), node.span()) {
            return;
        }
        syn::visit::visit_item(self, node);
    }

    fn visit_impl_item(&mut self, node: &ImplItem) {
        if self.record_if_test(impl_item_attrs(node), node.span()) {
            return;
        }
        syn::visit::visit_impl_item(self, node);
    }

    fn visit_trait_item(&mut self, node: &TraitItem) {
        if self.record_if_test(trait_item_attrs(node), node.span()) {
            return;
        }
        syn::visit::visit_trait_item(self, node);
    }

    fn visit_foreign_item(&mut self, node: &ForeignItem) {
        if self.record_if_test(foreign_item_attrs(node), node.span()) {
            return;
        }
        syn::visit::visit_foreign_item(self, node);
    }

    fn visit_field(&mut self, node: &Field) {
        if self.record_if_test_including_trailing_comma(&node.attrs, node.span()) {
            return;
        }
        syn::visit::visit_field(self, node);
    }

    fn visit_variant(&mut self, node: &Variant) {
        if self.record_if_test_including_trailing_comma(&node.attrs, node.span()) {
            return;
        }
        syn::visit::visit_variant(self, node);
    }

    fn visit_local(&mut self, node: &Local) {
        if self.record_if_test(&node.attrs, node.span()) {
            return;
        }
        syn::visit::visit_local(self, node);
    }

    fn visit_macro(&mut self, node: &syn::Macro) {
        self.scan_macro_tokens(&node.tokens);
        syn::visit::visit_macro(self, node);
    }
}

/// Returns the attributes attached to an [`Item`].
fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(node) => &node.attrs,
        Item::Enum(node) => &node.attrs,
        Item::ExternCrate(node) => &node.attrs,
        Item::Fn(node) => &node.attrs,
        Item::ForeignMod(node) => &node.attrs,
        Item::Impl(node) => &node.attrs,
        Item::Macro(node) => &node.attrs,
        Item::Mod(node) => &node.attrs,
        Item::Static(node) => &node.attrs,
        Item::Struct(node) => &node.attrs,
        Item::Trait(node) => &node.attrs,
        Item::TraitAlias(node) => &node.attrs,
        Item::Type(node) => &node.attrs,
        Item::Union(node) => &node.attrs,
        Item::Use(node) => &node.attrs,
        Item::Verbatim(_) | _ => &[],
    }
}

/// Returns the attributes attached to an [`ImplItem`].
fn impl_item_attrs(item: &ImplItem) -> &[Attribute] {
    match item {
        ImplItem::Const(node) => &node.attrs,
        ImplItem::Fn(node) => &node.attrs,
        ImplItem::Type(node) => &node.attrs,
        ImplItem::Macro(node) => &node.attrs,
        ImplItem::Verbatim(_) | _ => &[],
    }
}

/// Returns the attributes attached to a [`TraitItem`].
fn trait_item_attrs(item: &TraitItem) -> &[Attribute] {
    match item {
        TraitItem::Const(node) => &node.attrs,
        TraitItem::Fn(node) => &node.attrs,
        TraitItem::Type(node) => &node.attrs,
        TraitItem::Macro(node) => &node.attrs,
        TraitItem::Verbatim(_) | _ => &[],
    }
}

/// Returns the attributes attached to a [`ForeignItem`].
fn foreign_item_attrs(item: &ForeignItem) -> &[Attribute] {
    match item {
        ForeignItem::Fn(node) => &node.attrs,
        ForeignItem::Static(node) => &node.attrs,
        ForeignItem::Type(node) => &node.attrs,
        ForeignItem::Macro(node) => &node.attrs,
        ForeignItem::Verbatim(_) | _ => &[],
    }
}

/// Whether `attr` is a `#[cfg(...)]` attribute whose condition requires tests.
fn is_cfg_test_attribute(attr: &Attribute) -> bool {
    if !attr.path().is_ident("cfg") {
        return false;
    }
    let Meta::List(list) = &attr.meta else {
        return false;
    };
    let tokens: Vec<TokenTree> = list.tokens.clone().into_iter().collect();
    tokens_require_test(&tokens)
}

/// Whether a `cfg` condition requires tests.
///
/// Mirrors the previously hand-rolled condition check: a condition requires
/// tests when it is exactly `test`, or an `all(…)` group with at least one
/// argument that (recursively) requires tests. `any(…)`, `not(…)` and
/// key-value conditions never require tests here, matching the old lexer.
fn tokens_require_test(tokens: &[TokenTree]) -> bool {
    match tokens {
        [TokenTree::Ident(ident)] => ident == "test",
        [TokenTree::Ident(ident), TokenTree::Group(group)]
            if ident == "all" && group.delimiter() == Delimiter::Parenthesis =>
        {
            let inner: Vec<TokenTree> = group.stream().into_iter().collect();
            split_top_level_commas(&inner)
                .iter()
                .any(|arg| tokens_require_test(arg))
        }
        _ => false,
    }
}

/// Splits a token slice on commas that are not nested inside a group.
fn split_top_level_commas(tokens: &[TokenTree]) -> Vec<&[TokenTree]> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        if matches!(token, TokenTree::Punct(punct) if punct.as_char() == ',') {
            parts.push(&tokens[start..index]);
            start = index + 1;
        }
    }
    parts.push(&tokens[start..]);
    parts
}

/// Blanks out every `#[cfg(test)]` item in `source`, preserving line breaks.
fn strip_cfg_test_items(source: &str) -> Result<String, String> {
    let file = syn::parse_file(source)
        .map_err(|error| format!("failed to parse Rust source with syn: {error}"))?;
    let mut collector = CfgTestCollector::new(source);
    collector.visit_file(&file);
    // Blank out the removed ranges in place (preserving newlines) instead of
    // re-printing the AST, so the text that remains — and therefore every
    // code-line count — is identical to the original formatting.
    let mut stripped = source.as_bytes().to_vec();
    for range in &collector.ranges {
        for byte in &mut stripped[range.clone()] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(stripped)
        .map_err(|error| format!("stripped source is not valid UTF-8: {error}"))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::similar_names,
    reason = "unit tests strip and count fixture sources; unwraps and assertion failures \
              are test failures, not production panics"
)]
mod tests {
    use super::{
        TempDirGuard, count_rust_code_lines, parse_loc_config, run_loc_check, strip_cfg_test_items,
    };
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn test_source_with_tricky_literals() -> &'static str {
        concat!(
            "pub fn id<'a>(value: &'a str) -> &'a str { value }\n",
            "pub fn marker() -> &'static str { \"} #[cfg(test)] mod fake { {\" }\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    pub const TEXT: &str = \"}{{{#[cfg(test)]\";\n",
            "    pub const RAW: &str = r##\"}\"#[cfg(test)]\"##;\n",
            "    pub const RAW_BYTES: &[u8] = br#\"}{[\"#;\n",
            "    pub const BRACE: char = '}';\n",
            "    pub const QUOTE: char = '\\'';\n",
            "    pub const BYTE: u8 = b'}';\n",
            "    pub fn local<'a>(value: &'a str) -> &'a str { value }\n",
            "    // } {{{ #[cfg(test)]\n",
            "    /* outer /* inner } */ still } comment */\n",
            "    #[test]\n",
            "    fn it_works() { assert_eq!(\"}}\", \"}}\"); }\n",
            "}\n",
            "pub fn after() {}\n",
        )
    }

    #[test]
    fn strip_cfg_test_module_ignores_braces_in_literals_and_comments() {
        let stripped = strip_cfg_test_items(test_source_with_tricky_literals()).unwrap();
        assert!(
            stripped.contains("pub fn id<'a>"),
            "prod lifetime fn kept: {stripped}"
        );
        assert!(
            stripped.contains("pub fn marker()"),
            "prod string fn kept: {stripped}"
        );
        assert!(
            stripped.contains("pub fn after() {}"),
            "item after tests kept: {stripped}"
        );
        assert!(
            !stripped.contains("mod tests"),
            "test module stripped: {stripped}"
        );
        assert!(
            !stripped.contains("fn it_works"),
            "test fn stripped: {stripped}"
        );
        assert!(
            !stripped.contains("pub const TEXT"),
            "test const stripped: {stripped}"
        );
        assert!(
            stripped.contains("mod fake"),
            "fake attr inside a prod string is preserved verbatim, not stripped"
        );
    }

    #[test]
    fn strip_cfg_test_items_and_non_module_items() {
        let source = concat!(
            "pub const PROD: u32 = 1;\n",
            "#[cfg(test)]\n",
            "const TEST_ONLY: u32 = { let x = 41; x + 1 };\n",
            "#[cfg(test)]\n",
            "fn test_helper() -> u32 { 42 }\n",
            "#[cfg(all(test, unix))]\n",
            "mod extra_tests { pub fn nested() {} }\n",
            "#[cfg(feature = \"test\")]\n",
            "pub const FEATURE_CODED: u32 = 2;\n",
            "#[allow(dead_code)]\n",
            "#[cfg(test)]\n",
            "mod grouped { pub fn hidden() {} }\n",
            "pub fn tail() {}\n",
        );
        let stripped = strip_cfg_test_items(source).unwrap();
        assert!(stripped.contains("pub const PROD"), "kept: {stripped}");
        assert!(
            stripped.contains("FEATURE_CODED"),
            "feature cfg is not test cfg: {stripped}"
        );
        assert!(stripped.contains("pub fn tail()"), "tail kept: {stripped}");
        assert!(
            !stripped.contains("TEST_ONLY"),
            "cfg(test) const stripped: {stripped}"
        );
        assert!(
            !stripped.contains("test_helper"),
            "cfg(test) fn stripped: {stripped}"
        );
        assert!(
            !stripped.contains("mod extra_tests"),
            "cfg(all(test, ..)) stripped: {stripped}"
        );
        assert!(
            !stripped.contains("mod grouped"),
            "grouped cfg(test) stripped: {stripped}"
        );
    }

    // The expected counts below were cross-checked against the `tokei`
    // 15.x library's Rust classification (code lines only) for the same
    // sources; the built-in counter must reproduce them exactly.
    #[test]
    fn count_rust_code_lines_matches_tokei_samples() {
        let sample_a = concat!(
            "pub fn a() {}\n",
            "// line comment\n",
            "/* block one-liner */\n",
            "pub fn b() { /* trailing */ }\n",
            "   // indented comment\n",
            "/// doc comment\n",
            "pub fn c() {}\n",
            "pub fn d() {} /// trailing doc\n",
            "let s = \"/* not a comment */\";\n",
            "let t = \"/// not doc\";\n",
            "/* multi\n",
            "middle\n",
            "end */ pub fn e() {}\n",
            "pub fn f() {}\n",
        );
        assert_eq!(count_rust_code_lines(sample_a), 6, "sample a");

        let sample_b = concat!(
            "/// doc\n",
            "/// more\n",
            "pub fn a() {}\n",
            "/* start block\n",
            "still comment\n",
            "*/ pub fn b() {}\n",
            "pub fn c() {}\n",
            "let x = 1; /* start\n",
            "comment line\n",
            "more */ let y = 2;\n",
            "pub fn d() {}\n",
        );
        assert_eq!(count_rust_code_lines(sample_b), 4, "sample b");

        let sample_c = concat!(
            "pub fn a() {}\n",
            "// comment with \" quote and /* opener\n",
            "let s = \"multi\n",
            "still string // not comment\n",
            "end\";\n",
            "let r = r#\"raw // /* \" still raw\"#;\n",
            "let q = '\"';\n",
            "pub fn b() {}\n",
        );
        assert_eq!(count_rust_code_lines(sample_c), 7, "sample c");

        let sample_d = concat!(
            "//! Module doc.\n",
            "//! ```rust\n",
            "//! let x = 1;\n",
            "//! ```\n",
            "pub fn a() {}\n",
            "/* outer /* inner */ still outer */\n",
            "pub fn b() {}\n",
            "let c = 'x'; /// trailing doc on code line\n",
            "pub fn d() {}\n",
        );
        assert_eq!(count_rust_code_lines(sample_d), 3, "sample d");

        let sample_e = concat!(
            "pub fn a() {\n",
            "    let s = \"esc \\\" // not comment\";\n",
            "    /* block } {{ */\n",
            "    let t = \"\\\\\";\n",
            "}\n",
            "# /*\n",
            "pub fn chained() {}\n",
            "# */\n",
            "pub fn b() {}\n",
        );
        assert_eq!(count_rust_code_lines(sample_e), 6, "sample e");

        assert_eq!(count_rust_code_lines(""), 0, "empty source");
        assert_eq!(count_rust_code_lines("\n\n  \n"), 0, "blank lines only");
        assert_eq!(
            count_rust_code_lines("pub fn a() {}\n\n// c\npub fn b() {}"),
            2,
            "no trailing newline"
        );
    }

    #[test]
    fn count_char_literals_do_not_start_strings() {
        // `'"'` (and `b'"'`) must not open a string: the following comment
        // lines are comments, not string contents. Lifetimes (`'a`) must
        // not be mistaken for char literals either.
        let source = concat!(
            "pub fn a() {}\n",
            "pub fn b() {}\n",
            "pub const Q: char = '\"';\n",
            "// comment one\n",
            "// comment two\n",
            "pub fn c() {}\n",
            "pub fn d() {}\n",
        );
        assert_eq!(count_rust_code_lines(source), 5, "char literal '\"'");

        let source = concat!(
            "pub fn f<'a>(value: &'a str) -> &'a str { value }\n",
            "pub const B: u8 = b'\"';\n",
            "// comment\n",
            "pub const E: char = '\\'';\n",
            "// comment two\n",
            "pub fn g() {}\n",
        );
        assert_eq!(count_rust_code_lines(source), 4, "byte char and lifetimes");
    }

    #[test]
    fn count_plain_raw_strings_do_not_escape_the_closing_quote() {
        // In a plain raw string `r"..."` a backslash does not escape the
        // closing quote, so the comment lines after it stay comments.
        let source = concat!(
            "pub fn a() {}\n",
            "pub fn b() {}\n",
            "pub const R: &str = r\"\\\";\n",
            "// comment one\n",
            "// comment two\n",
            "pub fn c() {}\n",
            "pub fn d() {}\n",
        );
        assert_eq!(count_rust_code_lines(source), 5, "plain raw r\"...\\\"");

        let source = concat!(
            "pub const RB: &[u8] = br\"\\\";\n",
            "// comment\n",
            "pub fn g() {}\n",
        );
        assert_eq!(count_rust_code_lines(source), 2, "plain raw br\"...\\\"");
    }

    #[test]
    fn strip_cfg_test_field_and_variant_including_trailing_comma() {
        // The `syn` span of a field/variant ends before its trailing comma;
        // leaving the comma behind would leak one code line per item.
        let source = concat!(
            "pub struct S {\n",
            "    pub a: u32,\n",
            "    #[cfg(test)]\n",
            "    pub test_only: u32,\n",
            "    pub b: u32,\n",
            "}\n",
            "pub enum E {\n",
            "    A,\n",
            "    #[cfg(test)]\n",
            "    B,\n",
            "    C,\n",
            "}\n",
            "pub fn tail() {}\n",
        );
        let stripped = strip_cfg_test_items(source).unwrap();
        assert!(
            !stripped.contains("test_only"),
            "field stripped: {stripped}"
        );
        assert_eq!(count_rust_code_lines(&stripped), 9, "stripped: {stripped}");
    }

    #[test]
    fn strip_cfg_test_item_inside_macro_rules_body() {
        let source = concat!(
            "macro_rules! generate {\n",
            "    () => {\n",
            "        #[cfg(test)] pub fn generated_test() {}\n",
            "        pub fn generated_prod() {}\n",
            "    };\n",
            "}\n",
            "pub fn a() {}\n",
            "pub fn b() {}\n",
            "pub fn c() {}\n",
        );
        let stripped = strip_cfg_test_items(source).unwrap();
        assert!(
            !stripped.contains("generated_test"),
            "macro_rules cfg(test) item stripped: {stripped}"
        );
        assert!(
            stripped.contains("generated_prod"),
            "macro_rules prod item kept: {stripped}"
        );
        assert_eq!(count_rust_code_lines(&stripped), 8, "stripped: {stripped}");

        // The same applies to items passed directly to a macro invocation.
        let source =
            "make_items! { #[cfg(test)] pub fn generated_test() {} pub fn generated_prod() {} }\n";
        let stripped = strip_cfg_test_items(source).unwrap();
        assert!(
            !stripped.contains("generated_test"),
            "macro invocation cfg(test) item stripped: {stripped}"
        );
        assert!(
            stripped.contains("generated_prod"),
            "macro invocation prod item kept: {stripped}"
        );
    }

    #[test]
    fn macro_fragments_that_are_not_items_are_counted_conservatively() {
        // Documented limitation (see `scan_macro_tokens`): macro token
        // fragments that do not parse as items — here a struct-field
        // fragment — are not stripped. This pins the conservative
        // over-count: test code inside such fragments counts as code, so
        // it can never hide production code under the LOC limit.
        let source = concat!(
            "macro_rules! fields {\n",
            "    () => {\n",
            "        #[cfg(test)] pub test_only: u32,\n",
            "        pub a: u32\n",
            "    };\n",
            "}\n",
        );
        let stripped = strip_cfg_test_items(source).unwrap();
        assert!(
            stripped.contains("test_only"),
            "field fragment is not an item stream, so it is kept: {stripped}"
        );
        assert_eq!(count_rust_code_lines(&stripped), 6, "stripped: {stripped}");
    }

    fn code_lines(count: usize, prefix: &str) -> String {
        let mut text = String::new();
        for index in 0..count {
            let _ = writeln!(text, "pub const {prefix}{index}: u32 = {index};");
        }
        text
    }

    fn fixture_config(exception: Option<(&str, usize, &str)>) -> String {
        let mut text = String::from(
            "max_lines = 1000\ninclude_roots = [\"crates\"]\n\
             exclude_dirs = [\"tests\", \"examples\", \"benches\", \"target\"]\n",
        );
        if let Some((path, cap, reason)) = exception {
            let _ = write!(
                text,
                "\n[exceptions.\"{path}\"]\nmax_lines = {cap}\nreason = \"{reason}\"\n"
            );
        }
        text
    }

    fn write_fixture(root: &Path, rel_path: &str, content: &str) {
        let dest: PathBuf = root.join(rel_path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(dest, content).unwrap();
    }

    fn run_fixture(
        file_content: &str,
        exception: Option<(&str, usize, &str)>,
    ) -> super::CheckOutcome {
        let guard = TempDirGuard::new().unwrap();
        let fixture_rel = "crates/demo/src/lib.rs";
        write_fixture(&guard.path, "loc-limit.toml", &fixture_config(exception));
        write_fixture(&guard.path, fixture_rel, file_content);
        run_loc_check(&guard.path).unwrap()
    }

    #[test]
    fn full_check_fails_file_over_the_limit() {
        let outcome = run_fixture(&code_lines(1001, "VALUE_"), None);
        assert_eq!(
            outcome.counts.get("crates/demo/src/lib.rs"),
            Some(&1001),
            "the counter counted the stripped fixture"
        );
        assert!(
            outcome
                .errors
                .iter()
                .any(|error| error.contains("crates/demo/src/lib.rs") && error.contains("1001")),
            "expected an over-limit error, got: {:?}",
            outcome.errors
        );
        assert!(
            outcome
                .errors
                .iter()
                .any(|error| error.contains("submodules")),
            "error suggests splitting: {:?}",
            outcome.errors
        );
    }

    #[test]
    fn full_check_ignores_inline_test_lines() {
        let mut content = code_lines(600, "PROD_");
        content.push_str("#[cfg(test)]\nmod tests {\n");
        for index in 0..600 {
            let _ = writeln!(content, "    pub const TEST_{index}: u32 = {index};");
        }
        content.push_str("}\n");
        let outcome = run_fixture(&content, None);
        assert_eq!(outcome.counts.get("crates/demo/src/lib.rs"), Some(&600));
        assert!(
            outcome.errors.is_empty(),
            "600 prod + 600 cfg(test) lines must pass: {:?}",
            outcome.errors
        );
    }

    #[test]
    fn full_check_ratcheted_exception_must_not_grow() {
        let outcome = run_fixture(
            &code_lines(1200, "LEGACY_"),
            Some((
                "crates/demo/src/lib.rs",
                1100,
                "Legacy oversized module; refactor into submodules/subfolders or deduplicate",
            )),
        );
        assert!(
            outcome
                .errors
                .iter()
                .any(|error| error.contains("ratcheted exception")),
            "expected ratchet error: {:?}",
            outcome.errors
        );
    }

    #[test]
    fn full_check_stale_exception_below_limit_fails() {
        let outcome = run_fixture(
            &code_lines(10, "SMALL_"),
            Some((
                "crates/demo/src/lib.rs",
                1500,
                "Legacy oversized module; refactor into submodules/subfolders or deduplicate",
            )),
        );
        assert!(
            outcome.errors.iter().any(|error| error.contains("stale")),
            "expected stale-exception error: {:?}",
            outcome.errors
        );
    }

    #[test]
    fn full_check_empty_reason_fails() {
        let outcome = run_fixture(
            &code_lines(1200, "LEGACY_"),
            Some(("crates/demo/src/lib.rs", 1300, "")),
        );
        assert!(
            outcome
                .errors
                .iter()
                .any(|error| error.contains("empty `reason`")),
            "expected empty-reason error: {:?}",
            outcome.errors
        );
    }

    #[test]
    fn parse_loc_config_reads_multiline_arrays_and_exceptions() {
        let text = concat!(
            "max_lines = 1000\n",
            "include_roots = [\n    \"crates\",\n]\n",
            "exclude_dirs = [\"tests\", \"examples\"] # trailing comment\n",
            "\n[exceptions.\"crates/demo/src/lib.rs\"]\n",
            "max_lines = 1234\n",
            "reason = \"ratcheted # not a comment\"\n",
        );
        let config = parse_loc_config(text).unwrap();
        assert_eq!(config.max_lines, 1000);
        assert_eq!(config.include_roots, vec!["crates".to_owned()]);
        assert_eq!(
            config.exclude_dirs,
            vec!["tests".to_owned(), "examples".to_owned()]
        );
        let entry = &config.exceptions["crates/demo/src/lib.rs"];
        assert_eq!(entry.max_lines, Some(1234));
        assert_eq!(entry.reason.as_deref(), Some("ratcheted # not a comment"));

        let counts: BTreeMap<String, usize> =
            BTreeMap::from([("crates/demo/src/lib.rs".to_owned(), 5)]);
        let errors = super::check_counts(&config, &counts);
        assert!(errors.iter().any(|error| error.contains("stale")));
    }
}
