//! Deep Rust module fixture for high-throughput streaming simulation.

use std::fmt::{self, Display};

/// Severity levels reported by a streaming highlighter pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Notice,
    Warn,
    Error,
}

impl Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Trace => "TRACE",
            Self::Notice => "NOTICE",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        };
        f.write_str(label)
    }
}

/// Bounded ring buffer storing recent frame timings in microseconds.
#[derive(Clone, Debug)]
pub struct LatencyRing<const N: usize> {
    slots: [u64; N],
    len: usize,
    cursor: usize,
}

impl<const N: usize> Default for LatencyRing<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> LatencyRing<N> {
    /// Creates an empty ring buffer with fixed capacity `N`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [0; N],
            len: 0,
            cursor: 0,
        }
    }

    /// Pushes one sample, overwriting the oldest value once full.
    pub fn push(&mut self, sample_us: u64) {
        if N == 0 {
            return;
        }
        self.slots[self.cursor] = sample_us;
        self.cursor = (self.cursor + 1) % N;
        if self.len < N {
            self.len += 1;
        }
    }

    /// Computes an ordered percentile from the retained samples.
    #[must_use]
    pub fn percentile(&self, permille: usize) -> u64 {
        if self.len == 0 {
            return 0;
        }
        let mut copy = self.slots[..self.len].to_vec();
        copy.sort_unstable();
        let rank = (copy.len().saturating_sub(1) * permille.min(1000)) / 1000;
        copy[rank]
    }
}

/// Formats one telemetry line for the summary.
#[must_use]
pub fn format_summary(level: Level, chunks: usize, mib_s: f64, p99_us: u64) -> String {
    format!("[{level}] chunks={chunks} throughput={mib_s:.1}MiB/s p99={p99_us}us")
}
