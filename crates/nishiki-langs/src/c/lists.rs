//! The grammar's pattern lists: which patterns each context tries, in order,
//! and the bytes each pattern can start at.

mod entries;
mod starts;

use std::array;
use std::sync::OnceLock;

use entries::Entry;
use nishiki_core::__internal::arena::IdMap;
use starts::place::COUNT as PLACES;
use starts::starts;
pub(super) use starts::{EOT, blank_run_live, place};

use super::state::Rule;

/// Number of `u64` words in a C rule's pattern bitmask.
const MASK_WORDS: usize = 6;

/// Maximum number of flattened patterns a C rule's bitmask covers.
#[cfg(test)]
const MASK_BITS: usize = MASK_WORDS * 64;

type Mask = [u64; MASK_WORDS];

/// A pattern of the grammar: a `match` rule or the begin of a begin/end rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Pattern {
    DocLine,
    DocBlockOne,
    DocBlockBegin,
    BannerBlock,
    BlockComment,
    BannerLine,
    LineLeading,
    LineSlash,
    LineComment,
    DoxygenBare,
    DoxygenItalic,
    DoxygenBold,
    DoxygenRaw,
    DoxygenWordA,
    DoxygenWordB,
    DoxygenParameter,
    DoxygenWordC,
    DoxygenWordD,
    Gtkdoc,
    InlineComment,
    InlineEnd,
    InlineStar,
    DoubleQuote,
    SingleQuote,
    EscChar,
    EscBackslash,
    EscInvalid,
    Placeholder,
    PlaceholderBad,
    LineContinuation,
    Number,
    NumberSeparator,
    Sizeof,
    Decrement,
    Increment,
    CompoundAssign,
    BitwiseAssign,
    Shift,
    Compare,
    Logical,
    BitOperator,
    Assign,
    Arith,
    Ternary,
    KeywordControl,
    Primitive,
    BuiltIn,
    EnumStructUnion,
    AsmBegin,
    Typedef,
    Modifier,
    MacK,
    MacG,
    MacS,
    ConstLang,
    SysTypes,
    Pthread,
    Stdint,
    MacConst,
    MacType,
    PosixReserved,
    Predefined,
    PredefinedProbably,
    Semi,
    Comma,
    BracketBegin,
    BracketEmpty,
    Vararg,
    BlockBegin,
    BlockInnerBegin,
    ParensBegin,
    ParensBlockBegin,
    RangeColon,
    FunctionDefinitionBegin,
    FunctionParametersBegin,
    FunctionParensBegin,
    Probably,
    CallBegin,
    CallParensBegin,
    CFunctionCall,
    MethodAccess,
    MemberAccess,
    PlainAccess,
    InitializationBegin,
    DefineBegin,
    DefineParameterName,
    DefineParameterComma,
    DefineParameterEllipsis,
    DiagnosticBegin,
    IncludeBegin,
    PragmaMark,
    LineDirectiveBegin,
    UndefBegin,
    PragmaDirectiveBegin,
    DefineBlockBegin,
    DefineBlockInnerBegin,
    DefineLeftParen,
    DefineRightParen,
    DefineFunctionBegin,
    DefineCallBegin,
    DefineParensBegin,
    DefineDoubleQuoteBegin,
    DefineSingleQuoteBegin,
    DiagnosticDoubleQuoteBegin,
    DiagnosticSingleQuoteBegin,
    DiagnosticTextBegin,
    IncludeDoubleQuoteBegin,
    IncludeAngleBegin,
    UndefName,
    PragmaName,
    ConditionalIfBegin,
    ConditionalIfBlockBegin,
    EnabledIfBegin,
    EnabledIfBlockBegin,
    DisabledIfBegin,
    DisabledIfBlockBegin,
    Stray,
    HeadContinuationBegin,
    HeadPlainBegin,
    ConditionalElifBegin,
    LiveElifBegin,
    LiveElifBlockBegin,
    LiveElseBegin,
    LiveElseBlockBegin,
    DisabledElifBegin,
    DisabledElifOtherBegin,
    DisabledElifOtherBlockBegin,
    ElseBranchBegin,
    ElseBranchBlockBegin,
    ElifBranchBegin,
    ElifBranchBlockBegin,
    EnabledBodyBegin,
    EnabledBodyBlockBegin,
    DisabledBodyBegin,
    DisabledBodyBlockBegin,
    DisabledElifBodyBegin,
    ElifTailBegin,
    ElifTailBlockBegin,
    ElifElseBegin,
    ElifElseBlockBegin,
    ElifElifBegin,
    NestBegin,
    ConditionalDefinedKeyword,
    ConditionalDefinedInvalid,
    ConditionalTernaryBegin,
    ConditionalNamed,
    ConditionalParensBegin,
    ConditionalConstant,
    SwitchBegin,
    SwitchHeadBegin,
    SwitchBodyBegin,
    SwitchTailBegin,
    SwitchParensBegin,
    CaseBegin,
    DefaultBegin,
    AsmLineEnd,
    AsmParensBegin,
    AsmStringBegin,
    AsmInnerBegin,
    AsmLabel,
    AsmColon,
    ParameterDirections,
    /// The end pattern of the innermost rule.
    /// `ends` matches it by rule.
    End,
    HexFloat,
    DecFloat,
    Binary,
    Octal,
    HexInt,
    DecInt,
    InvalidNumber,
}

