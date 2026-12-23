//! Contrast checks on the style sheet's colours, for both themes.
//!
//! Test-only. WCAG contrast is defined with real arithmetic, which the rest
//! of the workspace forbids to keep generation identical on every target;
//! nothing here runs in the game.
#![allow(
    clippy::float_arithmetic,
    reason = "WCAG contrast is defined over real numbers; this module is test-only"
)]

use std::collections::BTreeMap;

const CSS: &str = include_str!("../style.css");

type Rgb = (u8, u8, u8);

fn channel(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.039_28 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance((r, g, b): Rgb) -> f64 {
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// The WCAG contrast ratio between two colors.
fn ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn hex(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
    Some((byte(0)?, byte(2)?, byte(4)?))
}

/// The text from `marker` to the next closing brace.
fn block<'a>(marker: &str) -> &'a str {
    let start = CSS
        .find(marker)
        .unwrap_or_else(|| panic!("no block {marker}"));
    let rest = CSS.get(start..).unwrap_or_default();
    rest.split_once('}').map_or(rest, |(inside, _)| inside)
}

/// `--name: #hex;` declarations in a block.
fn colors(text: &str) -> BTreeMap<String, Rgb> {
    text.split(';')
        .filter_map(|decl| {
            let (name, value) = decl
                .rsplit_once('{')
                .map_or(decl, |(_, d)| d)
                .split_once(':')?;
            let name = name.trim().strip_prefix("--")?;
            Some((name.to_string(), hex(value.trim())?))
        })
        .collect()
}

fn tints(line_prefix: &str) -> Vec<(String, Rgb)> {
    CSS.lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix(line_prefix)?;
            let kind = line
                .strip_prefix("[data-kind=\"")?
                .split('"')
                .next()?
                .to_string();
            let value = line.split("--tint:").nth(1)?.split(';').next()?.trim();
            Some((kind, hex(value)?))
        })
        .collect()
}

fn light() -> BTreeMap<String, Rgb> {
    colors(block(":root {"))
}

fn dark() -> BTreeMap<String, Rgb> {
    colors(block(":root[data-theme=\"dark\"] {"))
}

fn get(theme: &BTreeMap<String, Rgb>, name: &str) -> Rgb {
    *theme.get(name).unwrap_or_else(|| panic!("no --{name}"))
}

/// Text pairs need 4.5:1; borders, focus rings and other graphics need 3:1.
fn check(name: &str, theme: &BTreeMap<String, Rgb>) {
    let text = [
        ("fg", "bg"),
        ("fg", "cell"),
        ("fg", "answer"),
        ("fg", "given"),
        ("muted", "bg"),
        ("muted", "cell"),
        ("bad", "bg"),
        ("bad", "cell"),
        ("good", "bg"),
        ("bg", "undone"),
    ];
    for (f, b) in text {
        let r = ratio(get(theme, f), get(theme, b));
        assert!(r >= 4.5, "{name}: {f} on {b} is {r:.2}:1, needs 4.5:1");
    }
    let graphics = [
        ("line", "bg"),
        ("line", "cell"),
        ("focus", "bg"),
        ("focus", "cell"),
        ("fg", "bg"),
        ("undone", "bg"),
        ("undone", "box"),
        ("undone", "ok"),
    ];
    for (f, b) in graphics {
        let r = ratio(get(theme, f), get(theme, b));
        assert!(r >= 3.0, "{name}: {f} against {b} is {r:.2}:1, needs 3:1");
    }
}

#[test]
fn the_light_theme_passes() {
    check("light", &light());
}

#[test]
fn the_dark_theme_passes() {
    check("dark", &dark());
}

#[test]
fn the_automatic_dark_theme_matches_the_chosen_dark_theme() {
    let automatic = colors(block("  :root:not([data-theme=\"light\"]) {"));
    assert_eq!(automatic, dark());
}

#[test]
fn clue_tints_keep_text_readable_in_both_themes() {
    for (name, theme, prefix) in [
        ("light", light(), ".clue"),
        ("dark", dark(), ":root[data-theme=\"dark\"] .clue"),
    ] {
        let found = tints(prefix);
        assert_eq!(found.len(), 5, "{name} has a tint for every clue kind");
        for (kind, tint) in found {
            for text in ["fg", "muted", "bad"] {
                let r = ratio(get(&theme, text), tint);
                assert!(
                    r >= 4.5,
                    "{name} {kind}: {text} on tint is {r:.2}:1, needs 4.5:1"
                );
            }
        }
    }
}

#[test]
fn the_ratio_function_matches_known_values() {
    assert!((ratio((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 0.01);
    assert!((ratio((255, 255, 255), (255, 255, 255)) - 1.0).abs() < 0.001);
}
