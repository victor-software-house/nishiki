---
nishiki: patch!
---

Replace the six public `bool` options and builder setters on `AnsiOptions` and `HtmlOptions` with named `#[non_exhaustive]` enums (`SyncFrame`, `ProvisionalStyle`, `LineEndReset`, `LineWrapper`, `LineNumbers`, and `TokenBackgrounds`).
