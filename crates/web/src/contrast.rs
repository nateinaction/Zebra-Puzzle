//! Contrast and palette consistency checks on the stylesheet and static site
//! assets, for both themes.
//!
//! Test-only. WCAG contrast is defined with real arithmetic, which the rest
//! of the workspace forbids to keep generation identical on every target;
//! nothing here runs in the game.
#![allow(
    clippy::float_arithmetic,
    reason = "WCAG contrast is defined over real numbers; this module is test-only"
)]

use std::collections::{BTreeMap, BTreeSet};

use zebra_core::tiles::Color;

use crate::clues;

const CSS: &str = include_str!("../style.css");
const SITE_INDEX_HTML: &str = include_str!("../../../site/index.html");
const SITE_MANIFEST: &str = include_str!("../../../site/manifest.webmanifest");
const SITE_FAVICON: &str = include_str!("../../../site/favicon.svg");

/// The colours a highlighted clue borders its tiles in.
const MARKS: [&str; 3] = ["lit", "mark-double", "mark-corners"];

const BAND_CELL_MIX: css::ColorMix = css::ColorMix::new("cellbg", 82, "acc");
const BAND_CAND_MIX: css::ColorMix = css::ColorMix::new("box", 90, "acc");
const MARK_MIX: css::ColorMix = css::ColorMix::new("mark", 24, "cell");
const GLOW_WASH_MIX: css::ColorMix = css::ColorMix::new("glow", 16, "transparent");
const TRIAL_MIX: css::ColorMix = css::ColorMix::new("undone", 34, "cell");

// ---------------------------------------------------------------------------
// WCAG / sRGB color math
// ---------------------------------------------------------------------------
mod wcag {
    pub(super) type Rgb = (u8, u8, u8);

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

