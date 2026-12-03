//! Static keyword and function-name alternations matched in Less rules.

/// Alignment keywords matched by `PropertyValueConstantsAt0`.
pub(super) const ALIGN_KEYWORDS: &[&[u8]] = &[
    b"flex-start",
    b"flex-end",
    b"start",
    b"end",
    b"space-between",
    b"space-around",
    b"space-evenly",
    b"stretch",
    b"baseline",
    b"safe",
    b"unsafe",
    b"legacy",
    b"anchor-center",
    b"first",
    b"last",
    b"self-start",
    b"self-end",
];

/// Baseline alignment keywords matched by `PropertyValueConstantsAt1`.
pub(super) const BASELINE_KEYWORDS: &[&[u8]] = &[
    b"text-before-edge",
    b"before-edge",
    b"middle",
    b"central",
    b"text-after-edge",
    b"after-edge",
    b"ideographic",
    b"alphabetic",
    b"hanging",
    b"mathematical",
    b"top",
    b"center",
    b"bottom",
];

/// CSS-wide keywords matched by `GlobalPropertyValues`.
pub(super) const GLOBAL_KEYWORDS: &[&[u8]] =
    &[b"initial", b"inherit", b"unset", b"revert-layer", b"revert"];

/// Color space functions matched by `ColorFunctionsAt1`.
pub(super) const COLOR_SPACE_FUNCTIONS: &[&[u8]] =
    &[b"hsla", b"hsl", b"hwb", b"oklab", b"oklch", b"lab", b"lch"];

/// Color blend functions matched by `LessColorBlendFunctionsAt0`.
pub(super) const COLOR_BLEND_FUNCTIONS: &[&[u8]] = &[
    b"multiply",
    b"screen",
    b"overlay",
    b"softlight",
    b"hardlight",
    b"difference",
    b"exclusion",
    b"negation",
    b"average",
];

/// Color channel functions matched by `LessColorChannelFunctionsAt0`.
pub(super) const COLOR_CHANNEL_FUNCTIONS: &[&[u8]] = &[
    b"hue",
    b"saturation",
    b"lightness",
    b"hsvhue",
    b"hsvsaturation",
    b"hsvvalue",
    b"red",
    b"green",
    b"blue",
    b"alpha",
    b"luma",
    b"luminance",
];

/// Color operation functions matched by `LessColorOperationFunctionsAt2`.
pub(super) const COLOR_OPERATION_FUNCTIONS: &[&[u8]] = &[
    b"desaturate",
    b"saturate",
    b"lighten",
    b"darken",
    b"fadein",
    b"fadeout",
];

/// Unary math functions matched by `LessMathFunctionsAt0`.
pub(super) const MATH_FUNCTIONS: &[&[u8]] = &[
    b"ceil",
    b"floor",
    b"percentage",
    b"round",
    b"sqrt",
    b"abs",
    b"asin",
    b"acos",
    b"atan",
    b"sin",
    b"cos",
    b"tan",
];

/// Units accepted by `convert()` and `unit()`.
pub(super) const CONVERSION_UNITS: &[&[u8]] = &[
    b"cm", b"mm", b"m", b"in", b"pc", b"pt", b"px", b"ms", b"s", b"grad", b"rad", b"deg", b"turn",
    b"%", b"rem", b"em", b"ex", b"ch",
];

/// Less predicate functions matched by `LessTypeFunctionsAt0`.
pub(super) const TYPE_FUNCTIONS: &[&[u8]] = &[
    b"isnumber",
    b"isstring",
    b"iscolor",
    b"iskeyword",
    b"isurl",
    b"ispixel",
    b"isem",
    b"ispercentage",
    b"isruleset",
];

/// Shape position keywords matched by `ShapeFunctionsAt2At0At1`.
pub(super) const SHAPE_POSITIONS: &[&[u8]] = &[
    b"top",
    b"right",
    b"bottom",
    b"left",
    b"center",
    b"closest-side",
    b"farthest-side",
];

