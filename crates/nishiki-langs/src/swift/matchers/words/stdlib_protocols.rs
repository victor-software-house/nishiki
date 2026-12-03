//! Matchers for Swift standard-library protocol and `typealias` names.

use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The words of `BuiltinTypesBuiltinProtocolTypeAt1`'s regex.
const BUILTIN_TYPES_BUILTIN_PROTOCOL_TYPE_AT1: &[&[u8]] = &[
    b"AbsoluteValuable",
    b"AnyObject",
    b"BidirectionalCollection",
    b"BidirectionalIndexable",
    b"BinaryFloatingPoint",
    b"BitwiseOperations",
    b"CVarArg",
    b"Collection",
    b"Comparable",
    b"CustomDebugStringConvertible",
    b"CustomLeafReflectable",
    b"CustomPlaygroundQuickLookable",
    b"CustomReflectable",
    b"CustomStringConvertible",
    b"Equatable",
    b"Error",
    b"ExpressibleByArrayLiteral",
    b"ExpressibleByBooleanLiteral",
    b"ExpressibleByDictionaryLiteral",
    b"ExpressibleByExtendedGraphemeClusterLiteral",
    b"ExpressibleByFloatLiteral",
    b"ExpressibleByIntegerLiteral",
    b"ExpressibleByNilLiteral",
    b"ExpressibleByStringInterpolation",
    b"ExpressibleByStringLiteral",
    b"ExpressibleByUnicodeScalarLiteral",
    b"FloatingPoint",
    b"Hashable",
    b"Indexable",
    b"IndexableBase",
    b"Integer",
    b"IntegerArithmetic",
    b"IteratorProtocol",
    b"LazyCollectionProtocol",
    b"LazySequenceProtocol",
    b"LosslessStringConvertible",
    b"MirrorPath",
    b"MutableCollection",
    b"MutableIndexable",
    b"OptionSet",
    b"RandomAccessCollection",
    b"RandomAccessIndexable",
    b"RangeReplaceableCollection",
    b"RangeReplaceableIndexable",
    b"RawRepresentable",
    b"Sequence",
    b"SetAlgebra",
    b"SignedInteger",
    b"SignedNumber",
    b"Streamable",
    b"Strideable",
    b"TextOutputStream",
    b"UnicodeCodec",
    b"UnsignedInteger",
];

/// The words of `BuiltinTypesBuiltinProtocolTypeAt2`'s regex.
const BUILTIN_TYPES_BUILTIN_PROTOCOL_TYPE_AT2: &[&[u8]] = &[
    b"AnyCollectionType",
    b"ArrayLiteralConvertible",
    b"BidirectionalIndexType",
    b"BitwiseOperationsType",
    b"BooleanLiteralConvertible",
    b"BooleanType",
    b"CVarArgType",
    b"CollectionType",
    b"DictionaryLiteralConvertible",
    b"ErrorType",
    b"ExtendedGraphemeClusterLiteralConvertible",
    b"ExtensibleCollectionType",
    b"FloatLiteralConvertible",
    b"FloatingPointType",
    b"ForwardIndexType",
    b"GeneratorType",
    b"IntegerArithmeticType",
    b"IntegerLiteralConvertible",
    b"IntegerType",
    b"IntervalType",
    b"MirrorPathType",
    b"MirrorType",
    b"MutableCollectionType",
    b"MutableSliceable",
    b"NilLiteralConvertible",
    b"OptionSetType",
    b"OutputStreamType",
    b"RandomAccessIndexType",
    b"RangeReplaceableCollectionType",
    b"SequenceType",
    b"SetAlgebraType",
    b"SignedIntegerType",
    b"SignedNumberType",
    b"SinkType",
    b"Sliceable",
    b"StringInterpolationConvertible",
    b"StringLiteralConvertible",
    b"UnicodeCodecType",
    b"UnicodeScalarLiteralConvertible",
    b"UnsignedIntegerType",
];

/// The words of `BuiltinTypesBuiltinTypealiasAt0`'s regex.
const BUILTIN_TYPES_BUILTIN_TYPEALIAS_AT0: &[&[u8]] = &[
    b"AnyClass",
    b"Base",
    b"BooleanLiteralType",
    b"Buffer",
    b"CBool",
    b"CChar",
    b"CChar16",
    b"CChar32",
    b"CDouble",
    b"CFloat",
    b"CInt",
    b"CLong",
    b"CLongLong",
    b"CShort",
    b"CSignedChar",
    b"CUnsignedChar",
    b"CUnsignedInt",
    b"CUnsignedLong",
    b"CUnsignedLongLong",
    b"CUnsignedShort",
    b"CWideChar",
    b"Child",
    b"Children",
    b"CodeUnit",
    b"Distance",
    b"Element",
    b"Elements",
    b"Exponent",
    b"ExtendedGraphemeClusterLiteralType",
    b"ExtendedGraphemeClusterType",
    b"Float32",
    b"Float64",
    b"FloatLiteralType",
    b"Index",
    b"IndexDistance",
    b"Indices",
    b"IntMax",
    b"IntegerLiteralType",
    b"Iterator",
    b"Key",
    b"NativeBuffer",
    b"RawExponent",
    b"RawSignificand",
    b"RawValue",
    b"Storage",
    b"Stream1",
    b"Stream2",
    b"Stride",
    b"StringLiteralType",
    b"SubSequence",
    b"UIntMax",
    b"UTF16Index",
    b"UTF16View",
    b"UTF8Index",
    b"UnfoldFirstSequence",
    b"UnicodeScalarIndex",
    b"UnicodeScalarLiteralType",
    b"UnicodeScalarType",
    b"UnicodeScalarView",
    b"Value",
    b"Void",
];

/// The words of `BuiltinTypesBuiltinTypealiasAt1`'s regex.
const BUILTIN_TYPES_BUILTIN_TYPEALIAS_AT1: &[&[u8]] =
    &[b"Generator", b"PlaygroundQuickLook", b"UWord", b"Word"];

impl Lexer<'_> {
    /// `\bActor\b`, for `BuiltinTypesBuiltinProtocolTypeAt0`.
    pub(in crate::swift) fn rx_builtin_types_builtin_protocol_type_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"Actor")
    }

    /// `\b(?:…)\b`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinTypesBuiltinProtocolTypeAt1`.
    pub(in crate::swift) fn rx_builtin_types_builtin_protocol_type_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_PROTOCOL_TYPE_AT1)
    }

    /// `\b(?:…)\b`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinTypesBuiltinProtocolTypeAt2`.
    pub(in crate::swift) fn rx_builtin_types_builtin_protocol_type_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_PROTOCOL_TYPE_AT2)
    }

    /// `\b(?:…)\b`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinTypesBuiltinTypealiasAt0`.
    pub(in crate::swift) fn rx_builtin_types_builtin_typealias_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_TYPEALIAS_AT0)
    }

    /// `\b(?:Generator|PlaygroundQuickLook|UWord|Word)\b`, for
    /// `BuiltinTypesBuiltinTypealiasAt1`.
    pub(in crate::swift) fn rx_builtin_types_builtin_typealias_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_TYPEALIAS_AT1)
    }

    /// `\bAny\b`, for `BuiltinTypesAt5`.
    pub(in crate::swift) fn rx_builtin_types_at_5(&mut self, p: usize) -> Option<usize> {
        self.keyword(p, b"Any")
    }
}