    /// The WCAG 2.1 contrast ratio between two opaque sRGB colors.
    pub(super) fn ratio(a: Rgb, b: Rgb) -> f64 {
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
    pub(super) fn mix_srgb(a: Rgb, weight_a: f64, b: Rgb) -> Rgb {
        let weight_b = 1.0 - weight_a;
        let blend = |ca: u8, cb: u8| -> u8 {
            (f64::from(ca) * weight_a + f64::from(cb) * weight_b)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        (blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
    }

    pub(super) fn parse_hex(text: &str) -> Option<Rgb> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
        Some((byte(0)?, byte(2)?, byte(4)?))
    }

    pub(super) fn hex_string((r, g, b): Rgb) -> String {
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

// ---------------------------------------------------------------------------
// Whitespace-insensitive CSS token & static-asset extraction
// ---------------------------------------------------------------------------
mod css {
    use std::collections::{BTreeMap, BTreeSet};

    use super::wcag::{self, Rgb};

    #[derive(Clone, Debug)]
    pub(super) struct Palette(BTreeMap<String, Rgb>);

    impl Palette {
        pub(super) fn get(&self, name: &str) -> Rgb {
            *self.0.get(name).unwrap_or_else(|| panic!("no --{name}"))
        }

        pub(super) fn hex(&self, name: &str) -> String {
            wcag::hex_string(self.get(name))
        }

        pub(super) fn keys(&self) -> Vec<&str> {
            self.0.keys().map(String::as_str).collect()
        }
    }

    pub(super) struct ThemePalettes {
        pub(super) light: Palette,
        pub(super) dark: Palette,
    }

    /// A `color-mix(in srgb, ...)` expression paired with its exact blend weight.
    #[derive(Clone, Copy)]
    pub(super) struct ColorMix {
        foreground: &'static str,
        percent: u8,
        background: &'static str,
    }

    impl ColorMix {
        pub(super) const fn new(
            foreground: &'static str,
            percent: u8,
            background: &'static str,
        ) -> Self {
            Self {
                foreground,
                percent,
                background,
            }
        }

        pub(super) fn css(self) -> String {
            if self.background == "transparent" {
                format!(
                    "color-mix(in srgb, var(--{}) {}%, transparent)",
                    self.foreground, self.percent
                )
            } else {
                format!(
                    "color-mix(in srgb, var(--{}) {}%, var(--{}))",
                    self.foreground, self.percent, self.background
                )
            }
        }

        fn weight(self) -> f64 {
            f64::from(self.percent) / 100.0
        }

        pub(super) fn eval(self, theme: &Palette) -> Rgb {
            wcag::mix_srgb(
                theme.get(self.foreground),
                self.weight(),
                theme.get(self.background),
            )
        }

        pub(super) fn eval_over(self, foreground: Rgb, background: Rgb) -> Rgb {
            wcag::mix_srgb(foreground, self.weight(), background)
        }
    }

    pub(super) fn strip_comments(css: &str) -> String {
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

    /// Top-level CSS blocks as `(normalized_selector, raw_body)`.
    pub(super) fn top_level_blocks(source: &str) -> Vec<(String, String)> {
        let clean = strip_comments(source);
        let bytes = clean.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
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
            let selector = normalize_ws(&clean[start..i]);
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
            out.push((selector, clean[body_start..body_end].to_string()));
        }
        out
    }

    pub(super) fn declarations(body: &str) -> Vec<(String, String)> {
        body.split(';')
            .filter_map(|decl| {
                let (name, value) = decl.split_once(':')?;
                let name = name.trim();
                let value = normalize_ws(value);
                (!name.is_empty() && !value.is_empty()).then_some((name.to_string(), value))
            })
            .collect()
    }

    pub(super) fn block_declaration(source: &str, selector: &str, prop: &str) -> Option<String> {
        let want = normalize_ws(selector);
        top_level_blocks(source)
            .into_iter()
            .filter(|(sel, _)| sel == &want)
            .flat_map(|(_, body)| declarations(&body))
            .find_map(|(name, value)| (name == prop).then_some(value))
    }

    /// Parses `light-dark(#rrggbb, #rrggbb)` into its light and dark sRGB pairs.
    fn parse_light_dark(value: &str) -> Option<(Rgb, Rgb)> {
        let inner = value.strip_prefix("light-dark(")?.strip_suffix(')')?;
        let (light, dark) = inner.split_once(',')?;
        Some((
            wcag::parse_hex(light.trim())?,
            wcag::parse_hex(dark.trim())?,
        ))
    }

    /// Extracts all opaque `light-dark(#rrggbb, #rrggbb)` tokens from `:root`.
    pub(super) fn extract_palettes(source: &str) -> ThemePalettes {
        let mut light = BTreeMap::new();
        let mut dark = BTreeMap::new();
        for (selector, body) in top_level_blocks(source) {
            if selector != ":root" {
                continue;
            }
            for (name, value) in declarations(&body) {
                let Some(token) = name.strip_prefix("--") else {
                    continue;
                };
                if let Some((l, d)) = parse_light_dark(&value) {
                    light.insert(token.to_string(), l);
                    dark.insert(token.to_string(), d);
                }
            }
        }
        ThemePalettes {
            light: Palette(light),
            dark: Palette(dark),
        }
    }

    /// Extracts a quoted HTML attribute value from a single tag string.
    pub(super) fn html_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
        let needle = format!("{name}=\"");
        let after = tag.split_once(&needle)?.1;
        after.split_once('"').map(|(value, _)| value)
    }

    /// Returns every `<meta ...>` tag in `html` whose `name` is `"theme-color"`.
    pub(super) fn theme_color_meta_tags(html: &str) -> Vec<&str> {
        html.split('<')
            .filter_map(|chunk| chunk.split_once('>').map(|(tag, _)| tag))
            .filter(|tag| tag.starts_with("meta") && html_attr(tag, "name") == Some("theme-color"))
            .collect()
    }

    /// Extracts a top-level string field `"key": "value"` from a JSON file.
    pub(super) fn json_string_field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
        let needle = format!("\"{key}\"");
        let after_key = json.split_once(&needle)?.1;
        let after_colon = after_key.split_once(':')?.1.trim_start();
        let rest = after_colon.strip_prefix('"')?;
        rest.split_once('"').map(|(value, _)| value)
    }

    /// Extracts all lowercase 6-digit `#rrggbb` color literals in `text`.
    pub(super) fn hex_literals(text: &str) -> BTreeSet<String> {
        let bytes = text.as_bytes();
        let mut found = BTreeSet::new();
        let mut i = 0;
        while i + 7 <= bytes.len() {
            if bytes[i] == b'#' {
                let candidate = &text[i..i + 7];
                let after = bytes.get(i + 7).copied();
                if wcag::parse_hex(candidate).is_some()
                    && !after.is_some_and(|b| b.is_ascii_hexdigit())
                {
                    found.insert(candidate.to_ascii_lowercase());
                    i += 7;
                    continue;
                }
            }
            i += 1;
        }
        found
    }
}

// ---------------------------------------------------------------------------
// Contrast and palette policy assertions
// ---------------------------------------------------------------------------
fn palettes() -> css::ThemePalettes {
    css::extract_palettes(CSS)
}

/// Text pairs need 4.5:1; borders, focus rings, highlights and shapes need 3:1.
fn check_theme(name: &str, theme: &css::Palette) {
    check_text_pairs(name, theme);
    check_graphic_pairs(name, theme);
    check_mixed_surfaces(name, theme);
}

fn check_text_pairs(name: &str, theme: &css::Palette) {
    let text = [
        ("fg", "bg"),
        ("fg", "cell"),
        ("fg", "answer"),
        ("fg", "panel"),
        ("fg", "box"),
        ("fg", "cellbg"),
        ("fg", "ok"),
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
        // Inverse ink on filled buttons, badges, and pressed filter checkmarks.
        ("on-solid", "acc"),
        ("on-solid", "undone"),
        ("on-solid", "muted"),
        ("on-solid", "fg"),
        ("fg", "tint-path"),
        ("acc", "cell"),
        ("acc", "panel"),
    ];
    for (f, b) in text {
        let r = wcag::ratio(theme.get(f), theme.get(b));
        assert!(r >= 4.5, "{name}: {f} on {b} is {r:.2}:1, needs 4.5:1");
    }
}

fn check_graphic_pairs(name: &str, theme: &css::Palette) {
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
        let r = wcag::ratio(theme.get(f), theme.get(b));
        assert!(r >= 3.0, "{name}: {f} against {b} is {r:.2}:1, needs 3:1");
    }
}

fn check_mixed_surfaces(name: &str, theme: &css::Palette) {
    // Banded cells and candidates mix the base surface with `--acc`.
    for mix in [BAND_CELL_MIX, BAND_CAND_MIX] {
        let expr = mix.css();
        assert!(CSS.contains(&expr), "style.css must wire `{expr}`");
    }
    let band_cell_bg = BAND_CELL_MIX.eval(theme);
    let band_cand_bg = BAND_CAND_MIX.eval(theme);
    for (surface_name, surface) in [("band-cell", band_cell_bg), ("band-cand", band_cand_bg)] {
        for token in ["lit", "bad", "focus"] {
            let r = wcag::ratio(theme.get(token), surface);
            assert!(
                r >= 3.0,
                "{name}: {token} against {surface_name} is {r:.2}:1, needs 3:1"
            );
        }
    }

    // Trial-mode hidden candidates and clues mix `--undone` at 34% over `--cell`.
    let trial_expr = TRIAL_MIX.css();
    assert!(
        CSS.contains(&trial_expr),
        "style.css must wire `{trial_expr}`"
    );
    let trial_bg = TRIAL_MIX.eval(theme);
    let trial_text = wcag::ratio(theme.get("fg"), trial_bg);
    assert!(
        trial_text >= 4.5,
        "{name}: fg on trial mix is {trial_text:.2}:1, needs 4.5:1"
    );
    for token in ["undone", "focus", "lit"] {
        let r = wcag::ratio(theme.get(token), trial_bg);
        assert!(
            r >= 3.0,
            "{name}: {token} against trial mix is {r:.2}:1, needs 3:1"
        );
    }
}

fn check_clue_tints(name: &str, theme: &css::Palette) {
    for kind in clues::ORDER {
        let attr = kind.attr();
        let token = format!("tint-{attr}");
        let expected_rule = format!("[data-kind=\"{attr}\"] {{ --tint: var(--{token}); }}");
        assert!(
            CSS.contains(&expected_rule),
            "style.css must wire `{expected_rule}`"
        );
        let tint = theme.get(&token);
        for text in ["fg", "muted", "bad"] {
            let r = wcag::ratio(theme.get(text), tint);
            assert!(
                r >= 4.5,
                "{name} {attr}: {text} on tint is {r:.2}:1, needs 4.5:1"
            );
        }
        let lit = wcag::ratio(theme.get("lit"), tint);
        assert!(
            lit >= 3.0,
            "{name} {attr}: lit border on tint is {lit:.2}:1, needs 3:1"
        );
    }
}

/// A highlighted tile's border, the rings drawn round it, and the shape on it.
fn check_marks(name: &str, theme: &css::Palette) {
    let mark_expr = MARK_MIX.css();
    assert!(
        CSS.contains(&mark_expr),
        "style.css must wire `{mark_expr}`"
    );
    for mark in MARKS {
        assert!(
            CSS.contains(&format!("--mark: var(--{mark});")),
            "style.css must wire --{mark}"
        );
        let surface = MARK_MIX.eval_over(theme.get(mark), theme.get("cell"));
        for other in ["cellbg", "ok"] {
            let r = wcag::ratio(theme.get(mark), theme.get(other));
            assert!(r >= 3.0, "{name}: {mark} against {other} is {r:.2}:1");
        }
        for token in [mark, "acc", "focus"] {
            let r = wcag::ratio(theme.get(token), surface);
            assert!(r >= 3.0, "{name}: {token} on a {mark} tile is {r:.2}:1");
        }
        for color in Color::ALL {
            let id = color.id();
            let r = wcag::ratio(theme.get(&format!("shape-{id}")), surface);
            assert!(r >= 3.0, "{name}: {id} on a {mark} tile is {r:.2}:1");
        }
        let text = wcag::ratio(theme.get("fg"), surface);
        assert!(text >= 4.5, "{name}: text on a {mark} tile is {text:.2}:1");
    }
    // A pointed border leaves the tile's corners bare, so it meets what is behind them:
    // an open cell on either band, the clue's card, and a cell answered on a path.
    let band_cand_bg = BAND_CAND_MIX.eval(theme);
    for mark in ["lit", "mark-double"] {
        for (behind, surface) in [
            ("box", theme.get("box")),
            ("band-cand", band_cand_bg),
            ("tint-directional", theme.get("tint-directional")),
            ("tint-path", theme.get("tint-path")),
        ] {
            let r = wcag::ratio(theme.get(mark), surface);
            assert!(r >= 3.0, "{name}: {mark} against {behind} is {r:.2}:1");
        }
    }
}

fn check_shapes(name: &str, theme: &css::Palette) {
    let glow_expr = GLOW_WASH_MIX.css();
    assert!(
        CSS.contains(&glow_expr),
        "style.css must wire `{glow_expr}`"
    );
    let bg = theme.get("bg");
    let answer_bg = theme.get("answer");
    let box_bg = theme.get("box");
    let cell_bg = theme.get("cellbg");
    let band_cand_bg = BAND_CAND_MIX.eval(theme);
    let glow = theme.get("glow");
    let glow_box = GLOW_WASH_MIX.eval_over(glow, box_bg);
    let glow_band = GLOW_WASH_MIX.eval_over(glow, band_cand_bg);
    let ok_bg = theme.get("ok");

    for color in Color::ALL {
        let id = color.id();
        let token = format!("shape-{id}");
        let expected_rule = format!(".shape.{id} {{ fill: var(--{token}); }}");
        assert!(
            CSS.contains(&expected_rule),
            "style.css must wire `{expected_rule}`"
        );
        let fill = theme.get(&token);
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
            let r = wcag::ratio(fill, surface);
            assert!(
                r >= 3.0,
                "{name}: .shape.{id} against {surface_name} is {r:.2}:1, needs 3:1"
            );
        }
    }
}

