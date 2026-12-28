//! The regular expressions of `TextMate` grammars: `Oniguruma`'s syntax,
//! compiled to a program a backtracking machine runs.
//!
//! The syntax covers these parts:
//!
//! - classes with `&&` and POSIX brackets;
//! - lookahead and lookbehind;
//! - atomic groups;
//! - lazy and possessive quantifiers;
//! - back-references and named groups;
//! - subroutine calls (`\g<name>`);
//! - inline flags;
//! - the anchors `\A`, `\G`, `^` and `$`.
//!
//! The parser refuses these parts of Oniguruma's syntax:
//!
//! - callouts, such as `(*FAIL)` and `(*COUNT)`;
//! - the absent operator's forms that start `(?~|`;
//! - the absent operator inside a lookbehind or inside another's body.
//!
//! A grammar's pattern the parser refuses never matches.
//! The grammar still loads.
//!
//! Unicode properties are the character sets Oniguruma applies, measured into
//! [`unicode`].
//! Under `(?i)`, a character matches every character its simple case folds
//! join it to.
//! A fold of more than one character matches as a string, such as `ß` and
//! `ss` ([`folds`]).
//! Both are decided when the pattern compiles.

mod analysis;
pub(crate) mod ast;
mod folds;
pub(crate) mod parse;
mod program;
mod relax;
mod unicode;
mod vm;

#[cfg(test)]
mod tests;

use std::sync::Mutex;

use analysis::{Starts, anchors, first_bytes, literal_prefix, required_byte, uses_context};
use memchr::memmem::Finder;
use memchr::{memchr, memchr2, memchr3};
pub use parse::Error;
use parse::{Dialect, ParsedPattern, parse};
use program::{Program, compile};

/// The most instructions a pattern may compile to by default.
pub(crate) const MAX_INSTRUCTIONS: usize = 40_000;

/// Error message used when a pattern exceeds the instruction budget.
pub(crate) const PATTERN_TOO_LARGE: &str = "pattern too large";
use regex_syntax::hir::Hir;
use vm::Machine;
pub use vm::{Context, Scratch};

/// How a search finds the next position worth trying.
#[derive(Debug)]
enum Prefilter {
    /// Every position.
    None,
    /// A match starts with this byte.
    Byte(u8),
    /// A match starts with one of two bytes.
    Two(u8, u8),
    /// A match starts with one of three bytes.
    Three(u8, u8, u8),
    /// A match starts with a byte of the set.
    Set(Box<[bool; 256]>),
    /// A match starts with these bytes.
    /// It is boxed, because a finder is several times the size of the other
    /// variants on `x86_64`.
    Literal(Box<Finder<'static>>),
}

/// Which programs a line runs.
///
/// Under `(?i)`, a fold of more than one character adds alternatives, such as
/// `ss` for `ß` and `ß` for `ss`.
/// Each alternative that matches no ASCII-only text needs a character beyond
/// ASCII that such a fold involves.
/// A line without any of those characters therefore runs programs without
/// those alternatives.
/// They match the same on that line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Programs {
    /// The line contains none of those characters.
    #[default]
    Lean,
    /// The line contains one of them.
    Full,
}

impl Programs {
    /// The programs `line` runs, found without decoding.
    /// One pass checks that the line is ASCII, and a second pass runs only for
    /// a line that is not.
    /// It looks up each byte in a table of the first bytes of those
    /// characters' UTF-8 forms.
    /// It then checks the bytes after that first byte.
    ///
    /// The check runs in blocks of 64 bytes, one test per block.
    /// The lookup starts at the first block with a byte beyond ASCII.
    /// No character crosses into it from the ASCII blocks before it.
    #[inline]
    #[must_use]
    pub fn of(line: &[u8]) -> Self {
        let (blocks, tail) = line.as_chunks::<64>();
        let start = match blocks.iter().position(|block| !is_ascii(block)) {
            Some(block) => block * 64,
            None if is_ascii(tail) => return Self::Lean,
            None => blocks.len() * 64,
        };
        Self::beyond_ascii(line.get(start..).unwrap_or_default())
    }

