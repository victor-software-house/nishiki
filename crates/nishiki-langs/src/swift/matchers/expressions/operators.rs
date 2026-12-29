//! Matchers for Swift operators, effect specifiers, and conditional heads.

use crate::{
    classes::is_space,
    rules::Chars,
    swift::{
        engine::Lexer,
        matchers::names::{Dots, is_op_continue, is_op_head},
    },
};

/// Which operator the six operator patterns match, by the spacing around it.
#[derive(Clone, Copy, Debug)]
enum Spacing {
    /// After an opening character or a space, and before something else.
    Prefix,
    /// After something else, and before a closing character or a space.
    Postfix,
    /// Either.
    Any,
}

impl Lexer<'_> {
    /// The text before `p` that lets a prefix operator start there:
    /// `(?<=^|[(,:;\[{\s])`.
    fn before_open(&self, p: usize) -> bool {
        p == 0
            || self
                .char_before(p)
                .is_some_and(|c| matches!(c, '(' | ',' | ':' | ';' | '[' | '{') || is_space(c))
    }

    /// What lets a postfix operator end: `[]),:;}\s]|\z`, with the line feed
    /// counted as a space.
    /// `\z` contains at the end of a text that no line feed follows, as in a
    /// capture lexed again.
    fn before_close(&self, p: usize) -> bool {
        p >= self.lim()
            || matches!(self.at(p), b']' | b')' | b',' | b':' | b';' | b'}')
            || self.space_at(p) > 0
    }

    /// The possessive run `(?:(?!//|/\*|\*/)[operator character])++` from `i`.
    /// It never gives a character back.
    /// One pass is therefore the answer.
    fn operator_run(&self, i: usize, dots: Dots) -> Option<usize> {
        let mut end = i;
        while let Some((c, next)) = self.char_at(end)
            && !(self.starts(end, b"//") || self.starts(end, b"/*") || self.starts(end, b"*/"))
            && (is_op_head(c) || is_op_continue(c) || (dots == Dots::Taken && c == '.'))
        {
            end = next;
        }
        self.spend(end - i);
        (end > i).then_some(end)
    }

    /// `\G(lookbehind)(\.)?(operator run)++(lookahead)` with the spacing that
    /// `spacing` names.
    /// When `dots` takes them, the run follows a `.` and may contain more.
    fn operator_at(&mut self, p: usize, dots: Dots, spacing: Spacing) -> Option<usize> {
        if !(self.g && p == self.pos) {
            return None;
        }
        match spacing {
            Spacing::Prefix if !self.before_open(p) => return None,
            Spacing::Postfix if self.before_open(p) => return None,
            Spacing::Prefix | Spacing::Postfix | Spacing::Any => {}
        }
        let start = match dots {
            Dots::Taken => (self.at(p) == b'.').then_some(p + 1)?,
            Dots::Refused => p,
        };
        let end = self.operator_run(start, dots)?;
        match spacing {
            Spacing::Prefix if self.before_close(end) => return None,
            Spacing::Postfix if !self.before_close(end) => return None,
            Spacing::Prefix | Spacing::Postfix | Spacing::Any => {}
        }
        self.capture(0, p, end);
        Some(end)
    }

    /// `\b(?:((?:throws\s+|rethrows\s+)async)|((?:|re)throws)|(async))\b`, for
    /// `AsyncThrows`.
    pub(in crate::swift) fn rx_async_throws(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        for word in [b"throws".as_slice(), b"rethrows"] {
            if let Some(e) = self.lit(p, word) {
                let q = self.spaces(e);
                if q > e
                    && let Some(a) = self.lit(q, b"async")
                    && self.word_at(a).is_none()
                {
                    self.capture(1, p, a);
                    return Some(a);
                }
            }
        }
        if let Some(e) = self
            .keyword(p, b"throws")
            .or_else(|| self.keyword(p, b"rethrows"))
        {
            self.capture(2, p, e);
            return Some(e);
        }
        let e = self.keyword(p, b"async")?;
        self.capture(3, p, e);
        Some(e)
    }

    /// `\b(is\b|as([!?]\B|\b))`, for `OperatorsAt0`.
    pub(in crate::swift) fn rx_operators_at_0(&self, p: usize) -> Option<usize> {
        self.boundary(p).then_some(())?;
        if let Some(e) = self.keyword(p, b"is") {
            Some(e)
        } else {
            let e = self.lit(p, b"as")?;
            if matches!(self.at(e), b'!' | b'?') && self.word_at(e + 1).is_none() {
                Some(e + 1)
            } else {
                self.word_at(e).is_none().then_some(e)
            }
        }
    }

    /// `(?=(?<oph>[-!%\&*+/<-?^|~¡-§©«¬®°±¶»¿×÷‖‗†-‧‰-‾⁁-⁓⁕-⁞←-⏿─-❵➔-⯿⸀-⹿、。〃
    /// 〈-〰])|\.(\g<oph>|[.̀-ͯ᷀-᷿⃐-⃿︀-️︠-︯\x{E0100}-\x{E01EF}]))`, for `OperatorsAt1`.
    pub(in crate::swift) fn rx_operators_at_1(&self, p: usize) -> Option<usize> {
        let (c, end) = self.char_at(p)?;
        if is_op_head(c) {
            return Some(p);
        }
        if c == '.' {
            let (d, _) = self.char_at(end)?;
            if is_op_head(d) || d == '.' || is_op_continue(d) {
                return Some(p);
            }
        }
        None
    }

    /// `\G(?<=^|[(,:;\[{\s])((?!(//|/\*|\*/))([-!%\&*+/<-?^|~¡-§©«¬®°±¶»¿×÷̀-ͯ᷀-᷿‖‗
    /// †-‧‰-‾⁁-⁓⁕-⁞⃐-⃿←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰︀-️︠-︯\x{E0100}-\x{E01EF}]))++(?![]),:;
    /// }\s]|\z)`, for `OperatorsAt1At0`.
    pub(in crate::swift) fn rx_operators_at_1_at_0(&mut self, p: usize) -> Option<usize> {
        self.operator_at(p, Dots::Refused, Spacing::Prefix)
    }

    /// `\G(?<!^|[(,:;\[{\s])((?!(//|/\*|\*/))([-!%\&*+/<-?^|~¡-§©«¬®°±¶»¿×÷̀-ͯ᷀-᷿‖‗
    /// †-‧‰-‾⁁-⁓⁕-⁞⃐-⃿←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰︀-️︠-︯\x{E0100}-\x{E01EF}]))++(?=[]),:;
    /// }\s]|\z)`, for `OperatorsAt1At1`.
    pub(in crate::swift) fn rx_operators_at_1_at_1(&mut self, p: usize) -> Option<usize> {
        self.operator_at(p, Dots::Refused, Spacing::Postfix)
    }

    /// `\G((?!(//|/\*|\*/))([-!%\&*+/<-?^|~¡-§©«¬®°±¶»¿×÷̀-ͯ᷀-᷿‖‗†-‧‰-‾⁁-⁓⁕
    /// -⁞⃐-⃿←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰︀-️︠-︯\x{E0100}-\x{E01EF}]))++`, for
    /// `OperatorsAt1At2`.
    pub(in crate::swift) fn rx_operators_at_1_at_2(&mut self, p: usize) -> Option<usize> {
        self.operator_at(p, Dots::Refused, Spacing::Any)
    }

    /// `\G(?<=^|[(,:;\[{\s])\.((?!(//|/\*|\*/))([-!%\&*+./<-?^|~¡-§©«¬®°±¶»¿
    /// ×÷̀-ͯ᷀-᷿‖‗†-‧‰-‾⁁-⁓⁕-⁞⃐-⃿←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰︀-️︠-︯\x{E0100}-\x{E01EF}]))++(?!
    /// []),:;}\s]|\z)`, for `OperatorsAt1At3`.
    pub(in crate::swift) fn rx_operators_at_1_at_3(&mut self, p: usize) -> Option<usize> {
        self.operator_at(p, Dots::Taken, Spacing::Prefix)
    }

    /// `\G(?<!^|[(,:;\[{\s])\.((?!(//|/\*|\*/))([-!%\&*+./<-?^|~¡-§©«¬®°±¶»¿
    /// ×÷̀-ͯ᷀-᷿‖‗†-‧‰-‾⁁-⁓⁕-⁞⃐-⃿←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰︀-️︠-︯\x{E0100}-\x{E01EF}]))++(?
    /// =[]),:;}\s]|\z)`, for `OperatorsAt1At4`.
    pub(in crate::swift) fn rx_operators_at_1_at_4(&mut self, p: usize) -> Option<usize> {
        self.operator_at(p, Dots::Taken, Spacing::Postfix)
    }

    /// `\G\.((?!(//|/\*|\*/))([-!%\&*+./<-?^|~¡-§©«¬®°±¶»¿×÷̀-ͯ᷀-᷿‖‗†-‧‰-‾⁁-⁓⁕
    /// -⁞⃐-⃿←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰︀-️︠-︯\x{E0100}-\x{E01EF}]))++`, for
    /// `OperatorsAt1At5`.
    pub(in crate::swift) fn rx_operators_at_1_at_5(&mut self, p: usize) -> Option<usize> {
        self.operator_at(p, Dots::Taken, Spacing::Any)
    }

    /// `(?<!\.)\b(if|guard|switch|for)\b`, for `ConditionalsAt0`.
    pub(in crate::swift) fn rx_conditionals_at_0(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.word_in(p, &[b"if", b"guard", b"switch", b"for"])
            .inspect(|&e| self.capture(1, p, e))
    }

    /// `(?=\{)`, for `ConditionalsAt0End`.
    pub(in crate::swift) fn rx_conditionals_at_0_end(&self, p: usize) -> Option<usize> {
        (self.at(p) == b'{').then_some(p)
    }

    /// `(?<!\.)\b(while)\b`, for `ConditionalsAt1`.
    pub(in crate::swift) fn rx_conditionals_at_1(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        self.keyword(p, b"while")
            .inspect(|&e| self.capture(1, p, e))
    }

    /// `(?=\{)|$`, for `ConditionalsAt1End`.
    pub(in crate::swift) fn rx_conditionals_at_1_end(&self, p: usize) -> Option<usize> {
        (self.at(p) == b'{' || self.at_eol(p)).then_some(p)
    }
}
