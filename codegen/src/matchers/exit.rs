//! Placeholder exit resolution for [`super::writer`].
//!
//! Each node emits an exit placeholder (`exit_with!` or `exit_unless!`) that
//! [`resolve`] rewrites into `return` for a function/closure or `break 'label`
//! for a labelled block.

use proc_macro2::{Group, Ident, Punct, Spacing, TokenStream, TokenTree};
use quote::{format_ident, quote};

/// The name of the placeholder macro that marks where code leaves its
/// context with a value.
const EXIT: &str = "exit_with";

/// The code that leaves the current context with `value`.
///
/// It stays a placeholder until [`resolve`] reads the context.
/// A function or a closure returns the value; a labelled block breaks with it.
pub(super) fn exit(value: &TokenStream) -> TokenStream {
    let name = format_ident!("{EXIT}");
    quote!(#name!(#value))
}

/// The code that leaves the current context with no match.
pub(super) fn fail() -> TokenStream {
    exit(&quote!(None))
}

/// The name of the placeholder macro that binds what an option contains, or
/// leaves the context with no match when it contains nothing.
const EXIT_UNLESS: &str = "exit_unless";

/// The statement that binds `pattern` to what `option` contains, or leaves the
/// current context with no match.
///
/// It stays a placeholder until [`resolve`] reads the context.
/// A function or a closure uses `?`; a labelled block breaks.
pub(super) fn bind_or_fail(pattern: &TokenStream, option: &Ident) -> TokenStream {
    let name = format_ident!("{EXIT_UNLESS}");
    quote!(#name!(#pattern, #option);)
}

/// The resolved form of a [`bind_or_fail`] placeholder whose arguments are
/// `arguments`: a pattern group, a comma, then the option.
fn resolve_bind(arguments: TokenStream, label: Option<&TokenStream>) -> TokenStream {
    let mut trees = arguments.into_iter();
    let pattern = trees.next();
    let option = trees.skip(1).collect::<TokenStream>();
    label.map_or_else(
        || quote!(let #pattern = #option?),
        |label| quote!(let Some(#pattern) = #option else { break #label None; }),
    )
}

/// `code` with each exit placeholder made a `return`, or a `break` to `label`.
///
/// Every context inside `code` resolved its own exits when it was written.
/// So each placeholder left in `code` leaves `code`'s own context.
pub(super) fn resolve(code: TokenStream, label: Option<&TokenStream>) -> TokenStream {
    let mut out = TokenStream::new();
    let mut trees = code.into_iter();
    while let Some(tree) = trees.next() {
        match tree {
            TokenTree::Ident(ident) if ident == EXIT => {
                let (_, value) = (trees.next(), trees.next());
                if let Some(TokenTree::Group(value)) = value {
                    let value = value.stream();
                    out.extend(label.map_or_else(
                        || quote!(return #value),
                        |label| quote!(break #label #value),
                    ));
                }
            }
            TokenTree::Ident(ident) if ident == EXIT_UNLESS => {
                let (_, arguments) = (trees.next(), trees.next());
                if let Some(TokenTree::Group(arguments)) = arguments {
                    out.extend(resolve_bind(arguments.stream(), label));
                }
            }
            TokenTree::Group(group) => {
                let mut resolved = Group::new(group.delimiter(), resolve(group.stream(), label));
                resolved.set_span(group.span());
                out.extend([TokenTree::Group(resolved)]);
            }
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => {
                out.extend([tree]);
            }
        }
    }
    out
}

/// Whether `code` contains an exit placeholder.
pub(super) fn has_exit(code: &TokenStream) -> bool {
    code.clone().into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == EXIT || ident == EXIT_UNLESS,
        TokenTree::Group(group) => has_exit(&group.stream()),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// Whether `code` contains a statement outside its groups: a `;`.
pub(super) fn has_statements(code: &TokenStream) -> bool {
    code.clone()
        .into_iter()
        .any(|tree| matches!(tree, TokenTree::Punct(punct) if punct.as_char() == ';'))
}

/// A block label made from `name`, such as `'behind3`.
pub(super) fn label(name: &Ident) -> TokenStream {
    let lifetime = Punct::new('\'', Spacing::Joint);
    quote!(#lifetime #name)
}
