//! Strict, zero-recursion JSON serializer and parser for [`PlayerData`].
//!
//! Replaces `serde_json` on the shipped WASM path while matching the exact
//! schema and pretty-printed layout checked by `docs/data-format.schema.json`
//! and `tests/golden.rs`.

use std::collections::BTreeMap;

use crate::{
    ClueView, DataError, Detail, Details, Difficulty, Lang, PlayerData, Settings, Stats, Tally,
    Theme, TileSets, TimeTally, Times, Tips, Totals, FORMAT, SECTION_VERSION,
};

pub(crate) struct ParsedDocument {
    pub(crate) format: String,
    pub(crate) settings: (u8, Settings),
    pub(crate) difficulty: (u8, Difficulty),
    pub(crate) tile_sets: (u8, TileSets),
    pub(crate) totals: (u8, Totals),
    pub(crate) tips: (u8, Tips),
    pub(crate) times: Option<(u8, Times)>,
    pub(crate) details: Option<(u8, Details)>,
    pub(crate) stats: Option<(u8, Stats)>,
}

const fn clue_view_str(view: ClueView) -> &'static str {
    match view {
        ClueView::Pictures => "pictures",
        ClueView::Words => "words",
    }
}

fn parse_clue_view(s: &str) -> Result<ClueView, DataError> {
    match s {
        "pictures" => Ok(ClueView::Pictures),
        "words" => Ok(ClueView::Words),
        _ => Err(malformed("unknown clue_view")),
    }
}

const fn theme_str(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

fn parse_theme(s: &str) -> Result<Theme, DataError> {
    match s {
        "system" => Ok(Theme::System),
        "light" => Ok(Theme::Light),
        "dark" => Ok(Theme::Dark),
        _ => Err(malformed("unknown theme")),
    }
}

const fn lang_str(lang: Lang) -> &'static str {
    match lang {
        Lang::English => "english",
        Lang::Spanish => "spanish",
        Lang::French => "french",
        Lang::German => "german",
        Lang::Portuguese => "portuguese",
        Lang::Russian => "russian",
    }
}

fn parse_lang(s: &str) -> Result<Lang, DataError> {
    match s {
        "english" => Ok(Lang::English),
        "spanish" => Ok(Lang::Spanish),
        "french" => Ok(Lang::French),
        "german" => Ok(Lang::German),
        "portuguese" => Ok(Lang::Portuguese),
        "russian" => Ok(Lang::Russian),
        _ => Err(malformed("unknown language")),
    }
}

fn malformed(msg: &str) -> DataError {
    DataError::Malformed(msg.to_string())
}

const HEX: [u8; 16] = *b"0123456789abcdef";

