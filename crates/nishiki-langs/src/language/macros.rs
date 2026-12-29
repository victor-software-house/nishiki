//! The `languages!` macro generating `Language` and its dispatch tables.

/// The language list, and with it every function that has one arm per
/// language: [`Language`], [`Language::ALL`], [`Language::id`], the names
/// [`Language::from_name`] reads, and the three lexer entry points.
///
/// A row is one language:
///
/// - its variant;
/// - its Shiki names, the first of which is its id;
/// - what lexes it;
/// - whether its rules end at the line feed of a line that the containers
///   around a Markdown fence took whole.
///
/// A row's `module` is its hand-written lexer, optionally with the dialect
/// the module is told.
///
/// A module that lexes the text from the line's start marks
/// `from_start: true`.
/// Each entry point then calls its `line` through
/// [`Context::lex_from_start`], with a closure of its own.
/// Each closure gets its own copy of `lex_from_start`, with one caller.
///
/// A small hand-written lexer marks `inlined: true`.
/// Its arm of [`Language::lex`] contains the lexer inline.
/// Every other arm calls a `lex_arm` of its own, which has that one caller.
///
/// A new hand-written language is wired in with:
///
/// - one row here;
/// - its scope table in `src/scope.rs`;
/// - its frame tag in `src/tag.rs`;
/// - its fence names in `src/markdown/fence.rs`;
/// - its field in `src/scratch.rs` when it keeps buffers;
/// - its `lang-*` feature in `Cargo.toml`, with a `cfg` on each of these.
#[cfg_attr(
    not(all(
        feature = "lang-json",
        feature = "lang-markdown",
        feature = "lang-rust"
    )),
    expect(
        unused_macro_rules,
        reason = "macro arms are exercised across feature combinations"
    )
)]
macro_rules! languages {
    (@flag) => { false };
    (@flag $flag:literal) => { $flag };
    (@start [$module:ident] [$($dialect:expr)?] $arena:ident $base:ident) => {
        crate::$module::start($arena, $base $(, $dialect)?)
    };
    (@lex [] [$module:ident] [$($dialect:expr)?] $cx:ident $line:ident $state:ident) => {
        crate::$module::lex($cx, $($dialect,)? $line, $state)
    };
    (@lex [true] [$module:ident] [] $cx:ident $line:ident $state:ident) => {
        $cx.lex_from_start($line, |cx, rest| crate::$module::line(cx, rest, $state))
    };
    (@inlined [true] $from_start:tt $module:tt $dialect:tt $cx:ident $line:ident $state:ident) => {
        languages!(@lex $from_start $module $dialect $cx $line $state).state()
    };
    (@inlined [] $from_start:tt $module:tt $dialect:tt $cx:ident $line:ident $state:ident) => {{
        /// The language's lexer, called from its arm of [`Language::lex`]
        /// alone.
        #[inline]
        fn lex_arm(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> u32 {
            languages!(@lex $from_start $module $dialect cx line state).state()
        }
        lex_arm($cx, $line, $state)
    }};
    (@halts []) => {
        false
    };
    (@halts [true]) => {
        true
    };
    (
        @until [] [$module:ident] [$($dialect:expr)?]
        $cx:ident $line:ident $state:ident $end:ident $after:ident
    ) => {{
        let _ = ($cx, $line, $state, $end, $after);
        None
    }};
    (
        @until [true] [$module:ident] [$($dialect:expr)?]
        $cx:ident $line:ident $state:ident $end:ident $after:ident
    ) => {
        Some(crate::$module::lex_until($cx, $($dialect,)? $line, $state, $end, $after))
    };
    ($(
        $(#[$meta:meta])*
        $variant:ident {
            feature: $feature:literal,
            names: [$id:literal $(, $alias:literal)*],
            scope: $scope:literal,
            module: $module:ident
            $(, dialect: $dialect:expr)?
            $(, reads: [$($reads:ident),+])?
            $(, reads_line_feed: $line_feed:literal)?
            $(, halts: $halts:tt)?
            $(, from_start: $from_start:tt)?
            $(, inlined: $inlined:tt)?
            $(,)?
        }
    )*) => {
        /// A language nishiki highlights, named as Shiki names it.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Language {
            $(
                $(#[$meta])*
                #[cfg(feature = $feature)]
                #[cfg_attr(docsrs, doc(cfg(feature = $feature)))]
                $variant,
            )*
        }

        impl Language {
            /// Every supported language.
            pub const ALL: &[Language] = &[$(#[cfg(feature = $feature)] Language::$variant),*];

            /// The language's position in [`Language::ALL`]: its discriminant,
            /// since the enum and `ALL` list the rows in one order, which the
            /// assertion below checks. Markdown numbers its fence containers by it.
            #[cfg(feature = "lang-markdown")]
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless enum's discriminant is its position in `ALL`"
            )]
            pub(crate) const fn index(self) -> usize {
                self as usize
            }

            /// Shiki's id for the language, such as `"rust"`.
            #[must_use]
            pub fn id(self) -> &'static str {
                match self {
                    $(#[cfg(feature = $feature)] Language::$variant => $id,)*
                }
            }

            /// Root scope of Shiki's grammar for the language, such as `"source.rust"`.
            #[cfg(all(
                feature = "_textmate",
                any(feature = "lang-html-derivative", feature = "lang-php")
            ))]
            pub(crate) const fn grammar_scope(self) -> &'static str {
                match self {
                    $(#[cfg(feature = $feature)] Language::$variant => $scope,)*
                }
            }

            /// Static hand-off descriptor for this language.
            #[cfg(feature = "_textmate")]
            pub(crate) const fn hand_off_target(self) -> HandOffTarget {
                match self {
                    $(#[cfg(feature = $feature)] Language::$variant => {
                        const READS: &[&str] = &[$($(Language::$reads.grammar_scope()),+)?];
                        fn start(arena: &mut Arena, base: u32) -> u32 {
                            Language::$variant.start_embedded(arena, base)
                        }
                        fn lex(call: HandOffCall<'_>) -> (Finished, Option<Stopped>) {
                            crate::hand_off::lex_handed(Language::$variant, call)
                        }
                        HandOffTarget {
                            identity: SyntaxIdentity {
                                id: $id,
                                grammar_scope: $scope,
                                halts: languages!(@halts [$($halts)?]),
                                pops_host: Language::$variant.pops_host(),
                                reads_scopes: READS,
                            },
                            scope_tables: &TABLES,
                            start_embedded: start,
                            lex_handed: lex,
                        }
                    })*
                }
            }

            /// Hand-off descriptors for every enabled compiled language.
            #[cfg(feature = "_textmate")]
            pub(crate) const HAND_OFF_TARGETS: &[HandOffTarget] = &[
                $(#[cfg(feature = $feature)] Language::$variant.hand_off_target()),*
            ];

            /// The id and aliases, as Shiki lists them.
            #[must_use]
            pub fn names(self) -> &'static [&'static str] {
                match self {
                    $(#[cfg(feature = $feature)] Language::$variant => &[$id $(, $alias)*],)*
                }
            }

            /// Whether the language's rules end at the line feed of a line
            /// that the containers around a Markdown fence took whole.
            ///
            /// This is how Shiki's grammar sees such a line after the
            /// containers.
            /// The other lexers leave their state alone for such a line.
            ///
            /// It reads a table instead of a `match`.
            /// LLVM lowers a `match` on the language as a switch, and weighs
            /// the switch's branches by how many rows set the flag.
            /// Markdown's `step` inlines this test.
            /// A `match` here let one row's flag move the blocks of `step`.
            #[cfg(feature = "lang-markdown")]
            pub(crate) fn reads_line_feed(self) -> bool {
                /// Each row's flag, in the order of [`Language::ALL`].
                static FLAGS: [bool; Language::ALL.len()] =
                    [$(#[cfg(feature = $feature)] languages!(@flag $($line_feed)?)),*];
                FLAGS.get(self.index()).copied().unwrap_or(false)
            }

            /// The state at the start of a document whose scopes sit on
            /// `base`.
            #[cfg_attr(
                not(any($(feature = $feature),*)),
                expect(
                    unused_variables,
                    reason = "with no language feature on, no match arm reads the arguments"
                )
            )]
            pub(crate) fn start(self, arena: &mut Arena, base: u32) -> u32 {
                match self {
                    $(#[cfg(feature = $feature)] Language::$variant => {
                        /// This arm's start, with the arm as its one caller.
                        fn start_arm(arena: &mut Arena, base: u32) -> u32 {
                            languages!(@start [$module] [$($dialect)?] arena base)
                        }
                        start_arm(arena, base)
                    })*
                }
            }

            /// The state at the start of a Markdown fence's body.
            ///
            /// The body's text sits on `base` with no root scope of the
            /// language's own, as in Shiki's embedding.
            #[cfg(feature = "_start-embedded")]
            #[cfg_attr(
                not(feature = "_hand-lexers"),
                expect(dead_code, reason = "no language arm calls start_embedded")
            )]
            #[cfg_attr(
                not(any($(feature = $feature),*)),
                expect(
                    unused_variables,
                    reason = "with no language feature on, no match arm reads the arguments"
                )
            )]
            pub(crate) fn start_embedded(self, arena: &mut Arena, base: u32) -> u32 {
                match self {
                    $(
                        #[cfg(feature = $feature)]
                        Language::$variant => crate::$module::start_embedded(arena, base),
                    )*
                }
            }

            /// Lexes `line` from its `start` and from `state`, appending
            /// tokens whose ends count from the start of the whole line, and
            /// returns the state after it. The highlighter calls it for the
            /// line's own language, which needs no count back.
            ///
            /// The rows marked `inlined` lex here.
            /// Every other arm calls a function that contains its lexer.
            #[cfg_attr(
                not(any($(feature = $feature),*)),
                expect(
                    unused_variables,
                    reason = "with no language feature on, no match arm reads the arguments"
                )
            )]
            #[inline(always)]
            pub(crate) fn lex(self, cx: &mut Context<'_>, line: Line<'_>, state: u32) -> u32 {
                match self {
                    $(
                        #[cfg(feature = $feature)]
                        Language::$variant => languages!(
                            @inlined [$($inlined)?] [$($from_start)?] [$module] [$($dialect)?]
                            cx line state
                        ),
                    )*
                }
            }

            /// Lexes `line` like [`Language::lex`], for a language that
            /// another one embeds.
            ///
            /// It returns the steps it spent beside the state.
            /// The embedding lexer adds them to its own count.
            ///
            /// Embedded lines are the rare path, so this dispatch is cold
            /// and out of line.
            /// The lexers inline into [`Language::lex`] and its out-of-line
            /// arms alone, and the count stays off the highlighter's path.
            #[cfg_attr(
                not(any(
                    feature = "lang-markdown",
                    feature = "_embedding",
                    all(feature = "_textmate", feature = "_hand-lexers")
                )),
                expect(
                    dead_code,
                    reason = "only Markdown and the two engines embed through the dispatch"
                )
            )]
            #[cfg_attr(
                not(any($(feature = $feature),*)),
                expect(
                    unused_variables,
                    reason = "with no language feature on, no match arm reads the arguments"
                )
            )]
            #[cold]
            #[inline(never)]
            pub(crate) fn lex_embedded(
                self,
                cx: &mut Context<'_>,
                line: Line<'_>,
                state: u32,
            ) -> Finished {
                match self {
                    $(#[cfg(feature = $feature)] Language::$variant => {
                        /// This arm's lexer, with the arm as its one caller.
                        fn embedded_arm(
                            cx: &mut Context<'_>,
                            line: Line<'_>,
                            state: u32,
                        ) -> Finished {
                            languages!(
                                @lex [$($from_start)?] [$module] [$($dialect)?] cx line state
                            )
                        }
                        embedded_arm(cx, line, state)
                    })*
                }
            }

            /// Lexes `line` like [`Language::lex`], for a language that
            /// another one embeds.
            /// The line halts at the first place where `end` contains that the
            /// code reaches with only the language's root open.
            /// It also halts where `after` applies and nothing of the language
            /// matches.
            /// The second value contains where and why it stopped ([`Stopped`]).
            /// `None` for a language that cannot halt.
            #[cfg_attr(
                not(any(
                    feature = "_embedding",
                    all(feature = "_textmate", feature = "_hand-lexers"),
                    feature = "lang-markdown"
                )),
                expect(
                    dead_code,
                    reason = "only Markdown and the two engines embed other languages"
                )
            )]
            #[cfg_attr(
                not(any($(feature = $feature),*)),
                expect(
                    unused_variables,
                    reason = "with no language feature on, no match arm reads the arguments"
                )
            )]
            #[inline]
            pub(crate) fn lex_until(
                self,
                cx: &mut Context<'_>,
                line: Line<'_>,
                state: u32,
                end: &dyn Halt,
                after: Option<&dyn Halt>,
            ) -> Option<(Finished, Option<Stopped>)> {
                match self {
                    $(
                        #[cfg(feature = $feature)]
                        Language::$variant => languages!(
                            @until [$($halts)?] [$module] [$($dialect)?]
                            cx line state end after
                        ),
                    )*
                }
            }
        }
    };
}
