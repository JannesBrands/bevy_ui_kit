//! String helpers for rewriting gallery source paths, kept for the parity
//! driver's unit tests.

// Pure string helpers formerly shared by `build.rs` and the parity
// interaction driver.
//
// Since the gallery became a library crate dependency of the driver, no
// build script consumes this file any more; the driver still compiles it
// as its `build_helpers` module so its unit tests keep running under
// `cargo test -p material-design-3-examples --examples`. The helper
// functions themselves are now only called from those tests (the driver
// crate carries a matching `dead_code` allow). The file carries plain
// `//` comments only (no inner `//!` attributes) and must not depend on
// anything from the driver.

use std::path::Path;

/// Whether `line` opens an inner `#![allow(...)]` block, tolerating
/// whitespace between `#!`, `allow`, and `(`.
fn is_inner_allow_start(line: &str) -> bool {
    let Some(rest) = line.trim_start().strip_prefix("#!") else {
        return false;
    };
    let Some(rest) = rest.trim_start().strip_prefix('[') else {
        return false;
    };
    let Some(rest) = rest.trim_start().strip_prefix("allow") else {
        return false;
    };
    rest.trim_start().starts_with('(')
}

/// Rewrites a leading `#[path = "gallery/..."]` attribute to the absolute
/// gallery section directory.
///
/// Any indentation, either quote character, and flexible spacing around `=`
/// are accepted. Non-matching lines pass through unchanged.
fn rewrite_path_attr(line: &str, manifest_dir: &Path) -> String {
    let indent_len = line.len() - line.trim_start().len();
    let (indent, code) = line.split_at(indent_len);
    let Some(rest) = code.strip_prefix("#[") else {
        return line.to_owned();
    };
    let Some(rest) = rest.trim_start().strip_prefix("path") else {
        return line.to_owned();
    };
    let Some(rest) = rest.trim_start().strip_prefix('=') else {
        return line.to_owned();
    };
    let rest = rest.trim_start();
    let quote = rest.chars().next().filter(|q| *q == '"' || *q == '\'');
    let Some(quote) = quote else {
        return line.to_owned();
    };
    let Some(after_prefix) = rest[quote.len_utf8()..].strip_prefix("gallery/") else {
        return line.to_owned();
    };
    format!(
        "{indent}#[path = \"{}/{after_prefix}",
        escape_path(&manifest_dir.join("examples/gallery"))
    )
}

/// Renders `path` with forward slashes and escaped double quotes so it can be
/// embedded in a Rust string literal.
fn escape_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .replace('"', "\\\"")
}

