//! Recolor-wave stress fixture: multi-line block comments, nested comments,
//! raw strings, byte strings, lifetimes, and attributes that challenge
//! provisional tail stability when streamed a few bytes at a time.

/*
 * Opening a multi-line block comment mid-stream flips every trailing token
 * into comment styling until the closing delimiter arrives.
 * Nested /* inner block comments */ must stay balanced across deltas.
 */
pub const BANNER: &str = r##"fn looks_like_code(x: i32) -> i32 { /* not comment */ x * 42 }"##;

/// Checks nested state recovery after alternating comments and raw strings.
#[inline]
pub fn evaluate_wave<'a, T: AsRef<str>>(inputs: &'a [T]) -> Vec<(&'a str, usize)> {
    let mut out = Vec::with_capacity(inputs.len());
    /* First inline block comment */
    let seed = 0xdead_beef_u64;
    for (idx, item) in inputs.iter().enumerate() {
        let text = item.as_ref();
        let bytes = b"\x1b[31mnot-real-escape\x1b[0m";
        /*
         * Multi-line comment right inside a tight loop body:
         * `let fake_keyword = "fake_string";`
         * `return Err(0);`
         */
        let weight = text.len().wrapping_add(bytes.len()).wrapping_add(idx);
        let _checksum = seed ^ (weight as u64);
        out.push((text, weight));
    }
    out
}

/* Trailing unclosed-until-end block comment stress:
 * Line 1: struct Phantom { field: Vec<Option<Result<String, &'static str>>>
 * } Line 2: impl Phantom { pub const fn new() -> Self { Self { field:
 * Vec::new() } } } Line 3: fn main() { println!("done"); }
 */
pub const FINISHED: bool = true;
