//! `#[handle("account")]` in a `#[step_builder]` trait (decision 105): on a step's method, the
//! step keeps what the method returns; on one of its arguments, the step draws one the run kept
//! and hasn't dropped. The attribute is read here and taken out of the trait, as it's no
//! attribute of its own, and its mistakes are refused at its tokens.

use std::collections::{BTreeMap, HashSet};

use crate::step_builder::Refusal;
use crate::tree::{Delim, Tree, written};

/// The words Rust keeps for itself, strict and reserved: a handles' reference, `account(1)`, is a
/// function, so none can name one.
const KEYWORDS: [&str; 51] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual",
];

/// One `#[handle("…")]`: the handles' name, and its string's token.
#[derive(Debug)]
pub(crate) struct Marked<'a> {
    pub name: String,
    pub at: &'a Tree,
}

/// The attributes at the front of `trees`, each `#` and its brackets.
pub(crate) fn attributes(trees: &[Tree]) -> &[Tree] {
    let mut end = 0;
    while let [hash, Tree::Group(Delim::Bracket, _), ..] = &trees[end..] {
        if !hash.is_punct('#') {
            break;
        }
        end += 2;
    }
    &trees[..end]
}

/// The handles a `#[handle("…")]` among `attributes` names, if one is there, or why it can't be
/// read.
pub(crate) fn marked(attributes: &[Tree]) -> Option<Result<Marked<'_>, Refusal<'_>>> {
    attributes.iter().find_map(|attribute| match attribute {
        Tree::Group(Delim::Bracket, inner) => match inner.as_slice() {
            [word, rest @ ..] if word.is_ident("handle") => Some(named(word, rest)),
            _ => None,
        },
        _ => None,
    })
}

/// The name in `#[handle("account")]`, after its word, `handle`.
fn named<'a>(word: &'a Tree, rest: &'a [Tree]) -> Result<Marked<'a>, Refusal<'a>> {
    if let [Tree::Group(Delim::Paren, inner)] = rest {
        if let [at @ Tree::Literal(text)] = inner.as_slice() {
            if let Some(name) = text
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'))
            {
                return Ok(Marked {
                    name: name.to_string(),
                    at,
                });
            }
        }
    }
    Err(Refusal::at(
        word,
        "#[handle] takes the handles' name as a string: #[handle(\"account\")]",
    ))
}

/// The tokens of `trees` with each `#[handle(…)]` before them taken out: an argument's, `account:
/// AccountId`.
pub(crate) fn unmarked(trees: &[Tree]) -> &[Tree] {
    let front = attributes(trees);
    let handles = front
        .chunks(2)
        .all(|pair| matches!(pair, [_, Tree::Group(_, inner)] if inner.first().is_some_and(|word| word.is_ident("handle"))));
    if handles {
        &trees[front.len()..]
    } else {
        trees
    }
}

/// One place a trait names handles: the name, the type of the values, and the step it's on.
#[derive(Debug)]
pub(crate) struct Named<'a> {
    pub marked: Marked<'a>,
    pub ty: String,
}

/// Why the handles the trait names can't be, each at its name's token: a name that isn't a word a
/// number can follow, a keyword, a step's own name, or one with two types.
pub(crate) fn refused<'a>(named: &[Named<'a>], steps: &HashSet<String>) -> Vec<Refusal<'a>> {
    let mut types: BTreeMap<&str, &str> = BTreeMap::new();
    let mut refusals = Vec::new();
    for Named { marked, ty } in named {
        let name = marked.name.as_str();
        let why = if !is_word(name) {
            format!(
                "handles are named as a word a number can follow, such as \"account\": {:?}",
                name
            )
        } else if KEYWORDS.contains(&name) {
            format!("handles can't be called {name}: their reference, {name}(1), is a function")
        } else if steps.contains(name) {
            format!(
                "a step is called {name} too: the handles' reference, {name}(1), takes the step's name"
            )
        } else if let Some(other) = types.get(name).filter(|other| *other != ty) {
            format!("the handles {name:?} hold {other} and {ty}: give each name one type")
        } else {
            types.insert(name, ty);
            continue;
        };
        refusals.push(Refusal::at(marked.at, why));
    }
    refusals
}

/// The type a method returns, as written: the tokens after its `->`, up to a `where` or its end.
pub(crate) fn returned(rest: &[Tree]) -> String {
    let after = match rest {
        [dash, arrow, after @ ..] if dash.is_punct('-') && arrow.is_punct('>') => after,
        _ => return String::new(),
    };
    let end = after
        .iter()
        .position(|tree| tree.is_ident("where") || tree.is_punct(';'))
        .unwrap_or(after.len());
    written(&after[..end])
}

/// Whether `name` reads as one word with a number after it: a letter, then letters, digits or
/// underscores, not ending in a digit.
fn is_word(name: &str) -> bool {
    let mut characters = name.chars();
    let starts = characters.next().is_some_and(|c| c.is_ascii_alphabetic());
    let rest = characters.all(|c| c.is_ascii_alphanumeric() || c == '_');
    starts && rest && !name.ends_with(|c: char| c.is_ascii_digit())
}

/// `Banking` as a module's name, `banking`: snake case, `HTTPClient` as `http_client`.
pub(crate) fn snake(name: &str) -> String {
    let characters: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (index, &c) in characters.iter().enumerate() {
        let before = index.checked_sub(1).map(|at| characters[at]);
        let after = characters.get(index + 1);
        let starts_word = c.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_uppercase() && after.is_some_and(|after| after.is_lowercase()))
            });
        if starts_word {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

#[cfg(test)]
mod tests;