/// Renders the module-includable copy of the gallery source.
///
/// Strips the leading `//!` doc block and the leading inner `allow` block
/// (inner attributes cannot come from an `include!`), and rewrites `#[path]`
/// attributes via [`rewrite_path_attr`].
///
/// Only the *leading* block is stripped; lines after the first code line
/// pass through (with path rewriting), which was the documented residual
/// brittleness of the former `build.rs` inclusion.
fn render_gallery_parity_source(source: &str, manifest_dir: &Path) -> String {
    let mut output = String::with_capacity(source.len());
    let mut in_leading_docs = true;
    let mut stripping_allow = false;
    for line in source.lines() {
        if stripping_allow {
            if line.contains(")]") || line.trim_end().ends_with(']') {
                stripping_allow = false;
            }
            continue;
        }
        if in_leading_docs && is_inner_allow_start(line) {
            // The gallery crate root carries an inner `allow` block for demo
            // lints; inner attributes cannot come from an `include!`, and
            // the driver crate carries its own equivalent block.
            stripping_allow = !line.contains(")]");
            continue;
        }
        if in_leading_docs && line.trim_start().starts_with("//!") {
            continue;
        }
        if in_leading_docs && line.trim().is_empty() {
            continue;
        }
        in_leading_docs = false;
        output.push_str(&rewrite_path_attr(line, manifest_dir));
        output.push('\n');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{
        escape_path, is_inner_allow_start, render_gallery_parity_source, rewrite_path_attr,
    };
    use std::path::{Path, PathBuf};

    #[test]
    fn inner_allow_start_recognises_allow_blocks_only() {
        assert!(is_inner_allow_start("#![allow(clippy::all)]"));
        assert!(is_inner_allow_start("#![allow("));
        assert!(is_inner_allow_start("  #! [ allow (clippy::all)]"));
        assert!(is_inner_allow_start("#![ allow (dead_code)]"));
        // Inner attributes other than `allow` are not this helper's job.
        assert!(!is_inner_allow_start("#![deny(clippy::all)]"));
        assert!(!is_inner_allow_start("#![allow]"));
        assert!(!is_inner_allow_start("#[allow(dead_code)]"));
        // Doc comments and code are classified elsewhere in `build.rs`.
        assert!(!is_inner_allow_start("//! leading docs"));
        assert!(!is_inner_allow_start("fn gallery() {}"));
        assert!(!is_inner_allow_start("let x = 1; #![allow(dead_code)]"));
        assert!(!is_inner_allow_start(""));
    }

    #[test]
    fn rewrite_path_attr_only_rewrites_gallery_path_attributes() {
        let manifest = PathBuf::from("/manifest");
        assert_eq!(
            rewrite_path_attr("#[path = \"gallery/sections.rs\"]", &manifest),
            "#[path = \"/manifest/examples/gallery/sections.rs\"]"
        );
        // Indentation and flexible spacing are preserved/tolerated, and
        // any trailing code on the line survives the rewrite.
        assert_eq!(
            rewrite_path_attr("    #[path=\"gallery/motion.rs\"] mod motion;", &manifest),
            "    #[path = \"/manifest/examples/gallery/motion.rs\"] mod motion;"
        );
        // Single quotes are accepted as the opening quote.
        assert_eq!(
            rewrite_path_attr("#[path = 'gallery/a.rs']", &manifest),
            "#[path = \"/manifest/examples/gallery/a.rs']"
        );
        // Other prefixes, attributes and non-attribute lines pass through.
        assert_eq!(
            rewrite_path_attr("#[path = \"other/a.rs\"]", &manifest),
            "#[path = \"other/a.rs\"]"
        );
        assert_eq!(
            rewrite_path_attr("#[allow(dead_code)]", &manifest),
            "#[allow(dead_code)]"
        );
        assert_eq!(
            rewrite_path_attr("let p = \"gallery/a.rs\";", &manifest),
            "let p = \"gallery/a.rs\";"
        );
        // An expression value has no quote after `=` and is left alone
        // (the documented brittleness: it fails later, in the driver).
        assert_eq!(
            rewrite_path_attr("#[path = concat!(\"gallery\", \"/a.rs\")]", &manifest),
            "#[path = concat!(\"gallery\", \"/a.rs\")]"
        );
    }

    #[test]
    fn escape_path_escapes_backslashes_and_quotes() {
        assert_eq!(
            escape_path(Path::new(r"C:\Users\example\gallery")),
            "C:/Users/example/gallery"
        );
        assert_eq!(escape_path(Path::new("plain/path")), "plain/path");
        assert_eq!(escape_path(Path::new("a\"b")), "a\\\"b");
        assert_eq!(escape_path(Path::new("")), "");
    }

    #[test]
    fn render_strips_leading_gallery_header_and_rewrites_paths() {
        let source = "\
            //! Interactive gallery.\n\
            //!\n\
            //! More docs.\n\
            \n\
            #![allow(\n\
            \x20   clippy::all,\n\
            \x20   reason = \"demo\"\n\
            )]\n\
            \n\
            use std::path::Path;\n\
            \n\
            #[path = \"gallery/sections.rs\"]\n\
            mod sections;\n\
            \n\
            fn after() {}\n";
        let expected = "\
            use std::path::Path;\n\
            \n\
            #[path = \"/manifest/examples/gallery/sections.rs\"]\n\
            mod sections;\n\
            \n\
            fn after() {}\n";
        assert_eq!(
            render_gallery_parity_source(source, Path::new("/manifest")),
            expected
        );
    }

    #[test]
    fn render_does_not_strip_after_code_has_started() {
        // Single-line leading allow is stripped; once code starts, later
        // doc/allow-looking lines pass through unchanged (only the
        // leading block is stripped — the documented brittleness).
        let source = "#![allow(dead_code)]\nfn first() {}\n//! kept\n#![allow(clippy::all)]\n";
        let expected = "fn first() {}\n//! kept\n#![allow(clippy::all)]\n";
        assert_eq!(
            render_gallery_parity_source(source, Path::new("/manifest")),
            expected
        );
    }
}
