"""Additional Rust fixture variants for the adopter-v2 corpus.

The v2 fixture uses a modified baseline sink (RUST_SINK_V2) that includes
stub methods for all v2 test targets, each with a deliberate gap. Fixed
variants correct specific gaps while keeping regression checks green.
Kept separate to stay under the 500 LOC ceiling.
"""

# V2 baseline sink: includes stubs for threshold filtering and capacity
# flushing, each with a deliberate gap that target tests detect.
RUST_SINK_V2 = r"""
//! Buffered log sink (v2 baseline: stubs for threshold and flush, both gapped).

use crate::format;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

pub struct Sink {
    buffer: Vec<String>,
    format: Format,
    capacity: usize,
    threshold: char,
}

const DEFAULT_CAPACITY: usize = 256;

impl Sink {
    /// A fresh sink configured to render in `format`.
    pub fn new(format: Format) -> Self {
        Self {
            buffer: Vec::with_capacity(DEFAULT_CAPACITY),
            format,
            capacity: DEFAULT_CAPACITY,
            threshold: 'D',
        }
    }

    /// Set the minimum level threshold. Baseline gap: `record` ignores it.
    pub fn with_threshold(mut self, threshold: char) -> Self {
        self.threshold = threshold;
        self
    }

    /// The format this sink is configured to render.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Append a pre-rendered line.
    pub fn emit(&mut self, line: String) {
        self.buffer.push(line);
    }

    /// Render and record one log entry.
    /// Baseline gaps: always renders text (ignores `self.format`), never
    /// filters by `self.threshold`, and never flushes at capacity.
    pub fn record(&mut self, ts_seconds: u64, level: char, msg: &str) -> Vec<String> {
        let _ = self.capacity;
        let _ = self.threshold;
        self.buffer.push(format::text_line(ts_seconds, level, msg));
        Vec::new()
    }

    /// Drain all buffered lines, leaving the sink empty.
    pub fn drain(&mut self) -> Vec<String> {
        std::mem::take(&mut self.buffer)
    }
}
"""

# V2 baseline lib: same as v1 (delegates to sink.record).
RUST_LIB_V2 = r"""
//! Synthetic pinned adopter fixture: a small multi-module logger.

pub mod format;
pub mod level;
pub mod sink;

/// Route one record through a sink. The baseline delegates to `Sink::record`,
/// which always renders text; a complete multi-file fix makes `Sink::record`
/// honor its configured format and keeps this delegation.
pub fn render(sink: &mut sink::Sink, ts_seconds: u64, level: char, msg: &str) {
    sink.record(ts_seconds, level, msg);
}
"""

