//! Grammars a caller brings: `TextMate` grammars in Shiki's JSON form, compiled
//! at run time or loaded from bytes a build script wrote.
//!
//! - [`Grammar`] is a handle to one compiled grammar, interned for the process.
//! - [`Grammars`] is the set an include can name, defaulting unresolved
//!   whole-grammar includes to compiled [`Language`](crate::Language) lexers.
//! - [`Highlighter::for_grammar`](crate::Highlighter::for_grammar) links a
//!   grammar with a set into the engine's tables.

use std::borrow::Borrow;

use nishiki_core::HandOff;
use nishiki_langs::__internal::HAND_OFF_TARGETS;
pub use nishiki_textmate::{Grammar, GrammarError, GrammarErrorReason};

#[cfg(doc)]
use crate::Language;

/// The grammars an include can name, by root scope.
///
/// An include of a whole grammar resolves in this order:
///
/// 1. a language named with [`Grammars::hand_off`], whose lexer takes the
///    region, even when the set contains its grammar;
/// 2. a grammar in the set;
/// 3. with no language named, a language nishiki lexes by hand, such as
///    `Language::Css` for `source.css`, when its feature is on;
/// 4. else nothing: the include matches nothing, as in vscode-textmate.
#[derive(Clone, Debug)]
pub struct Grammars(nishiki_textmate::Grammars);

impl Default for Grammars {
    fn default() -> Self {
        Self::new()
    }
}

impl Grammars {
    /// An empty set whose unresolved whole-grammar includes fall back to
    /// compiled [`Language`] lexers until [`Grammars::hand_off`] is called.
    #[must_use]
    pub fn new() -> Grammars {
        Grammars(nishiki_textmate::Grammars::with_default_hand_offs(
            HAND_OFF_TARGETS,
        ))
    }

    /// Adds `grammar` to the set.
    /// It returns the grammar with the same scope that it replaced, if any.
    pub fn insert(&mut self, grammar: Grammar) -> Option<Grammar> {
        self.0.insert(grammar)
    }

    /// The grammar whose root scope is `scope`, if the set contains one.
    #[must_use]
    pub fn get(&self, scope: &str) -> Option<Grammar> {
        self.0.get(scope)
    }

    /// Names `target` (such as a [`Language`] or custom
    /// [`HandOffTarget`](crate::HandOffTarget)) to lex by hand where a grammar
    /// includes its whole grammar.
    ///
    /// Once any target is named, only named targets are lexed by hand.
    pub fn hand_off(&mut self, target: impl HandOff) {
        self.0.hand_off(target);
    }
}

impl Borrow<nishiki_textmate::Grammars> for Grammars {
    fn borrow(&self) -> &nishiki_textmate::Grammars {
        &self.0
    }
}

impl FromIterator<Grammar> for Grammars {
    fn from_iter<I: IntoIterator<Item = Grammar>>(grammars: I) -> Grammars {
        let mut set = Grammars::new();
        set.extend(grammars);
        set
    }
}

impl Extend<Grammar> for Grammars {
    fn extend<I: IntoIterator<Item = Grammar>>(&mut self, grammars: I) {
        self.0.extend(grammars);
    }
}

#[cfg(test)]
mod tests;
