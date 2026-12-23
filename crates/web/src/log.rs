//! Logging to the browser console and a bounded in-memory diagnostic ring buffer.
//!
//! The core and the data crate return errors as values and never log; this
//! crate is the edge, where an error gets its meaning, so it records an outcome
//! once, at the place that handles it. Nothing leaves the page: the console and
//! the local ring buffer (surfaced only through an explicit opt-in preview) are
//! the only destinations (ADR 0005).
//!
//! A log event names the kind of failure and the storage key or setting
//! involved, never what the player typed, chose or saved.
//!
//! Only events are recorded; spans are ignored, as the page has no work worth a
//! span. Release builds keep warnings and errors (`release_max_level_warn`).

use std::collections::VecDeque;
use std::fmt::{Debug, Write as _};
use std::sync::Mutex;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};
use web_sys::wasm_bindgen::JsValue;

/// Maximum number of `WARN`/`ERROR` entries retained in memory for opt-in diagnostics.
pub const RING_CAPACITY: usize = 50;

const MAX_TARGET_LEN: usize = 80;
const MAX_MESSAGE_LEN: usize = 160;
const MAX_FIELD_NAME_LEN: usize = 40;
const MAX_FIELD_VALUE_LEN: usize = 120;
const MAX_FIELDS: usize = 16;
const HEX_REDACT_RUN: usize = 16;
const REDACTED: &str = "[redacted]";

const SENSITIVE_FIELDS: &[&str] = &[
    "seed",
    "puzzle_id",
    "puzzle",
    "notes",
    "feedback",
    "text",
    "raw",
    "data",
    "json",
    "url",
    "query",
    "search",
    "path",
    "href",
    "value",
    "input",
    "payload",
    "entry",
];

static RECENT: Mutex<VecDeque<LogEntry>> = Mutex::new(VecDeque::new());

/// Severity retained in the in-memory diagnostic ring buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    /// A recoverable warning (`tracing::Level::WARN`).
    Warn,
    /// A failure (`tracing::Level::ERROR`).
    Error,
}

impl LogLevel {
    /// Converts a `tracing` level, retaining only `WARN` and `ERROR`.
    #[must_use]
    pub fn from_tracing(level: Level) -> Option<Self> {
        if level == Level::ERROR {
            Some(Self::Error)
        } else if level == Level::WARN {
            Some(Self::Warn)
        } else {
            None
        }
    }

    /// Uppercase label printed in diagnostic summaries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// One privacy-safe event kept in the in-memory diagnostic ring buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// Event level (`WARN` or `ERROR`).
    pub level: LogLevel,
    /// Module target where the event was emitted.
    pub target: String,
    /// Static message describing the outcome.
    pub message: String,
    /// Sanitized key-value fields attached to the event.
    pub fields: Vec<(String, String)>,
}

impl LogEntry {
    /// Formats this entry as a single plain-text diagnostic line.
    #[must_use]
    pub fn format_line(&self) -> String {
        format!(
            "[{}] {}",
            self.level.as_str(),
            render(&self.target, &self.message, &self.fields)
        )
    }
}

/// Current puzzle settings shown in the opt-in diagnostic summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticBoard {
    /// Number of categories.
    pub categories: u8,
    /// Number of positions per category.
    pub positions: u8,
    /// Number of open clues.
    pub open: u8,
    /// Failure setting token (`"warning"`, `"loss"`, or `"quiet"`).
    pub failure: &'static str,
    /// Hex-encoded seed, included only when the player explicitly opts in.
    pub seed_hex: String,
}

/// Replaces control characters with spaces and bounds the length safely.
fn sanitize_line(text: &str, max_chars: usize) -> String {
    let normalized: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = normalized.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let keep = max_chars.saturating_sub(3);
    let mut out: String = trimmed.chars().take(keep).collect();
    out.push_str("...");
    out
}

fn is_sensitive_field(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    SENSITIVE_FIELDS.contains(&lower.as_str())
}

