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

const CLUE_KINDS: [&str; 6] = [
    "near",
    "directional",
    "vertical",
    "either",
    "between",
    "open",
];
const SHAPE_COLORS: [&str; 6] = ["red", "blue", "green", "orange", "purple", "yellow"];
const BAND_CELL_MIX: &str = "color-mix(in srgb, var(--cellbg) 82%, var(--acc))";
const BAND_CAND_MIX: &str = "color-mix(in srgb, var(--box) 90%, var(--acc))";
const MARK_MIX: &str = "color-mix(in srgb, var(--mark) 24%, var(--cell))";
/// The colours a highlighted clue borders its tiles in.
const MARKS: [&str; 3] = ["lit", "mark-double", "mark-corners"];
const GLOW_WASH_MIX: &str = "rgb(var(--glow) / 0.16)";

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

/// Models CSS `color-mix(in srgb, a pct%, b)` for rounded 8-bit channels.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "sRGB channels are clamped to 0.0..=255.0 before rounding"
)]
fn mix_srgb(a: Rgb, weight_a: f64, b: Rgb) -> Rgb {
    let weight_b = 1.0 - weight_a;
    let blend = |ca: u8, cb: u8| -> u8 {
        (f64::from(ca) * weight_a + f64::from(cb) * weight_b)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
}

fn hex(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
    Some((byte(0)?, byte(2)?, byte(4)?))
}

fn rgb_triplet(text: &str) -> Option<Rgb> {
    let mut parts = text.split_whitespace();
    let r = parts.next()?.parse().ok()?;
    let g = parts.next()?.parse().ok()?;
    let b = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((r, g, b))
}

/// The text from `marker` to the next closing brace.
fn block<'a>(marker: &str) -> &'a str {
    let start = CSS
        .find(marker)
        .unwrap_or_else(|| panic!("no block {marker}"));
    let rest = CSS.get(start..).unwrap_or_default();
    rest.split_once('}').map_or(rest, |(inside, _)| inside)
}

/// `--name: #hex;` and `--name: R G B;` declarations in a block.
fn colors(text: &str) -> BTreeMap<String, Rgb> {
    text.split(';')
        .filter_map(|decl| {
            let (name, value) = decl
                .rsplit_once('{')
                .map_or(decl, |(_, d)| d)
                .split_once(':')?;
            let name = name.trim().strip_prefix("--")?;
            let value = value.trim();
            Some((name.to_string(), hex(value).or_else(|| rgb_triplet(value))?))
        })
        .collect()
}

fn band_cell(theme: &BTreeMap<String, Rgb>) -> Rgb {
    mix_srgb(get(theme, "cellbg"), 0.82, get(theme, "acc"))
}

fn band_cand(theme: &BTreeMap<String, Rgb>) -> Rgb {
    mix_srgb(get(theme, "box"), 0.90, get(theme, "acc"))
}

/// The fill of a tile bordered in `mark`.
fn mark_surface(theme: &BTreeMap<String, Rgb>, mark: &str) -> Rgb {
    mix_srgb(get(theme, mark), 0.24, get(theme, "cell"))
}

fn light() -> BTreeMap<String, Rgb> {
    colors(block(":root {"))
}

fn dark() -> BTreeMap<String, Rgb> {
    colors(block(":root[data-theme=\"dark\"] {"))
}

fn automatic_dark() -> BTreeMap<String, Rgb> {
    colors(block("  :root:not([data-theme=\"light\"]) {"))
}

fn get(theme: &BTreeMap<String, Rgb>, name: &str) -> Rgb {
    *theme.get(name).unwrap_or_else(|| panic!("no --{name}"))
}

/// Text pairs need 4.5:1; borders, focus rings, highlights and shapes need 3:1.
fn check(name: &str, theme: &BTreeMap<String, Rgb>) {
    let text = [
        ("fg", "bg"),
        ("fg", "cell"),
        ("fg", "answer"),
        ("fg", "panel"),
        ("fg", "box"),
        ("fg", "cellbg"),
        ("fg", "ok"),
        ("fg", "hi"),
        ("muted", "bg"),
        ("muted", "cell"),
        ("muted", "answer"),
        ("muted", "panel"),
        ("muted", "box"),
        ("bad", "bg"),
        ("bad", "cell"),
        ("bad", "panel"),
        ("bad", "ok"),
        ("good", "bg"),
        ("good", "cell"),
        ("good", "ok"),
        ("bg", "acc"),
        ("bg", "undone"),
        // The Discard button, and text on what belongs to a tried path.
        ("bg", "muted"),
        ("fg", "tint-path"),
        ("acc", "cell"),
        ("acc", "panel"),
    ];
    for (f, b) in text {
        let r = ratio(get(theme, f), get(theme, b));
        assert!(r >= 4.5, "{name}: {f} on {b} is {r:.2}:1, needs 4.5:1");
    }

    let graphics = [
        ("line", "bg"),
        ("line", "cell"),
        ("line", "panel"),
        ("line", "box"),
        ("focus", "bg"),
        ("focus", "cell"),
        ("focus", "panel"),
        ("focus", "box"),
        ("focus", "cellbg"),
        ("focus", "ok"),
        ("acc", "bg"),
        ("acc", "cell"),
        ("acc", "panel"),
        ("acc", "box"),
        ("acc", "cellbg"),
        ("acc", "answer"),
        ("cell", "acc"),
        ("lit", "bg"),
        ("lit", "cellbg"),
        ("lit", "panel"),
        ("lit", "box"),
        ("lit", "hi"),
        ("bad", "bg"),
        ("bad", "cell"),
        ("bad", "panel"),
        ("bad", "box"),
        ("bad", "cellbg"),
        ("bad", "ok"),
        ("good", "bg"),
        ("good", "ok"),
        ("undone", "bg"),
        ("undone", "box"),
        ("undone", "ok"),
        ("undone", "panel"),
        ("undone", "cellbg"),
        ("undone", "tint-path"),
        ("fg", "bg"),
        ("fg", "cell"),
        ("fg", "box"),
    ];
    for (f, b) in graphics {
        let r = ratio(get(theme, f), get(theme, b));
        assert!(r >= 3.0, "{name}: {f} against {b} is {r:.2}:1, needs 3:1");
    }

    // Banded cells and candidates mix the base surface with `--acc`.
    assert!(
        CSS.contains(BAND_CELL_MIX),
        "style.css must wire `{BAND_CELL_MIX}`"
    );
    assert!(
        CSS.contains(BAND_CAND_MIX),
        "style.css must wire `{BAND_CAND_MIX}`"
    );
    let band_cell_bg = band_cell(theme);
    let band_cand_bg = band_cand(theme);
    for (surface_name, surface) in [("band-cell", band_cell_bg), ("band-cand", band_cand_bg)] {
        for token in ["lit", "bad", "focus"] {
            let r = ratio(get(theme, token), surface);
            assert!(
                r >= 3.0,
                "{name}: {token} against {surface_name} is {r:.2}:1, needs 3:1"
            );
        }
    }
}

fn check_clue_tints(name: &str, theme: &BTreeMap<String, Rgb>) {
    for kind in CLUE_KINDS {
        let token = format!("tint-{kind}");
        let expected_rule = format!("\n[data-kind=\"{kind}\"] {{ --tint: var(--{token}); }}");
        assert!(
            CSS.contains(&expected_rule),
            "style.css must wire `{expected_rule}`"
        );
        let tint = get(theme, &token);
        for text in ["fg", "muted", "bad"] {
            let r = ratio(get(theme, text), tint);
            assert!(
                r >= 4.5,
                "{name} {kind}: {text} on tint is {r:.2}:1, needs 4.5:1"
            );
        }
        let lit = ratio(get(theme, "lit"), tint);
        assert!(
            lit >= 3.0,
            "{name} {kind}: lit border on tint is {lit:.2}:1, needs 3:1"
        );
    }
}

/// A highlighted tile's border, the rings drawn round it, and the shape on it.
fn check_marks(name: &str, theme: &BTreeMap<String, Rgb>) {
    assert!(CSS.contains(MARK_MIX), "style.css must wire `{MARK_MIX}`");
    for mark in MARKS {
        assert!(
            CSS.contains(&format!("--mark: var(--{mark});")),
            "style.css must wire --{mark}"
        );
        let surface = mark_surface(theme, mark);
        for other in ["cellbg", "ok"] {
            let r = ratio(get(theme, mark), get(theme, other));
            assert!(r >= 3.0, "{name}: {mark} against {other} is {r:.2}:1");
        }
        for token in [mark, "acc", "focus"] {
            let r = ratio(get(theme, token), surface);
            assert!(r >= 3.0, "{name}: {token} on a {mark} tile is {r:.2}:1");
        }
        for color in SHAPE_COLORS {
            let r = ratio(get(theme, &format!("shape-{color}")), surface);
            assert!(r >= 3.0, "{name}: {color} on a {mark} tile is {r:.2}:1");
        }
        let text = ratio(get(theme, "fg"), surface);
        assert!(text >= 4.5, "{name}: text on a {mark} tile is {text:.2}:1");
    }
    // A pointed border leaves the tile's corners bare, so it meets what is behind them:
    // an open cell on either band, the clue's card, and a cell answered on a path.
    for mark in ["lit", "mark-double"] {
        for (behind, surface) in [
            ("box", get(theme, "box")),
            ("band-cand", band_cand(theme)),
            ("tint-directional", get(theme, "tint-directional")),
            ("tint-path", get(theme, "tint-path")),
        ] {
            let r = ratio(get(theme, mark), surface);
            assert!(r >= 3.0, "{name}: {mark} against {behind} is {r:.2}:1");
        }
    }
}

fn check_shapes(name: &str, theme: &BTreeMap<String, Rgb>) {
    assert!(
        CSS.contains(GLOW_WASH_MIX),
        "style.css must wire `{GLOW_WASH_MIX}`"
    );
    let bg = get(theme, "bg");
    let answer_bg = get(theme, "answer");
    let box_bg = get(theme, "box");
    let cell_bg = get(theme, "cellbg");
    let band_cand_bg = band_cand(theme);
    let glow = get(theme, "glow");
    let glow_box = mix_srgb(box_bg, 0.84, glow);
    let glow_band = mix_srgb(band_cand_bg, 0.84, glow);
    let ok_bg = get(theme, "ok");

    for color in SHAPE_COLORS {
        let token = format!("shape-{color}");
        let expected_rule = format!(".shape.{color} {{ fill: var(--{token}); }}");
        assert!(
            CSS.contains(&expected_rule),
            "style.css must wire `{expected_rule}`"
        );
        let fill = get(theme, &token);
        for (surface_name, surface) in [
            ("bg", bg),
            ("answer", answer_bg),
            ("box", box_bg),
            ("cellbg", cell_bg),
            ("band-cand", band_cand_bg),
            ("glow-box", glow_box),
            ("glow-band", glow_band),
            ("ok", ok_bg),
        ] {
            let r = ratio(fill, surface);
            assert!(
                r >= 3.0,
                "{name}: .shape.{color} against {surface_name} is {r:.2}:1, needs 3:1"
            );
        }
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
    let chosen = dark();
    let automatic = automatic_dark();
    assert_eq!(automatic, chosen);
    let light_theme = light();
    let light_keys: Vec<&String> = light_theme.keys().collect();
    let dark_keys: Vec<&String> = chosen.keys().collect();
    assert_eq!(
        light_keys, dark_keys,
        "light and dark themes define the same tokens"
    );
}

#[test]
fn clue_tints_keep_text_and_highlights_readable_in_all_theme_blocks() {
    for (name, theme) in [
        ("light", light()),
        ("dark", dark()),
        ("automatic-dark", automatic_dark()),
    ] {
        check_clue_tints(name, &theme);
    }
}

#[test]
fn shape_fills_meet_contrast_in_all_theme_blocks() {
    for (name, theme) in [
        ("light", light()),
        ("dark", dark()),
        ("automatic-dark", automatic_dark()),
    ] {
        check_shapes(name, &theme);
    }
}

#[test]
fn highlighted_tiles_meet_contrast_in_all_theme_blocks() {
    for (name, theme) in [
        ("light", light()),
        ("dark", dark()),
        ("automatic-dark", automatic_dark()),
    ] {
        check_marks(name, &theme);
    }
}

#[test]
fn unused_legacy_tokens_are_not_kept_in_the_stylesheet() {
    assert!(!CSS.contains("--given:"), "unused --given token removed");
}

#[test]
fn the_ratio_function_matches_known_values() {
    assert!((ratio((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 0.01);
    assert!((ratio((255, 255, 255), (255, 255, 255)) - 1.0).abs() < 0.001);
}
