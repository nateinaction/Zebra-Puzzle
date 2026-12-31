//! Lints from the "How we check" sections of the ADRs, run as tests so they
//! fail the same CI job as everything else.
#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "integration-test helpers sit outside #[test] fns, where clippy's test allowance does not reach"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every file under `dir` with one of the extensions, as (relative path, text).
fn files(dir: &str, extensions: &[&str]) -> Vec<(String, String)> {
    fn walk(dir: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("directory").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, extensions, out);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e))
            {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    walk(&root().join(dir), extensions, &mut paths);
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let text = fs::read_to_string(&p).expect("readable");
            (
                p.strip_prefix(root())
                    .expect("inside")
                    .display()
                    .to_string(),
                text,
            )
        })
        .collect()
}

// ---------------------------------------------------------------- ADR 0002

/// Words the glossary says to avoid, minus words that are themselves defined
/// terms (for example "Theme", which is avoided for tile sets but is the name
/// of the light or dark appearance).
fn avoided_words() -> Vec<String> {
    let glossary = read("GLOSSARY.md");
    let defined: Vec<String> = glossary
        .lines()
        .filter_map(|l| {
            l.strip_prefix("**")?
                .split_once("**")
                .map(|(t, _)| t.to_lowercase())
        })
        .collect();
    let mut words = Vec::new();
    for line in glossary.lines() {
        let Some(list) = line.strip_prefix("_Avoid_:") else {
            continue;
        };
        for item in list.split(',') {
            let word = item.split('(').next().unwrap_or("").trim().to_lowercase();
            if !word.is_empty() && !defined.contains(&word) {
                words.push(word);
            }
        }
    }
    words.sort();
    words.dedup();
    words
}

/// The player-facing text of a message file: values only, with placeables
/// and ids removed.
fn message_text(ftl: &str) -> String {
    let mut out = String::new();
    for line in ftl.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        let text = if line.starts_with(|c: char| c.is_ascii_lowercase()) {
            line.split_once(" =").map_or(line, |(_, v)| v)
        } else {
            line
        };
        let mut depth = 0_u32;
        for c in text.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ if depth == 0 => out.push(c),
                _ => {}
            }
        }
        out.push('\n');
    }
    out
}

fn contains_word(text: &str, word: &str) -> bool {
    let lower = text.to_lowercase();
    lower.match_indices(word).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

#[test]
fn english_messages_avoid_the_words_the_glossary_forbids() {
    let text = message_text(&read("crates/text/locales/en.ftl"));
    let avoided = avoided_words();
    assert!(avoided.len() > 10, "the glossary lists words to avoid");
    let found: Vec<&String> = avoided.iter().filter(|w| contains_word(&text, w)).collect();
    assert!(
        found.is_empty(),
        "glossary words to avoid appear in en.ftl: {found:?}"
    );
}

/// The 1-based line number of byte offset `offset` in `source`.
fn line_at(source: &str, offset: usize) -> usize {
    source[..offset].bytes().filter(|&b| b == b'\n').count() + 1
}

/// Advances past a Rust line (`//`) or nested block (`/* ... */`) comment.
fn skip_rust_comment(bytes: &[u8], i: usize, end: usize) -> Option<usize> {
    if i + 1 >= end || bytes[i] != b'/' {
        return None;
    }
    if bytes[i + 1] == b'/' {
        let mut j = i + 2;
        while j < end && bytes[j] != b'\n' {
            j += 1;
        }
        return Some(j);
    }
    if bytes[i + 1] == b'*' {
        let mut j = i + 2;
        let mut depth = 1usize;
        while j + 1 < end && depth > 0 {
            if bytes[j] == b'/' && bytes[j + 1] == b'*' {
                depth += 1;
                j += 2;
            } else if bytes[j] == b'*' && bytes[j + 1] == b'/' {
                depth -= 1;
                j += 2;
            } else {
                j += 1;
            }
        }
        return Some(j);
    }
    None
}

/// Decodes a Rust string literal (`"..."` or `r#"..."#`) starting at `i`,
/// returning its decoded text and the byte index immediately after it.
fn parse_rust_string(source: &str, i: usize, end: usize) -> Option<(String, usize)> {
    let bytes = source.as_bytes();
    if i >= end {
        return None;
    }
    // Raw string: r"...", r#"..."#, etc.
    if bytes[i] == b'r' {
        let mut j = i + 1;
        while j < end && bytes[j] == b'#' {
            j += 1;
        }
        if j < end && bytes[j] == b'"' {
            let hashes = j - (i + 1);
            let content_start = j + 1;
            j = content_start;
            while j < end {
                if bytes[j] == b'"'
                    && j + 1 + hashes <= end
                    && bytes[j + 1..j + 1 + hashes].iter().all(|&b| b == b'#')
                {
                    return Some((source[content_start..j].to_string(), j + 1 + hashes));
                }
                j += 1;
            }
            return Some((source[content_start..end].to_string(), end));
        }
        return None;
    }
    if bytes[i] != b'"' {
        return None;
    }
    let mut out = String::new();
    let mut chars = source[i + 1..end].char_indices().peekable();
    while let Some((off, ch)) = chars.next() {
        match ch {
            '"' => return Some((out, i + 1 + off + 1)),
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('0') => out.push('\0'),
                Some('\n') => {
                    while chars.peek().is_some_and(|&(_, c)| c.is_whitespace()) {
                        chars.next();
                    }
                }
                Some('x') => {
                    let h1 = chars.next().map(|(_, c)| c);
                    let h2 = chars.next().map(|(_, c)| c);
                    if let (Some(a), Some(b)) = (h1, h2) {
                        let hex = [a, b].into_iter().collect::<String>();
                        if let Ok(v) = u8::from_str_radix(&hex, 16) {
                            out.push(char::from(v));
                        }
                    }
                }
                Some('u') if chars.peek().is_some_and(|&(_, c)| c == '{') => {
                    chars.next();
                    let mut hex = String::new();
                    for (_, c) in chars.by_ref() {
                        if c == '}' {
                            break;
                        }
                        if c != '_' {
                            hex.push(c);
                        }
                    }
                    if let Some(decoded) =
                        u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                    {
                        out.push(decoded);
                    }
                }
                Some(other) => out.push(other),
                None => break,
            },
            other => out.push(other),
        }
    }
    Some((out, end))
}

