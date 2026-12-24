//! Rust's chains, as the Rust edition's `pin` binding (E20) has them: the pin goes in as in a
//! Java chain, after the chain's last `.example(…)` or `.examples(…)`, else after the `for_all(…)`
//! line; and in a chain of steps on threads, after its `.threads(…)` line too, as
//! `.example([proptastic::thread(…), …])` is a method of the property `.threads(n)` makes, not of
//! the steps before it. Two more chains are refused, as a pin there wouldn't be the property's
//! alone: one inside a macro, a `macro_rules!` or a macro's call, whose tokens aren't code until
//! they're expanded, and one built outside the test function, in a helper every property that
//! calls it shares.
//!
//! Rust's code is rustfmt's, so the pin goes in as rustfmt would have it (decision 126): a chain
//! rustfmt kept on one line, `for_all(…).check(|x| {`, is broken first ([`one_line`]); the pin is
//! laid out as rustfmt lays a call, `.via(…)` on a line of its own ([`layout`]); and [`remove`]
//! finds it by its `.via(…)` and its tokens, wherever `cargo fmt` has moved it since ([`found`]).
//!
//! Where the chain is comes from reading the file up to its `for_all(`, as text: the brackets
//! open there, which of them a macro opened and which a function's body, with comments, strings,
//! raw strings, characters and lifetimes skipped. Never a parse.

use crate::{Chain, Pinned, Refused, character, inserted, via};

mod found;
mod layout;
mod one_line;

pub use found::{find, remove};

/// The call a Rust chain starts with.
pub const CALL: &str = "for_all";

/// The call that makes a property of steps one on threads, whose examples come after it.
const THREADS: &str = ".threads(";

/// `source` with `pin` inserted for the counterexample `id`, in the chain whose `for_all(` is on
/// line `at` (from 1), which the test function `function` builds, outside any macro.
pub fn insert(
    source: &str,
    at: usize,
    pin: &str,
    id: &str,
    function: &str,
) -> Result<Pinned, Refused> {
    if let Some(offset) = call_offset(source, at) {
        let within = within(&source[..offset]);
        if within.in_macro {
            return Err(Refused::InMacro);
        }
        if within.function.as_deref() != Some(function) {
            return Err(Refused::Elsewhere {
                function: function.to_string(),
                found: within.function,
            });
        }
    }
    let broken = one_line::broken(source, at);
    let chain = Chain {
        call: CALL,
        after: &[THREADS],
        examples: crate::EXAMPLES,
    };
    let source = broken.as_deref().unwrap_or(source);
    inserted(source, at, &chain, |indent| {
        layout::laid_out(pin, &via(id), indent)
    })
}

/// Where in `source` the `for_all(` on line `at` (from 1) starts, if that line has one.
fn call_offset(source: &str, at: usize) -> Option<usize> {
    let mut start = 0;
    for (index, line) in source.split_inclusive('\n').enumerate() {
        if index + 1 == at {
            return line.find(&format!("{CALL}(")).map(|within| start + within);
        }
        start += line.len();
    }
    None
}

/// What the code is in at a point: the innermost function whose body it's in, and whether a
/// macro's brackets are around it.
#[derive(Debug, PartialEq, Eq)]
struct Within {
    function: Option<String>,
    in_macro: bool,
}

/// What opened a bracket.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Frame {
    /// The body of the function named.
    Function(String),
    /// A macro's call, `assert!(`, or a `macro_rules!`'s body.
    Macro,
    Other,
}

/// A token, as far as telling a macro's brackets or a function's name needs: a name, with where
/// it ends; a `!`, with where it starts; anything else.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Name(String, usize),
    Bang(usize),
    Other,
}

/// The reading so far: the brackets open, the function whose `fn name` was read and whose body
/// hasn't opened yet, with how many brackets were open then, and the last three tokens.
#[derive(Debug)]
struct Scan {
    open: Vec<Frame>,
    signature: Option<(String, usize)>,
    last: [Token; 3],
}

/// What the end of `text` is within.
fn within(text: &str) -> Within {
    let mut scan = Scan {
        open: Vec::new(),
        signature: None,
        last: [Token::Other, Token::Other, Token::Other],
    };
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        at = scan.step(text, at, c);
    }
    let function = scan.open.iter().rev().find_map(|frame| match frame {
        Frame::Function(name) => Some(name.clone()),
        _ => None,
    });
    Within {
        function,
        in_macro: scan.open.contains(&Frame::Macro),
    }
}

impl Scan {
    /// Reads what starts at `at` in `text`, `c`, and says where the next thing starts. Comments,
    /// strings and characters are passed over as whitespace is: none comes between a macro's
    /// name and its `!`, or `fn` and the function's name.
    fn step(&mut self, text: &str, at: usize, c: char) -> usize {
        let rest = &text[at..];
        if let Some(skipped) = skipped(rest) {
            return at + skipped;
        }
        if c.is_alphabetic() || c == '_' {
            return at + self.word(rest, at);
        }
        match c {
            '(' | '[' | '{' => self.opened(c),
            ')' | ']' | '}' => {
                self.open.pop();
            }
            ';' => self.declared(),
            _ => {}
        }
        if !c.is_whitespace() {
            self.push(if c == '!' {
                Token::Bang(at)
            } else {
                Token::Other
            });
        }
        at + c.len_utf8()
    }

    /// A `;` at the depth a function's name was read at ends a declaration with no body, a
    /// trait's `fn deposit(&mut self);`.
    fn declared(&mut self) {
        if self.signature.as_ref().map(|(_, depth)| *depth) == Some(self.open.len()) {
            self.signature = None;
        }
    }

