//! Rust code-line counting (tokei-compatible semantics) for the
//! `loc-check` command, split out of `main.rs`. See the counting
//! section comment in the moved code for the classification rules.

// ── Rust code-line counting (tokei-compatible semantics) ─────────────────────
//
// Reproduces the line classification the `tokei` library (15.x) applies to
// Rust sources, without the dependency: a per-line fast path for lines that
// contain none of the "important" syntax starts (`"`, `#"`, `/*`, `///`,
// `//!`), and a byte-scanning state machine (string / raw-string / nested
// block-comment modes, `///`/`//!` doc blocks consumed as Markdown blobs)
// for the remaining lines. A line counts as code unless it is blank, a
// comment, or consumed by a doc-comment block; lines that start inside a
// block comment count as comments even when code follows the closing `*/`
// on the same line, exactly as tokei classifies them.

/// Returns whether `byte` is whitespace: a space or a control byte in
/// `\t`..=`\r`.
#[allow(
    clippy::redundant_pub_crate,
    reason = "the loc module is private to the binary root; pub(crate) is the intended ceiling"
)]
pub(crate) const fn is_ascii_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

/// Trims whitespace bytes (see `is_ascii_whitespace`) from both ends of `bytes`.
fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|byte| !is_ascii_whitespace(*byte))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|byte| !is_ascii_whitespace(*byte))
        .map_or(start, |index| index + 1);
    &bytes[start..end]
}

/// Trims whitespace bytes (see `is_ascii_whitespace`) from the start of `bytes`.
fn trim_ascii_start(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|byte| !is_ascii_whitespace(*byte))
        .unwrap_or(bytes.len());
    &bytes[start..]
}

/// Returns whether `haystack` contains `needle`; an empty needle never matches.
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

/// Line ranges `(start, end)` including the `\n` terminator, matching
/// `grep_searcher::LineStep`: a trailing terminator does not produce an
/// extra empty line, and neither does an empty input.
fn line_ranges(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0usize;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            ranges.push((start, index + 1));
            start = index + 1;
        }
    }
    if start < bytes.len() {
        ranges.push((start, bytes.len()));
    }
    ranges
}

/// If `window` (the unprocessed remainder of the file) starts a quote end,
/// an escaped backslash, or an escaped quote, returns how many bytes to
/// skip. Mirrors tokei's `parse_end_of_quote`, including that the escape
/// branches stay disabled after a verbatim quote until the next quote.
fn parse_end_of_quote(
    window: &[u8],
    quote: &mut Option<&'static [u8]>,
    quote_verbatim: bool,
) -> Option<usize> {
    if let Some(end) = *quote
        && window.starts_with(end)
    {
        *quote = None;
        return Some(end.len());
    }
    if quote_verbatim {
        return None;
    }
    if window.starts_with(b"\\\\") {
        return Some(2);
    }
    if window.starts_with(b"\\")
        && (window[1..].starts_with(b"\"") || window[1..].starts_with(b"#\""))
    {
        return Some(2);
    }
    None
}