fn push_u64(out: &mut String, mut value: u64) {
    let mut digits = [0u8; 20];
    let mut len = 0usize;
    loop {
        if let Some(slot) = digits.get_mut(len) {
            *slot = b'0' + (value % 10) as u8;
        }
        len += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    while len > 0 {
        len -= 1;
        if let Some(&b) = digits.get(len) {
            out.push(char::from(b));
        }
    }
}

fn push_bool(out: &mut String, value: bool) {
    out.push_str(if value { "true" } else { "false" });
}

fn push_json_str(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as usize;
                out.push_str("\\u00");
                if let Some(&hi) = HEX.get((code >> 4) & 0xf) {
                    out.push(char::from(hi));
                }
                if let Some(&lo) = HEX.get(code & 0xf) {
                    out.push(char::from(lo));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_section_head(out: &mut String, name: &str, comma: bool) {
    if comma {
        out.push_str(",\n");
    }
    out.push_str("    \"");
    out.push_str(name);
    out.push_str("\": {\n      \"version\": ");
    push_u64(out, u64::from(SECTION_VERSION));
    out.push_str(",\n      \"data\": {\n");
}

fn push_string_array(out: &mut String, items: &[String]) {
    if items.is_empty() {
        out.push_str("[]");
        return;
    }
    out.push_str("[\n");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push_str("          ");
        push_json_str(out, item);
    }
    out.push_str("\n        ]");
}

/// Serializes `data` as 2-space pretty-printed JSON matching `serde_json`.
pub(crate) fn encode_player_data(data: &PlayerData) -> String {
    let mut out = String::with_capacity(512);
    out.push_str("{\n  \"format\": ");
    push_json_str(&mut out, FORMAT);
    out.push_str(",\n  \"sections\": {\n");

    push_section_head(&mut out, "settings", false);
    out.push_str("        \"clue_view\": \"");
    out.push_str(clue_view_str(data.settings.clue_view));
    out.push_str("\",\n        \"theme\": \"");
    out.push_str(theme_str(data.settings.theme));
    out.push_str("\",\n        \"language\": ");
    match data.settings.language {
        Some(lang) => {
            out.push('"');
            out.push_str(lang_str(lang));
            out.push('"');
        }
        None => out.push_str("null"),
    }
    out.push_str(",\n        \"sound_on\": ");
    push_bool(&mut out, data.settings.sound_on);
    out.push_str(",\n        \"volume\": ");
    push_u64(&mut out, u64::from(data.settings.volume));
    out.push_str("\n      }\n    }");

    push_section_head(&mut out, "difficulty", true);
    out.push_str("        \"open_by_size\": ");
    if data.difficulty.open_by_size.is_empty() {
        out.push_str("{}");
    } else {
        out.push_str("{\n");
        for (i, (k, &v)) in data.difficulty.open_by_size.iter().enumerate() {
            if i > 0 {
                out.push_str(",\n");
            }
            out.push_str("          ");
            push_json_str(&mut out, k);
            out.push_str(": ");
            push_u64(&mut out, u64::from(v));
        }
        out.push_str("\n        }");
    }
    out.push_str(",\n        \"frozen\": ");
    push_bool(&mut out, data.difficulty.frozen);
    out.push_str("\n      }\n    }");

    push_section_head(&mut out, "tile_sets", true);
    out.push_str("        \"enabled\": ");
    push_string_array(&mut out, &data.tile_sets.enabled);
    out.push_str("\n      }\n    }");

    push_section_head(&mut out, "totals", true);
    out.push_str("        \"by_kind\": ");
    if data.totals.by_kind.is_empty() {
        out.push_str("{}");
    } else {
        out.push_str("{\n");
        for (i, (k, t)) in data.totals.by_kind.iter().enumerate() {
            if i > 0 {
                out.push_str(",\n");
            }
            out.push_str("          ");
            push_json_str(&mut out, k);
            out.push_str(": {\n            \"wins\": ");
            push_u64(&mut out, u64::from(t.wins));
            out.push_str(",\n            \"losses\": ");
            push_u64(&mut out, u64::from(t.losses));
            out.push_str("\n          }");
        }
        out.push_str("\n        }");
    }
    out.push_str("\n      }\n    }");

    push_section_head(&mut out, "tips", true);
    out.push_str("        \"dismissed\": ");
    push_string_array(&mut out, &data.tips.dismissed);
    out.push_str("\n      }\n    }");

    if data.times != Times::default() {
        push_section_head(&mut out, "times", true);
        push_times(&mut out, &data.times);
        out.push_str("\n      }\n    }");
    }

    if data.details != Details::default() {
        push_section_head(&mut out, "details", true);
        push_details(&mut out, &data.details);
        out.push_str("\n      }\n    }");
    }

    if data.stats != Stats::default() {
        push_section_head(&mut out, "stats", true);
        out.push_str("        \"enabled\": ");
        push_bool(&mut out, data.stats.enabled);
        out.push_str(",\n        \"results\": ");
        push_bool(&mut out, data.stats.results);
        out.push_str(",\n        \"wrong_moves\": ");
        push_bool(&mut out, data.stats.wrong_moves);
        out.push_str("\n      }\n    }");
    }

    out.push_str("\n  }\n}");
    out
}

/// The body of the times section.
fn push_times(out: &mut String, times: &Times) {
    out.push_str("        \"enabled\": ");
    push_bool(out, times.enabled);
    out.push_str(",\n        \"by_kind\": ");
    if times.by_kind.is_empty() {
        out.push_str("{}");
    } else {
        out.push_str("{\n");
        for (i, (k, t)) in times.by_kind.iter().enumerate() {
            if i > 0 {
                out.push_str(",\n");
            }
            out.push_str("          ");
            push_json_str(out, k);
            out.push_str(": {\n            \"solved\": ");
            push_u64(out, u64::from(t.solved));
            out.push_str(",\n            \"seconds\": ");
            push_u64(out, t.seconds);
            out.push_str("\n          }");
        }
        out.push_str("\n        }");
    }
}

/// The body of the details section, which is only written when it has entries.
fn push_details(out: &mut String, details: &Details) {
    out.push_str("        \"by_kind\": {\n");
    for (i, (key, d)) in details.by_kind.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push_str("          ");
        push_json_str(out, key);
        out.push_str(": {\n            \"warnings\": ");
        push_u64(out, u64::from(d.warnings));
        out.push_str(",\n            \"unaided_wins\": ");
        push_u64(out, u64::from(d.unaided_wins));
        out.push_str(",\n            \"best_seconds\": ");
        match d.best_seconds {
            Some(seconds) => push_u64(out, u64::from(seconds)),
            None => out.push_str("null"),
        }
        out.push_str(",\n            \"lost_seconds\": ");
        push_u64(out, d.lost_seconds);
        out.push_str("\n          }");
    }
    out.push_str("\n        }");
}

struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    const fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, expected: u8) -> Result<(), DataError> {
        self.skip_ws();
        if self.bump() == Some(expected) {
            Ok(())
        } else {
            Err(malformed("unexpected token"))
        }
    }

    fn consume_literal(&mut self, lit: &[u8]) -> bool {
        let Some(rest) = self.bytes.get(self.pos..) else {
            return false;
        };
        if rest.starts_with(lit) {
            self.pos += lit.len();
            true
        } else {
            false
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, DataError> {
        let mut val = 0u16;
        for _ in 0..4 {
            let b = self
                .bump()
                .ok_or_else(|| malformed("unterminated escape"))?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => return Err(malformed("invalid unicode escape")),
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, DataError> {
        self.expect(b'"')?;
        let mut out = String::new();
        let mut chunk_start = self.pos;
        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    if let Some(chunk) = self.src.get(chunk_start..self.pos) {
                        out.push_str(chunk);
                    }
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    if let Some(chunk) = self.src.get(chunk_start..self.pos) {
                        out.push_str(chunk);
                    }
                    self.pos += 1;
                    let esc = self
                        .bump()
                        .ok_or_else(|| malformed("unterminated escape"))?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&code) {
                                if self.bump() != Some(b'\\') || self.bump() != Some(b'u') {
                                    return Err(malformed("unpaired surrogate"));
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(malformed("invalid surrogate pair"));
                                }
                                let cp = 0x10000
                                    + ((u32::from(code - 0xD800) << 10) | u32::from(low - 0xDC00));
                                char::from_u32(cp)
                                    .ok_or_else(|| malformed("invalid unicode scalar"))?
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(malformed("unexpected low surrogate"));
                            } else {
                                char::from_u32(u32::from(code))
                                    .ok_or_else(|| malformed("invalid unicode scalar"))?
                            };
                            out.push(ch);
                        }
                        _ => return Err(malformed("invalid escape")),
                    }
                    chunk_start = self.pos;
                }
                0x00..=0x1F => return Err(malformed("control character in string")),
                _ => self.pos += 1,
            }
        }
        Err(malformed("unterminated string"))
    }

    fn parse_bool(&mut self) -> Result<bool, DataError> {
        self.skip_ws();
        if self.consume_literal(b"true") {
            Ok(true)
        } else if self.consume_literal(b"false") {
            Ok(false)
        } else {
            Err(malformed("expected boolean"))
        }
    }

    fn parse_u64(&mut self) -> Result<u64, DataError> {
        self.skip_ws();
        let first = self.peek().ok_or_else(|| malformed("expected number"))?;
        if !first.is_ascii_digit() {
            return Err(malformed("expected unsigned integer"));
        }
        let start = self.pos;
        if first == b'0' {
            self.pos += 1;
            if self.peek().is_some_and(|b| b.is_ascii_digit()) {
                return Err(malformed("leading zero in number"));
            }
        } else {
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(malformed("expected integer"));
        }
        let slice = self
            .src
            .get(start..self.pos)
            .ok_or_else(|| malformed("invalid number"))?;
        slice
            .parse::<u64>()
            .map_err(|_| malformed("integer overflow"))
    }

    fn parse_u8(&mut self) -> Result<u8, DataError> {
        u8::try_from(self.parse_u64()?).map_err(|_| malformed("u8 overflow"))
    }

    fn parse_u32(&mut self) -> Result<u32, DataError> {
        u32::try_from(self.parse_u64()?).map_err(|_| malformed("u32 overflow"))
    }

    fn parse_object(
        &mut self,
        on_field: &mut dyn FnMut(&mut Self, String) -> Result<(), DataError>,
    ) -> Result<(), DataError> {
        self.expect(b'{')?;
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(());
        }
        loop {
            let key = self.parse_string()?;
            self.expect(b':')?;
            on_field(self, key)?;
            self.skip_ws();
            match self.bump() {
                Some(b',') => {}
                Some(b'}') => return Ok(()),
                _ => return Err(malformed("expected ',' or '}'")),
            }
        }
    }

    fn parse_string_array(&mut self) -> Result<Vec<String>, DataError> {
        self.expect(b'[')?;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_string()?);
            self.skip_ws();
            match self.bump() {
                Some(b',') => {}
                Some(b']') => return Ok(items),
                _ => return Err(malformed("expected ',' or ']'")),
            }
        }
    }

    fn parse_section_envelope(
        &mut self,
        parse_data: &mut dyn FnMut(&mut Self) -> Result<(), DataError>,
    ) -> Result<u8, DataError> {
        let mut version = None;
        let mut saw_data = false;
        self.parse_object(&mut |p, key| match key.as_str() {
            "version" => set_once(&mut version, p.parse_u8()?),
            "data" => {
                if saw_data {
                    return Err(malformed("duplicate field"));
                }
                saw_data = true;
                parse_data(p)
            }
            _ => Err(malformed("unknown field in section")),
        })?;
        if !saw_data {
            return Err(malformed("missing field `data`"));
        }
        req(version, "version")
    }

    /// A whole section: its version and what `parse` makes of its data.
    fn parse_section<T>(
        &mut self,
        parse: fn(&mut Self) -> Result<T, DataError>,
    ) -> Result<(u8, T), DataError> {
        let mut body = None;
        let version = self.parse_section_envelope(&mut |p| {
            body = Some(parse(p)?);
            Ok(())
        })?;
        Ok((version, req(body, "data")?))
    }

    fn parse_settings(&mut self) -> Result<Settings, DataError> {
        let mut clue_view = None;
        let mut theme = None;
        let mut language = None;
        let mut sound_on = None;
        let mut volume = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "clue_view" => {
                let v = parse_clue_view(&p.parse_string()?)?;
                set_once(&mut clue_view, v)
            }
            "theme" => {
                let v = parse_theme(&p.parse_string()?)?;
                set_once(&mut theme, v)
            }
            "language" => {
                p.skip_ws();
                let v = if p.consume_literal(b"null") {
                    None
                } else {
                    Some(parse_lang(&p.parse_string()?)?)
                };
                set_once(&mut language, v)
            }
            "sound_on" => set_once(&mut sound_on, p.parse_bool()?),
            "volume" => set_once(&mut volume, p.parse_u8()?),
            _ => Err(malformed("unknown field in settings")),
        })?;
        Ok(Settings {
            clue_view: req(clue_view, "clue_view")?,
            theme: req(theme, "theme")?,
            language: req(language, "language")?,
            sound_on: req(sound_on, "sound_on")?,
            volume: req(volume, "volume")?,
        })
    }

    fn parse_difficulty(&mut self) -> Result<Difficulty, DataError> {
        let mut open_by_size = None;
        let mut frozen = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "open_by_size" => {
                let mut map = BTreeMap::new();
                p.parse_object(&mut |p, k| {
                    let v = p.parse_u8()?;
                    map.insert(k, v);
                    Ok(())
                })?;
                set_once(&mut open_by_size, map)
            }
            "frozen" => set_once(&mut frozen, p.parse_bool()?),
            _ => Err(malformed("unknown field in difficulty")),
        })?;
        Ok(Difficulty {
            open_by_size: req(open_by_size, "open_by_size")?,
            frozen: req(frozen, "frozen")?,
        })
    }

    fn parse_tile_sets(&mut self) -> Result<TileSets, DataError> {
        let mut enabled = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "enabled" => set_once(&mut enabled, p.parse_string_array()?),
            _ => Err(malformed("unknown field in tile_sets")),
        })?;
        Ok(TileSets {
            enabled: req(enabled, "enabled")?,
        })
    }

    fn parse_tally(&mut self) -> Result<Tally, DataError> {
        let mut wins = None;
        let mut losses = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "wins" => set_once(&mut wins, p.parse_u32()?),
            "losses" => set_once(&mut losses, p.parse_u32()?),
            _ => Err(malformed("unknown field in tally")),
        })?;
        Ok(Tally {
            wins: req(wins, "wins")?,
            losses: req(losses, "losses")?,
        })
    }

    fn parse_totals(&mut self) -> Result<Totals, DataError> {
        let mut by_kind = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "by_kind" => {
                let mut map = BTreeMap::new();
                p.parse_object(&mut |p, k| {
                    let v = p.parse_tally()?;
                    map.insert(k, v);
                    Ok(())
                })?;
                set_once(&mut by_kind, map)
            }
            _ => Err(malformed("unknown field in totals")),
        })?;
        Ok(Totals {
            by_kind: req(by_kind, "by_kind")?,
        })
    }

    fn parse_tips(&mut self) -> Result<Tips, DataError> {
        let mut dismissed = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "dismissed" => set_once(&mut dismissed, p.parse_string_array()?),
            _ => Err(malformed("unknown field in tips")),
        })?;
        Ok(Tips {
            dismissed: req(dismissed, "dismissed")?,
        })
    }

    fn parse_time_tally(&mut self) -> Result<TimeTally, DataError> {
        let mut solved = None;
        let mut seconds = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "solved" => set_once(&mut solved, p.parse_u32()?),
            "seconds" => set_once(&mut seconds, p.parse_u64()?),
            _ => Err(malformed("unknown field in time tally")),
        })?;
        Ok(TimeTally {
            solved: req(solved, "solved")?,
            seconds: req(seconds, "seconds")?,
        })
    }

    fn parse_times(&mut self) -> Result<Times, DataError> {
        let mut enabled = None;
        let mut by_kind = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "enabled" => set_once(&mut enabled, p.parse_bool()?),
            "by_kind" => {
                let mut map = BTreeMap::new();
                p.parse_object(&mut |p, k| {
                    let v = p.parse_time_tally()?;
                    map.insert(k, v);
                    Ok(())
                })?;
                set_once(&mut by_kind, map)
            }
            _ => Err(malformed("unknown field in times")),
        })?;
        Ok(Times {
            enabled: req(enabled, "enabled")?,
            by_kind: req(by_kind, "by_kind")?,
        })
    }

    fn parse_detail(&mut self) -> Result<Detail, DataError> {
        let mut warnings = None;
        let mut unaided_wins = None;
        let mut best_seconds = None;
        let mut lost_seconds = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "warnings" => set_once(&mut warnings, p.parse_u32()?),
            "unaided_wins" => set_once(&mut unaided_wins, p.parse_u32()?),
            "best_seconds" => {
                p.skip_ws();
                let v = if p.consume_literal(b"null") {
                    None
                } else {
                    Some(p.parse_u32()?)
                };
                set_once(&mut best_seconds, v)
            }
            "lost_seconds" => set_once(&mut lost_seconds, p.parse_u64()?),
            _ => Err(malformed("unknown field in detail")),
        })?;
        Ok(Detail {
            warnings: req(warnings, "warnings")?,
            unaided_wins: req(unaided_wins, "unaided_wins")?,
            best_seconds: req(best_seconds, "best_seconds")?,
            lost_seconds: req(lost_seconds, "lost_seconds")?,
        })
    }

    fn parse_details(&mut self) -> Result<Details, DataError> {
        let mut by_kind = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "by_kind" => {
                let mut map = BTreeMap::new();
                p.parse_object(&mut |p, k| {
                    let v = p.parse_detail()?;
                    map.insert(k, v);
                    Ok(())
                })?;
                set_once(&mut by_kind, map)
            }
            _ => Err(malformed("unknown field in details")),
        })?;
        Ok(Details {
            by_kind: req(by_kind, "by_kind")?,
        })
    }

    fn parse_stats(&mut self) -> Result<Stats, DataError> {
        let mut enabled = None;
        let mut results = None;
        let mut wrong_moves = None;
        self.parse_object(&mut |p, key| match key.as_str() {
            "enabled" => set_once(&mut enabled, p.parse_bool()?),
            "results" => set_once(&mut results, p.parse_bool()?),
            "wrong_moves" => set_once(&mut wrong_moves, p.parse_bool()?),
            _ => Err(malformed("unknown field in stats")),
        })?;
        Ok(Stats {
            enabled: req(enabled, "enabled")?,
            results: req(results, "results")?,
            wrong_moves: req(wrong_moves, "wrong_moves")?,
        })
    }
}

