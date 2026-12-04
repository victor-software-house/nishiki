---
nishiki: patch
---

Speed up rule-engine lexing with compile-time word bitmask sets, per-position word and space memos, and inline byte-table lookups.
Instruction counts drop by 6% to 15% on Objective-C, Ruby, GDScript, Go, Zig, PHP, and Python, and improve across C++, Java, Swift, Scala, Elixir, Perl, and Blade with unchanged output.
