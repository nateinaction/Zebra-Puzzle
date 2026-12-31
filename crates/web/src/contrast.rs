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

const BAND_CELL_MIX: css::TokenMix = css::TokenMix::new("cellbg", 82, "acc");
const BAND_CAND_MIX: css::TokenMix = css::TokenMix::new("box", 90, "acc");
const TRIAL_MIX: css::TokenMix = css::TokenMix::new("undone", 34, "cell");
const MARK_MIX: css::MarkMix = css::MarkMix::new(24, "cell");
const GLOW_WASH_MIX: css::AlphaWash = css::AlphaWash::new("glow", 16);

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

    pub(super) type LinearRgb = (f64, f64, f64);
    type OkLab = (f64, f64, f64);
    type Matrix3 = [[f64; 3]; 3];

    /// Color-vision deficiency simulation modes using Machado et al. (2009)
    /// full-dichromacy linear-sRGB matrices (severity 1.0).
    #[derive(Clone, Copy, Debug)]
    pub(super) enum Cvd {
        Normal,
        Protanopia,
        Deuteranopia,
        Tritanopia,
    }

    impl Cvd {
        pub(super) const ALL_DEFICIENCIES: [Self; 3] =
            [Self::Protanopia, Self::Deuteranopia, Self::Tritanopia];

        const fn matrix(self) -> Matrix3 {
            match self {
                Self::Normal => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                Self::Protanopia => [
                    [0.152_286, 1.052_583, -0.204_868],
                    [0.114_503, 0.786_281, 0.099_216],
                    [-0.003_882, -0.048_116, 1.051_998],
                ],
                Self::Deuteranopia => [
                    [0.367_322, 0.860_646, -0.227_968],
                    [0.280_085, 0.672_501, 0.047_413],
                    [-0.011_820, 0.042_940, 0.968_881],
                ],
                Self::Tritanopia => [
                    [1.255_528, -0.076_749, -0.178_779],
                    [-0.078_411, 0.930_809, 0.147_602],
                    [0.004_733, 0.691_367, 0.303_900],
                ],
            }
        }
    }

    pub(super) fn linear_rgb((r, g, b): Rgb) -> LinearRgb {
        (channel(r), channel(g), channel(b))
    }

    pub(super) fn simulate_cvd(rgb: Rgb, cvd: Cvd) -> LinearRgb {
        let (r, g, b) = linear_rgb(rgb);
        let m = cvd.matrix();
        let apply = |row: [f64; 3]| (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, 1.0);
        (apply(m[0]), apply(m[1]), apply(m[2]))
    }

    /// Converts linear sRGB into Björn Ottosson's `OKLab` perceptual color space.
    fn linear_srgb_to_oklab((red, green, blue): LinearRgb) -> OkLab {
        let long = 0.412_221_470_8 * red + 0.536_332_536_3 * green + 0.051_445_992_9 * blue;
        let med = 0.211_903_498_2 * red + 0.680_699_545_1 * green + 0.107_396_956_6 * blue;
        let short = 0.088_302_461_9 * red + 0.281_718_837_6 * green + 0.629_978_700_5 * blue;

        let l_ = long.cbrt();
        let m_ = med.cbrt();
        let s_ = short.cbrt();

        (
            0.210_454_255_3 * l_ + 0.793_617_785_0 * m_ - 0.004_072_046_8 * s_,
            1.977_998_495_1 * l_ - 2.428_592_205_0 * m_ + 0.450_593_709_9 * s_,
            0.025_904_037_1 * l_ + 0.782_771_766_2 * m_ - 0.808_675_766_0 * s_,
        )
    }

    pub(super) fn oklab_distance(a: Rgb, b: Rgb, cvd: Cvd) -> f64 {
        let (l1, a1, b1) = linear_srgb_to_oklab(simulate_cvd(a, cvd));
        let (l2, a2, b2) = linear_srgb_to_oklab(simulate_cvd(b, cvd));
        let dl = l1 - l2;
        let da = a1 - a2;
        let db = b1 - b2;
        (dl * dl + da * da + db * db).sqrt()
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

        pub(super) fn contains(&self, name: &str) -> bool {
            self.0.contains_key(name)
        }

        pub(super) fn is_empty(&self) -> bool {
            self.0.is_empty()
        }

        pub(super) fn hex(&self, name: &str) -> String {
            wcag::hex_string(self.get(name))
        }

        pub(super) fn keys(&self) -> BTreeSet<String> {
            self.0.keys().cloned().collect()
        }
    }

    pub(super) struct ThemePalettes {
        pub(super) light: Palette,
        pub(super) dark: Palette,
    }

    /// `color-mix(in srgb, var(--fg) pct%, var(--bg))` between two fixed theme tokens.
    #[derive(Clone, Copy)]
    pub(super) struct TokenMix {
        foreground: &'static str,
        percent: u8,
        background: &'static str,
    }

    impl TokenMix {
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
            format!(
                "color-mix(in srgb, var(--{}) {}%, var(--{}))",
                self.foreground, self.percent, self.background
            )
        }

        pub(super) fn eval(self, theme: &Palette) -> Rgb {
            wcag::mix_srgb(
                theme.get(self.foreground),
                f64::from(self.percent) / 100.0,
                theme.get(self.background),
            )
        }
    }

    /// `color-mix(in srgb, var(--mark) pct%, var(--bg))` parameterized by a mark token.
    #[derive(Clone, Copy)]
    pub(super) struct MarkMix {
        percent: u8,
        background: &'static str,
    }

    impl MarkMix {
        pub(super) const fn new(percent: u8, background: &'static str) -> Self {
            Self {
                percent,
                background,
            }
        }

        pub(super) fn css(self) -> String {
            format!(
                "color-mix(in srgb, var(--mark) {}%, var(--{}))",
                self.percent, self.background
            )
        }

        pub(super) fn eval(self, theme: &Palette, mark: &str) -> Rgb {
            wcag::mix_srgb(
                theme.get(mark),
                f64::from(self.percent) / 100.0,
                theme.get(self.background),
            )
        }
    }

    /// `color-mix(in srgb, var(--fg) pct%, transparent)` composited over a surface.
    #[derive(Clone, Copy)]
    pub(super) struct AlphaWash {
        foreground: &'static str,
        percent: u8,
    }

    impl AlphaWash {
        pub(super) const fn new(foreground: &'static str, percent: u8) -> Self {
            Self {
                foreground,
                percent,
            }
        }

        pub(super) fn css(self) -> String {
            format!(
                "color-mix(in srgb, var(--{}) {}%, transparent)",
                self.foreground, self.percent
            )
        }

        pub(super) fn eval_over(self, theme: &Palette, surface: Rgb) -> Rgb {
            wcag::mix_srgb(
                theme.get(self.foreground),
                f64::from(self.percent) / 100.0,
                surface,
            )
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

    /// Canonicalizes whitespace in a CSS value (collapsing whitespace and
    /// normalizing spaces around `(`, `)`, and `,`).
    pub(super) fn canonical_value(text: &str) -> String {
        let ws = normalize_ws(text);
        let mut out = String::with_capacity(ws.len());
        let mut chars = ws.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                ' ' if matches!(chars.peek(), Some(')' | ',')) => {}
                '(' => {
                    out.push('(');
                    if chars.peek() == Some(&' ') {
                        chars.next();
                    }
                }
                ',' => {
                    out.push(',');
                    if !matches!(chars.peek(), Some(' ' | ')') | None) {
                        out.push(' ');
                    }
                }
                _ => out.push(c),
            }
        }
        out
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

    /// All style rule blocks, recursively descending into `@media` / at-rules.
    pub(super) fn rule_blocks(source: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (selector, body) in top_level_blocks(source) {
            if selector.starts_with('@') {
                out.extend(rule_blocks(&body));
            } else {
                out.push((selector, body));
            }
        }
        out
    }

    fn split_selector_list(selector: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut paren = 0usize;
        let mut bracket = 0usize;
        for (i, b) in selector.bytes().enumerate() {
            match b {
                b'(' => paren += 1,
                b')' => paren = paren.saturating_sub(1),
                b'[' => bracket += 1,
                b']' => bracket = bracket.saturating_sub(1),
                b',' if paren == 0 && bracket == 0 => {
                    out.push(normalize_ws(&selector[start..i]));
                    start = i + 1;
                }
                _ => {}
            }
        }
        out.push(normalize_ws(&selector[start..]));
        out
    }

    pub(super) fn declarations(body: &str) -> Vec<(String, String)> {
        body.split(';')
            .filter_map(|decl| {
                let (name, value) = decl.split_once(':')?;
                let name = name.trim();
                let value = canonical_value(value);
                (!name.is_empty() && !value.is_empty()).then_some((name.to_string(), value))
            })
            .collect()
    }

    /// All declarations in every rule matching `selector`, in source order.
    pub(super) fn block_declarations(source: &str, selector: &str) -> Vec<(String, String)> {
        let want = normalize_ws(selector);
        rule_blocks(source)
            .into_iter()
            .filter(|(sel, _)| split_selector_list(sel).iter().any(|s| s == &want))
            .flat_map(|(_, body)| declarations(&body))
            .collect()
    }

    /// The effective value of `prop` in rules matching `selector` (CSS cascade
    /// order: last declaration wins).
    pub(super) fn block_declaration(source: &str, selector: &str, prop: &str) -> Option<String> {
        block_declarations(source, selector)
            .into_iter()
            .filter_map(|(name, value)| (name == prop).then_some(value))
            .next_back()
    }

    /// True if any style rule declares `prop: expected_value` (ignoring whitespace).
    pub(super) fn has_declaration(source: &str, prop: &str, expected_value: &str) -> bool {
        let want = canonical_value(expected_value);
        rule_blocks(source)
            .into_iter()
            .flat_map(|(_, body)| declarations(&body))
            .any(|(name, value)| name == prop && value == want)
    }

    /// True if any style rule declares `prop` whose canonical value contains `fragment`.
    pub(super) fn has_declaration_containing(source: &str, prop: &str, fragment: &str) -> bool {
        let want = canonical_value(fragment);
        rule_blocks(source)
            .into_iter()
            .flat_map(|(_, body)| declarations(&body))
            .any(|(name, value)| name == prop && value.contains(&want))
    }

    fn is_hex_color(text: &str) -> bool {
        let Some(digits) = text.strip_prefix('#') else {
            return false;
        };
        matches!(digits.len(), 3 | 4 | 6 | 8) && digits.bytes().all(|b| b.is_ascii_hexdigit())
    }

    /// Parses `light-dark(#rrggbb, #rrggbb)` into its light and dark opaque sRGB pairs.
    fn parse_light_dark(value: &str) -> Option<(Rgb, Rgb)> {
        let inner = value.strip_prefix("light-dark(")?.strip_suffix(')')?;
        let (light, dark) = inner.split_once(',')?;
        Some((
            wcag::parse_hex(light.trim())?,
            wcag::parse_hex(dark.trim())?,
        ))
    }

    /// True if `value` is `light-dark(<hex>, <hex>)` with 3-, 4-, 6-, or 8-digit hexes.
    pub(super) fn is_light_dark_hex_pair(value: &str) -> bool {
        let Some(inner) = value
            .strip_prefix("light-dark(")
            .and_then(|s| s.strip_suffix(')'))
        else {
            return false;
        };
        let Some((light, dark)) = inner.split_once(',') else {
            return false;
        };
        is_hex_color(light.trim()) && is_hex_color(dark.trim())
    }

    /// True if `value` uses at least one valid `light-dark(<hex>, <hex>)` call
    /// and contains no bare hex color literals outside those calls.
    pub(super) fn all_hex_in_light_dark(value: &str) -> bool {
        let mut rest = value;
        let mut stripped = String::with_capacity(value.len());
        let mut count = 0usize;
        while let Some(start) = rest.find("light-dark(") {
            stripped.push_str(&rest[..start]);
            let after_open = &rest[start..];
            let Some(close) = after_open.find(')') else {
                return false;
            };
            let call = &after_open[..=close];
            if !is_light_dark_hex_pair(call) {
                return false;
            }
            count += 1;
            rest = &after_open[close + 1..];
        }
        stripped.push_str(rest);
        count > 0 && hex_literals(&stripped).is_empty()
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

    /// Extracts a quoted HTML attribute value from a single tag string,
    /// requiring an ASCII whitespace boundary before `name="`.
    pub(super) fn html_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
        let needle = format!("{name}=\"");
        let bytes = tag.as_bytes();
        let mut offset = 0;
        while let Some(pos) = tag.get(offset..)?.find(&needle) {
            let abs = offset + pos;
            if abs > 0 && bytes.get(abs - 1).is_some_and(u8::is_ascii_whitespace) {
                let after = tag.get(abs + needle.len()..)?;
                return after.split_once('"').map(|(value, _)| value);
            }
            offset = abs + 1;
        }
        None
    }

    /// Returns every `<meta ...>` tag in `html` whose `name` is `"theme-color"`.
    pub(super) fn theme_color_meta_tags(html: &str) -> Vec<&str> {
        html.split('<')
            .filter_map(|chunk| chunk.split_once('>').map(|(tag, _)| tag))
            .filter(|tag| {
                tag.starts_with("meta")
                    && tag.as_bytes().get(4).is_some_and(u8::is_ascii_whitespace)
                    && html_attr(tag, "name") == Some("theme-color")
            })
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

    fn is_ident_byte(b: u8) -> bool {
        b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
    }

    /// Extracts all lowercase 3-, 4-, 6-, and 8-digit `#hex` color literals in `text`.
    pub(super) fn hex_literals(text: &str) -> BTreeSet<String> {
        let bytes = text.as_bytes();
        let mut found = BTreeSet::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'#' {
                let prev_ok = i == 0 || (!is_ident_byte(bytes[i - 1]) && bytes[i - 1] != b'&');
                let mut end = i + 1;
                while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                    end += 1;
                }
                let digits = end - (i + 1);
                let next_ok = bytes.get(end).copied().is_none_or(|b| !is_ident_byte(b));
                if prev_ok && next_ok && matches!(digits, 3 | 4 | 6 | 8) {
                    found.insert(text[i..end].to_ascii_lowercase());
                    i = end;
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
    assert!(
        css::has_declaration(CSS, "--rim", &BAND_CELL_MIX.css()),
        "style.css must wire `--rim: {}`",
        BAND_CELL_MIX.css()
    );
    assert!(
        css::has_declaration(CSS, "--cand-bg", &BAND_CAND_MIX.css()),
        "style.css must wire `--cand-bg: {}`",
        BAND_CAND_MIX.css()
    );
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
        css::has_declaration(CSS, "background", &trial_expr),
        "style.css must wire `background: {trial_expr}`"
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
        let selector = format!("[data-kind=\"{attr}\"]");
        let expected_value = format!("var(--{token})");
        assert_eq!(
            css::block_declaration(CSS, &selector, "--tint").as_deref(),
            Some(expected_value.as_str()),
            "style.css must wire `{selector} {{ --tint: {expected_value}; }}`"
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
    assert_eq!(
        css::block_declaration(CSS, "[data-mark]", "--mark-fill").as_deref(),
        Some(mark_expr.as_str()),
        "style.css must wire `[data-mark] {{ --mark-fill: {mark_expr}; }}`"
    );
    for mark in MARKS {
        assert!(
            css::has_declaration(CSS, "--mark", &format!("var(--{mark})")),
            "style.css must wire `--mark: var(--{mark})`"
        );
        let surface = MARK_MIX.eval(theme, mark);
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
        css::has_declaration_containing(CSS, "box-shadow", &glow_expr),
        "style.css must wire `{glow_expr}` in `box-shadow`"
    );
    let bg = theme.get("bg");
    let answer_bg = theme.get("answer");
    let box_bg = theme.get("box");
    let cell_bg = theme.get("cellbg");
    let band_cand_bg = BAND_CAND_MIX.eval(theme);
    let glow_box = GLOW_WASH_MIX.eval_over(theme, box_bg);
    let glow_band = GLOW_WASH_MIX.eval_over(theme, band_cand_bg);
    let ok_bg = theme.get("ok");
    let cutout_bg = theme.get("shape-cutout");

    for selector in [".shape-hole", ".shape-defs .pat-cut"] {
        let decls = css::block_declarations(CSS, selector);
        assert!(
            decls
                .iter()
                .any(|(prop, val)| prop == "fill" && val == "var(--shape-cutout)"),
            "style.css must wire `{selector} {{ fill: var(--shape-cutout); }}`"
        );
        assert!(
            decls
                .iter()
                .any(|(prop, val)| prop == "fill" && val == "Canvas"),
            "style.css must wire forced-colors `{selector} {{ fill: Canvas; }}`"
        );
    }

    for color in Color::ALL {
        let id = color.id();
        let token = format!("shape-{id}");
        let selector = format!(".shape.{id}");
        let expected_value = format!("var(--{token})");
        assert_eq!(
            css::block_declaration(CSS, &selector, "fill").as_deref(),
            Some(expected_value.as_str()),
            "style.css must wire `{selector} {{ fill: {expected_value}; }}`"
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
            ("shape-cutout", cutout_bg),
        ] {
            let r = wcag::ratio(fill, surface);
            assert!(
                r >= 3.0,
                "{name}: .shape.{id} against {surface_name} is {r:.2}:1, needs 3:1"
            );
        }
    }
}

/// Verifies pairwise perceptual separation across the shape palette under
/// normal vision and simulated protanopia, deuteranopia, and tritanopia, plus
/// separation between `--shape-yellow` and the `--lit` highlight token across
/// normal vision and all simulated dichromacies.
fn check_shape_separation(name: &str, theme: &css::Palette) {
    let yellow = theme.get("shape-yellow");
    let lit = theme.get("lit");
    assert_ne!(
        yellow, lit,
        "{name}: --shape-yellow must not share the exact hex value of --lit"
    );
    let yellow_lit_de = wcag::oklab_distance(yellow, lit, wcag::Cvd::Normal);
    assert!(
        yellow_lit_de >= 0.06,
        "{name}: --shape-yellow vs --lit normal OKLab delta-E is {yellow_lit_de:.4}, needs >= 0.06"
    );
    for cvd in wcag::Cvd::ALL_DEFICIENCIES {
        let cvd_de = wcag::oklab_distance(yellow, lit, cvd);
        assert!(
            cvd_de >= 0.04,
            "{name}: --shape-yellow vs --lit under {cvd:?} has OKLab delta-E {cvd_de:.4}, needs >= 0.04"
        );
    }

    for (i, a) in Color::ALL.iter().enumerate() {
        let ca = theme.get(&format!("shape-{}", a.id()));
        for b in Color::ALL.iter().skip(i + 1) {
            let cb = theme.get(&format!("shape-{}", b.id()));
            let normal_de = wcag::oklab_distance(ca, cb, wcag::Cvd::Normal);
            assert!(
                normal_de >= 0.10,
                "{name}: normal OKLab delta-E between {a:?} and {b:?} is {normal_de:.4}, needs >= 0.10"
            );
            for cvd in wcag::Cvd::ALL_DEFICIENCIES {
                let cvd_de = wcag::oklab_distance(ca, cb, cvd);
                assert!(
                    cvd_de >= 0.025,
                    "{name}: {cvd:?} OKLab delta-E between {a:?} and {b:?} is {cvd_de:.4}, needs >= 0.025"
                );
            }
        }
    }

    // The top pairs preferred by separation-aware draw ordering stay strongly
    // separated across every simulated dichromacy.
    for (a, b) in [
        (Color::Blue, Color::Orange),
        (Color::Red, Color::Blue),
        (Color::Green, Color::Purple),
        (Color::Purple, Color::Yellow),
        (Color::Red, Color::Purple),
        (Color::Blue, Color::Yellow),
    ] {
        let ca = theme.get(&format!("shape-{}", a.id()));
        let cb = theme.get(&format!("shape-{}", b.id()));
        for cvd in wcag::Cvd::ALL_DEFICIENCIES {
            let cvd_de = wcag::oklab_distance(ca, cb, cvd);
            assert!(
                cvd_de >= 0.14,
                "{name}: top pair {a:?}-{b:?} under {cvd:?} has OKLab delta-E {cvd_de:.4}, needs >= 0.14"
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
    const COMPOSITE_LIGHT_DARK_TOKENS: [&str; 2] = ["shadow", "float"];
    const ALPHA_LIGHT_DARK_TOKENS: [&str; 2] = ["tilebg", "shade"];

    let p = palettes();
    assert!(
        !p.light.is_empty(),
        ":root must declare light-dark palette tokens"
    );
    assert_eq!(
        css::block_declaration(CSS, ":root", "color-scheme").as_deref(),
        Some("light dark")
    );

    // Every custom property in top-level `:root` must be a `light-dark(...)` color
    // token (opaque in `palettes()` or an allowlisted translucent color) or an
    // allowlisted composite token whose color parts all use `light-dark(...)`.
    let mut opaque_root_tokens = BTreeSet::new();
    for (selector, body) in css::top_level_blocks(CSS) {
        assert!(
            !selector.to_ascii_lowercase().contains("prefers-color-scheme"),
            "dark theme must not duplicate tokens in a prefers-color-scheme media query: `{selector}`"
        );
        if selector != ":root" {
            continue;
        }
        for (name, value) in css::declarations(&body) {
            if name == "color-scheme" {
                continue;
            }
            let token = name
                .strip_prefix("--")
                .unwrap_or_else(|| panic!("unexpected non-token declaration `{name}` in `:root`"));
            if COMPOSITE_LIGHT_DARK_TOKENS.contains(&token) {
                assert!(
                    css::all_hex_in_light_dark(&value),
                    ":root `--{token}` must express all colors via light-dark(...), got `{value}`"
                );
            } else if ALPHA_LIGHT_DARK_TOKENS.contains(&token) {
                assert!(
                    css::is_light_dark_hex_pair(&value),
                    ":root `--{token}` must be `light-dark(<hex>, <hex>)`, got `{value}`"
                );
            } else {
                assert!(
                    p.light.contains(token) && p.dark.contains(token),
                    ":root `--{token}` must be an opaque `light-dark(#rrggbb, #rrggbb)` token, got `{value}`"
                );
                opaque_root_tokens.insert(token.to_string());
            }
        }
    }
    assert_eq!(
        p.light.keys(),
        opaque_root_tokens,
        "light palette must match top-level :root opaque tokens"
    );
    assert_eq!(
        p.dark.keys(),
        opaque_root_tokens,
        "dark palette must match top-level :root opaque tokens"
    );

    // Explicit theme override blocks must only toggle `color-scheme` and never
    // re-declare `--*` tokens or other properties.
    for (selector, _) in css::rule_blocks(CSS) {
        if selector.contains("data-theme") {
            assert!(
                selector == ":root[data-theme=\"light\"]"
                    || selector == ":root[data-theme=\"dark\"]",
                "unexpected data-theme selector `{selector}`; keep theme overrides on :root color-scheme only"
            );
        }
    }
    assert_eq!(
        css::block_declarations(CSS, ":root[data-theme=\"light\"]"),
        vec![("color-scheme".to_string(), "light".to_string())],
        ":root[data-theme=\"light\"] must declare only `color-scheme: light`"
    );
    assert_eq!(
        css::block_declarations(CSS, ":root[data-theme=\"dark\"]"),
        vec![("color-scheme".to_string(), "dark".to_string())],
        ":root[data-theme=\"dark\"] must declare only `color-scheme: dark`"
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
    let tags = css::theme_color_meta_tags(SITE_INDEX_HTML);
    assert_eq!(
        tags.len(),
        2,
        "site/index.html must define exactly two theme-color meta tags"
    );
    let metas: BTreeMap<&str, (&str, &str)> = tags
        .into_iter()
        .map(|tag| {
            let scheme = css::html_attr(tag, "data-scheme").expect("theme-color data-scheme");
            let media = css::html_attr(tag, "media").expect("theme-color media");
            let content = css::html_attr(tag, "content").expect("theme-color content");
            (scheme, (media, content))
        })
        .collect();
    assert_eq!(
        metas.len(),
        2,
        "site/index.html theme-color meta tags must have distinct light/dark data-scheme values"
    );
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
    for (selector, body) in css::rule_blocks(CSS) {
        for (name, value) in css::declarations(&body) {
            assert_ne!(name, "--given", "unused --given token removed");
            assert!(
                !value.contains("--given"),
                "unused --given reference in `{selector}`"
            );
            assert_ne!(name, "--hi", "unused --hi token removed");
            assert!(
                !value.contains("--hi"),
                "unused --hi reference in `{selector}`"
            );
            assert!(
                !(name == "color" && value == "var(--bg)"),
                "use --on-solid for inverse ink on filled controls instead of overloading --bg in `{selector}`"
            );
        }
    }

    // Outside top-level `:root`, forbid raw hex color literals except the
    // intentional `#000` alpha mask stop on `[data-mark="corners"]`.
    for (selector, body) in css::top_level_blocks(CSS) {
        if selector == ":root" {
            continue;
        }
        let nested = if selector.starts_with('@') {
            css::rule_blocks(&body)
        } else {
            vec![(selector, body)]
        };
        for (rule_sel, rule_body) in nested {
            for (name, value) in css::declarations(&rule_body) {
                for hex in css::hex_literals(&value) {
                    let allowed_corners_mask = rule_sel.contains("[data-mark=\"corners\"]")
                        && name == "mask"
                        && hex == "#000";
                    assert!(
                        allowed_corners_mask,
                        "hardcoded hex literal `{hex}` in `{rule_sel} {{ {name}: {value}; }}`; define a token in `:root`"
                    );
                }
            }
        }
    }
}

#[test]
fn css_parser_helpers_handle_cascade_whitespace_and_boundaries() {
    // Cascade order: last declaration wins within and across blocks.
    let sample = r"
        .a { color: var(--fg); color: var( --acc ); }
        .a { color: var(--bg); }
    ";
    assert_eq!(
        css::block_declaration(sample, ".a", "color").as_deref(),
        Some("var(--bg)")
    );

    // Whitespace-insensitive value normalization for multiline color-mix.
    let multiline = "color-mix(\n  in srgb ,\n  var( --glow ) 16% ,\n  transparent\n)";
    assert_eq!(
        css::canonical_value(multiline),
        "color-mix(in srgb, var(--glow) 16%, transparent)"
    );

    // HTML attribute matching requires a leading ASCII whitespace boundary.
    let tag = r#"meta data-content="wrong" name="theme-color" content="right""#;
    assert_eq!(css::html_attr(tag, "content"), Some("right"));
    assert_eq!(css::html_attr(tag, "data-content"), Some("wrong"));

    // Hex literal scanning recognizes 3-, 4-, 6-, and 8-digit hexes and skips identifiers/entities.
    let found = css::hex_literals(
        "fill=\"#AbC\" stroke=\"#0004\" bg=\"#123456\" shade=\"#1B1F2E1F\" #dead-end #bedtime &#1234; #12345",
    );
    let expected: BTreeSet<String> = ["#abc", "#0004", "#123456", "#1b1f2e1f"]
        .into_iter()
        .map(str::to_string)
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn shape_palette_stays_separable_under_cvd_and_distinct_from_lit_in_both_themes() {
    let p = palettes();
    check_shape_separation("light", &p.light);
    check_shape_separation("dark", &p.dark);
}

#[test]
fn color_separation_table_matches_live_stylesheet_cvd_distances() {
    let p = palettes();
    for (i, &first) in Color::ALL.iter().enumerate() {
        assert_eq!(zebra_core::tiles::color_separation(first, first), 0);
        let first_light = p.light.get(&format!("shape-{}", first.id()));
        let first_dark = p.dark.get(&format!("shape-{}", first.id()));
        for &second in Color::ALL.iter().skip(i + 1) {
            let second_light = p.light.get(&format!("shape-{}", second.id()));
            let second_dark = p.dark.get(&format!("shape-{}", second.id()));
            let worst = wcag::Cvd::ALL_DEFICIENCIES
                .into_iter()
                .flat_map(|cvd| {
                    [
                        wcag::oklab_distance(first_light, second_light, cvd),
                        wcag::oklab_distance(first_dark, second_dark, cvd),
                    ]
                })
                .fold(f64::INFINITY, f64::min);
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "OKLab delta-E * 1000 is non-negative and well below u16::MAX"
            )]
            let expected = (worst * 1000.0).round() as u16;
            let actual = zebra_core::tiles::color_separation(first, second);
            assert_eq!(
                actual, expected,
                "color_separation({first:?}, {second:?}) = {actual} drifted from live palette worst CVD OKLab*1000 = {expected} ({worst:.4})"
            );
        }
    }
}

#[test]
fn cvd_simulation_preserves_achromatic_colors_and_distance_symmetry() {
    for gray in [(0, 0, 0), (128, 128, 128), (255, 255, 255)] {
        let base = wcag::linear_rgb(gray);
        for cvd in wcag::Cvd::ALL_DEFICIENCIES {
            let sim = wcag::simulate_cvd(gray, cvd);
            assert!((sim.0 - base.0).abs() < 1e-4, "{gray:?} {cvd:?} r");
            assert!((sim.1 - base.1).abs() < 1e-4, "{gray:?} {cvd:?} g");
            assert!((sim.2 - base.2).abs() < 1e-4, "{gray:?} {cvd:?} b");
        }
        assert!(wcag::oklab_distance(gray, gray, wcag::Cvd::Normal) < 1e-9);
    }
    let a = (200, 40, 40);
    let b = (30, 120, 210);
    for cvd in [
        wcag::Cvd::Normal,
        wcag::Cvd::Protanopia,
        wcag::Cvd::Deuteranopia,
        wcag::Cvd::Tritanopia,
    ] {
        let forward = wcag::oklab_distance(a, b, cvd);
        let reverse = wcag::oklab_distance(b, a, cvd);
        assert!((forward - reverse).abs() < 1e-9, "{cvd:?} symmetry");
        assert!(forward > 0.1, "{cvd:?} distinct colors");
    }
}

#[test]
fn the_ratio_function_matches_known_values() {
    assert!((wcag::ratio((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 0.01);
    assert!((wcag::ratio((255, 255, 255), (255, 255, 255)) - 1.0).abs() < 0.001);
}
