//! Logging to the browser console.
//!
//! The core and the data crate return errors as values and never log; this
//! crate is the edge, where an error gets its meaning, so it records an outcome
//! once, at the place that handles it. Nothing leaves the page: the console is
//! the only destination (ADR 0005).
//!
//! A log event names the kind of failure and the storage key or setting
//! involved, never what the player typed, chose or saved.
//!
//! Only events are recorded; spans are ignored, as the page has no work worth a
//! span. Release builds keep warnings and errors (`release_max_level_warn`).

use std::fmt::Debug;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};
use web_sys::wasm_bindgen::JsValue;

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

/// Sends each event to the console method that matches its level.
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
    use tracing::{Event, Metadata, Subscriber};

    use super::{render, Collected};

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
}