/// Step position keywords matched by `StepsFunctionAt0`.
pub(super) const STEP_POSITIONS: &[&[u8]] = &[
    b"jump-start",
    b"jump-end",
    b"jump-none",
    b"jump-both",
    b"start",
    b"end",
];

/// Counter symbol systems matched by `SymbolsFunctionAt0At0`.
pub(super) const SYMBOL_SYSTEMS: &[&[u8]] =
    &[b"cyclic", b"numeric", b"alphabetic", b"symbolic", b"fixed"];

/// Rotation and skew transform functions matched by `TransformFunctionsAt3`.
pub(super) const ROTATE_SKEW_FUNCTIONS: &[&[u8]] = &[
    b"rotateX", b"rotateY", b"rotateZ", b"rotate", b"skewX", b"skewY",
];

/// Basic CSS named colors matched by `ColorValuesAt4`.
pub(super) const BASIC_COLORS: &[&[u8]] = &[
    b"aqua", b"black", b"blue", b"fuchsia", b"gray", b"green", b"lime", b"maroon", b"navy",
    b"olive", b"orange", b"purple", b"red", b"silver", b"teal", b"white", b"yellow",
];

/// Animation direction keywords matched by `PropertyValueConstantsAt6`.
pub(super) const ANIMATION_DIRECTIONS: &[&[u8]] =
    &[b"normal", b"alternate-reverse", b"alternate", b"reverse"];

/// Easing timing functions matched by `PropertyValueConstantsAt11`.
pub(super) const TIMING_FUNCTIONS: &[&[u8]] = &[
    b"linear",
    b"ease-in-out",
    b"ease-in",
    b"ease-out",
    b"ease",
    b"step-start",
    b"step-end",
];

/// Radial gradient extent and position keywords matched by
/// `GradientFunctionsAt1At0At7`.
pub(super) const RADIAL_POSITIONS: &[&[u8]] = &[
    b"top",
    b"right",
    b"bottom",
    b"left",
    b"center",
    b"farthest-corner",
    b"farthest-side",
    b"closest-corner",
    b"closest-side",
];

/// Filter functions matched by `FilterFunctionsAt2`.
pub(super) const FILTER_FUNCTIONS: &[&[u8]] = &[
    b"brightness",
    b"contrast",
    b"grayscale",
    b"invert",
    b"opacity",
    b"saturate",
    b"sepia",
];

/// Tree-structural `:nth-*` pseudo-classes matched by `PseudoSelectorsAt3`.
pub(super) const NTH_PSEUDOS: &[&[u8]] = &[
    b"nth-last-child",
    b"nth-last-of-type",
    b"nth-child",
    b"nth-of-type",
];

/// Functional selector pseudo-classes matched by `PseudoSelectorsAt4`.
pub(super) const SELECTOR_PSEUDOS: &[&[u8]] =
    &[b"host-context", b"host", b"has", b"is", b"not", b"where"];

/// Container query features matched by `AtContainerAt0At0At1At0`.
pub(super) const CONTAINER_FEATURES: &[&[u8]] = &[
    b"aspect-ratio",
    b"block-size",
    b"height",
    b"inline-size",
    b"orientation",
    b"width",
];

/// Less `@import` option keywords matched by `AtImportAt3At0`.
pub(super) const IMPORT_OPTIONS: &[&[u8]] = &[
    b"reference",
    b"inline",
    b"less",
    b"css",
    b"once",
    b"multiple",
    b"optional",
];

/// Transition property names matched by `RuleListBodyAt5At8`.
pub(super) const TRANSITION_PROPERTIES: &[&[u8]] = &[
    b"transition-property",
    b"transition-duration",
    b"transition-delay",
    b"transition-timing-function",
    b"transition",
];

/// Keywords accepted by `will-change` matched by `RuleListBodyAt5At10At1`.
pub(super) const WILL_CHANGE_KEYWORDS: &[&[u8]] = &[
    b"unset",
    b"initial",
    b"inherit",
    b"will-change",
    b"auto",
    b"scroll-position",
    b"contents",
];
