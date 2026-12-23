//! Lints from the "How we check" sections of the ADRs, run as tests so they
//! fail the same CI job as everything else.
#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "integration-test helpers sit outside #[test] fns, where clippy's test allowance does not reach"
)]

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
