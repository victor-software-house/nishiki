---
"nishiki": patch
---

Fix 32-bit theme trie slot hashing (`home(hash, mask)`) so `wasm32-unknown-unknown` and other 32-bit targets resolve VS Code and bundled themes identically to 64-bit targets.