fn has_long_hex_run(text: &str) -> bool {
    let mut run = 0usize;
    for ch in text.chars() {
        if ch.is_ascii_hexdigit() {
            run += 1;
            if run >= HEX_REDACT_RUN {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn contains_sensitive_pattern(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("seed=")
        || lower.contains("puzzle_id=")
        || lower.contains("://")
        || has_long_hex_run(text)
}

fn sanitize_field(name: &str, value: &str) -> (String, String) {
    let clean_name = sanitize_line(name, MAX_FIELD_NAME_LEN);
    let clean_value = if is_sensitive_field(&clean_name) {
        REDACTED.to_string()
    } else {
        let normalized = sanitize_line(value, MAX_FIELD_VALUE_LEN);
        if contains_sensitive_pattern(&normalized) {
            REDACTED.to_string()
        } else {
            normalized
        }
    };
    (clean_name, clean_value)
}

/// Builds a sanitized [`LogEntry`] when `level` is `WARN` or `ERROR`.
#[must_use]
pub fn sanitize_entry(
    level: Level,
    target: &str,
    message: &str,
    fields: &[(String, String)],
) -> Option<LogEntry> {
    let log_level = LogLevel::from_tracing(level)?;
    let clean_target = sanitize_line(target, MAX_TARGET_LEN);
    let clean_message = {
        let line = sanitize_line(message, MAX_MESSAGE_LEN);
        if contains_sensitive_pattern(&line) {
            REDACTED.to_string()
        } else {
            line
        }
    };
    let clean_fields = fields
        .iter()
        .take(MAX_FIELDS)
        .map(|(k, v)| sanitize_field(k, v))
        .collect();
    Some(LogEntry {
        level: log_level,
        target: clean_target,
        message: clean_message,
        fields: clean_fields,
    })
}

fn push_bounded(buffer: &mut VecDeque<LogEntry>, capacity: usize, entry: LogEntry) {
    if capacity == 0 {
        return;
    }
    while buffer.len() >= capacity {
        buffer.pop_front();
    }
    buffer.push_back(entry);
}

/// Fixed-capacity FIFO ring buffer that drops the oldest entry when full.
#[derive(Clone, Debug)]
pub struct RingBuffer {
    capacity: usize,
    entries: VecDeque<LogEntry>,
}

impl RingBuffer {
    /// Creates an empty ring buffer holding at most `capacity` entries.
    #[must_use]
    pub const fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: VecDeque::new(),
        }
    }

    /// Inserts an already-sanitized entry, evicting the oldest if at capacity.
    pub fn push(&mut self, entry: LogEntry) {
        push_bounded(&mut self.entries, self.capacity, entry);
    }

    /// Sanitizes and records an event if it is `WARN` or `ERROR`.
    /// Returns `true` when the event was stored.
    pub fn record_event(
        &mut self,
        level: Level,
        target: &str,
        message: &str,
        fields: &[(String, String)],
    ) -> bool {
        let Some(entry) = sanitize_entry(level, target, message, fields) else {
            return false;
        };
        if self.capacity == 0 {
            return false;
        }
        self.push(entry);
        true
    }

    /// Returns a snapshot of retained entries from oldest to newest.
    #[must_use]
    pub fn snapshot(&self) -> Vec<LogEntry> {
        self.entries.iter().cloned().collect()
    }

    /// Number of retained entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the buffer contains no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Removes all retained entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Records a `WARN` or `ERROR` event into the process-wide bounded buffer.
fn record_recent(level: Level, target: &str, message: &str, fields: &[(String, String)]) {
    let Some(entry) = sanitize_entry(level, target, message, fields) else {
        return;
    };
    if let Ok(mut guard) = RECENT.lock() {
        push_bounded(&mut guard, RING_CAPACITY, entry);
    }
}

/// Returns a snapshot of recent sanitized `WARN`/`ERROR` entries, oldest first.
#[must_use]
pub fn recent_entries() -> Vec<LogEntry> {
    RECENT
        .lock()
        .map_or_else(|_| Vec::new(), |guard| guard.iter().cloned().collect())
}

/// Formats the opt-in plain-text diagnostic summary shown to the player before
/// copying or downloading it.
#[must_use]
pub fn format_diagnostic_summary(
    app_version: &str,
    generator_version: u8,
    board: Option<&DiagnosticBoard>,
    include_seed: bool,
    entries: &[LogEntry],
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Zebra Puzzle diagnostic summary");
    let _ = writeln!(out, "App version: {}", sanitize_line(app_version, 40));
    let _ = writeln!(out, "Generator version: {generator_version}");
    match board {
        Some(b) => {
            let _ = writeln!(
                out,
                "Board: {}x{}, open={}, failure={}",
                b.categories,
                b.positions,
                b.open,
                sanitize_line(b.failure, 20)
            );
            if include_seed {
                let seed = sanitize_line(&b.seed_hex, 128);
                if !seed.is_empty() {
                    let _ = writeln!(out, "Seed: {seed}");
                }
            }
        }
        None => {
            let _ = writeln!(out, "Board: none active");
        }
    }
    let _ = writeln!(out, "Recent warnings/errors ({}):", entries.len());
    if entries.is_empty() {
        out.push_str("(none recorded in this session)");
    } else {
        for (idx, entry) in entries.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&entry.format_line());
        }
    }
    out
}

/// One event line: `target: message key=value key=value`.
#[must_use]
pub fn render(target: &str, message: &str, fields: &[(String, String)]) -> String {
    fields
        .iter()
        .fold(format!("{target}: {message}"), |line, (name, value)| {
            format!("{line} {name}={value}")
        })
}

/// An event's message and its other fields, as text.
#[derive(Default)]
struct Collected {
    message: String,
    fields: Vec<(String, String)>,
}

impl Collected {
    fn push(&mut self, field: &Field, value: String) {
        if field.name() == "message" {
            self.message = value;
        } else {
            self.fields.push((field.name().to_string(), value));
        }
    }
}

impl Visit for Collected {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.push(field, value.to_string());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.push(field, format!("{value:?}"));
    }
}

