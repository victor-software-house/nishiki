//! Matchers for Swift standard-library methods and global functions.

use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The words of `BuiltinFunctionsAt0`'s regex.
const BUILTIN_FUNCTIONS_AT0: &[&[u8]] = &[
    b"contains",
    b"filter",
    b"first",
    b"flatMap",
    b"forEach",
    b"index",
    b"map",
    b"max",
    b"min",
    b"partition",
    b"sort",
    b"sorted",
    b"split",
    b"withCString",
    b"withMutableCharacters",
    b"withUTF8Buffer",
    b"withUnsafeBufferPointer",
    b"withUnsafeMutableBufferPointer",
    b"withUnsafeMutablePointerToElements",
    b"withUnsafeMutablePointerToHeader",
    b"withUnsafeMutablePointers",
];

/// The words of `BuiltinFunctionsAt1`'s regex.
const BUILTIN_FUNCTIONS_AT1: &[&[u8]] = &[
    b"abs",
    b"add",
    b"addProduct",
    b"addWithOverflow",
    b"adding",
    b"addingProduct",
    b"advanced",
    b"advancedBy",
    b"alloc",
    b"allocate",
    b"append",
    b"appendContentsOf",
    b"assign",
    b"assignBackwardFrom",
    b"assignFrom",
    b"assumingMemoryBound",
    b"autorelease",
    b"bindMemory",
    b"clamp",
    b"clamped",
    b"copy",
    b"copyBytes",
    b"countByEnumerating",
    b"create",
    b"dealloc",
    b"deallocate",
    b"deallocateCapacity",
    b"decode",
    b"decodeCString",
    b"deinitialize",
    b"descendant",
    b"destroy",
    b"distance",
    b"distanceTo",
    b"divide",
    b"divideWithOverflow",
    b"divided",
    b"dropFirst",
    b"dropLast",
    b"elementsEqual",
    b"encode",
    b"enumerate",
    b"enumerated",
    b"escape",
    b"escaped",
    b"exclusiveOr",
    b"exclusiveOrInPlace",
    b"flatten",
    b"formIndex",
    b"formIntersection",
    b"formRemainder",
    b"formSquareRoot",
    b"formSymmetricDifference",
    b"formTruncatingRemainder",
    b"formUnion",
    b"fromCString",
    b"fromCStringRepairingIllFormedUTF8",
    b"fromOpaque",
    b"generate",
    b"getElement",
    b"getObjects",
    b"hasPrefix",
    b"hasSuffix",
    b"holdsUniqueOrPinnedReference",
    b"holdsUniqueReference",
    b"indexForKey",
    b"indexOf",
    b"initialize",
    b"initializeFrom",
    b"initializeMemory",
    b"insert",
    b"insertContentsOf",
    b"intersect",
    b"intersectInPlace",
    b"intersection",
    b"isContinuation",
    b"isDisjoint",
    b"isDisjointWith",
    b"isEqual",
    b"isLeadSurrogate",
    b"isLess",
    b"isLessThanOrEqualTo",
    b"isMutableAndUniquelyReferenced",
    b"isMutableAndUniquelyReferencedOrPinned",
    b"isStrictSubset",
    b"isStrictSubsetOf",
    b"isStrictSuperset",
    b"isStrictSupersetOf",
    b"isSubset",
    b"isSubsetOf",
    b"isSuperset",
    b"isSupersetOf",
    b"isTotallyOrdered",
    b"isTrailSurrogate",
    b"isUniqueReference",
    b"isUniquelyReferenced",
    b"isUniquelyReferencedOrPinned",
    b"joinWithSeparator",
    b"joined",
    b"leadSurrogate",
    b"lexicographicalCompare",
    b"lexicographicallyPrecedes",
    b"load",
    b"lowercased",
    b"makeDescription",
    b"makeIterator",
    b"maxElement",
    b"maximum",
    b"maximumMagnitude",
    b"measure",
    b"minElement",
    b"minimum",
    b"minimumMagnitude",
    b"move",
    b"moveAssign",
    b"moveAssignFrom",
    b"moveInitialize",
    b"moveInitializeBackwardFrom",
    b"moveInitializeFrom",
    b"moveInitializeMemory",
    b"multiplied",
    b"multiply",
    b"multiplyWithOverflow",
    b"negate",
    b"negated",
    b"next",
    b"objectAt",
    b"overlaps",
    b"passRetained",
    b"passUnretained",
    b"popFirst",
    b"popLast",
    b"predecessor",
    b"prefix",
    b"reduce",
    b"release",
    b"remainder",
    b"remainderWithOverflow",
    b"remove",
    b"removeAll",
    b"removeAtIndex",
    b"removeFirst",
    b"removeLast",
    b"removeRange",
    b"removeSubrange",
    b"removeValue",
    b"removeValueForKey",
    b"replace",
    b"replaceRange",
    b"replaceSubrange",
    b"requestNativeBuffer",
    b"requestUniqueMutableBackingBuffer",
    b"reserveCapacity",
    b"retain",
    b"reverse",
    b"reversed",
    b"round",
    b"rounded",
    b"samePosition",
    b"sortInPlace",
    b"squareRoot",
    b"starts",
    b"storeBytes",
    b"stride",
    b"subtract",
    b"subtractInPlace",
    b"subtractWithOverflow",
    b"subtracting",
    b"successor",
    b"suffix",
    b"symmetricDifference",
    b"takeRetainedValue",
    b"takeUnretainedValue",
    b"toIntMax",
    b"toOpaque",
    b"toUIntMax",
    b"trailSurrogate",
    b"transcodedLength",
    b"truncatingRemainder",
    b"underestimateCount",
    b"union",
    b"unionInPlace",
    b"unwrappedOrError",
    b"update",
    b"updateValue",
    b"uppercased",
    b"width",
    b"withMemoryRebound",
    b"write",
    b"writeTo",
];