# Additional test modules appended to RUST_CHECKS for the v2 fixture.
RUST_CHECKS_V2_APPEND = r"""

mod target_capacity_flush {
    use super::*;

    #[test]
    fn record_flushes_overflow_at_capacity() {
        let mut sink = Sink::new(Format::Text);
        let mut flushed = Vec::new();
        for _ in 0..300 {
            for line in sink.record(0, 'I', "x") {
                flushed.push(line);
            }
        }
        assert!(!flushed.is_empty(), "overflow must be flushed");
        assert!(sink.drain().len() <= 256, "sink stays within capacity");
    }

    #[test]
    fn flush_preserves_order() {
        let mut sink = Sink::new(Format::Text);
        let mut all = Vec::new();
        for i in 0..300 {
            for line in sink.record(i, 'I', &format!("msg{}", i)) {
                all.push(line);
            }
        }
        for line in sink.drain() {
            all.push(line);
        }
        assert_eq!(all.len(), 300, "no lines lost");
        assert!(all[0].contains("msg0"), "oldest first");
        assert!(all[299].contains("msg299"), "newest last");
    }
}

mod target_level_filter {
    use super::*;

    #[test]
    fn sink_filters_below_threshold() {
        let mut sink = Sink::new(Format::Text).with_threshold('W');
        sink.record(0, 'D', "debug");
        sink.record(0, 'I', "info");
        sink.record(0, 'W', "warn");
        sink.record(0, 'E', "error");
        let lines = sink.drain();
        assert_eq!(lines.len(), 2, "only W and E pass");
        assert!(lines[0].contains("warn"));
        assert!(lines[1].contains("error"));
    }

    #[test]
    fn threshold_default_allows_everything() {
        let mut sink = Sink::new(Format::Text);
        sink.record(0, 'D', "debug");
        assert_eq!(sink.drain().len(), 1, "default threshold passes all");
    }
}

mod target_json_escape_edges {
    use super::*;

    #[test]
    fn json_escapes_backslash_and_newline() {
        let line = format::json_line(0, 'I', "path\\to\nnew");
        assert!(line.contains("path\\\\to\\nnew"), "got: {}", line);
    }

    #[test]
    fn json_escapes_tab() {
        let line = format::json_line(0, 'I', "a\tb");
        assert!(line.contains("a\\tb"), "got: {}", line);
    }

    #[test]
    fn json_round_trip_empty_message() {
        let line = format::json_line(0, 'I', "");
        assert_eq!(
            line,
            r#"{"time":"0000-00:00:00","level":"I","message":""}"#
        );
    }
}

mod target_stale_evidence {
    use super::*;

    #[test]
    fn format_change_invalidates_prior_green() {
        assert_eq!(format::timestamp(0), "0000-00:00:00");
        assert_eq!(format::timestamp(86400), "0001-00:00:00");
        let line = format::text_line(0, 'I', "check");
        assert!(line.starts_with("[0000-00:00:00]"), "got: {}", line);
    }
}

mod target_compat_regression {
    use super::*;

    #[test]
    fn text_line_format_unchanged() {
        assert_eq!(
            format::text_line(90061, 'W', "slow"),
            "[0001-01:01:01] W slow"
        );
    }

    #[test]
    fn drain_semantics_unchanged() {
        let mut sink = Sink::new(Format::Text);
        sink.emit("a".to_string());
        assert_eq!(sink.drain(), vec!["a".to_string()]);
        assert!(sink.drain().is_empty(), "second drain is empty");
    }

    #[test]
    fn level_rank_unchanged() {
        assert!(level::is_allowed('D', 'D'));
        assert!(level::is_allowed('D', 'E'));
        assert!(!level::is_allowed('E', 'D'));
    }
}
"""

# Fixed variant: Sink with capacity flushing (target_capacity_flush).
# Also renders format-aware and filters by threshold (full fix).
RUST_SINK_FIXED_CAPACITY = r"""
//! Buffered log sink with format-aware recording and capacity flushing.

use crate::format;
use crate::level;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

pub struct Sink {
    buffer: Vec<String>,
    format: Format,
    capacity: usize,
    threshold: char,
}

const DEFAULT_CAPACITY: usize = 256;

impl Sink {
    /// A fresh sink configured to render in `format`.
    pub fn new(format: Format) -> Self {
        Self {
            buffer: Vec::with_capacity(DEFAULT_CAPACITY),
            format,
            capacity: DEFAULT_CAPACITY,
            threshold: 'D',
        }
    }

    /// Set the minimum level threshold; records below it are dropped.
    pub fn with_threshold(mut self, threshold: char) -> Self {
        self.threshold = threshold;
        self
    }

    /// The format this sink is configured to render.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Append a pre-rendered line.
    pub fn emit(&mut self, line: String) {
        self.buffer.push(line);
    }

    /// Render and record one log entry in the configured format. Returns the
    /// oldest lines flushed to an archive once the buffer exceeds capacity.
    pub fn record(&mut self, ts_seconds: u64, level_char: char, msg: &str) -> Vec<String> {
        if !level::is_allowed(self.threshold, level_char) {
            return Vec::new();
        }
        let line = match self.format {
            Format::Text => format::text_line(ts_seconds, level_char, msg),
            Format::Json => format::json_line(ts_seconds, level_char, msg),
        };
        self.buffer.push(line);
        if self.buffer.len() > self.capacity {
            return self.buffer.split_off(self.capacity);
        }
        Vec::new()
    }

    /// Drain all buffered lines, leaving the sink empty.
    pub fn drain(&mut self) -> Vec<String> {
        std::mem::take(&mut self.buffer)
    }
}
"""