#[test]
fn the_light_theme_passes() {
    check_theme("light", &palettes().light);
}

#[test]
fn the_dark_theme_passes() {
    check_theme("dark", &palettes().dark);
}

#[test]
fn theme_blocks_define_one_single_source_of_truth() {
    let p = palettes();
    assert_eq!(
        p.light.keys(),
        p.dark.keys(),
        "light and dark themes define the same tokens"
    );
    assert_eq!(
        css::block_declaration(CSS, ":root", "color-scheme").as_deref(),
        Some("light dark")
    );
    assert_eq!(
        css::block_declaration(CSS, ":root[data-theme=\"light\"]", "color-scheme").as_deref(),
        Some("light")
    );
    assert_eq!(
        css::block_declaration(CSS, ":root[data-theme=\"dark\"]", "color-scheme").as_deref(),
        Some("dark")
    );
    assert!(
        !CSS.contains("prefers-color-scheme: dark"),
        "dark theme must not duplicate tokens in a prefers-color-scheme media query"
    );
}

#[test]
fn clue_tints_keep_text_and_highlights_readable_in_both_themes() {
    let p = palettes();
    check_clue_tints("light", &p.light);
    check_clue_tints("dark", &p.dark);
}

#[test]
fn shape_fills_meet_contrast_in_both_themes() {
    let p = palettes();
    check_shapes("light", &p.light);
    check_shapes("dark", &p.dark);
}

