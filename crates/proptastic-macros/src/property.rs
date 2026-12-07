//! `#[proptastic::property]`: the draws named by the check closure's pattern, read as the test is
//! compiled, since a closure's parameter names can't be read when it runs (E8, decision 141).
//! `|sku|` names the one draw `sku`; `|(sku, quantity)|` names each part of a tuple of draws;
//! a part that isn't a plain name, `_`, `&x` or `Line { .. }`, names nothing.
//!
//! This is the plain code over [`Tree`]s that says what a `.check(…)` names; `lib.rs` walks the
//! compiler's tokens, keeping their spans, and puts `.draw_names(&[…])` before each such
//! `.check(…)`, so the test expands to the fluent calls it was written as, with one more.

use crate::tree::{Delim, Tree, split_commas};

/// The methods whose closure's pattern names the draws: `check`, and `check_async` for when an
/// async check comes (R36), which needs nothing more here.
pub(crate) const CHECKS: [&str; 2] = ["check", "check_async"];

/// What a test function's tokens are, for the attribute: one, or why the attribute can't go on
/// them.
pub(crate) fn refusal(attribute: &[Tree], item: &[Tree]) -> Option<&'static str> {
    if !attribute.is_empty() {
        return Some(
            "#[proptastic::property] takes no arguments: name a draw with .named(\"…\") on its \
             domain",
        );
    }
    let function = item.iter().any(|tree| tree.is_ident("fn"))
        && matches!(item.last(), Some(Tree::Group(Delim::Brace, _)));
    (!function).then_some(
        "#[proptastic::property] goes on a test function, whose .check(|…| …) closures it reads \
         the draws' names from",
    )
}

/// The draws a `.check(…)`'s arguments name, one for each part of the closure's pattern, none
/// where a part isn't a plain name; nothing when the argument isn't a closure written there.
pub(crate) fn names(arguments: &[Tree]) -> Option<Vec<Option<String>>> {
    let parameters = parameters(arguments)?;
    match split_commas(parameters).as_slice() {
        [pattern] => Some(pattern_names(untyped(pattern))),
        _ => None,
    }
}

/// The tokens between a closure's bars, after `move` or `async`, as `.check(…)`'s only argument.
fn parameters(arguments: &[Tree]) -> Option<&[Tree]> {
    let mut rest = arguments;
    while let [word, after @ ..] = rest {
        if !(word.is_ident("move") || word.is_ident("async")) {
            break;
        }
        rest = after;
    }
    let [bar, after @ ..] = rest else {
        return None;
    };
    if !bar.is_punct('|') {
        return None;
    }
    let end = after.iter().position(|tree| tree.is_punct('|'))?;
    Some(&after[..end])
}

/// `pattern` without the type after it: `sku` of `sku: String`, never a path's `::`.
fn untyped(pattern: &[Tree]) -> &[Tree] {
    let colon = (0..pattern.len()).find(|&at| {
        let colon = |at: usize| pattern.get(at).is_some_and(|tree| tree.is_punct(':'));
        colon(at) && !colon(at + 1) && !(at > 0 && colon(at - 1))
    });
    colon.map_or(pattern, |at| &pattern[..at])
}

/// The names a pattern gives the draws: a tuple's, one for each part, else its own.
fn pattern_names(pattern: &[Tree]) -> Vec<Option<String>> {
    match pattern {
        [Tree::Group(Delim::Paren, parts)] => {
            split_commas(parts).into_iter().map(binding).collect()
        }
        _ => vec![binding(pattern)],
    }
}

/// The name `pattern` binds, if it's a plain one: `sku`, `mut sku`, `ref sku`, `sku @ …`; none for
/// `_` or anything else.
fn binding(pattern: &[Tree]) -> Option<String> {
    let mut rest = pattern;
    while let [word, after @ ..] = rest {
        if !(word.is_ident("ref") || word.is_ident("mut")) {
            break;
        }
        rest = after;
    }
    let (Tree::Ident(name), after) = rest.split_first()? else {
        return None;
    };
    let bound = after.is_empty() || after[0].is_punct('@');
    let name = name.strip_prefix("r#").unwrap_or(name);
    (bound && name != "_").then(|| name.to_string())
}

/// `.draw_names(&[…])`, which a `.check(…)` naming `names` follows: each name a string, or
/// `None`.
pub(crate) fn draw_names(names: &[Option<String>]) -> String {
    let each: Vec<String> = names
        .iter()
        .map(|name| match name {
            Some(name) => format!("::core::option::Option::Some({name:?})"),
            None => "::core::option::Option::None".to_string(),
        })
        .collect();
    format!(".draw_names(&[{}])", each.join(", "))
}

/// What the test's body starts with when it names a draw: the fallback a receiver that isn't a
/// property takes, so its `.check(…)` compiles as it did.
pub(crate) const FALLBACK: &str = "#[allow(unused_imports)] use ::proptastic::DrawNames as _;";

#[cfg(test)]
mod tests;