    /// The programs `line` runs, when it contains a byte beyond ASCII.
    ///
    /// Only a lead byte, one with its top two bits set, can start such a
    /// character.
    /// [`next_lead`] passes over the other bytes eight at a time.
    ///
    /// A lead byte's second byte is checked against [`folds::WIDE_SECOND`]
    /// before the rest.
    /// Two-byte characters are decided there.
    /// A three-byte one whose second byte no such character has, such as `∈`,
    /// is passed over.
    ///
    /// Each turn of the loop takes the rest of the line after the byte it
    /// looks up.
    /// The rest therefore shrinks by at least a byte every turn.
    #[inline(never)]
    fn beyond_ascii(line: &[u8]) -> Self {
        let mut rest = line;
        while let Some((&lead, after)) = next_lead(rest)
            .and_then(|start| rest.get(start..))
            .and_then(<[u8]>::split_first)
        {
            rest = after;
            let Some(group) = folds::WIDE_LEAD
                .get(usize::from(lead))
                .copied()
                .and_then(|g| g.checked_sub(1))
                .map(usize::from)
            else {
                continue;
            };
            let (Some(&second), Some(&mask)) = (rest.first(), folds::WIDE_SECOND.get(group)) else {
                continue;
            };
            if second & 0xc0 != 0x80 || (mask >> (second & 0x3f)) & 1 == 0 {
                continue;
            }
            if lead < 0xe0 {
                return Self::Full;
            }
            let found = rest
                .get(..2)
                .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
                .map(u16::from_be_bytes)
                .zip(folds::WIDE_TAILS.get(group))
                .is_some_and(|(tail, tails)| tails.binary_search(&tail).is_ok());
            if found {
                return Self::Full;
            }
        }
        Self::Lean
    }
}

/// Whether `line` is all ASCII, eight bytes at a time and inline.
/// It has no early exit.
/// The loop then has no call to set up, and it folds into vector code.
#[inline]
fn is_ascii(line: &[u8]) -> bool {
    let (words, rest) = line.as_chunks::<8>();
    let high = words
        .iter()
        .fold(0, |high, &word| high | u64::from_ne_bytes(word));
    let rest = rest.iter().fold(0, |high, &byte| high | u64::from(byte));
    (high | rest) & 0x8080_8080_8080_8080 == 0
}

/// Where the first lead byte of `bytes` is.
/// A lead byte has its top two bits set and starts a character of two bytes
/// or more.
/// The search reads eight bytes at a time.
/// Shifting each byte's bit 6 into its bit 7 marks the bytes with both set.
fn next_lead(bytes: &[u8]) -> Option<usize> {
    let (words, rest) = bytes.as_chunks::<8>();
    for (index, &word) in words.iter().enumerate() {
        let word = u64::from_le_bytes(word);
        let leads = word & (word << 1) & 0x8080_8080_8080_8080;
        if leads != 0 {
            let within = usize::try_from(leads.trailing_zeros() / 8).unwrap_or(0);
            return Some(index * 8 + within);
        }
    }
    rest.iter()
        .position(|&byte| byte >= 0xc0)
        .map(|within| words.len() * 8 + within)
}

/// A pattern parsed once for a scanner's build.
///
/// A scanner reads the first bytes and the relaxed expression.
/// The parsed tree waits here until the pattern's program compiles.
/// Most patterns a scanner lists are never tried, so most never compile.
#[derive(Debug)]
pub struct Sketch {
    /// The bytes a match can start with.
    /// `None` when a match can be empty, so it can start anywhere.
    first: Option<Box<[bool; 256]>>,
    /// The pattern as a plain expression that matches at least what it does.
    /// `None` for a pattern that depends on the document or needs no text.
    relaxed: Option<Box<Hir>>,
    /// The parsed tree, until [`Regex::from_sketch`] takes it.
    tree: Mutex<Option<Box<ParsedPattern>>>,
}

impl Sketch {
    /// Parses `pattern` of a grammar once and sketches it.
    ///
    /// The sketch reads the full tree, whatever the kind of line.
    /// The lean rewrite only drops alternatives.
    /// So the full tree's first bytes and relaxed expression cover the lean
    /// tree's.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when `pattern` fails to parse.
    pub fn for_grammar(pattern: &str) -> Result<Self, Error> {
        Self::build(pattern, Dialect::Grammar)
    }

    /// Parses `pattern` as Oniguruma reads it, and sketches it.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when `pattern` fails to parse.
    #[cfg(test)]
    pub fn oniguruma(pattern: &str) -> Result<Self, Error> {
        Self::build(pattern, Dialect::Oniguruma)
    }

    fn build(pattern: &str, dialect: Dialect) -> Result<Self, Error> {
        let parsed = parse(pattern, dialect)?;
        let mut set = [false; 256];
        let nullable = first_bytes(&parsed.root, &mut set);
        let relaxed = (!uses_context(&parsed.root))
            .then(|| relax::relaxed(&parsed.root))
            .filter(|relaxed| relaxed.properties().minimum_len().is_none_or(|len| len > 0));
        Ok(Self {
            first: (!nullable).then(|| Box::new(set)),
            relaxed: relaxed.map(Box::new),
            tree: Mutex::new(Some(Box::new(parsed))),
        })
    }

    /// Whether a match can start with `byte`.
    pub fn can_start_with(&self, byte: u8) -> bool {
        self.first
            .as_ref()
            .is_none_or(|first| first.get(usize::from(byte)).copied().unwrap_or(false))
    }