fn set_once<T>(slot: &mut Option<T>, value: T) -> Result<(), DataError> {
    if slot.is_some() {
        return Err(malformed("duplicate field"));
    }
    *slot = Some(value);
    Ok(())
}

fn req<T>(slot: Option<T>, field: &str) -> Result<T, DataError> {
    slot.ok_or_else(|| {
        let mut msg = String::from("missing field `");
        msg.push_str(field);
        msg.push('`');
        DataError::Malformed(msg)
    })
}

/// Parses a complete `PlayerData` JSON document strictly.
pub(crate) fn decode_document(text: &str) -> Result<ParsedDocument, DataError> {
    let mut parser = Parser::new(text);
    let mut format = None;
    let mut sections = None;
    parser.parse_object(&mut |p, key| match key.as_str() {
        "format" => set_once(&mut format, p.parse_string()?),
        "sections" => {
            let mut settings = None;
            let mut difficulty = None;
            let mut tile_sets = None;
            let mut totals = None;
            let mut tips = None;
            let mut times = None;
            let mut details = None;
            let mut stats = None;
            p.parse_object(&mut |p, sec_key| match sec_key.as_str() {
                "settings" => {
                    let v = p.parse_section(Parser::parse_settings)?;
                    set_once(&mut settings, v)
                }
                "difficulty" => {
                    let v = p.parse_section(Parser::parse_difficulty)?;
                    set_once(&mut difficulty, v)
                }
                "tile_sets" => {
                    let v = p.parse_section(Parser::parse_tile_sets)?;
                    set_once(&mut tile_sets, v)
                }
                "totals" => {
                    let v = p.parse_section(Parser::parse_totals)?;
                    set_once(&mut totals, v)
                }
                "tips" => {
                    let v = p.parse_section(Parser::parse_tips)?;
                    set_once(&mut tips, v)
                }
                "times" => {
                    p.skip_ws();
                    let v = if p.consume_literal(b"null") {
                        None
                    } else {
                        Some(p.parse_section(Parser::parse_times)?)
                    };
                    set_once(&mut times, v)
                }
                "details" => {
                    let v = p.parse_section(Parser::parse_details)?;
                    set_once(&mut details, v)
                }
                "stats" => {
                    let v = p.parse_section(Parser::parse_stats)?;
                    set_once(&mut stats, v)
                }
                _ => Err(malformed("unknown section")),
            })?;
            set_once(
                &mut sections,
                (
                    req(settings, "settings")?,
                    req(difficulty, "difficulty")?,
                    req(tile_sets, "tile_sets")?,
                    req(totals, "totals")?,
                    req(tips, "tips")?,
                    times.flatten(),
                    details,
                    stats,
                ),
            )
        }
        _ => Err(malformed("unknown top-level field")),
    })?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(malformed("trailing characters"));
    }
    let (settings, difficulty, tile_sets, totals, tips, times, details, stats) =
        req(sections, "sections")?;
    Ok(ParsedDocument {
        format: req(format, "format")?,
        settings,
        difficulty,
        tile_sets,
        totals,
        tips,
        times,
        details,
        stats,
    })
}