#[test]
fn highlighted_tiles_meet_contrast_in_both_themes() {
    let p = palettes();
    check_marks("light", &p.light);
    check_marks("dark", &p.dark);
}

#[test]
fn site_assets_match_stylesheet_palette() {
    let p = palettes();
    let light_bg = p.light.hex("bg");
    let dark_bg = p.dark.hex("bg");

    // site/index.html theme-color meta tags match light and dark --bg.
    let metas: BTreeMap<&str, (&str, &str)> = css::theme_color_meta_tags(SITE_INDEX_HTML)
        .into_iter()
        .map(|tag| {
            let scheme = css::html_attr(tag, "data-scheme").expect("theme-color data-scheme");
            let media = css::html_attr(tag, "media").expect("theme-color media");
            let content = css::html_attr(tag, "content").expect("theme-color content");
            (scheme, (media, content))
        })
        .collect();
    assert_eq!(
        metas.get("light"),
        Some(&("(prefers-color-scheme: light)", light_bg.as_str())),
        "site/index.html light theme-color must match light --bg"
    );
    assert_eq!(
        metas.get("dark"),
        Some(&("(prefers-color-scheme: dark)", dark_bg.as_str())),
        "site/index.html dark theme-color must match dark --bg"
    );

    // site/manifest.webmanifest background_color and theme_color match light --bg.
    assert_eq!(
        css::json_string_field(SITE_MANIFEST, "background_color"),
        Some(light_bg.as_str()),
        "site/manifest.webmanifest background_color must match light --bg"
    );
    assert_eq!(
        css::json_string_field(SITE_MANIFEST, "theme_color"),
        Some(light_bg.as_str()),
        "site/manifest.webmanifest theme_color must match light --bg"
    );

    // site/favicon.svg uses only the canonical light-theme tokens (acc, bg, fg, good).
    let expected_favicon: BTreeSet<String> = ["acc", "bg", "fg", "good"]
        .into_iter()
        .map(|token| p.light.hex(token))
        .collect();
    assert_eq!(
        css::hex_literals(SITE_FAVICON),
        expected_favicon,
        "site/favicon.svg colors must match light --acc, --bg, --fg, and --good"
    );
}

#[test]
fn unused_legacy_tokens_and_hardcoded_literals_are_not_kept_in_the_stylesheet() {
    assert!(!CSS.contains("--given:"), "unused --given token removed");
    assert!(!CSS.contains("--hi:"), "unused --hi token removed");
    assert!(
        !CSS.contains("color: var(--bg)"),
        "use --on-solid for inverse ink on filled controls instead of overloading --bg"
    );
    for (selector, body) in css::top_level_blocks(CSS) {
        if selector == ":root" {
            continue;
        }
        assert!(
            !body.contains("#1b1f2e1f"),
            "hardcoded shadow literal in `{selector}`; use var(--shade)"
        );
    }
}

#[test]
fn the_ratio_function_matches_known_values() {
    assert!((wcag::ratio((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 0.01);
    assert!((wcag::ratio((255, 255, 255), (255, 255, 255)) - 1.0).abs() < 0.001);
}