/// The words of `BuiltinFunctionsAt2`'s regex.
const BUILTIN_FUNCTIONS_AT2: &[&[u8]] = &[
    b"characterAtIndex",
    b"copyWithZone",
    b"countByEnumeratingWithState",
    b"customMirror",
    b"customPlaygroundQuickLook",
    b"getMirror",
    b"isASCII",
    b"isEmptyInput",
    b"join",
    b"keyEnumerator",
    b"length",
    b"member",
    b"moveInitializeAssignFrom",
    b"nextObject",
    b"objectAtIndex",
    b"objectEnumerator",
    b"objectForKey",
    b"put",
    b"samePositionIn",
    b"startsWith",
    b"superclassMirror",
    b"withUnsafeMutablePointerToValue",
];

/// The words of `BuiltinGlobalFunctionsAt1`'s regex.
const BUILTIN_GLOBAL_FUNCTIONS_AT1: &[&[u8]] = &[b"anyGenerator", b"autoreleasepool"];

/// The words of `BuiltinGlobalFunctionsAt2`'s regex.
const BUILTIN_GLOBAL_FUNCTIONS_AT2: &[&[u8]] = &[
    b"abs",
    b"alignof",
    b"alignofValue",
    b"assert",
    b"assertionFailure",
    b"debugPrint",
    b"dump",
    b"fatalError",
    b"getVaList",
    b"isKnownUniquelyReferenced",
    b"isUniquelyReferenced",
    b"isUniquelyReferencedNonObjC",
    b"max",
    b"min",
    b"numericCast",
    b"precondition",
    b"preconditionFailure",
    b"print",
    b"readLine",
    b"repeatElement",
    b"sequence",
    b"sizeof",
    b"sizeofValue",
    b"stride",
    b"strideof",
    b"strideofValue",
    b"swap",
    b"transcode",
    b"unsafeAddress",
    b"unsafeAddressOf",
    b"unsafeBitCast",
    b"unsafeDowncast",
    b"unsafeUnwrap",
    b"withExtendedLifetime",
    b"withUnsafeMutablePointer",
    b"withUnsafePointer",
    b"withVaList",
    b"zip",
];

/// The words of `BuiltinGlobalFunctionsAt3`'s regex.
const BUILTIN_GLOBAL_FUNCTIONS_AT3: &[&[u8]] = &[
    b"advance",
    b"distance",
    b"dropFirst",
    b"dropLast",
    b"extend",
    b"insert",
    b"join",
    b"lazy",
    b"overlaps",
    b"prefix",
    b"reflect",
    b"removeAll",
    b"removeAtIndex",
    b"removeLast",
    b"removeRange",
    b"sort",
    b"splice",
    b"split",
    b"suffix",
    b"withUnsafeMutablePointers",
    b"withUnsafePointers",
];

impl Lexer<'_> {
    /// `(?<=\.)(?:…)`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinFunctionsAt0`.
    pub(in crate::swift) fn rx_builtin_functions_at_0(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        let end = self.listed_run(p, BUILTIN_FUNCTIONS_AT0)?;
        self.ahead_open(end, b"({").then_some(end)
    }

    /// `(?<=\.)(?:…)`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinFunctionsAt1`.
    pub(in crate::swift) fn rx_builtin_functions_at_1(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        let end = self.listed_run(p, BUILTIN_FUNCTIONS_AT1)?;
        self.ahead_open(end, b"(").then_some(end)
    }

    /// `(?<=\.)(?:…)(?=\s*\()`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinFunctionsAt2`.
    pub(in crate::swift) fn rx_builtin_functions_at_2(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'.') {
            return None;
        }
        let end = self.listed_run(p, BUILTIN_FUNCTIONS_AT2)?;
        self.ahead_open(end, b"(").then_some(end)
    }

    /// `\b(type)(\()\s*(of)(:)`, for `BuiltinGlobalFunctionsAt0`.
    pub(in crate::swift) fn rx_builtin_global_functions_at_0(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self.lit(p, b"type")?;
        let open = self.lit(word, b"(")?;
        let of = self.space_end(open);
        let of_end = self.lit(of, b"of")?;
        let colon = self.lit(of_end, b":")?;
        self.capture(1, p, word);
        self.capture(2, word, open);
        self.capture(3, of, of_end);
        self.capture(4, of_end, colon);
        Some(colon)
    }

    /// `\ba(?:nyGenerator|utoreleasepool)(?=\s*[({])\b`, for
    /// `BuiltinGlobalFunctionsAt1`.
    pub(in crate::swift) fn rx_builtin_global_functions_at_1(&mut self, p: usize) -> Option<usize> {
        let end = self.listed(p, BUILTIN_GLOBAL_FUNCTIONS_AT1)?;
        self.ahead_open(end, b"({").then_some(end)
    }

    /// `\b(?:…)`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinGlobalFunctionsAt2`.
    pub(in crate::swift) fn rx_builtin_global_functions_at_2(&mut self, p: usize) -> Option<usize> {
        let end = self.listed(p, BUILTIN_GLOBAL_FUNCTIONS_AT2)?;
        self.ahead_open(end, b"(").then_some(end)
    }

    /// `\b(?:…)(?=\s*\()`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinGlobalFunctionsAt3`.
    pub(in crate::swift) fn rx_builtin_global_functions_at_3(&mut self, p: usize) -> Option<usize> {
        let end = self.listed(p, BUILTIN_GLOBAL_FUNCTIONS_AT3)?;
        self.ahead_open(end, b"(").then_some(end)
    }
}