#[cfg(test)]
mod tests {
    use super::{decode_document, encode_player_data, push_json_str, Parser};
    use crate::{from_json, to_json, DataError, PlayerData};

    #[test]
    fn json_string_escapes_and_surrogate_pairs_round_trip() {
        let mut p = Parser::new(r#""a\"b\\c\/d\b\f\n\r\t\u0041\uD83D\uDE00""#);
        assert_eq!(
            p.parse_string(),
            Ok("a\"b\\c/d\u{08}\u{0C}\n\r\tA😀".into())
        );

        let mut encoded = String::new();
        push_json_str(&mut encoded, "hi\"\\\u{08}\u{0C}\n\r\t\u{01}");
        assert_eq!(encoded, r#""hi\"\\\b\f\n\r\t\u0001""#);
    }

    #[test]
    fn json_parser_rejects_malformed_edge_cases() {
        let valid = to_json(&PlayerData::default()).expect("encode");
        assert!(matches!(
            from_json(&format!("{valid} trailing")),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            from_json(&valid.replace("\"volume\": 60", "\"volume\": 060")),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            from_json(&valid.replace("\"volume\": 60", "\"volume\": -1")),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            from_json(&valid.replace("\"volume\": 60", "\"volume\": 60.0")),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            from_json(&valid.replace("\"volume\": 60", "\"volume\": 60, \"volume\": 60")),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            from_json(&valid.replace("\"volume\": 60", "\"volume\": 60,")),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            decode_document(r#"{"format":"\uD800","sections":{}}"#),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            decode_document(r#"{"format":"\uDC00","sections":{}}"#),
            Err(DataError::Malformed(_))
        ));
        assert!(matches!(
            decode_document("{\"format\":\"a\nb\",\"sections\":{}}"),
            Err(DataError::Malformed(_))
        ));
    }

    #[test]
    fn null_times_section_is_accepted_as_default() {
        let base = encode_player_data(&PlayerData::default());
        let with_null = base.replacen("\"tips\": {", "\"times\": null,\n    \"tips\": {", 1);
        assert_eq!(from_json(&with_null), Ok(PlayerData::default()));
    }
}
