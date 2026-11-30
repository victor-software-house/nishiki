//! Named Unicode character properties and word-character checks.

use super::super::unicode::NAMES;
use super::Property;

impl Property {
    /// Every character.
    pub(in super::super) const ANY: Property = Property(&[(0, 0x10_ffff)]);

    /// Whether `c` is in the set.
    pub(in super::super) fn matches(self, c: char) -> bool {
        let code = u32::from(c);
        let at = self.0.partition_point(|&(_, last)| last < code);
        self.0.get(at).is_some_and(|&(first, _)| first <= code)
    }

    /// Whether the set contains a character above ASCII.
    #[cfg(all(nishiki_unstable, feature = "_rule-engine"))]
    pub(crate) fn wide(self) -> bool {
        self.0.last().is_some_and(|&(_, last)| last >= 0x80)
    }
}

/// The set a `\p{..}` or `[:..:]` name stands for, as Oniguruma measures it:
/// names ignore case, `_`, `-` and spaces.
pub(in super::super) fn property_named(name: &str) -> Option<Property> {
    let lower = name.to_ascii_lowercase().replace(['_', ' ', '-'], "");
    let key = match lower.as_str() {
        "any" => return Some(Property::ANY),
        "letter" => "l",
        "uppercaseletter" => "lu",
        "lowercaseletter" => "ll",
        "titlecaseletter" => "lt",
        "modifierletter" => "lm",
        "otherletter" => "lo",
        "mark" => "m",
        "nonspacingmark" => "mn",
        "spacingmark" => "mc",
        "enclosingmark" => "me",
        "number" => "n",
        "decimalnumber" => "nd",
        "letternumber" => "nl",
        "othernumber" => "no",
        "punctuation" => "p",
        "connectorpunctuation" => "pc",
        "dashpunctuation" => "pd",
        "openpunctuation" => "ps",
        "closepunctuation" => "pe",
        "initialpunctuation" => "pi",
        "finalpunctuation" => "pf",
        "otherpunctuation" => "po",
        "symbol" => "s",
        "mathsymbol" => "sm",
        "currencysymbol" => "sc",
        "modifiersymbol" => "sk",
        "othersymbol" => "so",
        "separator" => "z",
        "spaceseparator" => "zs",
        "lineseparator" => "zl",
        "paragraphseparator" => "zp",
        "other" => "c",
        "control" => "cc",
        "format" => "cf",
        "privateuse" => "co",
        "unassigned" => "cn",
        "surrogate" => "cs",
        "xids" => "xidstart",
        "xidc" => "xidcontinue",
        "ids" => "idstart",
        "idc" => "idcontinue",
        "wspace" => "whitespace",
        "hex" | "hexdigit" | "asciihexdigit" => "xdigit",
        other => other,
    };
    let index = NAMES.binary_search_by(|&(name, _)| name.cmp(key)).ok()?;
    NAMES.get(index).map(|&(_, set)| Property(set))
}

/// A set `property_named` is known to have.
pub(in super::super) fn builtin(name: &str) -> Property {
    property_named(name).unwrap_or(Property::ANY)
}

/// `\w`, and what `\b` tests.
///
/// Inlined across codegen units.
/// At 16 units it stayed a call from the machine.
#[inline]
pub(in super::super) fn is_word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    builtin("word").matches(c)
}
