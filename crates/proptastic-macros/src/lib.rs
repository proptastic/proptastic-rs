//! The derives and attributes `proptastic` re-exports: `#[derive(SourceForm)]`,
//! `#[derive(Arbitrary)]` and `#[step_builder]`. Users depend on `proptastic`, never on this crate.
//!
//! The derive reads the item straight from its tokens, with no parser crate, so it costs almost
//! nothing to compile. The tokens are copied into trees of its own first, and everything after
//! that is plain code over them that the crate's own tests run, as a proc-macro's API works only
//! inside the compiler.

// On docs.rs (`--cfg docsrs`, nightly): an item only some systems or features have says which.
#![cfg_attr(docsrs, feature(doc_cfg))]

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

mod arbitrary;
mod handles;
mod source_form;
mod step_builder;
mod step_sources;
mod tree;

use tree::{Delim, Tree};

/// Derives `Arbitrary` for a struct or an enum: a struct drawn field by field in the order
/// declared, each by its type, and an enum as a `one_of` of its variants in the order declared,
/// the first the simplest, each as likely as another unless `#[proptastic(weighted = 3)]` on the
/// variant says. Each of a struct's fields gets a token, an associated constant named as the
/// field in upper snake case, `Trade::QUANTITY`, or `Pair::_0` by its place, with the field's
/// visibility, for `any::<Trade>().with(Trade::QUANTITY, …)`. Each field's type must be
/// `Arbitrary` too. A generic type isn't taken yet: write its `Arbitrary` by hand.
#[proc_macro_derive(Arbitrary, attributes(proptastic))]
pub fn derive_arbitrary(input: TokenStream) -> TokenStream {
    let code = arbitrary::derive(&trees(input)).unwrap_or_else(|why| refused(&why));
    // The code written is always Rust; were it not, the item would fail to compile anyway.
    code.parse().unwrap_or_default()
}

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

/// Makes typed steps of a trait's methods: `BankingSteps` beside `trait Banking`, a typed method
/// for each step, and `BankingStep`, a function for each that pins it. Each required method that
/// takes `&mut self` or `&self` is a step; one that can't be is a compile error at its tokens,
/// saying why.
#[proc_macro_attribute]
pub fn step_builder(attribute: TokenStream, item: TokenStream) -> TokenStream {
    let attribute_trees = trees(attribute.clone());
    let item_trees = trees(item.clone());
    let mut out = without_handles(item.clone());
    match step_builder::build(&attribute_trees, &item_trees) {
        // The code written is always Rust; were it not, the trait's uses would fail to compile.
        Ok(code) => out.extend(code.parse::<TokenStream>().unwrap_or_default()),
        Err(refusals) => {
            for refusal in refusals {
                let span = refusal
                    .at
                    .and_then(|at| {
                        span_of(&attribute, &attribute_trees, at)
                            .or_else(|| span_of(&item, &item_trees, at))
                    })
                    .unwrap_or_else(Span::call_site);
                out.extend(refused_at(span, &refusal.why));
            }
        }
    }
    out
}

/// `stream` without its `#[handle(…)]` attributes, at any depth: the step builder reads them, and
/// they're no attribute the compiler knows. Every other token keeps its span.
fn without_handles(stream: TokenStream) -> TokenStream {
    let mut out = Vec::new();
    let mut tokens = stream.into_iter().peekable();
    while let Some(token) = tokens.next() {
        let handle = matches!(&token, TokenTree::Punct(hash) if hash.as_char() == '#')
            && matches!(tokens.peek(), Some(TokenTree::Group(group)) if is_handle(group));
        if handle {
            tokens.next();
            continue;
        }
        out.push(match token {
            TokenTree::Group(group) => {
                let mut kept = Group::new(group.delimiter(), without_handles(group.stream()));
                kept.set_span(group.span());
                TokenTree::Group(kept)
            }
            other => other,
        });
    }
    out.into_iter().collect()
}

/// Whether `group` is the brackets of a `#[handle(…)]`.
fn is_handle(group: &Group) -> bool {
    group.delimiter() == Delimiter::Bracket
        && matches!(group.stream().into_iter().next(), Some(TokenTree::Ident(word)) if word.to_string() == "handle")
}

/// The span of the token in `stream` that `target` was copied from, as [`trees`] copied `trees`
/// from it.
fn span_of(stream: &TokenStream, trees: &[Tree], target: &Tree) -> Option<Span> {
    stream
        .clone()
        .into_iter()
        .zip(trees)
        .find_map(|(token, tree)| match (&token, tree) {
            _ if std::ptr::eq(tree, target) => Some(token.span()),
            (TokenTree::Group(group), Tree::Group(_, inner)) => {
                span_of(&group.stream(), inner, target)
            }
            _ => None,
        })
}

/// A compile error saying `why`, at `span`: `::core::compile_error!("…")`.
fn refused_at(span: Span, why: &str) -> TokenStream {
    let mut message = Literal::string(why);
    message.set_span(span);
    let punct = |c: char, spacing: Spacing| {
        let mut punct = Punct::new(c, spacing);
        punct.set_span(span);
        TokenTree::Punct(punct)
    };
    let mut group = Group::new(Delimiter::Parenthesis, TokenTree::Literal(message).into());
    group.set_span(span);
    [
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        TokenTree::Ident(Ident::new("core", span)),
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        TokenTree::Ident(Ident::new("compile_error", span)),
        punct('!', Spacing::Alone),
        TokenTree::Group(group),
        punct(';', Spacing::Alone),
    ]
    .into_iter()
    .collect()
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
