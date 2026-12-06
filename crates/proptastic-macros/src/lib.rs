//! The derives and attributes `proptastic` re-exports: `#[derive(SourceForm)]` now, and
//! `#[derive(Arbitrary)]` and `#[step_builder]` as their slices land. Users depend on
//! `proptastic`, never on this crate.
//!
//! The derive reads the item straight from its tokens, with no parser crate, so it costs almost
//! nothing to compile. The tokens are copied into trees of its own first, and everything after
//! that is plain code over them that the crate's own tests run, as a proc-macro's API works only
//! inside the compiler.

use proc_macro::{Delimiter, TokenStream, TokenTree};

mod source_form;
mod tree;

use tree::{Delim, Tree};

/// Derives `SourceForm` for a struct or an enum: a value is written as the literal that builds
/// it, `Order { held: 0_i64, quantity: 1_u32 }`, `Point(1_i64, 2_i64)` or `Side::Buy`, and shown
/// to people the same way with its numbers as written, `Order { held: 0, quantity: 1 }`. Each
/// field's type must be a `SourceForm` too. A generic type isn't taken yet: write its
/// `SourceForm` by hand.
#[proc_macro_derive(SourceForm)]
pub fn derive_source_form(input: TokenStream) -> TokenStream {
    let code = source_form::derive(&trees(input)).unwrap_or_else(|why| refused(&why));
    // The code written is always Rust; were it not, the item would fail to compile anyway.
    code.parse().unwrap_or_default()
}

/// A compile error saying `why`.
fn refused(why: &str) -> String {
    format!("::core::compile_error!({why:?});")
}

/// The tokens, as trees the derive reads.
fn trees(input: TokenStream) -> Vec<Tree> {
    input.into_iter().map(tree).collect()
}

fn tree(token: TokenTree) -> Tree {
    match token {
        TokenTree::Ident(ident) => Tree::Ident(ident.to_string()),
        TokenTree::Punct(punct) => Tree::Punct(punct.as_char()),
        TokenTree::Literal(literal) => Tree::Literal(literal.to_string()),
        TokenTree::Group(group) => {
            let delim = match group.delimiter() {
                Delimiter::Parenthesis => Delim::Paren,
                Delimiter::Brace => Delim::Brace,
                Delimiter::Bracket => Delim::Bracket,
                Delimiter::None => Delim::None,
            };
            Tree::Group(delim, trees(group.stream()))
        }
    }
}
