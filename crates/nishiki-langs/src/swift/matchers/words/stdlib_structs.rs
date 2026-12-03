//! Matchers for Swift standard-library class, enum, and struct names.

use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The words of `BuiltinTypesBuiltinClassType`'s regex.
const BUILTIN_TYPES_BUILTIN_CLASS_TYPE: &[&[u8]] = &[
    b"AnyGenerator",
    b"ManagedBuffer",
    b"ManagedProtoBuffer",
    b"NonObjectiveCBase",
];

/// The words of `BuiltinTypesBuiltinEnumTypeAt2`'s regex.
const BUILTIN_TYPES_BUILTIN_ENUM_TYPE_AT2: &[&[u8]] = &[
    b"AncestorRepresentation",
    b"Bit",
    b"DictionaryIndexRepresentation",
    b"DictionaryIteratorRepresentation",
    b"DisplayStyle",
    b"FloatingPointClassification",
    b"FloatingPointRoundingRule",
    b"FloatingPointSign",
    b"ImplicitlyUnwrappedOptional",
    b"MemoryLayout",
    b"Never",
    b"Optional",
    b"PlaygroundQuickLook",
    b"Representation",
    b"SetIndexRepresentation",
    b"SetIteratorRepresentation",
    b"UnicodeDecodingResult",
];

/// The words of `BuiltinTypesBuiltinEnumTypeAt3`'s regex.
const BUILTIN_TYPES_BUILTIN_ENUM_TYPE_AT3: &[&[u8]] = &[b"MirrorDisposition", b"QuickLookObject"];

/// The words of `BuiltinTypesBuiltinStructTypeAt0`'s regex.
const BUILTIN_TYPES_BUILTIN_STRUCT_TYPE_AT0: &[&[u8]] = &[
    b"AnyBidirectionalCollection",
    b"AnyCollection",
    b"AnyGenerator",
    b"AnyHashable",
    b"AnyIndex",
    b"AnyIterator",
    b"AnyRandomAccessCollection",
    b"AnySequence",
    b"Array",
    b"ArraySlice",
    b"AutoreleasingUnsafeMutablePointer",
    b"BidirectionalSlice",
    b"Bool",
    b"COpaquePointer",
    b"CVaListPointer",
    b"Character",
    b"CharacterView",
    b"ClosedInterval",
    b"ClosedRange",
    b"ClosedRangeIndex",
    b"ClosedRangeIterator",
    b"CollectionOfOne",
    b"ContiguousArray",
    b"CountableClosedRange",
    b"CountableRange",
    b"DefaultBidirectionalIndices",
    b"DefaultIndices",
    b"DefaultRandomAccessIndices",
    b"Dictionary",
    b"DictionaryIndex",
    b"DictionaryIterator",
    b"DictionaryLiteral",
    b"Double",
    b"EmptyCollection",
    b"EmptyGenerator",
    b"EmptyIterator",
    b"EnumerateGenerator",
    b"EnumerateSequence",
    b"EnumeratedIterator",
    b"EnumeratedSequence",
    b"FlattenBidirectionalCollection",
    b"FlattenBidirectionalCollectionIndex",
    b"FlattenCollection",
    b"FlattenCollectionIndex",
    b"FlattenGenerator",
    b"FlattenIterator",
    b"FlattenSequence",
    b"Float",
    b"Float80",
    b"GeneratorOfOne",
    b"GeneratorSequence",
    b"HalfOpenInterval",
    b"Index",
    b"IndexingGenerator",
    b"IndexingIterator",
    b"Indices",
    b"Int",
    b"Int16",
    b"Int32",
    b"Int64",
    b"Int8",
    b"Iterator",
    b"IteratorOverOne",
    b"IteratorSequence",
    b"JoinGenerator",
    b"JoinedIterator",
    b"JoinedSequence",
    b"LazyBidirectionalCollection",
    b"LazyCollection",
    b"LazyFilterBidirectionalCollection",
    b"LazyFilterCollection",
    b"LazyFilterGenerator",
    b"LazyFilterIndex",
    b"LazyFilterIterator",
    b"LazyFilterSequence",
    b"LazyMapBidirectionalCollection",
    b"LazyMapCollection",
    b"LazyMapGenerator",
    b"LazyMapIterator",
    b"LazyMapRandomAccessCollection",
    b"LazyMapSequence",
    b"LazyRandomAccessCollection",
    b"LazySequence",
    b"LegacyChildren",
    b"ManagedBufferPointer",
    b"Mirror",
    b"MutableBidirectionalSlice",
    b"MutableRandomAccessSlice",
    b"MutableRangeReplaceableBidirectionalSlice",
    b"MutableRangeReplaceableRandomAccessSlice",
    b"MutableRangeReplaceableSlice",
    b"MutableSlice",
    b"ObjectIdentifier",
    b"OpaquePointer",
    b"PermutationGenerator",
    b"RandomAccessSlice",
    b"Range",
    b"RangeGenerator",
    b"RangeReplaceableBidirectionalSlice",
    b"RangeReplaceableRandomAccessSlice",
    b"RangeReplaceableSlice",
    b"Repeat",
    b"Repeated",
    b"ReversedCollection",
    b"ReversedIndex",
    b"ReversedRandomAccessCollection",
    b"ReversedRandomAccessIndex",
    b"Set",
    b"SetIndex",
    b"SetIterator",
    b"Slice",
    b"StaticString",
    b"StrideThrough",
    b"StrideThroughGenerator",
    b"StrideThroughIterator",
    b"StrideTo",
    b"StrideToGenerator",
    b"StrideToIterator",
    b"String",
    b"UInt",
    b"UInt16",
    b"UInt32",
    b"UInt64",
    b"UInt8",
    b"UTF16",
    b"UTF16View",
    b"UTF32",
    b"UTF8",
    b"UTF8View",
    b"UnfoldSequence",
    b"UnicodeScalar",
    b"UnicodeScalarView",
    b"Unmanaged",
    b"UnsafeBufferPointer",
    b"UnsafeBufferPointerGenerator",
    b"UnsafeBufferPointerIterator",
    b"UnsafeMutableBufferPointer",
    b"UnsafeMutablePointer",
    b"UnsafeMutableRawPointer",
    b"UnsafePointer",
    b"UnsafeRawPointer",
    b"Zip2Iterator",
    b"Zip2Sequence",
];

