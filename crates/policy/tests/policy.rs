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

/// Text a player can read that is written straight into the views instead of
/// coming from a message file.
#[test]
fn no_player_facing_text_is_hard_coded_in_the_views() {
    // Names and symbols that are not translated: each language's own name,
    // and glyphs that are not words.
    let allowed = ["English", "Español", "?", "⚠ ✖ ◌"];
    let mut found = Vec::new();
    for (path, source) in files("crates/web/src", &["rs"]) {
        for (n, line) in source.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") || trimmed.starts_with("///") {
                continue;
            }
            // <tag ...>"literal"</tag>
            let mut rest = trimmed;
            while let Some(at) = rest.find(">\"") {
                let after = &rest[at + 2..];
                if let Some(end) = after.find("\"<") {
                    let text = &after[..end];
                    if !allowed.contains(&text) && text.chars().any(char::is_alphabetic) {
                        found.push(format!("{path}:{}: {text:?}", n + 1));
                    }
                    rest = &after[end..];
                } else {
                    break;
                }
            }
            // aria-label="literal" and title="literal"
            for attr in ["aria-label=\"", "title=\"", "placeholder=\"", "alt=\""] {
                if let Some(at) = trimmed.find(attr) {
                    let text = trimmed[at + attr.len()..].split('"').next().unwrap_or("");
                    if text.chars().any(char::is_alphabetic) {
                        found.push(format!("{path}:{}: {attr}{text}\"", n + 1));
                    }
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "hard-coded player-facing text:\n{}",
        found.join("\n")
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

#[test]
fn nothing_in_the_style_sheet_animates_or_flashes() {
    let css = read("crates/web/style.css");
    // Switching animation off for reduced motion is the one allowed use.
    let css = css.replace("animation: none", "");
    for word in ["@keyframes", "animation:", "animation-name", "blink"] {
        assert!(!css.contains(word), "style.css uses {word}");
    }
    // Transitions are allowed only to be switched off for reduced motion.
    assert!(!css.contains("transition:") || css.contains("prefers-reduced-motion: reduce"));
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
