# High-Throughput Streaming Highlighting Architecture

This trace exercises incremental lexing, `DEC 2026` synchronized framing, and SGR delta minimization across embedded language fences.

## 1. Incremental Lexer Pipeline

```rust
use std::collections::BTreeMap;

/// Tracks per-line state transitions across streaming deltas.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameMetrics {
    pub chunks: usize,
    pub dirty_lines: usize,
    pub flicker_cells: usize,
    pub buckets: BTreeMap<&'static str, u64>,
}

impl FrameMetrics {
    /// Records one completed delta and updates latency histograms.
    pub fn record(&mut self, dirty: usize, flicker: usize, micros: u64) {
        self.chunks += 1;
        self.dirty_lines += dirty;
        self.flicker_cells += flicker;
        let bucket = match micros {
            0..=9 => "sub-10us",
            10..=49 => "10-49us",
            50..=199 => "50-199us",
            _ => "200us+",
        };
        *self.buckets.entry(bucket).or_insert(0) += 1;
    }
}
```

## 2. Live Web Ghostty Client

```tsx
export interface StreamFrame {
  readonly seq: number;
  readonly elapsedMs: number;
  readonly mibPerSec: number;
  readonly p99Micros: number;
  readonly flickerCells: number;
  readonly ansi: string;
}

export function TelemetryStrip({ frame }: { frame: StreamFrame }) {
  const rate = `${frame.mibPerSec.toFixed(1)} MiB/s`;
  const latency = `${frame.p99Micros.toFixed(1)} us p99`;
  return (
    <div className="hud" data-seq={frame.seq}>
      <strong>{rate}</strong>
      <span>{latency}</span>
      <em>{`flicker: ${frame.flickerCells}`}</em>
    </div>
  );
}
```

## 3. Analytical Telemetry Query

```sql
-- Roll up p50, p99, and flicker totals per stability mode
WITH framed AS (
    SELECT
        run_id,
        stability_mode,
        delta_us,
        flicker_cells,
        percent_rank() OVER (PARTITION BY stability_mode ORDER BY delta_us) AS pct
    FROM stream_deltas
    WHERE bytes_pushed > 0
)
SELECT
    stability_mode,
    count(*) AS deltas,
    round(avg(delta_us), 2) AS mean_us,
    max(CASE WHEN pct <= 0.99 THEN delta_us END) AS p99_us,
    sum(flicker_cells) AS total_flickers
FROM framed
GROUP BY stability_mode
ORDER BY p99_us ASC;
```

## 4. Python Replay Verification

```python
from dataclasses import dataclass
from statistics import median


@dataclass(frozen=True)
class ReplaySummary:
    language: str
    chunks: int
    mib_per_s: float
    p99_us: float


def summarize(samples_us: list[float], total_bytes: int, elapsed_s: float) -> ReplaySummary:
    ordered = sorted(samples_us)
    p99_idx = min(len(ordered) - 1, int(len(ordered) * 0.99))
    mib_s = (total_bytes / (1024 * 1024)) / max(elapsed_s, 1e-9)
    return ReplaySummary(
        language="markdown",
        chunks=len(ordered),
        mib_per_s=round(mib_s, 2),
        p99_us=round(ordered[p99_idx] if ordered else median([0.0]), 2),
    )
```

## 5. Deployment Script

```bash
#!/usr/bin/env bash
set -euo pipefail

port="${SIM_PORT:-47834}"
theme="${SIM_THEME:-github-dark}"
rate="${SIM_RATE:-5000}"

printf 'Serving Ghostty simulator on http://127.0.0.1:%s (theme=%s, rate=%s tok/s)\n' \
  "$port" "$theme" "$rate"
```

## 6. Diff Verification

```diff
--- a/crates/nishiki-core/src/document.rs
+++ b/crates/nishiki-core/src/document.rs
@@ -455,4 +455,6 @@ impl<S: Syntax> Document<S> {
     pub fn set_stability(&mut self, stability: Stability) {
+        // Defer unstable tail tokens until delimiters close.
         self.body.stability = stability;
     }
 }
```
