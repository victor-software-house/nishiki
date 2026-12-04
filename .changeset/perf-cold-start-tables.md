---
nishiki: patch
---

Speed up deep scope styling by resolving cached-parent theme misses in one step without heap allocation.
Build Shell and C dispatch tables with fixed bitmasks instead of per-byte heap vectors to cut cold-start overhead.
