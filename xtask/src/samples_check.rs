//! `samples-check` subcommand: validates `samples/manifest.toml` against
//! documentation pages and widget sample route registrations.
//!
//! The checker verifies unique sample IDs, routes, docs paths, and
//! `(family, slug)` pairs; that every docs page exists under `docs/src/`,
//! contains a Markdown heading and at least 120 words of prose before its
//! first `<iframe`, and embeds exactly one `<iframe>` whose `src` is
//! `../../demo/<family>/?sample=<route>`; and that the quoted route literal
//! appears in Rust sources under `crates/widget_samples/src/samples/<family>/`.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const FAMILIES: [&str; 3] = ["foundation", "material", "cupertino"];
const MIN_PROSE_WORDS: usize = 120;
const USAGE: &str = "Usage: cargo run --quiet -p xtask -- samples-check [--list-missing]";

/// Deserialized contents of `samples/manifest.toml`.
#[derive(Debug, Deserialize)]
struct Manifest {
    version: u32,
    #[serde(default)]
    sample: Vec<Sample>,
}

/// One manifest entry: a widget demo with its docs page and route.
#[derive(Debug, Deserialize)]
struct Sample {
    id: String,
    family: String,
    category: String,
    title: String,
    slug: String,
    route: String,
    docs: String,
}

/// Per-family totals of samples and of docs pages and routes found or missing.
#[derive(Debug, Default)]
struct FamilySummary {
    samples: usize,
    docs_present: usize,
    docs_missing: usize,
    routes_present: usize,
    routes_missing: usize,
}

/// A sample whose docs page was not found under `docs/src/`.
#[derive(Debug)]
struct MissingDoc {
    id: String,
    family: String,
    route: String,
    docs_path: String,
}

/// A sample whose route literal was not registered in its family's Rust sources.
#[derive(Debug)]
struct MissingRoute {
    id: String,
    family: String,
    route: String,
    source_dir: String,
}

/// Results of one validation run, shared by the default and `--list-missing` output.
#[derive(Debug)]
struct CheckReport {
    total_samples: usize,
    summaries: BTreeMap<String, FamilySummary>,
    missing_docs: Vec<MissingDoc>,
    missing_routes: Vec<MissingRoute>,
    errors: Vec<String>,
}

