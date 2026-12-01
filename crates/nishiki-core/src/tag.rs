//! Shared frame-rule tag primitives and [`frame_rules!`] macro.
//!
//! Each lexer owns a distinct high-byte range in `Frame::rule`.
//! Byte `0x10` is reserved here for the `TextMate` engine.

/// The bits of a frame code that name the variant within a lexer's enum;
/// the bits above them hold the lexer's tag.
pub const RULE_MASK: u16 = 0x00ff;

/// The frame tag reserved for the `TextMate` engine.
pub const TEXTMATE: u16 = 0x1000;

/// Declares a lexer's frame rules: a fieldless enum tagged with `$tag`.
#[macro_export]
#[doc(hidden)]
macro_rules! frame_rules {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident: $tag:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident,
            )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
        }

        impl $name {
            /// Every variant, in code order.
            $vis const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The variant as a frame stores it: the lexer's tag in the high
            /// byte, the variant's position in the low one.
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
            )]
            $vis const fn code(self) -> u16 {
                $tag | self as u16
            }

            /// The variant a frame's code names, or the first variant for a
            /// code that is not this lexer's.
            $vis fn from_code(code: u16) -> $name {
                const TOP: $name = $name::ALL[0];
                if code & !$crate::__internal::tag::RULE_MASK != $tag {
                    return TOP;
                }
                $name::ALL
                    .get(usize::from(code & $crate::__internal::tag::RULE_MASK))
                    .copied()
                    .unwrap_or(TOP)
            }
        }

        #[cfg(test)]
        mod frame_rules_round_trip {
            use super::$name;

            #[test]
            fn every_rule_survives_its_code() {
                for (index, &rule) in $name::ALL.iter().enumerate() {
                    let code = rule.code();
                    assert_eq!(
                        usize::from(code & $crate::__internal::tag::RULE_MASK),
                        index,
                        "{rule:?}"
                    );
                    assert_eq!($name::from_code(code), rule);
                }
                assert_eq!($name::from_code(0), $name::ALL[0]);
            }
        }
    };
}