    /// The relaxed expression, or `None` for a pattern no automaton can take.
    pub fn relaxed(&self) -> Option<&Hir> {
        self.relaxed.as_deref()
    }
}

/// A compiled regular expression.
#[derive(Debug)]
pub struct Regex {
    program: Program,
    prefilter: Prefilter,
    anchored: Option<Starts>,
    context_free: bool,
    /// A byte every match has at or after its start.
    required: Option<u8>,
}

impl Regex {
    /// Compiles `pattern` as Oniguruma reads it.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when `pattern` fails to parse or compile.
    #[cfg(test)]
    pub fn new(pattern: &str) -> Result<Self, Error> {
        Self::compile(
            parse(pattern, Dialect::Oniguruma)?,
            Programs::Full,
            Some(MAX_INSTRUCTIONS),
        )
    }

    /// Compiles `pattern` as Oniguruma reads it, for a [`Programs::Lean`]
    /// line.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when `pattern` fails to parse or compile.
    #[cfg(test)]
    pub fn lean(pattern: &str) -> Result<Self, Error> {
        Self::compile(
            parse(pattern, Dialect::Oniguruma)?,
            Programs::Lean,
            Some(MAX_INSTRUCTIONS),
        )
    }

    /// Compiles `pattern` of a grammar, where `\z` never matches, as one of
    /// `programs`.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when `pattern` fails to parse or compile.
    pub fn for_grammar(pattern: &str, programs: Programs) -> Result<Self, Error> {
        Self::compile(
            parse(pattern, Dialect::Grammar)?,
            programs,
            Some(MAX_INSTRUCTIONS),
        )
    }

    /// Compiles `pattern` of a grammar with a custom instruction ceiling.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when `pattern` fails to parse or exceeds
    /// `max_instructions`.
    pub(crate) fn for_grammar_with_limit(
        pattern: &str,
        programs: Programs,
        max_instructions: Option<usize>,
    ) -> Result<Self, Error> {
        Self::compile(
            parse(pattern, Dialect::Grammar)?,
            programs,
            max_instructions,
        )
    }

    /// Number of VM instructions in the compiled pattern.
    #[inline]
    #[must_use]
    pub(crate) fn instruction_count(&self) -> usize {
        self.program.insts.len()
    }

    /// Compiles the pattern of `sketch` as one of `programs`, from the tree
    /// the sketch kept.
    ///
    /// The tree is taken, so the sketch is left without it.
    /// The sketch's lock is poisoned if a thread panicked while containing it.
    /// A poisoned lock and an empty slot both mean `pattern` is parsed again.
    /// Neither one panics.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when `pattern` fails to parse or compile.
    pub fn from_sketch(sketch: &Sketch, pattern: &str, programs: Programs) -> Result<Self, Error> {
        let tree = sketch.tree.lock().ok().and_then(|mut tree| tree.take());
        let parsed = match tree {
            Some(tree) => *tree,
            None => parse(pattern, Dialect::Grammar)?,
        };
        Self::compile(parsed, programs, Some(MAX_INSTRUCTIONS))
    }

    fn compile(
        mut parsed: ParsedPattern,
        programs: Programs,
        max_instructions: Option<usize>,
    ) -> Result<Self, Error> {
        match programs {
            Programs::Lean => {
                if let Some(root) = ast::lean(&parsed.root) {
                    parsed.root = root;
                }
            }
            Programs::Full => {}
        }
        let program = compile(&parsed, max_instructions)?;
        let anchored = anchors(&parsed.root);
        let prefix = literal_prefix(&parsed.root);
        let mut set = [false; 256];
        let nullable = first_bytes(&parsed.root, &mut set);
        let members: Vec<u8> = (0..=255_u8)
            .zip(set)
            .filter_map(|(b, present)| present.then_some(b))
            .collect();
        let prefilter = if prefix.len() >= 2 {
            Prefilter::Literal(Box::new(Finder::new(&prefix).into_owned()))
        } else if nullable || members.len() == 256 {
            Prefilter::None
        } else {
            match members.as_slice() {
                [a] => Prefilter::Byte(*a),
                [a, b] => Prefilter::Two(*a, *b),
                [a, b, c] => Prefilter::Three(*a, *b, *c),
                _ => Prefilter::Set(Box::new(set)),
            }
        };
        Ok(Self {
            program,
            prefilter,
            anchored,
            context_free: !uses_context(&parsed.root),
            required: required_byte(&parsed.root),
        })
    }

    /// Whether a match depends only on the text and where the search starts.
    ///
    /// Then a match found from one position is the match found from any
    /// position up to its start.
    #[must_use]
    pub fn context_free(&self) -> bool {
        self.context_free
    }

