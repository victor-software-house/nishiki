//! Matchers for Swift standard-library properties.

use crate::classes::is_word;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The words of `BuiltinPropertiesAt1`'s regex.
const BUILTIN_PROPERTIES_AT1: &[&[u8]] = &[
    b"alignment",
    b"allZeros",
    b"allocatedElementCount",
    b"array",
    b"arrayPropertyIsNativeTypeChecked",
    b"base",
    b"baseAddress",
    b"bigEndian",
    b"binade",
    b"bitPattern",
    b"buffer",
    b"byteSize",
    b"byteSwapped",
    b"capacity",
    b"characters",
    b"count",
    b"countTrailingZeros",
    b"customMirror",
    b"customPlaygroundQuickLook",
    b"debugDescription",
    b"description",
    b"elements",
    b"endIndex",
    b"exponent",
    b"exponentBitCount",
    b"exponentBitPattern",
    b"first",
    b"firstElementAddress",
    b"firstElementAddressIfContiguous",
    b"floatingPointClass",
    b"greatestFiniteMagnitude",
    b"hasPointerRepresentation",
    b"hashValue",
    b"header",
    b"identity",
    b"indices",
    b"infinity",
    b"isASCII",
    b"isCanonical",
    b"isEmpty",
    b"isFinite",
    b"isInfinite",
    b"isNaN",
    b"isNormal",
    b"isSignMinus",
    b"isSignaling",
    b"isSignalingNaN",
    b"isSubnormal",
    b"isZero",
    b"keys",
    b"last",
    b"lazy",
    b"leastNonzeroMagnitude",
    b"leastNormalMagnitude",
    b"littleEndian",
    b"lowercaseString",
    b"max",
    b"memory",
    b"min",
    b"nan",
    b"nativeOwner",
    b"nextDown",
    b"nextUp",
    b"nulTerminatedUTF8",
    b"owner",
    b"pi",
    b"pointee",
    b"quietNaN",
    b"radix",
    b"rawValue",
    b"sign",
    b"signBitIndex",
    b"signalingNaN",
    b"significand",
    b"significandBitCount",
    b"significandBitPattern",
    b"significandWidth",
    b"size",
    b"startIndex",
    b"stride",
    b"stringValue",
    b"subscriptBaseAddress",
    b"summary",
    b"superclassMirror",
    b"uintValue",
    b"ulp",
    b"ulpOfOne",
    b"underestimatedCount",
    b"unicodeScalar",
    b"unicodeScalars",
    b"unsafelyUnwrapped",
    b"uppercaseString",
    b"utf16",
    b"utf8",
    b"utf8CString",
    b"utf8CodeUnitCount",
    b"utf8Start",
    b"value",
    b"values",
];

/// The words of `BuiltinPropertiesAt2`'s regex.
const BUILTIN_PROPERTIES_AT2: &[&[u8]] = &[
    b"boolValue",
    b"disposition",
    b"end",
    b"objectIdentifier",
    b"quickLookObject",
    b"start",
    b"valueType",
];

/// The words of `BuiltinPropertiesAt3`'s regex.
const BUILTIN_PROPERTIES_AT3: &[&[u8]] = &[
    b"attributedString",
    b"awayFromZero",
    b"bezierPath",
    b"bool",
    b"collection",
    b"color",
    b"customized",
    b"dictionary",
    b"double",
    b"down",
    b"emptyInput",
    b"error",
    b"float",
    b"generated",
    b"image",
    b"int",
    b"minus",
    b"negativeInfinity",
    b"negativeNormal",
    b"negativeSubnormal",
    b"negativeZero",
    b"none",
    b"optional",
    b"plus",
    b"point",
    b"positiveInfinity",
    b"positiveNormal",
    b"positiveSubnormal",
    b"positiveZero",
    b"quietNaN",
    b"range",
    b"rectangle",
    b"scalarValue",
    b"set",
    b"signalingNaN",
    b"size",
    b"some",
    b"sound",
    b"sprite",
    b"suppressed",
    b"text",
    b"toNearestOrAwayFromZero",
    b"toNearestOrEven",
    b"towardZero",
    b"tuple",
    b"uInt",
    b"up",
    b"url",
    b"view",
];

impl Lexer<'_> {
    /// `(?<=(?:^|\W)(?:Process\.|CommandLine\.))(arguments|argc|unsafeArgv)`,
    /// for `BuiltinPropertiesAt0`.
    pub(in crate::swift) fn rx_builtin_properties_at_0(&mut self, p: usize) -> Option<usize> {
        let after = |owner: &[u8]| {
            p >= owner.len()
                && self.text(p - owner.len(), p) == owner
                && match p - owner.len() {
                    0 => true,
                    start => self.char_before(start).is_some_and(|c| !is_word(c)),
                }
        };
        if !(after(b"Process.") || after(b"CommandLine.")) {
            return None;
        }
        [&b"arguments"[..], b"argc", b"unsafeArgv"]
            .into_iter()
            .find_map(|word| self.lit(p, word))
    }

    /// `(?<=\.)(?:…)\b`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinPropertiesAt1`.
    pub(in crate::swift) fn rx_builtin_properties_at_1(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        self.listed_run(p, BUILTIN_PROPERTIES_AT1)
    }

    /// `(?<=\.)(?:
    /// boolValue|disposition|end|objectIdentifier|quickLookObject|start|valueType)\
    /// b`, for `BuiltinPropertiesAt2`.
    pub(in crate::swift) fn rx_builtin_properties_at_2(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        self.listed_run(p, BUILTIN_PROPERTIES_AT2)
    }

    /// `(?<=\.)(?:…)\b`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinPropertiesAt3`.
    pub(in crate::swift) fn rx_builtin_properties_at_3(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        self.listed_run(p, BUILTIN_PROPERTIES_AT3)
    }
}
