//! [`Tree`], a token as the derives read it: copied out of the compiler's tokens, so the code that
//! reads an item runs in a plain test too.

/// A token, or a group of them in brackets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Tree {
    Ident(String),
    Punct(char),
    Literal(String),
    Group(Delim, Vec<Tree>),
}

/// A group's brackets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delim {
    Paren,
    Brace,
    Bracket,
    /// An invisible group, as a macro's `$ty` hands one over.
    None,
}

impl Tree {
    /// Whether this is the punctuation `c`.
    pub(crate) fn is_punct(&self, c: char) -> bool {
        matches!(self, Tree::Punct(p) if *p == c)
    }

    /// Whether this is the word `word`.
    pub(crate) fn is_ident(&self, word: &str) -> bool {
        matches!(self, Tree::Ident(ident) if ident == word)
    }
}

/// `trees` split at the commas outside angle brackets, an empty last part dropped. The `>` of an
/// arrow, `Box<dyn Fn(u8) -> u8>`, closes none.
pub(crate) fn split_commas(trees: &[Tree]) -> Vec<&[Tree]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut angles = 0_i32;
    for (index, tree) in trees.iter().enumerate() {
        let arrow = index > 0 && trees[index - 1].is_punct('-');
        if tree.is_punct('<') {
            angles += 1;
        } else if tree.is_punct('>') && !arrow {
            angles -= 1;
        } else if tree.is_punct(',') && angles == 0 {
            parts.push(&trees[start..index]);
            start = index + 1;
        }
    }
    if start < trees.len() {
        parts.push(&trees[start..]);
    }
    parts
}

/// `trees` without the attributes and the visibility in front: `#[…]`, `pub`, `pub(crate)`.
pub(crate) fn unadorned(trees: &[Tree]) -> &[Tree] {
    let mut rest = trees;
    while let [hash, Tree::Group(Delim::Bracket, _), after @ ..] = rest {
        if !hash.is_punct('#') {
            break;
        }
        rest = after;
    }
    match rest {
        [vis, Tree::Group(Delim::Paren, _), after @ ..] if vis.is_ident("pub") => after,
        [vis, after @ ..] if vis.is_ident("pub") => after,
        _ => rest,
    }
}

/// `trees` written as source reads them: `Vec<u32>`, `HashMap<u32, String>`, `&'static str`.
pub(crate) fn written(trees: &[Tree]) -> String {
    let mut out = String::new();
    let mut last: Option<&Tree> = None;
    for tree in trees {
        let spaced = matches!(
            (last, tree),
            (Some(Tree::Punct(',' | ';')), _)
                | (
                    Some(Tree::Ident(_) | Tree::Literal(_)),
                    Tree::Ident(_) | Tree::Literal(_)
                )
        );
        if spaced {
            out.push(' ');
        }
        match tree {
            Tree::Ident(text) | Tree::Literal(text) => out.push_str(text),
            Tree::Punct(c) => out.push(*c),
            Tree::Group(delim, inner) => {
                let (open, close) = match delim {
                    Delim::Paren => ("(", ")"),
                    Delim::Brace => ("{", "}"),
                    Delim::Bracket => ("[", "]"),
                    Delim::None => ("", ""),
                };
                out.push_str(&format!("{open}{}{close}", written(inner)));
            }
        }
        last = Some(tree);
    }
    out
}

/// Source text as trees, for the tests: words, numbers, punctuation and brackets.
#[cfg(test)]
pub(crate) fn lexed(text: &str) -> Vec<Tree> {
    let mut chars = text.chars().peekable();
    lexed_until(&mut chars, None)
}

#[cfg(test)]
fn lexed_until(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    end: Option<char>,
) -> Vec<Tree> {
    let mut out = Vec::new();
    while let Some(c) = chars.next() {
        if Some(c) == end {
            break;
        }
        let group = match c {
            '(' => Some((Delim::Paren, ')')),
            '{' => Some((Delim::Brace, '}')),
            '[' => Some((Delim::Bracket, ']')),
            _ => None,
        };
        if let Some((delim, close)) = group {
            out.push(Tree::Group(delim, lexed_until(chars, Some(close))));
        } else if c == '"' {
            let text: String = chars.by_ref().take_while(|&next| next != '"').collect();
            out.push(Tree::Literal(format!("\"{text}\"")));
        } else if c.is_alphanumeric() || c == '_' {
            let mut word = c.to_string();
            while let Some(&next) = chars.peek().filter(|n| n.is_alphanumeric() || **n == '_') {
                word.push(next);
                chars.next();
            }
            let number = c.is_ascii_digit();
            out.push(if number {
                Tree::Literal(word)
            } else {
                Tree::Ident(word)
            });
        } else if !c.is_whitespace() {
            out.push(Tree::Punct(c));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commas_inside_angle_brackets_don_t_split() {
        let trees = lexed("a: HashMap<u8, u8>, b: u8,");
        let parts: Vec<String> = split_commas(&trees).into_iter().map(written).collect();
        assert_eq!(parts, ["a:HashMap<u8, u8>", "b:u8"]);
        let arrows = lexed("f: Box<dyn Fn(u8) -> u8, u8>, g: u8");
        let parts: Vec<String> = split_commas(&arrows).into_iter().map(written).collect();
        assert_eq!(parts, ["f:Box<dyn Fn(u8)->u8, u8>", "g:u8"]);
    }

    #[test]
    fn attributes_and_visibility_are_left_out() {
        let trees = lexed("#[doc = 1] #[serde] pub(crate) held: u8");
        assert_eq!(written(unadorned(&trees)), "held:u8");
        assert_eq!(written(unadorned(&lexed("pub u8"))), "u8");
        assert_eq!(written(unadorned(&lexed("# u8"))), "#u8");
        assert_eq!(written(unadorned(&lexed("x [y] u8"))), "x[y]u8");
        assert_eq!(written(unadorned(&lexed("u8"))), "u8");
    }

    #[test]
    fn a_type_is_written_as_source_reads_it() {
        assert_eq!(written(&lexed("Vec < u32 >")), "Vec<u32>");
        assert_eq!(written(&lexed("& 'static str")), "&'static str");
        assert_eq!(written(&lexed("[u8 ; 4]")), "[u8; 4]");
        assert_eq!(written(&lexed("(u8,u8)")), "(u8, u8)");
        assert_eq!(written(&lexed("{a}")), "{a}");
        assert_eq!(written(&lexed("dyn Debug")), "dyn Debug");
        assert_eq!(written(&lexed("4 u8")), "4 u8");
        assert_eq!(written(&[Tree::Group(Delim::None, lexed("u8"))]), "u8");
    }

    #[test]
    fn a_tree_knows_its_word_and_its_punctuation() {
        assert!(Tree::Punct(',').is_punct(','));
        assert!(!Tree::Punct(';').is_punct(','));
        assert!(!Tree::Ident(",".into()).is_punct(','));
        assert!(Tree::Ident("pub".into()).is_ident("pub"));
        assert!(!Tree::Ident("pubs".into()).is_ident("pub"));
        assert!(!Tree::Punct('p').is_ident("p"));
    }
}