/// The words of `BuiltinTypesBuiltinStructTypeAt1`'s regex.
const BUILTIN_TYPES_BUILTIN_STRUCT_TYPE_AT1: &[&[u8]] = &[
    b"AnyBidirectionalIndex",
    b"AnyForwardCollection",
    b"AnyForwardIndex",
    b"AnyRandomAccessIndex",
    b"DictionaryGenerator",
    b"FilterCollection",
    b"FilterCollectionIndex",
    b"FilterGenerator",
    b"FilterSequence",
    b"LazyForwardCollection",
    b"MapCollection",
    b"MapGenerator",
    b"MapSequence",
    b"RawByte",
    b"ReverseCollection",
    b"ReverseIndex",
    b"ReverseRandomAccessCollection",
    b"ReverseRandomAccessIndex",
    b"SetGenerator",
    b"SinkOf",
    b"Zip2Generator",
];

impl Lexer<'_> {
    /// `\b(Managed((?:|Proto)Buffer)|NonObjectiveCBase|AnyGenerator)\b`, for
    /// `BuiltinTypesBuiltinClassType`.
    pub(in crate::swift) fn rx_builtin_types_builtin_class_type(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_CLASS_TYPE)
    }

    /// `\b(?:CommandLine|Process(?=\.))\b`, for
    /// `BuiltinTypesBuiltinEnumTypeAt0`.
    pub(in crate::swift) fn rx_builtin_types_builtin_enum_type_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.word_end(p);
        let word = self.text(p, end);
        (word == b"CommandLine" || (word == b"Process" && self.at(end) == b'.')).then_some(end)
    }

    /// `\bNever\b`, for `BuiltinTypesBuiltinEnumTypeAt1`.
    pub(in crate::swift) fn rx_builtin_types_builtin_enum_type_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.keyword(p, b"Never")
    }

    /// `\b(?:ImplicitlyUnwrappedOptional|Representation|MemoryLayout|FloatingPointClassification|SetIndexRepresentation|SetIteratorRepresentation|FloatingPointRoundingRule|UnicodeDecodingResult|Optional|DictionaryIndexRepresentation|AncestorRepresentation|DisplayStyle|PlaygroundQuickLook|Never|FloatingPointSign|Bit|DictionaryIteratorRepresentation)\b`,
    /// for `BuiltinTypesBuiltinEnumTypeAt2`.
    pub(in crate::swift) fn rx_builtin_types_builtin_enum_type_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_ENUM_TYPE_AT2)
    }

    /// `\b(?:MirrorDisposition|QuickLookObject)\b`, for
    /// `BuiltinTypesBuiltinEnumTypeAt3`.
    pub(in crate::swift) fn rx_builtin_types_builtin_enum_type_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_ENUM_TYPE_AT3)
    }

    /// `\b(?:…)\b`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinTypesBuiltinStructTypeAt0`.
    pub(in crate::swift) fn rx_builtin_types_builtin_struct_type_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_STRUCT_TYPE_AT0)
    }

    /// `\b(?:…)\b`, a long alternation that the word list of this
    /// matcher spells out, for `BuiltinTypesBuiltinStructTypeAt1`.
    pub(in crate::swift) fn rx_builtin_types_builtin_struct_type_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.listed(p, BUILTIN_TYPES_BUILTIN_STRUCT_TYPE_AT1)
    }
}