/// Sends each event to the console method that matches its level and keeps
/// sanitized warnings and errors in the in-memory diagnostic ring buffer.
struct Console;

impl Subscriber for Console {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        // The macros already drop what the build's maximum level excludes.
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        // Spans are ignored; any valid id will do.
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut collected = Collected::default();
        event.record(&mut collected);
        let meta = event.metadata();
        let line = JsValue::from_str(&render(
            meta.target(),
            &collected.message,
            &collected.fields,
        ));
        let level = *meta.level();
        record_recent(level, meta.target(), &collected.message, &collected.fields);
        if level == Level::ERROR {
            web_sys::console::error_1(&line);
        } else if level == Level::WARN {
            web_sys::console::warn_1(&line);
        } else if level == Level::INFO {
            web_sys::console::info_1(&line);
        } else {
            web_sys::console::debug_1(&line);
        }
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// Installs the console logger. Called once, at the start of `main`.
pub fn init() {
    if tracing::subscriber::set_global_default(Console).is_err() {
        // Already installed (a second call): the first one stays.
        tracing::debug!("a logger was already installed");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tracing::span::{Attributes, Id, Record};
    use tracing::{Event, Level, Metadata, Subscriber};

    use super::{
        format_diagnostic_summary, render, sanitize_entry, Collected, DiagnosticBoard, LogLevel,
        RingBuffer, MAX_FIELDS, MAX_FIELD_VALUE_LEN, REDACTED, RING_CAPACITY,
    };

    type CapturedEvent = (String, Vec<(String, String)>);

    struct Capture(Arc<Mutex<Vec<CapturedEvent>>>);

    impl Subscriber for Capture {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }

        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(1)
        }

        fn record(&self, _: &Id, _: &Record<'_>) {}

        fn record_follows_from(&self, _: &Id, _: &Id) {}

        fn event(&self, event: &Event<'_>) {
            let mut collected = Collected::default();
            event.record(&mut collected);
            if let Ok(mut guard) = self.0.lock() {
                guard.push((collected.message, collected.fields));
            }
        }

        fn enter(&self, _: &Id) {}

        fn exit(&self, _: &Id) {}
    }

    #[test]
    fn an_event_is_a_target_a_message_and_its_fields() {
        let fields = vec![
            ("key".to_string(), "zebra.marks".to_string()),
            ("error".to_string(), "QuotaExceeded".to_string()),
        ];
        assert_eq!(
            render("zebra_web::storage", "could not remember progress", &fields),
            "zebra_web::storage: could not remember progress key=zebra.marks error=QuotaExceeded"
        );
    }

    #[test]
    fn an_event_without_fields_is_just_the_message() {
        assert_eq!(render("zebra_web", "started", &[]), "zebra_web: started");
    }

    #[test]
    fn visitor_records_str_without_quotes_and_debug_with_debug_format() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let subscriber = Capture(Arc::clone(&events));
        tracing::subscriber::with_default(subscriber, || {
            let detail = Some("QuotaExceeded");
            tracing::warn!(
                key = "zebra.marks",
                reason = "malformed",
                error = ?detail,
                "stored marks are unreadable"
            );
        });
        let captured = events.lock().ok().and_then(|g| g.first().cloned());
        assert_eq!(
            captured,
            Some((
                "stored marks are unreadable".to_string(),
                vec![
                    ("key".to_string(), "zebra.marks".to_string()),
                    ("reason".to_string(), "malformed".to_string()),
                    ("error".to_string(), "Some(\"QuotaExceeded\")".to_string()),
                ],
            ))
        );
    }

    #[test]
    fn ring_buffer_evicts_oldest_entries_at_capacity() {
        let mut buf = RingBuffer::new(RING_CAPACITY);
        for i in 0..(RING_CAPACITY + 5) {
            let kept = buf.record_event(
                Level::WARN,
                "zebra_web::storage",
                &format!("event {i}"),
                &[],
            );
            assert!(kept);
        }
        assert_eq!(buf.len(), RING_CAPACITY);
        let snap = buf.snapshot();
        assert_eq!(snap.first().map(|e| e.message.as_str()), Some("event 5"));
        assert_eq!(
            snap.last().map(|e| e.message.as_str()),
            Some(&format!("event {}", RING_CAPACITY + 4)[..])
        );
        buf.clear();
        assert!(buf.is_empty());

        let mut zero = RingBuffer::new(0);
        assert!(!zero.record_event(Level::ERROR, "zebra_web", "ignored", &[]));
        assert!(zero.is_empty());
    }

