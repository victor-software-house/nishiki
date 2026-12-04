---
nishiki: patch
---

Speed up the TypeScript, JavaScript, TSX, and JSX lexers with compile-time byte dispatch tables and inlined cursor helpers.
TypeScript and JavaScript lexing uses 25% fewer instructions, and embedded Svelte, Vue, and Astro lexing improves 10% to 15% with unchanged output.