impl CheckReport {
    /// Creates an empty report with a zeroed summary for every known family.
    fn new() -> Self {
        let summaries = FAMILIES
            .iter()
            .map(|family| ((*family).to_owned(), FamilySummary::default()))
            .collect();
        Self {
            total_samples: 0,
            summaries,
            missing_docs: Vec::new(),
            missing_routes: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// Returns the total of errors, missing docs and missing routes.
    const fn issue_count(&self) -> usize {
        self.errors.len() + self.missing_docs.len() + self.missing_routes.len()
    }
}

/// Ids, routes, docs paths and `(family, slug)` pairs seen so far, to detect duplicates.
#[derive(Default)]
struct SeenFields {
    ids: BTreeSet<String>,
    routes: BTreeMap<String, String>,
    docs: BTreeMap<String, String>,
    slugs: BTreeMap<(String, String), String>,
}

/// Entry point for the `samples-check` subcommand; `args` excludes the
/// subcommand name.
#[allow(
    clippy::redundant_pub_crate,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "unreachable_pub deny; CLI reports go to stdout/stderr"
)]
pub(super) fn run(args: &[String]) -> ExitCode {
    let list_missing = match args {
        [] => false,
        [flag] if flag == "--list-missing" => true,
        [flag] if matches!(flag.as_str(), "--help" | "-h" | "help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!(
                "samples-check: unknown arguments: {}\n{USAGE}",
                args.join(" ")
            );
            return ExitCode::from(2);
        }
    };
    let current_dir = match env::current_dir() {
        Ok(dir) => dir,
        Err(error) => {
            eprintln!("samples-check: failed to determine current directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    let Some(root) = crate::find_samples_root(&current_dir) else {
        eprintln!(
            "samples-check: could not find `samples/manifest.toml` or `loc-limit.toml` at or \
             above {}; run xtask from the workspace root",
            current_dir.display()
        );
        return ExitCode::FAILURE;
    };
    match run_check(&root) {
        Ok(report) => {
            if list_missing {
                report_missing(&report);
                ExitCode::SUCCESS
            } else {
                report_default(&report)
            }
        }
        Err(error) => {
            eprintln!("samples-check: FAILED: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Parses the manifest text and rejects versions other than 1.
fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let manifest: Manifest =
        toml::from_str(text).map_err(|error| format!("samples/manifest.toml: {error}"))?;
    if manifest.version != 1 {
        return Err(format!(
            "samples/manifest.toml: unsupported version {} (expected 1)",
            manifest.version
        ));
    }
    Ok(manifest)
}

/// Reads `samples/manifest.toml` under `root` and validates every sample entry.
fn run_check(root: &Path) -> Result<CheckReport, String> {
    let manifest_path = root.join("samples/manifest.toml");
    let manifest_text = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("failed to read {}: {error}", manifest_path.display()))?;
    let manifest = parse_manifest(&manifest_text)?;
    let mut report = CheckReport::new();
    let mut seen = SeenFields::default();
    let mut family_sources: BTreeMap<String, Option<String>> = BTreeMap::new();

    for (index, sample) in manifest.sample.iter().enumerate() {
        report.total_samples += 1;
        let label = sample_label(sample, index);
        validate_required_fields(sample, &label, &mut report.errors);
        check_duplicates(sample, &label, &mut seen, &mut report.errors);
        let family_is_known = FAMILIES.contains(&sample.family.as_str());
        if !family_is_known {
            report.errors.push(format!(
                "{label}: unknown family `{}` (expected foundation, material, or cupertino)",
                sample.family
            ));
        }
        check_docs(root, sample, &label, &mut report);
        if family_is_known {
            check_route(root, sample, &mut family_sources, &mut report)?;
        }
    }

    Ok(report)
}

/// Builds a readable label for a sample, falling back to its position when the id is empty.
fn sample_label(sample: &Sample, index: usize) -> String {
    if sample.id.trim().is_empty() {
        format!("sample #{}", index + 1)
    } else {
        format!("sample `{}`", sample.id)
    }
}

/// Records an error for each required sample field that is empty or whitespace.
fn validate_required_fields(sample: &Sample, label: &str, errors: &mut Vec<String>) {
    let required = [
        ("id", sample.id.as_str()),
        ("family", sample.family.as_str()),
        ("category", sample.category.as_str()),
        ("title", sample.title.as_str()),
        ("slug", sample.slug.as_str()),
        ("route", sample.route.as_str()),
        ("docs", sample.docs.as_str()),
    ];
    for (field, value) in required {
        if value.trim().is_empty() {
            errors.push(format!("{label}: `{field}` must not be empty"));
        }
    }
}

/// Records an error for each id, route, docs path or `(family, slug)` pair already seen.
fn check_duplicates(sample: &Sample, label: &str, seen: &mut SeenFields, errors: &mut Vec<String>) {
    if !seen.ids.insert(sample.id.clone()) {
        errors.push(format!("{label}: duplicate sample id `{}`", sample.id));
    }
    if let Some(previous) = seen.routes.insert(sample.route.clone(), sample.id.clone()) {
        errors.push(format!(
            "{label}: duplicate route `{}` (also used by `{previous}`)",
            sample.route
        ));
    }
    if let Some(previous) = seen.docs.insert(sample.docs.clone(), sample.id.clone()) {
        errors.push(format!(
            "{label}: duplicate docs path `{}` (also used by `{previous}`)",
            sample.docs
        ));
    }
    let slug_key = (sample.family.clone(), sample.slug.clone());
    if let Some(previous) = seen.slugs.insert(slug_key, sample.id.clone()) {
        errors.push(format!(
            "{label}: duplicate (family, slug) (`{}`, `{}`) (also used by `{previous}`)",
            sample.family, sample.slug
        ));
    }
}

/// Checks that the sample's docs page exists, updates the family summary and validates it.
fn check_docs(root: &Path, sample: &Sample, label: &str, report: &mut CheckReport) {
    let docs_path = root.join("docs/src").join(&sample.docs);
    let docs_display = format!("docs/src/{}", sample.docs);
    if docs_path.is_file() {
        if let Some(summary) = report.summaries.get_mut(&sample.family) {
            summary.samples += 1;
            summary.docs_present += 1;
        }
        match fs::read_to_string(&docs_path) {
            Ok(text) => validate_docs(sample, &text, &docs_display, &mut report.errors),
            Err(error) => report.errors.push(format!(
                "{label}: failed to read {}: {error}",
                docs_path.display()
            )),
        }
    } else {
        if let Some(summary) = report.summaries.get_mut(&sample.family) {
            summary.samples += 1;
            summary.docs_missing += 1;
        }
        report.missing_docs.push(MissingDoc {
            id: sample.id.clone(),
            family: sample.family.clone(),
            route: sample.route.clone(),
            docs_path: docs_display,
        });
    }
}

/// Checks that the sample's route literal appears in its family's Rust sources.
///
/// Loads each family's sources once and caches them in `family_sources`. Updates
/// the family summary and records a [`MissingRoute`] when the literal is absent.
fn check_route(
    root: &Path,
    sample: &Sample,
    family_sources: &mut BTreeMap<String, Option<String>>,
    report: &mut CheckReport,
) -> Result<(), String> {
    if !family_sources.contains_key(&sample.family) {
        let source_dir = root
            .join("crates/widget_samples/src/samples")
            .join(&sample.family);
        let loaded = load_rust_sources(&source_dir)?;
        family_sources.insert(sample.family.clone(), loaded);
    }
    let needle = format!("\"{}\"", sample.route);
    let found = family_sources
        .get(&sample.family)
        .and_then(Option::as_ref)
        .is_some_and(|sources| sources.contains(&needle));
    if found {
        if let Some(summary) = report.summaries.get_mut(&sample.family) {
            summary.routes_present += 1;
        }
    } else {
        if let Some(summary) = report.summaries.get_mut(&sample.family) {
            summary.routes_missing += 1;
        }
        report.missing_routes.push(MissingRoute {
            id: sample.id.clone(),
            family: sample.family.clone(),
            route: sample.route.clone(),
            source_dir: format!("crates/widget_samples/src/samples/{}", sample.family),
        });
    }
    Ok(())
}

/// Validates a docs page's heading, prose word count and embedded `<iframe>`.
fn validate_docs(sample: &Sample, text: &str, docs_display: &str, errors: &mut Vec<String>) {
    let label = if sample.id.trim().is_empty() {
        format!("sample with route `{}`", sample.route)
    } else {
        format!("sample `{}`", sample.id)
    };
    if !has_markdown_heading(text) {
        errors.push(format!(
            "{label}: {docs_display} has no Markdown `#` heading"
        ));
    }
    let words = prose_words_before_iframe(text);
    if words < MIN_PROSE_WORDS {
        errors.push(format!(
            "{label}: {docs_display} has {words} word(s) of prose before the first `<iframe` \
             (need at least {MIN_PROSE_WORDS})"
        ));
    }
    let expected_src = format!("../../demo/{}/?sample={}", sample.family, sample.route);
    if let Err(message) = check_iframe(text, &expected_src) {
        errors.push(format!("{label}: {docs_display}: {message}"));
    }
}

/// Concatenates every `.rs` file under `dir`, or returns `None` if it is not a directory.
fn load_rust_sources(dir: &Path) -> Result<Option<String>, String> {
    if !dir.is_dir() {
        return Ok(None);
    }
    let mut files = Vec::new();
    collect_rust_files(dir, &mut files)?;
    let mut combined = String::new();
    for path in files {
        let source = fs::read_to_string(&path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        combined.push_str(&source);
        combined.push('\n');
    }
    Ok(Some(combined))
}

/// Recursively collects all `.rs` files under `dir` into `files`.
fn collect_rust_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("failed to read directory {}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry
            .map_err(|error| format!("failed to read directory {}: {error}", dir.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("failed to stat {}: {error}", path.display()))?;
        if file_type.is_dir() {
            collect_rust_files(&path, files)?;
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

/// Returns `true` when `text` contains a Markdown ATX heading (`#`..`######`
/// followed by whitespace or end of line).
fn has_markdown_heading(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim_start();
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        if hashes == 0 || hashes > 6 {
            return false;
        }
        trimmed[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
    })
}

/// Returns the byte index of the first `<iframe`, matched case-insensitively.
fn find_first_iframe_index(text: &str) -> Option<usize> {
    text.to_ascii_lowercase().find("<iframe")
}

/// Counts words in the prose before the first `<iframe` occurrence, dropping
/// leading Markdown heading markers and whitespace-only/punctuation tokens.
fn prose_words_before_iframe(text: &str) -> usize {
    let before = find_first_iframe_index(text).map_or(text, |index| &text[..index]);
    let mut words = 0;
    for line in before.lines() {
        let trimmed = line.trim();
        let stripped = trimmed.trim_start_matches('#').trim_start();
        words += stripped
            .split_whitespace()
            .filter(|word| word.chars().any(char::is_alphanumeric))
            .count();
    }
    words
}

/// Verifies that `text` embeds exactly one `<iframe>` whose `src` equals `expected_src`.
fn check_iframe(text: &str, expected_src: &str) -> Result<(), String> {
    let iframes = extract_iframe_srcs(text);
    match iframes.as_slice() {
        [] => Err(format!(
            "missing <iframe> (expected src=\"{expected_src}\")"
        )),
        [None] => Err(format!(
            "<iframe> is missing a src attribute (expected src=\"{expected_src}\")"
        )),
        [Some(actual)] if actual == expected_src => Ok(()),
        [Some(actual)] => Err(format!(
            "<iframe> src is \"{actual}\", expected \"{expected_src}\""
        )),
        _ => Err(format!(
            "expected exactly one <iframe> with src=\"{expected_src}\", found {} <iframe> tag(s)",
            iframes.len()
        )),
    }
}

/// Extracts the `src` value of every `<iframe>` tag, using `None` when it has none.
///
/// A tag whose `src` attribute is missing yields `None`; a tag that is never
/// closed also yields `None` and ends the scan.
fn extract_iframe_srcs(text: &str) -> Vec<Option<String>> {
    let lower = text.to_ascii_lowercase();
    let mut srcs = Vec::new();
    let mut cursor = 0;
    while let Some(relative) = lower[cursor..].find("<iframe") {
        let tag_start = cursor + relative;
        let after_name = tag_start + "<iframe".len();
        let next_char = text[after_name..].chars().next();
        if let Some(ch) = next_char
            && !ch.is_whitespace()
            && !matches!(ch, '>' | '/')
        {
            cursor = after_name;
            continue;
        }
        let Some(end) = find_tag_end(text, after_name) else {
            srcs.push(None);
            break;
        };
        srcs.push(extract_src_attribute(&text[after_name..end]));
        cursor = end + 1;
    }
    srcs
}

/// Returns the index of the `>` closing a tag, ignoring `>` inside quoted values.
fn find_tag_end(text: &str, from: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (offset, ch) in text[from..].char_indices() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '>' => return Some(from + offset),
            _ => {}
        }
    }
    None
}

/// Parses a tag body and returns the last `src` value, quoted or bare.
fn extract_src_attribute(body: &str) -> Option<String> {
    let bytes = body.as_bytes();
    let mut index = 0;
    let mut src = None;
    while index < bytes.len() {
        while index < bytes.len() && (bytes[index].is_ascii_whitespace() || bytes[index] == b'/') {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let name_start = index;
        while index < bytes.len()
            && (bytes[index].is_ascii_alphanumeric()
                || matches!(bytes[index], b'_' | b'-' | b':' | b'.'))
        {
            index += 1;
        }
        if index == name_start {
            let width = body[index..].chars().next().map_or(1, char::len_utf8);
            index += width;
            continue;
        }
        let name = body[name_start..index].to_ascii_lowercase();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let mut value = None;
        if index < bytes.len() && bytes[index] == b'=' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && (bytes[index] == b'"' || bytes[index] == b'\'') {
                let quote = bytes[index];
                index += 1;
                let value_start = index;
                while index < bytes.len() && bytes[index] != quote {
                    index += 1;
                }
                value = Some(body[value_start..index].to_owned());
                if index < bytes.len() {
                    index += 1;
                }
            } else {
                let value_start = index;
                while index < bytes.len()
                    && !bytes[index].is_ascii_whitespace()
                    && !matches!(bytes[index], b'>' | b'/')
                {
                    index += 1;
                }
                value = Some(body[value_start..index].to_owned());
            }
        }
        if name == "src" && value.is_some() {
            src = value;
        }
    }
    src
}

#[allow(
    clippy::print_stdout,
    reason = "CLI tool: per-family sample summary is printed to stdout"
)]
/// Prints the total sample count and a per-family breakdown of docs and routes.
fn print_summary(report: &CheckReport) {
    println!(
        "samples-check: {} sample(s) in manifest",
        report.total_samples
    );
    for family in FAMILIES {
        if let Some(summary) = report.summaries.get(family) {
            println!(
                "  {family}: {} sample(s) (docs: {} present, {} missing; routes: {} present, {} missing)",
                summary.samples,
                summary.docs_present,
                summary.docs_missing,
                summary.routes_present,
                summary.routes_missing
            );
        }
    }
}

#[allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "CLI tool: samples-check reports results on stdout and failures on stderr"
)]
/// Prints the full report and returns a failing exit code when any issue was found.
fn report_default(report: &CheckReport) -> ExitCode {
    print_summary(report);
    let issues = report.issue_count();
    if issues == 0 {
        println!("samples-check: ok");
        return ExitCode::SUCCESS;
    }
    for error in &report.errors {
        eprintln!("samples-check: FAILED: {error}");
    }
    for item in &report.missing_docs {
        eprintln!(
            "samples-check: FAILED: sample `{}` [{}] route `{}`: missing docs file {}",
            item.id, item.family, item.route, item.docs_path
        );
    }
    for item in &report.missing_routes {
        eprintln!(
            "samples-check: FAILED: sample `{}` [{}] route `{}`: route literal \"{}\" not found \
             under {}/",
            item.id, item.family, item.route, item.route, item.source_dir
        );
    }
    eprintln!(
        "samples-check: FAILED with {issues} issue(s) ({} missing docs, {} missing routes, {} other issue(s))",
        report.missing_docs.len(),
        report.missing_routes.len(),
        report.errors.len()
    );
    ExitCode::FAILURE
}