    /// Reads the word at the start of `rest`, at `at`: a raw string, or a name. A name after
    /// `fn` is a function's, whose body is the next `{` at the same depth.
    fn word(&mut self, rest: &str, at: usize) -> usize {
        if let Some(skipped) = raw_string(rest) {
            return skipped;
        }
        let length = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let name = &rest[..length];
        if matches!(&self.last[2], Token::Name(word, _) if word == "fn") {
            self.signature = Some((name.to_string(), self.open.len()));
        }
        self.push(Token::Name(name.to_string(), at + length));
        length
    }

    /// A bracket `c` opened: a function's body, a macro's, or another.
    fn opened(&mut self, c: char) {
        let frame = match self.signature.take() {
            Some((name, depth)) if c == '{' && depth == self.open.len() => Frame::Function(name),
            signature => {
                self.signature = signature;
                if self.macro_opens() {
                    Frame::Macro
                } else {
                    Frame::Other
                }
            }
        };
        self.open.push(frame);
    }

    /// Whether a bracket opening now is a macro's: a name then `!` before it, `assert!(` or
    /// `tests! {`, with nothing between the name and the `!`, which tells it from `if !(…)`; or
    /// `macro_rules! name`.
    fn macro_opens(&self) -> bool {
        match &self.last {
            [_, Token::Name(_, end), Token::Bang(bang)] => end == bang,
            [Token::Name(word, _), Token::Bang(_), Token::Name(..)] => word == "macro_rules",
            _ => false,
        }
    }

    fn push(&mut self, token: Token) {
        self.last.rotate_left(1);
        self.last[2] = token;
    }
}

/// How long the comment, string or character `rest` starts with is, if it starts with one. A `'`
/// that starts no character starts a lifetime or a label, which is read as a name after it.
fn skipped(rest: &str) -> Option<usize> {
    if rest.starts_with("//") {
        return Some(rest.find('\n').unwrap_or(rest.len()));
    }
    if rest.starts_with("/*") {
        return Some(block_comment(rest));
    }
    if let Some(text) = rest.strip_prefix('"') {
        return Some(1 + string_end(text));
    }
    if let Some(after) = rest.strip_prefix('\'') {
        if !character(rest) {
            return Some(1);
        }
        // An escape's character is ASCII, `'\''` or `'\u{2a}'`; one character may be wider.
        let from = match after.chars().next() {
            Some('\\') => 3,
            first => 1 + first.map_or(0, char::len_utf8),
        };
        let closing = rest.get(from..).and_then(|after| after.find('\''));
        return Some(closing.map_or(rest.len(), |closing| from + closing + 1));
    }
    None
}

/// How long the block comment `rest` starts with is, comments nested in it too.
fn block_comment(rest: &str) -> usize {
    let mut depth = 0usize;
    let mut at = 0;
    while let Some(c) = rest[at..].chars().next() {
        if rest[at..].starts_with("/*") {
            depth += 1;
            at += 2;
        } else if rest[at..].starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += c.len_utf8();
        }
    }
    at
}

/// How far into `rest`, a string's text after its opening `"`, its closing `"` ends.
fn string_end(rest: &str) -> usize {
    let mut escaped = false;
    for (at, c) in rest.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return at + 1,
            _ => {}
        }
    }
    rest.len()
}

/// How long the raw string `rest` starts with is, `r"…"`, `r#"…"#`, `br"…"` or `cr"…"`, if it
/// starts with one; and a byte or C string, `b"…"` or `c"…"`, likewise.
fn raw_string(rest: &str) -> Option<usize> {
    let prefix = ["br", "cr", "r", "b", "c"]
        .into_iter()
        .find(|prefix| rest.starts_with(prefix))?;
    let after = &rest[prefix.len()..];
    if !prefix.ends_with('r') {
        return after
            .starts_with('"')
            .then(|| prefix.len() + 1 + string_end(&after[1..]));
    }
    let hashes = after.len() - after.trim_start_matches('#').len();
    let opened = after[hashes..].strip_prefix('"')?;
    let closing = format!("\"{}", "#".repeat(hashes));
    let length = opened
        .find(&closing)
        .map_or(opened.len(), |at| at + closing.len());
    Some(prefix.len() + hashes + 1 + length)
}

/// The pieces of `text` from `at` on, in order, each with where it starts: a comment, a string, a
/// raw or byte string, a character, a word (a name or a number), or one other character. A `'`
/// that starts no character is a piece of its own, and the lifetime's name a word after it.
pub(crate) fn pieces(text: &str, at: usize) -> impl Iterator<Item = (usize, &str)> {
    let mut at = at;
    std::iter::from_fn(move || {
        let rest = text.get(at..).filter(|rest| !rest.is_empty())?;
        let length = piece_length(rest);
        let piece = (at, &rest[..length]);
        at += length;
        Some(piece)
    })
}

/// How long the piece `rest` starts with is, as [`pieces`] reads it.
fn piece_length(rest: &str) -> usize {
    if let Some(skipped) = skipped(rest) {
        return skipped;
    }
    let first = rest.chars().next().map_or(1, char::len_utf8);
    if !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return first;
    }
    raw_string(rest).unwrap_or_else(|| {
        rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len())
    })
}

/// Whether `piece` is a comment.
pub(crate) fn comment(piece: &str) -> bool {
    piece.starts_with("//") || piece.starts_with("/*")
}

#[cfg(test)]
mod tests;
