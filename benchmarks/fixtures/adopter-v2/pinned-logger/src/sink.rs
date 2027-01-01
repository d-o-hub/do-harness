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