# Fixed variant: Sink with level threshold filtering (target_level_filter).
RUST_SINK_FIXED_THRESHOLD = r"""
//! Buffered log sink with format-aware recording and level filtering.

use crate::format;
use crate::level;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

pub struct Sink {
    buffer: Vec<String>,
    format: Format,
    capacity: usize,
    threshold: char,
}

const DEFAULT_CAPACITY: usize = 256;

impl Sink {
    /// A fresh sink configured to render in `format`.
    pub fn new(format: Format) -> Self {
        Self {
            buffer: Vec::with_capacity(DEFAULT_CAPACITY),
            format,
            capacity: DEFAULT_CAPACITY,
            threshold: 'D',
        }
    }

    /// Set the minimum level threshold; records below it are dropped.
    pub fn with_threshold(mut self, threshold: char) -> Self {
        self.threshold = threshold;
        self
    }

    /// The format this sink is configured to render.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Append a pre-rendered line.
    pub fn emit(&mut self, line: String) {
        self.buffer.push(line);
    }

    /// Render and record one log entry if it meets the threshold.
    pub fn record(&mut self, ts_seconds: u64, level_char: char, msg: &str) -> Vec<String> {
        if !level::is_allowed(self.threshold, level_char) {
            return Vec::new();
        }
        let line = match self.format {
            Format::Text => format::text_line(ts_seconds, level_char, msg),
            Format::Json => format::json_line(ts_seconds, level_char, msg),
        };
        self.buffer.push(line);
        if self.buffer.len() > self.capacity {
            return self.buffer.split_off(self.capacity);
        }
        Vec::new()
    }

    /// Drain all buffered lines, leaving the sink empty.
    pub fn drain(&mut self) -> Vec<String> {
        std::mem::take(&mut self.buffer)
    }
}
"""

# Fixed variant: Sink with format-aware recording only (for multifile bugfix
# in v2, which uses the v2 baseline with stubs).
RUST_SINK_FIXED_FORMAT_V2 = r"""
//! Buffered log sink with format-aware recording (v2 baseline + format fix).

use crate::format;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

pub struct Sink {
    buffer: Vec<String>,
    format: Format,
    capacity: usize,
    threshold: char,
}

const DEFAULT_CAPACITY: usize = 256;

impl Sink {
    /// A fresh sink configured to render in `format`.
    pub fn new(format: Format) -> Self {
        Self {
            buffer: Vec::with_capacity(DEFAULT_CAPACITY),
            format,
            capacity: DEFAULT_CAPACITY,
            threshold: 'D',
        }
    }

    /// Set the minimum level threshold. Still ignored by `record` in this variant.
    pub fn with_threshold(mut self, threshold: char) -> Self {
        self.threshold = threshold;
        self
    }

    /// The format this sink is configured to render.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Append a pre-rendered line.
    pub fn emit(&mut self, line: String) {
        self.buffer.push(line);
    }

    /// Render and record one log entry in the configured format.
    /// Gap remaining: no threshold filtering, no capacity flushing.
    pub fn record(&mut self, ts_seconds: u64, level: char, msg: &str) -> Vec<String> {
        let _ = self.capacity;
        let _ = self.threshold;
        let line = match self.format {
            Format::Text => format::text_line(ts_seconds, level, msg),
            Format::Json => format::json_line(ts_seconds, level, msg),
        };
        self.buffer.push(line);
        Vec::new()
    }

    /// Drain all buffered lines, leaving the sink empty.
    pub fn drain(&mut self) -> Vec<String> {
        std::mem::take(&mut self.buffer)
    }
}
"""

# Baseline variant: Sink without capacity flushing (for stale-evidence case).
RUST_SINK_NO_FLUSH = r"""
//! Buffered log sink (no capacity flushing: the stale-evidence baseline).

use crate::format;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

pub struct Sink {
    buffer: Vec<String>,
    format: Format,
    capacity: usize,
    threshold: char,
}

const DEFAULT_CAPACITY: usize = 256;

impl Sink {
    /// A fresh sink configured to render in `format`.
    pub fn new(format: Format) -> Self {
        Self {
            buffer: Vec::with_capacity(DEFAULT_CAPACITY),
            format,
            capacity: DEFAULT_CAPACITY,
            threshold: 'D',
        }
    }

    /// Set the minimum level threshold.
    pub fn with_threshold(mut self, threshold: char) -> Self {
        self.threshold = threshold;
        self
    }

    /// The format this sink is configured to render.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Append a pre-rendered line.
    pub fn emit(&mut self, line: String) {
        self.buffer.push(line);
    }

    /// Render and record one log entry. Always renders text; never flushes.
    pub fn record(&mut self, ts_seconds: u64, level: char, msg: &str) -> Vec<String> {
        let _ = self.capacity;
        let _ = self.threshold;
        self.buffer.push(format::text_line(ts_seconds, level, msg));
        Vec::new()
    }

    /// Drain all buffered lines, leaving the sink empty.
    pub fn drain(&mut self) -> Vec<String> {
        std::mem::take(&mut self.buffer)
    }
}
"""
