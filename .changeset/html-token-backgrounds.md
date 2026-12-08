---
"nishiki": patch
---

`HtmlRenderer` no longer paints a token's own theme background, as Shiki does not.
`HtmlOptions::token_backgrounds` turns them back on.
`Style::with_background_of` copies one style's background onto another.
