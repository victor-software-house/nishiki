---
nishiki: patch
---

Add streaming stability, long-line checkpoints, and style deltas to `Document`:

- Add `Stability` (`Fast`, `Balanced`, `ZeroFlicker`) so open lines defer
  lookahead-sensitive tails.
- Add mid-line checkpoints on long streamed JSON lines past 512 bytes.
- Add `Document::take_style_deltas` for incremental style updates.
