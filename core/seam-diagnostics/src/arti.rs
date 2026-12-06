// SPDX-License-Identifier: AGPL-3.0-only
//! Arti's own log, into the recorder. Arti logs through `tracing`; this layer keeps its crates at
//! info and up (debug lines, even the onion services', were half of every export and crowded out
//! the app's own story), and drops everything else. Each line goes through the recorder's filter
//! like any other event. Arti's safe logging must stay on as well: the app's Tor layer locks it on
//! before Arti starts (`seam-tor`).

use std::fmt::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

use crate::Recorder;

pub struct ArtiLayer {
    recorder: &'static Recorder,
    /// The last line recorded, and when: Arti repeats some warnings every second or two while Tor
    /// struggles.
    last: Mutex<Option<(String, Instant)>>,
    /// How long the same line again is left out: once a minute says it's still happening, and a
    /// failure that comes back later is recorded again.
    quiet: Duration,
}

impl ArtiLayer {
    pub fn new(recorder: &'static Recorder) -> Self {
        Self::with_quiet(recorder, Duration::from_secs(60))
    }

    /// [`Self::new`] leaving out a repeated line for `quiet` (tests).
    pub fn with_quiet(recorder: &'static Recorder, quiet: Duration) -> Self {
        Self {
            recorder,
            last: Mutex::default(),
            quiet,
        }
    }
}

fn wanted(target: &str, level: Level) -> bool {
    let krate = target.split("::").next().unwrap_or(target);
    (krate.starts_with("tor_") || krate.starts_with("arti")) && level <= Level::INFO
}

impl<S: Subscriber> Layer<S> for ArtiLayer {
    fn enabled(&self, metadata: &tracing::Metadata<'_>, _: Context<'_, S>) -> bool {
        wanted(metadata.target(), *metadata.level())
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let meta = event.metadata();
        if !wanted(meta.target(), *meta.level()) {
            return;
        }
        let mut fields = Fields::default();
        event.record(&mut fields);
        let line = format!(
            "{} {}: {}{}",
            meta.level(),
            meta.target(),
            fields.message,
            fields.rest
        );
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if matches!(&*last, Some((l, at)) if *l == line && now.duration_since(*at) < self.quiet) {
            return; // the same line again, so soon, says nothing new
        }
        self.recorder.record("arti", &line);
        *last = Some((line, now));
    }
}

/// The message, then every other field as ` name=value`.
#[derive(Default)]
struct Fields {
    message: String,
    rest: String,
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.rest, " {}={value:?}", field.name());
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            let _ = write!(self.rest, " {}={value}", field.name());
        }
    }
}