#[allow(
    clippy::print_stdout,
    reason = "CLI tool: --list-missing prints its informational report to stdout"
)]
/// Prints the summary plus every missing docs page, missing route and other error.
fn report_missing(report: &CheckReport) {
    print_summary(report);
    println!("missing docs ({}):", report.missing_docs.len());
    for item in &report.missing_docs {
        println!(
            "  {} [{}] route \"{}\": {}",
            item.id, item.family, item.route, item.docs_path
        );
    }
    println!("missing routes ({}):", report.missing_routes.len());
    for item in &report.missing_routes {
        println!(
            "  {} [{}] route \"{}\": no \"{}\" literal under {}/",
            item.id, item.family, item.route, item.route, item.source_dir
        );
    }
    if !report.errors.is_empty() {
        println!("other issues ({}):", report.errors.len());
        for error in &report.errors {
            println!("  {error}");
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "unit tests exercise fixture checks; unwraps and assertion failures are test failures"
)]
mod tests {
    use super::{
        CheckReport, check_iframe, has_markdown_heading, parse_manifest, prose_words_before_iframe,
        run_check,
    };
    use crate::TempDirGuard;
    use std::fs;
    use std::path::Path;

    fn write_fixture(root: &Path, relative: &str, content: &str) {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    fn manifest_entry(id: &str, family: &str, slug: &str, route: &str, docs: &str) -> String {
        format!(
            "[[sample]]\n\
             id = \"{id}\"\n\
             family = \"{family}\"\n\
             category = \"Category\"\n\
             title = \"Title\"\n\
             slug = \"{slug}\"\n\
             route = \"{route}\"\n\
             docs = \"{docs}\"\n\n"
        )
    }

    #[test]
    fn parse_manifest_reads_entries_and_rejects_bad_version() {
        let text = format!(
            "version = 1\n\n{}",
            manifest_entry(
                "FND-L01",
                "foundation",
                "row",
                "foundation-row",
                "samples/foundation/row.md"
            )
        );
        let manifest = parse_manifest(&text).unwrap();
        assert_eq!(manifest.version, 1);
        assert_eq!(manifest.sample.len(), 1);
        let sample = &manifest.sample[0];
        assert_eq!(sample.id, "FND-L01");
        assert_eq!(sample.route, "foundation-row");
        assert_eq!(sample.docs, "samples/foundation/row.md");

        let wrong_version = parse_manifest(&text.replace("version = 1", "version = 2"));
        assert!(
            wrong_version.unwrap_err().contains("unsupported version 2"),
            "wrong version must fail"
        );
        assert!(
            parse_manifest("version = 1\n\n[[sample]]\nid = \"x\"\n").is_err(),
            "missing required sample fields must fail"
        );
    }

    #[test]
    fn heading_prose_and_iframe_helpers() {
        assert!(has_markdown_heading("# Row\nbody"));
        assert!(has_markdown_heading("intro\n\n### Details\nbody"));
        assert!(!has_markdown_heading("#hashtag\nbody"));
        assert!(!has_markdown_heading("plain prose only"));

        let words = format!("## Row\n\n{}", "alpha ".repeat(120));
        assert_eq!(prose_words_before_iframe(&words), 121);
        assert_eq!(
            prose_words_before_iframe("one two\n<iframe src=\"x\">three four"),
            2
        );
        assert_eq!(
            prose_words_before_iframe("# Title\n\n-- **bold**\n<iframe>tail"),
            2
        );

        let expected = "../../demo/foundation/?sample=foundation-row";
        let multi_attrs = concat!(
            "<p>before</p>\n",
            "<iframe\n",
            "  title=\"Row demo\"\n",
            "  loading=\"lazy\"\n",
            "  src=\"../../demo/foundation/?sample=foundation-row\"\n",
            "></iframe>"
        );
        assert!(check_iframe(multi_attrs, expected).is_ok());
        assert!(
            check_iframe(
                "<iframe width='100%' src='../../demo/foundation/?sample=foundation-row'></iframe>",
                expected
            )
            .is_ok()
        );
        assert!(
            check_iframe(
                "<iframe data-src=\"other\" src=\"../../demo/foundation/?sample=wrong\"></iframe>",
                expected
            )
            .unwrap_err()
            .contains("expected")
        );
        assert!(
            check_iframe("<p>no iframe</p>", expected)
                .unwrap_err()
                .contains("missing <iframe>")
        );
        let twice = format!("{multi_attrs}{multi_attrs}");
        assert!(
            check_iframe(&twice, expected)
                .unwrap_err()
                .contains("exactly one")
        );
    }

    #[test]
    fn full_fixture_counts_present_and_missing_items() {
        let guard = TempDirGuard::new().unwrap();
        let root = &guard.path;
        let manifest = format!(
            "version = 1\n\n{}{}",
            manifest_entry(
                "FND-L01",
                "foundation",
                "row",
                "foundation-row",
                "foundation/row.md"
            ),
            manifest_entry(
                "FND-L02",
                "foundation",
                "column",
                "foundation-column",
                "foundation/column.md"
            ),
        );
        write_fixture(root, "samples/manifest.toml", &manifest);
        let prose = "word ".repeat(125);
        let docs = format!(
            "# Row\n\n{prose}\n\n<iframe title=\"Row\" loading=\"lazy\" \
             src=\"../../demo/foundation/?sample=foundation-row\"></iframe>\n"
        );
        write_fixture(root, "docs/src/foundation/row.md", &docs);
        write_fixture(
            root,
            "crates/widget_samples/src/samples/foundation/layout/mod.rs",
            "pub fn spawn(route: &str) -> bool { route == \"foundation-row\" }\n",
        );

        let report = run_check(root).unwrap();
        assert_eq!(report.total_samples, 2);
        assert!(
            report.errors.is_empty(),
            "unexpected errors: {:?}",
            report.errors
        );
        assert_eq!(report.missing_docs.len(), 1);
        assert_eq!(report.missing_docs[0].id, "FND-L02");
        assert_eq!(report.missing_routes.len(), 1);
        assert_eq!(report.missing_routes[0].id, "FND-L02");
        let foundation = &report.summaries["foundation"];
        assert_eq!(foundation.samples, 2);
        assert_eq!(foundation.docs_present, 1);
        assert_eq!(foundation.docs_missing, 1);
        assert_eq!(foundation.routes_present, 1);
        assert_eq!(foundation.routes_missing, 1);
    }

    #[test]
    fn full_fixture_reports_duplicates_and_bad_docs_content() {
        let guard = TempDirGuard::new().unwrap();
        let root = &guard.path;
        let entry = manifest_entry(
            "FND-L01",
            "foundation",
            "row",
            "foundation-row",
            "foundation/row.md",
        );
        let manifest = format!("version = 1\n\n{entry}{entry}");
        write_fixture(root, "samples/manifest.toml", &manifest);
        let docs = concat!(
            "# Row\n\n",
            "short prose\n\n",
            "<iframe title=\"Row\" src=\"../../demo/foundation/?sample=wrong\"></iframe>\n"
        );
        write_fixture(root, "docs/src/foundation/row.md", docs);
        write_fixture(
            root,
            "crates/widget_samples/src/samples/foundation/layout/mod.rs",
            "pub fn spawn() { let _ = \"foundation-row\"; }\n",
        );

        let report = run_check(root).unwrap();
        let errors = report.errors.join("\n");
        for needle in [
            "duplicate sample id",
            "duplicate route",
            "duplicate docs path",
            "duplicate (family, slug)",
            "word(s) of prose",
            "expected \"../../demo/foundation/?sample=foundation-row\"",
        ] {
            assert!(
                errors.contains(needle),
                "missing error {needle:?}: {errors}"
            );
        }
        assert!(report.missing_docs.is_empty());
        assert!(report.missing_routes.is_empty());
        assert_eq!(CheckReport::new().issue_count(), 0);
    }
}
