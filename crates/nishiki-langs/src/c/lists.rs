//! The grammar's pattern lists: which patterns each context tries, in order,
//! and the bytes each pattern can start at.

mod entries;
mod starts;

use std::collections::HashMap;
use std::sync::OnceLock;

use entries::Entry;
use starts::place::COUNT as PLACES;
pub(super) use starts::{EOT, blank_run_live, place};

use super::state::Rule;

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
    pub(super) fn of(r: Rule) -> Option<&'static Table> {
        static TABLES: [OnceLock<Table>; Rule::ALL.len()] =
            [const { OnceLock::new() }; Rule::ALL.len()];
        TABLES
            .get(r.index())
            .map(|table| table.get_or_init(move || Table::build(r)))
    }

    /// Builds the table over sets of the context's patterns.
    /// A set has one bit per pattern, in the order the context tries them.
    /// A class is the set of patterns a byte can start, and a `place` is the
    /// set of patterns it allows.
    /// Only a set not seen before gets a list.
    fn build(r: Rule) -> Table {
        let mut flat = Vec::new();
        for list in r.entries() {
            flatten(list, &mut flat);
        }
        let words = flat.len().div_ceil(64).max(1);
        let set = |keep: &dyn Fn(Pattern) -> bool| {
            let mut bits = vec![0_u64; words];
            for (i, &p) in flat.iter().enumerate() {
                if keep(p) {
                    bits[i / 64] |= 1 << (i % 64);
                }
            }
            bits
        };
        let mut signatures: Vec<Vec<u64>> = Vec::new();
        let mut class_of = [0; EOT + 1];
        for (byte, class) in class_of.iter_mut().enumerate() {
            let signature = set(&|p| u8::try_from(byte).map_or(true, |b| starts::starts(p, b)));
            let index = signatures
                .iter()
                .position(|known| *known == signature)
                .unwrap_or_else(|| {
                    signatures.push(signature);
                    signatures.len() - 1
                });
            *class = u8::try_from(index).unwrap_or(u8::MAX);
        }
        let mut lists: Vec<Vec<Pattern>> = Vec::new();
        let mut seen: HashMap<Vec<u64>, u16> = HashMap::new();
        let mut ids = Vec::with_capacity(PLACES * signatures.len());
        let mut key = vec![0_u64; words];
        for flags in 0..PLACES {
            let allows = set(&|p| starts::allowed(flags, p));
            for signature in &signatures {
                for ((bits, starts), allows) in key.iter_mut().zip(signature).zip(&allows) {
                    *bits = starts & allows;
                }
                let id = if let Some(&id) = seen.get(key.as_slice()) {
                    id
                } else {
                    let list = flat
                        .iter()
                        .enumerate()
                        .filter(|&(i, _)| key[i / 64] & (1 << (i % 64)) != 0)
                        .map(|(_, &p)| p)
                        .collect();
                    lists.push(list);
                    let id = u16::try_from(lists.len() - 1).unwrap_or(0);
                    seen.insert(key.clone(), id);
                    id
                };
                ids.push(id);
            }
        }
        Table {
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
    use super::{Rule, Table};

    #[test]
    fn tables_fit_their_indices() {
        for &r in Rule::ALL {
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
