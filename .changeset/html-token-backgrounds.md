---
"nishiki": patch
---

`HtmlRenderer` paints no token background by default, as Shiki does.
`HtmlOptions::token_backgrounds` turns them on.
`Style::with_background_of` copies one style's background onto another.