/// Skips a Rust char literal (`'a'`, `'\n'`, `'\u{...}'`), returning `None`
/// for lifetimes like `'static`.
fn skip_rust_char(source: &str, i: usize, end: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if i >= end || bytes[i] != b'\'' {
        return None;
    }
    let rest = &source[i + 1..end];
    if rest.starts_with('\\') {
        let mut iter = rest.char_indices().skip(1);
        for (off, c) in iter.by_ref() {
            if c == '\'' {
                return Some(i + 1 + off + 1);
            }
            if c == '\n' {
                return None;
            }
        }
        return None;
    }
    let mut iter = rest.char_indices();
    let (_, first) = iter.next()?;
    if first == '\'' || first == '\n' {
        return None;
    }
    let (close_off, second) = iter.next()?;
    (second == '\'').then_some(i + 1 + close_off + 1)
}

/// Finds the byte index of the matching closing delimiter (`}`, `)`, `]`) for
/// the opening delimiter at `open`, skipping comments, strings and chars.
fn find_matching_delim(source: &str, open: usize, end: usize) -> usize {
    let bytes = source.as_bytes();
    let (up, down) = match bytes[open] {
        b'{' => (b'{', b'}'),
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        _ => return open,
    };
    let mut i = open + 1;
    let mut depth = 1usize;
    while i < end && depth > 0 {
        if let Some(next) = skip_rust_comment(bytes, i, end) {
            i = next;
        } else if let Some((_, next)) = parse_rust_string(source, i, end) {
            i = next;
        } else if let Some(next) = skip_rust_char(source, i, end) {
            i = next;
        } else if bytes[i] == up {
            depth += 1;
            i += 1;
        } else if bytes[i] == down {
            depth -= 1;
            if depth == 0 {
                return i;
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    end
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// If `view! {` starts at `i`, returns the byte index of the opening `{`.
fn view_macro_brace(bytes: &[u8], i: usize, start: usize, end: usize) -> Option<usize> {
    if i > start && is_ident_byte(bytes[i - 1]) {
        return None;
    }
    if i + 4 > end || &bytes[i..i + 4] != b"view" {
        return None;
    }
    let mut j = i + 4;
    while j < end && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    if j >= end || bytes[j] != b'!' {
        return None;
    }
    j += 1;
    while j < end && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    (j < end && bytes[j] == b'{').then_some(j)
}

/// Scans Rust code in `source[start..end]` for `view! { ... }` blocks.
fn scan_rust_for_views(
    path: &str,
    source: &str,
    start: usize,
    end: usize,
    allowed: &[&str],
    found: &mut Vec<String>,
) {
    let bytes = source.as_bytes();
    let mut i = start;
    while i < end {
        if let Some(next) = skip_rust_comment(bytes, i, end) {
            i = next;
        } else if let Some((_, next)) = parse_rust_string(source, i, end) {
            i = next;
        } else if let Some(next) = skip_rust_char(source, i, end) {
            i = next;
        } else if let Some(brace) = view_macro_brace(bytes, i, start, end) {
            let close = find_matching_delim(source, brace, end);
            scan_view_body(path, source, brace + 1, close, allowed, found);
            i = (close + 1).min(end);
        } else {
            i += 1;
        }
    }
}

/// Checks whether a player-facing HTML attribute starts at `i` inside a tag,
/// returning `(attr_name, decoded_value, next_index)` when its value is a
/// string literal.
fn match_text_attr(
    source: &str,
    i: usize,
    tag_start: usize,
    end: usize,
) -> Option<(&'static str, String, usize)> {
    let bytes = source.as_bytes();
    if i > tag_start && (is_ident_byte(bytes[i - 1]) || bytes[i - 1] == b'-') {
        return None;
    }
    for attr in ["aria-label", "title", "placeholder", "alt"] {
        let ab = attr.as_bytes();
        if i + ab.len() <= end && &bytes[i..i + ab.len()] == ab {
            let mut j = i + ab.len();
            while j < end && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < end && bytes[j] == b'=' {
                j += 1;
                while j < end && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if let Some((text, next)) = parse_rust_string(source, j, end) {
                    return Some((attr, text, next));
                }
            }
        }
    }
    None
}

/// Scans an HTML/component tag starting at `<` (`tag_start`) inside a `view!`
/// block, returning the byte index immediately after its closing `>`.
fn scan_view_tag(
    path: &str,
    source: &str,
    tag_start: usize,
    end: usize,
    allowed: &[&str],
    found: &mut Vec<String>,
) -> usize {
    let bytes = source.as_bytes();
    let mut i = tag_start + 1;
    while i < end {
        if let Some(next) = skip_rust_comment(bytes, i, end) {
            i = next;
        } else if let Some(brace) = view_macro_brace(bytes, i, tag_start + 1, end) {
            let close = find_matching_delim(source, brace, end);
            scan_view_body(path, source, brace + 1, close, allowed, found);
            i = (close + 1).min(end);
        } else if matches!(bytes[i], b'{' | b'(' | b'[') {
            let close = find_matching_delim(source, i, end);
            scan_rust_for_views(path, source, i + 1, close, allowed, found);
            i = (close + 1).min(end);
        } else if let Some((attr, text, next)) = match_text_attr(source, i, tag_start + 1, end) {
            if !allowed.contains(&text.as_str()) && text.chars().any(char::is_alphabetic) {
                found.push(format!("{path}:{}: {attr}={text:?}", line_at(source, i)));
            }
            i = next;
        } else if let Some((_, next)) = parse_rust_string(source, i, end) {
            i = next;
        } else if let Some(next) = skip_rust_char(source, i, end) {
            i = next;
        } else if bytes[i] == b'>' {
            let arrow = i > tag_start + 1 && matches!(bytes[i - 1], b'-' | b'=');
            if !arrow {
                return i + 1;
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    end
}

/// Scans the body of a `view! { ... }` macro for hard-coded text literals
/// (single-line or multiline) and hard-coded text attributes.
fn scan_view_body(
    path: &str,
    source: &str,
    start: usize,
    end: usize,
    allowed: &[&str],
    found: &mut Vec<String>,
) {
    let bytes = source.as_bytes();
    let mut i = start;
    while i < end {
        if let Some(next) = skip_rust_comment(bytes, i, end) {
            i = next;
        } else if bytes[i] == b'{' {
            let close = find_matching_delim(source, i, end);
            scan_rust_for_views(path, source, i + 1, close, allowed, found);
            i = (close + 1).min(end);
        } else if bytes[i] == b'<' {
            i = scan_view_tag(path, source, i, end, allowed, found);
        } else if let Some((text, next)) = parse_rust_string(source, i, end) {
            if !allowed.contains(&text.as_str()) && text.chars().any(char::is_alphabetic) {
                found.push(format!("{path}:{}: {text:?}", line_at(source, i)));
            }
            i = next;
        } else {
            i += 1;
        }
    }
}

fn find_hard_coded_view_text(path: &str, source: &str) -> Vec<String> {
    // Names and symbols that are not translated: each language's own name,
    // and glyphs that are not words.
    let allowed = ["English", "Español", "?", "⚠ ✖ ◌"];
    let mut found = Vec::new();
    scan_rust_for_views(path, source, 0, source.len(), &allowed, &mut found);
    found
}

/// Text a player can read that is written straight into the views instead of
/// coming from a message file. Catches single-line and multiline text literals
/// and attributes inside `view!` macros.
#[test]
fn no_player_facing_text_is_hard_coded_in_the_views() {
    let mut found = Vec::new();
    for (path, source) in files("crates/web/src", &["rs"]) {
        found.extend(find_hard_coded_view_text(&path, &source));
    }
    assert!(
        found.is_empty(),
        "hard-coded player-facing text:\n{}",
        found.join("\n")
    );
}

#[test]
fn view_text_lint_catches_multiline_literals_and_ignores_rust_code() {
    let bad = r#"
        fn example() {
            view! {
                <button type="button">
                    "Click me"
                </button>
                <p>"Hello
                    world"</p>
                <span aria-label="Hard-coded label">"\u{2190}"</span>
                <For each=items key=|x| *x children=|_| view! { <p>"Nested text"</p> } />
            }
        }
    "#;
    let found = find_hard_coded_view_text("test.rs", bad);
    assert_eq!(found.len(), 4, "expected 4 violations, got {found:?}");
    assert!(found.iter().any(|f| f.contains("Click me")));
    assert!(found.iter().any(|f| f.contains("Hello")));
    assert!(found.iter().any(|f| f.contains("aria-label=")));
    assert!(found.iter().any(|f| f.contains("Nested text")));

    let good = r#"
        // view! { <p>"ignored comment"</p> }
        fn example() {
            let msg = "plain rust string outside view";
            view! {
                // "comment inside view"
                <button type="button" class="primary" aria-label=move || say("key")>
                    "\u{2190}"
                    {move || say("button-label", &[])}
                </button>
                <p>": "{msg}</p>
            }
        }
    "#;
    assert_eq!(
        find_hard_coded_view_text("test.rs", good),
        Vec::<String>::new()
    );
}

fn skip_ws_and_comments(bytes: &[u8], mut i: usize, end: usize) -> usize {
    while i < end {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
        } else if let Some(next) = skip_rust_comment(bytes, i, end) {
            i = next;
        } else {
            break;
        }
    }
    i
}

/// If a `#[cfg(test)]` attribute starts at `i`, returns the byte index
/// immediately after the annotated item (its `{ ... }` block or `;`).
fn skip_cfg_test_item(source: &str, i: usize, end: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if i + 2 > end || bytes[i] != b'#' || bytes[i + 1] != b'[' {
        return None;
    }
    let attr_close = find_matching_delim(source, i + 1, end);
    if attr_close >= end {
        return None;
    }
    let inner: String = source[i + 2..attr_close]
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    if inner != "cfg(test)" {
        return None;
    }
    let mut j = attr_close + 1;
    loop {
        j = skip_ws_and_comments(bytes, j, end);
        if j + 1 < end && bytes[j] == b'#' && bytes[j + 1] == b'[' {
            let close = find_matching_delim(source, j + 1, end);
            j = (close + 1).min(end);
        } else {
            break;
        }
    }
    while j < end {
        if let Some(next) = skip_rust_comment(bytes, j, end) {
            j = next;
        } else if let Some((_, next)) = parse_rust_string(source, j, end) {
            j = next;
        } else if let Some(next) = skip_rust_char(source, j, end) {
            j = next;
        } else if bytes[j] == b'{' {
            let close = find_matching_delim(source, j, end);
            return Some((close + 1).min(end));
        } else if bytes[j] == b';' {
            return Some(j + 1);
        } else if matches!(bytes[j], b'(' | b'[') {
            let close = find_matching_delim(source, j, end);
            j = (close + 1).min(end);
        } else {
            j += 1;
        }
    }
    Some(end)
}

/// All message IDs defined in a Fluent `.ftl` file (lines starting with ASCII
/// lowercase followed by ` =`).
fn fluent_message_ids(ftl: &str) -> BTreeSet<String> {
    ftl.lines()
        .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()))
        .filter_map(|line| line.split_once(" =").map(|(id, _)| id.trim().to_string()))
        .collect()
}

/// Matches a Fluent lookup call starting at `i` (`say(`, `.say(`, `.message(`,
/// `.format(`, or `.has_message(`), returning the byte index of the opening `(`.
fn fluent_call_open_paren(bytes: &[u8], i: usize, start: usize, end: usize) -> Option<usize> {
    let after_name = if bytes[i] == b'.' {
        let name_start = skip_ws_and_comments(bytes, i + 1, end);
        let mut matched = None;
        for name in ["say", "message", "format", "has_message"] {
            let nb = name.as_bytes();
            if name_start + nb.len() <= end
                && &bytes[name_start..name_start + nb.len()] == nb
                && (name_start + nb.len() == end || !is_ident_byte(bytes[name_start + nb.len()]))
            {
                matched = Some(name_start + nb.len());
                break;
            }
        }
        matched?
    } else if (i == start || (!is_ident_byte(bytes[i - 1]) && bytes[i - 1] != b'.'))
        && i + 3 <= end
        && &bytes[i..i + 3] == b"say"
        && (i + 3 == end || !is_ident_byte(bytes[i + 3]))
    {
        i + 3
    } else {
        return None;
    };
    let paren = skip_ws_and_comments(bytes, after_name, end);
    (paren < end && bytes[paren] == b'(').then_some(paren)
}

/// Finds the end of the first argument inside `source[arg_start..close_paren]`,
/// stopping at the first top-level `,` or `close_paren`.
fn first_arg_end(source: &str, arg_start: usize, close_paren: usize) -> usize {
    let bytes = source.as_bytes();
    let mut i = arg_start;
    while i < close_paren {
        if let Some(next) = skip_rust_comment(bytes, i, close_paren) {
            i = next;
        } else if let Some((_, next)) = parse_rust_string(source, i, close_paren) {
            i = next;
        } else if let Some(next) = skip_rust_char(source, i, close_paren) {
            i = next;
        } else if matches!(bytes[i], b'(' | b'[' | b'{') {
            let close = find_matching_delim(source, i, close_paren);
            i = (close + 1).min(close_paren);
        } else if bytes[i] == b',' {
            return i;
        } else {
            i += 1;
        }
    }
    close_paren
}

/// Extracts string-literal message keys from a first-argument expression
/// (either a direct string literal or `if ... { "..." } else { "..." }`).
fn extract_literal_keys(
    source: &str,
    start: usize,
    end: usize,
    depth: usize,
    out: &mut Vec<(usize, String)>,
) {
    if depth > 4 {
        return;
    }
    let bytes = source.as_bytes();
    let p = skip_ws_and_comments(bytes, start, end);
    if p >= end {
        return;
    }
    if let Some((text, next)) = parse_rust_string(source, p, end) {
        if skip_ws_and_comments(bytes, next, end) >= end {
            out.push((p, text));
        }
        return;
    }
    if p + 2 <= end && &bytes[p..p + 2] == b"if" && (p + 2 == end || !is_ident_byte(bytes[p + 2])) {
        let mut j = p + 2;
        while j < end {
            if let Some(next) = skip_rust_comment(bytes, j, end) {
                j = next;
            } else if let Some((_, next)) = parse_rust_string(source, j, end) {
                j = next;
            } else if let Some(next) = skip_rust_char(source, j, end) {
                j = next;
            } else if matches!(bytes[j], b'(' | b'[') {
                let close = find_matching_delim(source, j, end);
                j = (close + 1).min(end);
            } else if bytes[j] == b'{' {
                let then_close = find_matching_delim(source, j, end);
                extract_literal_keys(source, j + 1, then_close, depth + 1, out);
                let after_then = skip_ws_and_comments(bytes, (then_close + 1).min(end), end);
                if after_then + 4 <= end
                    && &bytes[after_then..after_then + 4] == b"else"
                    && (after_then + 4 == end || !is_ident_byte(bytes[after_then + 4]))
                {
                    let else_start = skip_ws_and_comments(bytes, after_then + 4, end);
                    if else_start < end && bytes[else_start] == b'{' {
                        let else_close = find_matching_delim(source, else_start, end);
                        extract_literal_keys(source, else_start + 1, else_close, depth + 1, out);
                    } else {
                        extract_literal_keys(source, else_start, end, depth + 1, out);
                    }
                }
                return;
            } else {
                j += 1;
            }
        }
    }
}

fn find_unknown_fluent_keys(path: &str, source: &str, known: &BTreeSet<String>) -> Vec<String> {
    let bytes = source.as_bytes();
    let end = source.len();
    let mut found = Vec::new();
    let mut i = 0;
    while i < end {
        if let Some(next) = skip_rust_comment(bytes, i, end) {
            i = next;
        } else if let Some(next) = skip_cfg_test_item(source, i, end) {
            i = next;
        } else if let Some((_, next)) = parse_rust_string(source, i, end) {
            i = next;
        } else if let Some(next) = skip_rust_char(source, i, end) {
            i = next;
        } else if let Some(open_paren) = fluent_call_open_paren(bytes, i, 0, end) {
            let close_paren = find_matching_delim(source, open_paren, end);
            let arg_end = first_arg_end(source, open_paren + 1, close_paren);
            let mut keys = Vec::new();
            extract_literal_keys(source, open_paren + 1, arg_end, 0, &mut keys);
            for (offset, key) in keys {
                if !known.contains(&key) {
                    found.push(format!(
                        "{path}:{}: unknown Fluent key {key:?}",
                        line_at(source, offset)
                    ));
                }
            }
            i = open_paren + 1;
        } else {
            i += 1;
        }
    }
    found
}

/// Every literal Fluent message key passed to `say`, `.say`, `.message`,
/// `.format`, or `.has_message` in `crates/web/src` must exist in `en.ftl`
/// (ADR 0002 / ADR 0012).
#[test]
fn every_literal_fluent_key_in_the_web_crate_exists_in_english() {
    let known = fluent_message_ids(&read("crates/text/locales/en.ftl"));
    assert!(known.len() > 50, "en.ftl defines player-facing messages");
    let mut found = Vec::new();
    for (path, source) in files("crates/web/src", &["rs"]) {
        found.extend(find_unknown_fluent_keys(&path, &source, &known));
    }
    assert!(
        found.is_empty(),
        "unknown Fluent message keys in crates/web/src:\n{}",
        found.join("\n")
    );
}

/// Every shape color in [`zebra_core::tiles::Color::ALL`] must have a
/// `family-{id}` entry in every locale file.
#[test]
fn every_shape_color_has_a_family_name_in_every_locale() {
    let locales = files("crates/text/locales", &["ftl"]);
    assert_eq!(locales.len(), zebra_core::language::Language::ALL.len());
    for (path, source) in locales {
        let ids = fluent_message_ids(&source);
        for color in zebra_core::tiles::Color::ALL {
            let key = format!("family-{}", color.id());
            assert!(ids.contains(&key), "{path} lacks `{key}`");
        }
    }
}

#[test]
fn fluent_key_lint_catches_unknown_keys_and_ignores_comments_and_valid_keys() {
    let known = fluent_message_ids("title = Zebra\naction-hide = Hide\naction-close = Close\n");
    let sample = r#"
        // say("commented-out-key", &[])
        /* i18n.say("block-comment-key", &[]) */
        fn render(i18n: I18n, hide: bool) {
            let ok = say("title", &[]);
            let ok_branch = i18n.say(if hide { "action-hide" } else { "action-close" }, &[]);
            let bad1 = say("no-such-key", &[]);
            let bad2 = i18n.say("bad-key", &[]);
            let bad3 = text.format("missing-format", &[]);
            let bad4 = text.message("missing-msg");
            let bad5 = text.has_message("missing-check");
            let bad6 = say(if hide { "action-hide" } else { "missing-branch" }, &[]);
            let ignored_str = "say(\"not-a-call\")";
        }
        #[cfg(test)]
        mod tests {
            fn t() {
                let _ = say("test-only-key", &[]);
            }
        }
    "#;
    let found = find_unknown_fluent_keys("sample.rs", sample, &known);
    assert_eq!(found.len(), 6, "expected 6 unknown keys, got {found:?}");
    assert!(found.iter().any(|f| f.contains("no-such-key")));
    assert!(found.iter().any(|f| f.contains("bad-key")));
    assert!(found.iter().any(|f| f.contains("missing-format")));
    assert!(found.iter().any(|f| f.contains("missing-msg")));
    assert!(found.iter().any(|f| f.contains("missing-check")));
    assert!(found.iter().any(|f| f.contains("missing-branch")));
}

// ---------------------------------------------------------------- ADR 0003

#[test]
fn an_engagement_feature_is_registered_before_the_player_data_mentions_it() {
    // `ENGAGEMENT` in the data crate is the registry, and a test there asserts
    // that every entry is off by default. Anything named here that the player
    // data mentions must be in it. The core never knows of any of them.
    let engagement = [
        "timer",
        "score",
        "streak",
        "notification",
        "leaderboard",
        "reminder",
        "daily",
    ];
    let data = read("crates/data/src/lib.rs").to_lowercase();
    let registry = data
        .split_once("pub const engagement")
        .and_then(|(_, rest)| rest.split_once(';')?.1.split_once(';'))
        .map(|(entries, _)| entries.to_string())
        .expect("the data crate has a registry of engagement features");
    let core = files("crates/core/src", &["rs"]);
    for word in engagement {
        assert!(
            !data.contains(word) || registry.contains(&format!("(\"{word}\"")),
            "player data mentions {word}, which is not in the registry"
        );
        for (path, source) in &core {
            assert!(
                !source.to_lowercase().contains(word),
                "{path} mentions {word}"
            );
        }
    }
}

// ---------------------------------------------------------------- ADR 0005

#[test]
fn no_code_reaches_the_network_except_the_service_worker_cache_fallback() {
    let banned = [
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "sendBeacon",
        "EventSource",
        "navigator.connection",
    ];
    let mut sources = files("crates", &["rs"]);
    sources.extend(files("site", &["js", "html"]));
    for (path, source) in sources {
        if path.ends_with("site/sw.js") || path.contains("crates/policy/") {
            // The service worker asks the same-origin server first and falls back
            // to its cache when offline; the page's Content Security Policy forbids any
            // other origin, and a browser check confirms it.
            continue;
        }
        for word in banned {
            assert!(!source.contains(word), "{path} uses {word}");
        }
    }
}

#[test]
fn the_site_names_no_other_origin() {
    for (path, source) in files("site", &["html", "js"])
        .into_iter()
        .chain(files("crates/web", &["css"]))
    {
        assert!(
            !source.contains("http://") && !source.contains("https://"),
            "{path} names an external origin"
        );
    }
    let page = read("site/index.html");
    assert!(
        page.contains("default-src 'none'"),
        "the page sets a strict policy"
    );
    assert!(page.contains("connect-src 'self'"));
    // 'wasm-unsafe-eval' is needed to run WebAssembly and nothing more.
    assert!(!page.contains("'unsafe-inline'") && !page.contains("'unsafe-eval'"));
}

const BANNED_FINGERPRINTING_APIS: &[&str] = &[
    "userAgent",
    "user_agent",
    "hardwareConcurrency",
    "hardware_concurrency",
    "deviceMemory",
    "device_memory",
    "colorDepth",
    "color_depth",
    "pixelDepth",
    "pixel_depth",
    "toDataURL",
    "to_data_url",
    "WebGL",
    "webgl",
    "getBattery",
    "get_battery",
    "OfflineAudioContext",
    "createDynamicsCompressor",
    "navigator.plugins",
    "navigator.mimeTypes",
];

fn push_newlines(out: &mut String, slice: &str) {
    for _ in slice.bytes().filter(|&b| b == b'\n') {
        out.push('\n');
    }
}

/// Removes Rust comments and `#[cfg(test)]` items while preserving string
/// literals and line numbers.
fn strip_rust_comments_and_tests(source: &str) -> String {
    let bytes = source.as_bytes();
    let end = source.len();
    let mut out = String::with_capacity(end);
    let mut i = 0;
    while i < end {
        if let Some(next) = skip_rust_comment(bytes, i, end) {
            push_newlines(&mut out, &source[i..next]);
            out.push(' ');
            i = next;
        } else if let Some(next) = skip_cfg_test_item(source, i, end) {
            push_newlines(&mut out, &source[i..next]);
            out.push(' ');
            i = next;
        } else if let Some((_, next)) = parse_rust_string(source, i, end) {
            out.push_str(&source[i..next]);
            i = next;
        } else if let Some(next) = skip_rust_char(source, i, end) {
            out.push_str(&source[i..next]);
            i = next;
        } else if let Some(ch) = source[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// Removes JS line (`//`) and block (`/* ... */`) comments while preserving
/// string/template literals and line numbers.
fn strip_js_comments(source: &str) -> String {
    let bytes = source.as_bytes();
    let end = source.len();
    let mut out = String::with_capacity(end);
    let mut i = 0;
    while i < end {
        if matches!(bytes[i], b'"' | b'\'' | b'`') {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < end {
                if bytes[i] == b'\\' && i + 1 < end {
                    i += 1;
                    if let Some(ch) = source[i..end].chars().next() {
                        i += ch.len_utf8();
                    }
                } else if bytes[i] == quote {
                    i += 1;
                    break;
                } else if let Some(ch) = source[i..end].chars().next() {
                    i += ch.len_utf8();
                } else {
                    break;
                }
            }
            out.push_str(&source[start..i]);
        } else if i + 1 < end && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            let start = i;
            i += 2;
            while i < end && bytes[i] != b'\n' {
                i += 1;
            }
            push_newlines(&mut out, &source[start..i]);
            out.push(' ');
        } else if i + 1 < end && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < end && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(end);
            push_newlines(&mut out, &source[start..i]);
            out.push(' ');
        } else if let Some(ch) = source[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// Removes HTML `<!-- ... -->` comments while preserving line numbers.
fn strip_html_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        if let Some((comment, after)) = rest[start + 4..].split_once("-->") {
            push_newlines(&mut out, comment);
            out.push(' ');
            rest = after;
        } else {
            push_newlines(&mut out, &rest[start..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn find_fingerprinting_apis(path: &str, source: &str) -> Vec<String> {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let cleaned = match ext.as_deref() {
        Some("rs") => strip_rust_comments_and_tests(source),
        Some("js") => strip_js_comments(source),
        Some("html") => strip_html_comments(source),
        _ => source.to_string(),
    };
    let mut found = Vec::new();
    for api in BANNED_FINGERPRINTING_APIS {
        for (offset, _) in cleaned.match_indices(api) {
            found.push(format!(
                "{path}:{}: uses fingerprinting API `{api}`",
                line_at(&cleaned, offset)
            ));
        }
    }
    found
}

/// ADR 0005: the game reads no device details beyond layout and the language
/// setting.
#[test]
fn no_code_uses_device_fingerprinting_apis() {
    let mut sources = files("crates/web/src", &["rs"]);
    sources.extend(files("site", &["js", "html"]));
    let mut found = Vec::new();
    for (path, source) in sources {
        found.extend(find_fingerprinting_apis(&path, &source));
    }
    assert!(
        found.is_empty(),
        "device fingerprinting APIs found:\n{}",
        found.join("\n")
    );
}

#[test]
fn fingerprinting_lint_catches_banned_apis_and_ignores_comments_and_tests() {
    let rust_bad = r#"
        // navigator.userAgent is banned in comments? No, comments are ignored.
        /* hardwareConcurrency in a block comment */
        fn probe() {
            let _ = nav.user_agent();
            let _ = canvas.to_data_url();
            let _ = canvas.get_context("webgl");
            let _ = nav.hardware_concurrency();
        }
        #[cfg(test)]
        mod tests {
            fn ignored() {
                let _ = "OfflineAudioContext";
            }
        }
    "#;
    let rust_found = find_fingerprinting_apis("probe.rs", rust_bad);
    assert_eq!(rust_found.len(), 4, "expected 4 Rust hits: {rust_found:?}");
    assert!(rust_found.iter().any(|f| f.contains("user_agent")));
    assert!(rust_found.iter().any(|f| f.contains("to_data_url")));
    assert!(rust_found.iter().any(|f| f.contains("webgl")));
    assert!(rust_found
        .iter()
        .any(|f| f.contains("hardware_concurrency")));

    let js_bad = r"
        // navigator.userAgent ignored in comment
        const ua = navigator.userAgent;
        const plugins = navigator.plugins;
        const ctx = new OfflineAudioContext(1, 44100, 44100);
    ";
    let js_found = find_fingerprinting_apis("probe.js", js_bad);
    assert_eq!(js_found.len(), 3, "expected 3 JS hits: {js_found:?}");
    assert!(js_found.iter().any(|f| f.contains("userAgent")));
    assert!(js_found.iter().any(|f| f.contains("navigator.plugins")));
    assert!(js_found.iter().any(|f| f.contains("OfflineAudioContext")));

    let clean_js = "navigator.serviceWorker.register('./sw.js');";
    assert_eq!(
        find_fingerprinting_apis("start.js", clean_js),
        Vec::<String>::new()
    );
}

// ---------------------------------------------------------------- ADR 0001

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .split_once("*/")
            .map_or("", |(_, after)| after);
    }
    out.push_str(rest);
    out
}

fn normalize_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_reduced_motion_media(prelude: &str) -> bool {
    let lower = prelude.to_lowercase();
    let Some((_, after)) = lower.split_once("prefers-reduced-motion") else {
        return false;
    };
    let Some((_, val)) = after.split_once(':') else {
        return false;
    };
    val.trim_start().starts_with("reduce")
}

/// The trailing pseudo-element of a selector (e.g. `"::before"`), if any.
fn trailing_pseudo_element(selector: &str) -> Option<&str> {
    let last_part = selector.split_whitespace().last()?;
    let at = last_part.rfind("::")?;
    let pseudo = &last_part[at..];
    let name_end = pseudo[2..]
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .map_or(pseudo.len(), |i| i + 2);
    Some(&pseudo[..name_end])
}

#[derive(Default)]
struct CssMotion {
    violations: Vec<String>,
    transitioning: Vec<String>,
    /// `(normalized_selector, is_important)` for selectors disabled under
    /// `@media (prefers-reduced-motion: reduce)`.
    disabled_in_reduced_motion: Vec<(String, bool)>,
}

fn inspect_css_declarations(
    selectors: &[String],
    body: &str,
    in_reduced_motion: bool,
    out: &mut CssMotion,
) {
    for decl in body.split(';') {
        let Some((raw_prop, raw_val)) = decl.split_once(':') else {
            continue;
        };
        let prop = raw_prop.trim().to_lowercase();
        let val = normalize_ws(raw_val).to_lowercase();
        if prop.contains("blink") || val.contains("blink") {
            out.violations
                .push(format!("uses blink in `{prop}: {val}`"));
        }
        if prop == "animation-name" || prop == "animation" || prop.starts_with("animation-") {
            let allowed_off = in_reduced_motion
                && prop == "animation"
                && (val == "none" || val == "none !important");
            if !allowed_off {
                out.violations.push(format!("uses `{prop}: {val}`"));
            }
        }
        if prop == "transition" || prop.starts_with("transition-") {
            if in_reduced_motion {
                if prop == "transition" && (val == "none" || val == "none !important") {
                    let important = val.ends_with("!important");
                    for sel in selectors {
                        out.disabled_in_reduced_motion
                            .push((sel.clone(), important));
                    }
                }
            } else {
                let is_noop = (prop == "transition" && val == "none")
                    || (prop == "transition-duration" && (val == "0s" || val == "0ms"));
                if !is_noop {
                    out.transitioning.extend(selectors.iter().cloned());
                }
            }
        }
    }
}

fn parse_css_blocks(css: &str, in_reduced_motion: bool, out: &mut CssMotion) {
    let bytes = css.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        // Scan prelude up to `{` or `;`.
        let start = i;
        while i < bytes.len() && bytes[i] != b'{' && bytes[i] != b';' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b';' {
            i += 1;
            continue;
        }
        let prelude = normalize_ws(&css[start..i]);
        // Find matching `}` for the block body.
        let body_start = i + 1;
        let mut depth = 1usize;
        i = body_start;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        let body_end = if depth == 0 { i - 1 } else { bytes.len() };
        let body = &css[body_start..body_end];

        let lower = prelude.to_lowercase();
        if lower.starts_with("@keyframes") {
            out.violations.push(format!("uses `{prelude}`"));
        } else if lower.starts_with("@media") {
            let reduced = in_reduced_motion || is_reduced_motion_media(&prelude);
            parse_css_blocks(body, reduced, out);
        } else if lower.starts_with('@') {
            parse_css_blocks(body, in_reduced_motion, out);
        } else {
            let selectors: Vec<String> = prelude
                .split(',')
                .map(normalize_ws)
                .filter(|s| !s.is_empty())
                .collect();
            inspect_css_declarations(&selectors, body, in_reduced_motion, out);
        }
    }
}

fn selector_disabled_for_reduced_motion(selector: &str, disabled: &[(String, bool)]) -> bool {
    if let Some(pseudo) = trailing_pseudo_element(selector) {
        let wildcard = format!("*{pseudo}");
        disabled
            .iter()
            .any(|(d, important)| d == selector || (*important && d == &wildcard))
    } else {
        disabled
            .iter()
            .any(|(d, important)| d == selector || (*important && d == "*"))
    }
}

fn check_stylesheet_motion(css: &str) -> Vec<String> {
    let clean = strip_css_comments(css);
    let mut motion = CssMotion::default();
    parse_css_blocks(&clean, false, &mut motion);
    for sel in &motion.transitioning {
        if !selector_disabled_for_reduced_motion(sel, &motion.disabled_in_reduced_motion) {
            motion.violations.push(format!(
                "transitioning selector `{sel}` is not disabled under `@media (prefers-reduced-motion: reduce)`"
            ));
        }
    }
    motion.violations
}

#[test]
fn nothing_in_the_style_sheet_animates_or_flashes() {
    let violations = check_stylesheet_motion(&read("crates/web/style.css"));
    assert!(
        violations.is_empty(),
        "style.css motion policy violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn motion_lint_requires_every_transitioning_selector_and_pseudo_element_to_be_disabled() {
    let uncovered_pseudo = "
        .card::before { transition: opacity 0.2s; }
        @media (prefers-reduced-motion: reduce) { * { transition: none !important; } }
    ";
    assert!(
        !check_stylesheet_motion(uncovered_pseudo).is_empty(),
        "`*` alone does not disable transitions on `::before`"
    );

    let uncovered_selector = "
        .a { transition: opacity 0.2s; }
        .b { transition: transform 0.2s; }
        @media (prefers-reduced-motion: reduce) { .a { transition: none !important; } }
    ";
    let errs = check_stylesheet_motion(uncovered_selector);
    assert_eq!(errs.len(), 1, "expected `.b` to be flagged: {errs:?}");
    assert!(errs[0].contains(".b"));

    let covered = "
        .a { transition: opacity 0.2s; }
        .card::before { transition: opacity 0.2s; }
        @media (prefers-reduced-motion: reduce) {
            *, *::before, *::after { transition: none !important; animation: none !important; }
        }
    ";
    assert_eq!(check_stylesheet_motion(covered), Vec::<String>::new());
}

// ---------------------------------------------------------------- ADR 0007

#[test]
fn the_core_stays_pure() {
    let manifest = read("crates/core/Cargo.toml");
    let dependencies = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap_or("")
        .split('[')
        .next()
        .unwrap_or("");
    for web in [
        "web-sys",
        "js-sys",
        "wasm-bindgen",
        "leptos",
        "gloo",
        "serde_json",
        "tokio",
    ] {
        assert!(!dependencies.contains(web), "the core depends on {web}");
    }
    let banned = [
        "std::fs",
        "std::net",
        "std::process",
        "std::env",
        "std::time",
        "SystemTime",
        "Instant",
        "println!",
        "eprintln!",
    ];
    for (path, source) in files("crates/core/src", &["rs"]) {
        // The oracle is test-only measuring code and is compiled only for tests.
        if path.ends_with("oracle.rs") {
            continue;
        }
        let production = source.split("#[cfg(test)]").next().unwrap_or("");
        for word in banned {
            assert!(!production.contains(word), "{path} uses {word}");
        }
    }
}

#[test]
fn the_front_end_has_no_puzzle_logic_it_does_not_get_from_the_core() {
    // The web crate may not reimplement clue semantics or the solver: it uses
    // `Clue::eval`, `solves`, `generate` and `Play::step` from the core.
    for (path, source) in files("crates/web/src", &["rs"]) {
        assert!(
            !source.contains("abs_diff"),
            "{path} computes clue geometry itself"
        );
        assert!(!source.contains("count_solutions"), "{path} runs a solver");
    }
}