/// If the remainder of the file from `offset` trims to a `///` or `//!` doc
/// comment, returns the byte offset just past the consecutive doc-comment
/// lines sharing that syntax (the Markdown blob tokei consumes), or the
/// offset where the first following non-doc line starts.
fn doc_block_end(bytes: &[u8], offset: usize) -> Option<usize> {
    let rest = trim_ascii_start(&bytes[offset..]);
    let syntax: &[u8] = if rest.starts_with(b"///") {
        b"///"
    } else if rest.starts_with(b"//!") {
        b"//!"
    } else {
        return None;
    };
    let mut end_of_block = bytes.len();
    let mut pos = offset;
    loop {
        if pos >= bytes.len() {
            break;
        }
        let chunk_end = bytes[pos..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(bytes.len(), |index| pos + index + 1);
        if trim_ascii_start(&bytes[pos..chunk_end]).starts_with(syntax) {
            end_of_block = chunk_end;
            pos = chunk_end;
        } else {
            end_of_block = pos;
            break;
        }
    }
    Some(end_of_block)
}

/// Returns the byte length of a char literal starting at `window`, if any.
///
/// Handles `'"'`, `'\''`, `'\n'`, `'\xNN'`, and `'\u{…}'`, including the
/// `b'…'` byte-char form, which reaches this check at its `'`. The scanner
/// uses the length to skip over the literal instead of mistaking a `"` inside
/// it for a string start.
///
/// Lifetimes (`'a`, `'static`, `'_`, labels) are not char literals and return
/// `None`: they have no closing `'` right after the single (escaped)
/// character.
fn char_literal_len(window: &[u8]) -> Option<usize> {
    let rest = window.strip_prefix(b"'")?;
    if rest.first() == Some(&b'\\') {
        // Escaped char literal.
        match rest.get(1) {
            Some(b'u') if rest.get(2) == Some(&b'{') => {
                let close = rest.iter().position(|byte| *byte == b'}')?;
                if rest.get(close + 1) == Some(&b'\'') {
                    return Some(close + 3);
                }
                return None;
            }
            Some(b'x')
                if rest.len() >= 5
                    && rest[2].is_ascii_hexdigit()
                    && rest[3].is_ascii_hexdigit() =>
            {
                return if rest[4] == b'\'' { Some(6) } else { None };
            }
            Some(_) if rest.get(2) == Some(&b'\'') => return Some(4),
            _ => return None,
        }
    }
    // Unescaped char literal: exactly one Unicode character, then `'`.
    let first = *rest.first().filter(|byte| **byte != b'\'')?;
    let char_len = if first < 0x80 {
        1
    } else if first >= 0xf0 {
        4
    } else if first >= 0xe0 {
        3
    } else if first >= 0xc0 {
        2
    } else {
        return None;
    };
    if rest.get(char_len) == Some(&b'\'') {
        Some(char_len + 2)
    } else {
        None
    }
}

/// If `window` starts a string/raw-string literal or a (nested) block
/// comment, enters the corresponding mode and returns the start length.
fn parse_quote_or_comment_start(
    window: &[u8],
    quote: &mut Option<&'static [u8]>,
    quote_verbatim: &mut bool,
    stack: &mut Vec<&'static [u8]>,
) -> Option<usize> {
    if quote.is_none() && stack.is_empty() {
        if let Some(len) = char_literal_len(window) {
            return Some(len);
        }
        let (end, verbatim, len): (&'static [u8], bool, usize) =
            if window.starts_with(b"br##\"") || window.starts_with(b"cr##\"") {
                (b"\"##", true, 5)
            } else if window.starts_with(b"r##\"") {
                (b"\"##", true, 4)
            } else if window.starts_with(b"br#\"") || window.starts_with(b"cr#\"") {
                (b"\"#", true, 4)
            } else if window.starts_with(b"r#\"") {
                (b"\"#", true, 3)
            } else if window.starts_with(b"br\"") || window.starts_with(b"cr\"") {
                // Plain raw strings are verbatim too: a `\"` inside does not
                // escape anything, and the next `"` ends the literal.
                (b"\"", true, 3)
            } else if window.starts_with(b"r\"") {
                (b"\"", true, 2)
            } else if window.starts_with(b"b\"") || window.starts_with(b"c\"") {
                (b"\"", false, 2)
            } else if window.starts_with(b"\"") {
                (b"\"", false, 1)
            } else if window.starts_with(b"#\"") {
                (b"\"#", false, 2)
            } else {
                return parse_block_comment_start(window, *quote, stack);
            };
        *quote = Some(end);
        *quote_verbatim = verbatim;
        return Some(len);
    }
    parse_block_comment_start(window, *quote, stack)
}

/// If `window` starts a `/*` block comment outside a quote, pushes its end
/// marker and returns the start length.
fn parse_block_comment_start(
    window: &[u8],
    quote: Option<&'static [u8]>,
    stack: &mut Vec<&'static [u8]>,
) -> Option<usize> {
    if quote.is_none() && window.starts_with(b"/*") {
        stack.push(b"*/");
        return Some(2);
    }
    None
}

/// Whether a scanned line is a comment under tokei's rules: a line wholly
/// made of `//…` or `/*…*/`, any line started inside a block comment, or a
/// line starting a block comment that is still open. Lines ending inside a
/// string literal are code.
fn line_is_comment(
    trimmed: &[u8],
    quote: Option<&'static [u8]>,
    stack: &[&'static [u8]],
    started_in_comments: bool,
) -> bool {
    if quote.is_some() {
        return false;
    }
    let whole_line_is_comment =
        trimmed.starts_with(b"//") || (trimmed.starts_with(b"/*") && trimmed.ends_with(b"*/"));
    if whole_line_is_comment || started_in_comments {
        return true;
    }
    stack.last().is_some() && trimmed.starts_with(b"/*")
}

/// Counts non-test code lines in stripped Rust source with tokei's Rust
/// semantics (see the section comment above).
#[allow(
    clippy::redundant_pub_crate,
    reason = "the loc module is private to the binary root; pub(crate) is the intended ceiling"
)]
pub(crate) fn count_rust_code_lines(source: &str) -> usize {
    let bytes = source.as_bytes();
    let lines = line_ranges(bytes);
    let mut code = 0usize;
    let mut quote: Option<&'static [u8]> = None;
    let mut quote_verbatim = false;
    let mut stack: Vec<&'static [u8]> = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let (start, end) = lines[index];
        let trimmed = trim_ascii(&bytes[start..end]);
        let plain = quote.is_none() && stack.is_empty();
        if plain {
            if trimmed.is_empty() {
                index += 1;
                continue;
            }
            let needs_scan = contains_bytes(trimmed, b"\"")
                || contains_bytes(trimmed, b"#\"")
                || contains_bytes(trimmed, b"/*")
                || contains_bytes(trimmed, b"///")
                || contains_bytes(trimmed, b"//!");
            if !needs_scan {
                if !trimmed.starts_with(b"//") {
                    code += 1;
                }
                index += 1;
                continue;
            }
        }
        let started_in_comments = !stack.is_empty();
        let mut skip = 0usize;
        let mut consumed_end: Option<usize> = None;
        for offset in start..end {
            if skip != 0 {
                skip -= 1;
                continue;
            }
            let window = &bytes[offset..];
            if trim_ascii(window).is_empty() {
                break;
            }
            if let Some(amount) = parse_end_of_quote(window, &mut quote, quote_verbatim) {
                skip = amount - 1;
                continue;
            }
            if stack
                .last()
                .is_some_and(|end_marker| window.starts_with(end_marker))
            {
                stack.pop();
                skip = 1;
                continue;
            }
            if quote.is_some() {
                continue;
            }
            if stack.is_empty()
                && let Some(doc_end) = doc_block_end(bytes, offset)
            {
                consumed_end = Some(doc_end);
                break;
            }
            if let Some(amount) =
                parse_quote_or_comment_start(window, &mut quote, &mut quote_verbatim, &mut stack)
            {
                skip = amount - 1;
                continue;
            }
            if stack.is_empty() && window.starts_with(b"//") {
                break;
            }
        }
        if let Some(doc_end) = consumed_end {
            index += 1;
            while index < lines.len() && lines[index].0 < doc_end {
                index += 1;
            }
            continue;
        }
        if !line_is_comment(trimmed, quote, &stack, started_in_comments) {
            code += 1;
        }
        index += 1;
    }
    code
}
