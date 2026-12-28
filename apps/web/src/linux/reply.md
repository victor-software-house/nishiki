# Incremental Streaming in `nishiki`

`Document` lexes each completed line once and defers lookahead-sensitive
tokens under `Stability::ZeroFlicker` so live terminal and web UIs never
flash wrong colours mid-token.

```rust
use nishiki::{Document, Language, Stability, Until, themes};

let mut doc = Document::new(Language::Rust, themes::GITHUB_DARK.clone());
doc.set_stability(Stability::ZeroFlicker);
for chunk in ["pub fn ", "render<T: Display>", "(x: &T) -> String {\n"] {
    doc.push_str(chunk);
    doc.lex(Until::End);
}
```

## Browser Highlight API (`0` DOM `<span>`s)

```typescript
import { Effect, Schema } from "effect";

export const StyleDelta = Schema.Struct({
  stackId: Schema.Number,
  foreground: Schema.String,
  selector: Schema.NullOr(Schema.String),
});
```

```sql
SELECT engine, round(median_mib_s, 1) AS mib_s, worst_fidelity_pct
FROM corpus_benchmarks
WHERE exact_files >= 85
ORDER BY mib_s DESC;
```