    /// Matches `text` at exactly `at`, leaving the groups in `scratch`.
    /// It is only for a pattern that is [`context_free`](Regex::context_free).
    pub fn match_at(
        &self,
        scratch: &mut Scratch,
        text: &[u8],
        at: usize,
        context: Context,
        steps: &mut u64,
    ) -> bool {
        scratch.reset(&self.program);
        let mut machine = Machine {
            program: &self.program,
            text,
            context,
            steps,
            scratch,
        };
        try_at(&mut machine, at)
    }

    /// Whether `pattern` of a grammar compiles to another program for a
    /// [`Programs::Lean`] line than for a [`Programs::Full`] one.
    #[must_use]
    pub fn lean_differs(pattern: &str) -> bool {
        parse(pattern, Dialect::Grammar).is_ok_and(|parsed| ast::lean(&parsed.root).is_some())
    }

    /// How many capture groups the pattern has.
    #[must_use]
    pub fn groups(&self) -> usize {
        self.program.groups
    }

    /// Searches `text` for the leftmost match that starts at or after
    /// `from`, leaving the groups in `scratch`.
    /// `steps` is the budget the search spends.
    /// When it reaches zero, the search gives up.
    ///
    /// An anchored pattern is tried only at the start of the document when the
    /// text contains no newline before its last byte.
    /// `^` can also start a match after a newline inside the text.
    /// A line contains no such newline.
    pub fn find(
        &self,
        scratch: &mut Scratch,
        text: &[u8],
        from: usize,
        context: Context,
        steps: &mut u64,
    ) -> bool {
        scratch.clear_call_limit_hit();
        if let Some(byte) = self.required
            && text
                .get(from..)
                .is_none_or(|rest| memchr(byte, rest).is_none())
        {
            return false;
        }
        scratch.reset(&self.program);
        let mut machine = Machine {
            program: &self.program,
            text,
            context,
            steps,
            scratch,
        };
        let len = text.len();
        let one_line =
            memchr(b'\n', text.get(..len.saturating_sub(1)).unwrap_or_default()).is_none();
        if let Some(starts) = self.anchored
            && (!starts.caret || one_line)
        {
            let mut candidates = [None; 3];
            if starts.text || starts.caret {
                candidates[0] = Some(0);
            }
            if starts.search {
                candidates[2] = context.search;
            }
            let mut tried = [usize::MAX; 3];
            for (index, candidate) in candidates.iter().enumerate() {
                let Some(at) = *candidate else { continue };
                if at < from || at > len || tried.contains(&at) {
                    continue;
                }
                if let Some(slot) = tried.get_mut(index) {
                    *slot = at;
                }
                if try_at(&mut machine, at) {
                    return true;
                }
                if *machine.steps == 0 {
                    return false;
                }
            }
            return false;
        }
        let mut pos = from;
        while pos <= len {
            let Some(next) = self.next_start(text, pos) else {
                return false;
            };
            pos = next;
            if try_at(&mut machine, pos) {
                return true;
            }
            if *machine.steps == 0 {
                return false;
            }
            pos += 1;
            while text.get(pos).is_some_and(|&b| b & 0xc0 == 0x80) {
                pos += 1;
            }
        }
        false
    }

    /// The first position at or after `pos` where a match can start.
    fn next_start(&self, text: &[u8], pos: usize) -> Option<usize> {
        let rest = text.get(pos..)?;
        let skip = match &self.prefilter {
            Prefilter::None => return Some(pos),
            Prefilter::Byte(a) => memchr(*a, rest)?,
            Prefilter::Two(a, b) => memchr2(*a, *b, rest)?,
            Prefilter::Three(a, b, c) => memchr3(*a, *b, *c, rest)?,
            Prefilter::Set(set) => rest
                .iter()
                .position(|&b| set.get(usize::from(b)).copied().unwrap_or(false))?,
            Prefilter::Literal(finder) => finder.find(rest)?,
        };
        Some(pos + skip)
    }
}

/// Tries a match that starts at `at`, leaving the groups in the scratch.
///
/// The scratch is clear without a reset.
/// The search reset it before its first attempt.
/// A failed attempt undoes every change it made on the way out of
/// [`Machine::run`].
fn try_at(machine: &mut Machine<'_>, at: usize) -> bool {
    debug_assert!(machine.scratch.is_clear(), "a failed attempt left state");
    let Some(end) = machine.run(0, at, None) else {
        return false;
    };
    if let [start, finish, ..] = machine.scratch.slots.as_mut_slice() {
        *start = u32::try_from(at).unwrap_or(vm::UNSET);
        *finish = u32::try_from(end).unwrap_or(vm::UNSET);
    }
    true
}