/// One context's patterns by the position's `place` and first byte, in the
/// order the context tries them.
pub(super) struct Table {
    /// The class of each byte, and of the end of text.
    class_of: [u8; EOT + 1],
    /// How many classes the context has.
    classes: usize,
    /// For each `place` and class, the list that applies.
    ids: Vec<u16>,
    lists: Vec<Vec<Pattern>>,
}

impl Table {
    /// The table of context `r`, built the first time a line reaches `r`.
    /// A line pays only for the contexts it opens.
    ///
    /// Bytes that start the same patterns share a class, and each `place` has a
    /// column per class.
    /// A class index fits a `u8`, and a list index fits a `u16`.
    /// `tables_fit_their_indices` checks both, so the fallbacks never apply.
    /// It is `None` only for an `r` outside [`Rule::ALL`], and no such `r`
    /// exists.
    pub(super) fn of(r: Rule) -> Option<&'static Self> {
        static TABLES: [OnceLock<Table>; Rule::ALL.len()] =
            [const { OnceLock::new() }; Rule::ALL.len()];
        TABLES
            .get(r.index())
            .map(|table| table.get_or_init(move || Self::build(r)))
    }

    /// Builds the table over sets of the context's patterns.
    /// A set has one bit per pattern, in the order the context tries them.
    /// A class is the set of patterns a byte can start, and a `place` is the
    /// set of patterns it allows.
    /// Only a set not seen before gets a list.
    fn build(r: Rule) -> Self {
        let mut flat = Vec::new();
        for list in r.entries() {
            flatten(list, &mut flat);
        }
        let mut byte_sigs: [Mask; EOT + 1] = [[0; MASK_WORDS]; EOT + 1];
        for (i, &p) in flat.iter().enumerate() {
            let word = i / 64;
            let bit = 1_u64 << (i % 64);
            if let Some(slot) = byte_sigs[EOT].get_mut(word) {
                *slot |= bit;
            }
            for b in 0..=u8::MAX {
                if starts(p, b)
                    && let Some(slot) = byte_sigs
                        .get_mut(usize::from(b))
                        .and_then(|mask| mask.get_mut(word))
                {
                    *slot |= bit;
                }
            }
        }
        let mut signatures: Vec<Mask> = Vec::new();
        let mut sig_ids: IdMap<Mask, u8> = IdMap::default();
        let mut class_of = [0_u8; EOT + 1];
        for (&signature, class) in byte_sigs.iter().zip(class_of.iter_mut()) {
            *class = if let Some(&id) = sig_ids.get(&signature) {
                id
            } else {
                let id = u8::try_from(signatures.len()).unwrap_or(u8::MAX);
                signatures.push(signature);
                sig_ids.insert(signature, id);
                id
            };
        }
        let mut lists: Vec<Vec<Pattern>> = Vec::new();
        let mut seen: IdMap<Mask, u16> = IdMap::default();
        let mut ids = Vec::with_capacity(PLACES * signatures.len());
        for flags in 0..PLACES {
            let mut allows: Mask = [0; MASK_WORDS];
            for (i, &p) in flat.iter().enumerate() {
                if starts::allowed(flags, p)
                    && let Some(slot) = allows.get_mut(i / 64)
                {
                    *slot |= 1_u64 << (i % 64);
                }
            }
            for &signature in &signatures {
                let key = array::from_fn(|word| {
                    signature.get(word).copied().unwrap_or(0)
                        & allows.get(word).copied().unwrap_or(0)
                });
                let id = if let Some(&id) = seen.get(&key) {
                    id
                } else {
                    let count: usize = key
                        .iter()
                        .map(|&word| usize::try_from(word.count_ones()).unwrap_or(0))
                        .sum();
                    let mut list = Vec::with_capacity(count);
                    for (word_index, &(mut word)) in key.iter().enumerate() {
                        let offset = word_index * 64;
                        while word != 0 {
                            let bit = usize::try_from(word.trailing_zeros()).unwrap_or(0);
                            if let Some(&pattern) = flat.get(offset + bit) {
                                list.push(pattern);
                            }
                            word &= word - 1;
                        }
                    }
                    lists.push(list);
                    let id = u16::try_from(lists.len() - 1).unwrap_or(0);
                    seen.insert(key, id);
                    id
                };
                ids.push(id);
            }
        }
        Self {
            class_of,
            classes: signatures.len(),
            ids,
            lists,
        }
    }

    pub(super) fn candidates(&self, place: usize, index: usize) -> &[Pattern] {
        let class = self
            .class_of
            .get(index)
            .map_or(0, |&class| usize::from(class));
        self.ids
            .get(place * self.classes + class)
            .and_then(|&id| self.lists.get(usize::from(id)))
            .map_or(&[], Vec::as_slice)
    }
}

fn flatten(list: &[Entry], out: &mut Vec<Pattern>) {
    for item in list {
        match *item {
            Entry::Pattern(p) => out.push(p),
            Entry::Group(group) => flatten(group, out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MASK_BITS, Rule, Table, flatten};

    #[test]
    fn tables_fit_their_indices() {
        for &r in Rule::ALL {
            let mut flat = Vec::new();
            for list in r.entries() {
                flatten(list, &mut flat);
            }
            assert!(
                flat.len() <= MASK_BITS,
                "{r:?}: {} patterns exceed bitmask width",
                flat.len()
            );
            let table = Table::of(r).unwrap_or_else(|| panic!("no table for {r:?}"));
            assert!(table.classes <= 1 << 8, "{r:?}: {} classes", table.classes);
            assert!(
                table.lists.len() <= 1 << 16,
                "{r:?}: {} lists",
                table.lists.len()
            );
        }
    }
}