    #[test]
    fn ring_buffer_keeps_only_warn_and_error_levels() {
        let mut buf = RingBuffer::new(10);
        for level in [Level::TRACE, Level::DEBUG, Level::INFO] {
            assert!(!buf.record_event(level, "zebra_web::sound", "noisy", &[]));
        }
        assert!(buf.is_empty());
        assert!(buf.record_event(Level::WARN, "zebra_web::storage", "warned", &[]));
        assert!(buf.record_event(Level::ERROR, "zebra_web::i18n", "failed", &[]));
        let snap = buf.snapshot();
        assert_eq!(snap.len(), 2);
        assert_eq!(snap.first().map(|e| e.level), Some(LogLevel::Warn));
        assert_eq!(snap.get(1).map(|e| e.level), Some(LogLevel::Error));
    }

    #[test]
    fn sanitizer_redacts_sensitive_fields_and_bounds_entries() {
        let mut fields = vec![
            ("key".to_string(), "zebra.setup".to_string()),
            ("seed".to_string(), "deadbeef".to_string()),
            ("puzzle_id".to_string(), "3x4/1/warning/v2/ab".to_string()),
            ("notes".to_string(), "player secret".to_string()),
            (
                "detail".to_string(),
                "0123456789abcdef0123456789abcdef".to_string(),
            ),
            (
                "other".to_string(),
                "https://example.test/?seed=1".to_string(),
            ),
            ("error".to_string(), "line1\nline2\tline3".to_string()),
        ];
        for i in 0..20 {
            fields.push((format!("f{i}"), "x".repeat(MAX_FIELD_VALUE_LEN + 20)));
        }
        let entry = sanitize_entry(Level::WARN, "zebra_web::storage", "stored\nsetup", &fields)
            .expect("warn is retained");
        assert_eq!(entry.message, "stored setup");
        assert_eq!(entry.fields.len(), MAX_FIELDS);
        assert_eq!(
            entry.fields.first(),
            Some(&("key".to_string(), "zebra.setup".to_string()))
        );
        for sensitive in ["seed", "puzzle_id", "notes", "detail", "other"] {
            let val = entry
                .fields
                .iter()
                .find(|(k, _)| k == sensitive)
                .map(|(_, v)| v.as_str());
            assert_eq!(val, Some(REDACTED), "{sensitive} should be redacted");
        }
        let err_val = entry
            .fields
            .iter()
            .find(|(k, _)| k == "error")
            .map(|(_, v)| v.as_str());
        assert_eq!(err_val, Some("line1 line2 line3"));
        let long_val = entry
            .fields
            .iter()
            .find(|(k, _)| k == "f0")
            .map(|(_, v)| v.as_str())
            .expect("f0 present");
        assert_eq!(long_val.chars().count(), MAX_FIELD_VALUE_LEN);
        assert!(long_val.ends_with("..."));
    }

    #[test]
    fn diagnostic_summary_omits_seed_by_default_and_formats_entries() {
        let board = DiagnosticBoard {
            categories: 3,
            positions: 4,
            open: 1,
            failure: "warning",
            seed_hex: "aa".repeat(32),
        };
        let without_seed = format_diagnostic_summary("0.1.0", 2, Some(&board), false, &[]);
        assert!(without_seed.contains("App version: 0.1.0"));
        assert!(without_seed.contains("Generator version: 2"));
        assert!(without_seed.contains("Board: 3x4, open=1, failure=warning"));
        assert!(!without_seed.contains("Seed:"));
        assert!(!without_seed.contains(&board.seed_hex));
        assert!(without_seed.contains("Recent warnings/errors (0):"));
        assert!(without_seed.contains("(none recorded in this session)"));

        let entry = sanitize_entry(
            Level::WARN,
            "zebra_web::storage",
            "stored setup is unreadable",
            &[
                ("key".to_string(), "zebra.setup".to_string()),
                ("reason".to_string(), "malformed".to_string()),
            ],
        )
        .expect("warn is retained");
        let with_seed =
            format_diagnostic_summary("0.1.0", 2, Some(&board), true, std::slice::from_ref(&entry));
        assert!(with_seed.contains(&format!("Seed: {}", board.seed_hex)));
        assert!(with_seed.contains("Recent warnings/errors (1):"));
        assert!(with_seed.contains(
            "[WARN] zebra_web::storage: stored setup is unreadable key=zebra.setup reason=malformed"
        ));

        let no_board = format_diagnostic_summary("0.1.0", 2, None, true, &[]);
        assert!(no_board.contains("Board: none active"));
        assert!(!no_board.contains("Seed:"));
    }
}
