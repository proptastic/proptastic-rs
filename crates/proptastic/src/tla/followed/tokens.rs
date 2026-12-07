//! TLA+ source as tokens, comments blanked out first so every column stays where it was.

/// A token of a TLA+ expression, where it is in the source, and whether it's the first on its
/// line: TLA+ reads a bulleted `\/` list by its columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
    pub first: bool,
}

impl Token {
    pub(crate) fn is(&self, text: &str) -> bool {
        self.text == text
    }

    /// Whether it's a name: it starts with a letter or `_`.
    pub(crate) fn identifier(&self) -> bool {
        self.text
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
    }
}

/// The source with each comment's characters, all but its line breaks, turned to spaces: each
/// `(* … *)`, then each `\* …` to the end of its line.
pub(crate) fn uncommented(source: &str) -> String {
    let mut out: Vec<char> = source.chars().collect();
    let mut at = 0;
    while at + 1 < out.len() {
        let pair = (out[at], out[at + 1]);
        let end = match pair {
            ('(', '*') => (at + 2..out.len().saturating_sub(1))
                .find(|&close| out[close] == '*' && out[close + 1] == ')')
                .map(|close| close + 2),
            ('\\', '*') => Some(
                (at..out.len())
                    .find(|&end| out[end] == '\n')
                    .unwrap_or(out.len()),
            ),
            _ => None,
        };
        // What's blanked is spaces, read past one at a time.
        if let Some(end) = end {
            let blanked = out[at..end].iter_mut().filter(|c| **c != '\n');
            blanked.for_each(|c| *c = ' ');
        }
        at += 1;
    }
    out.into_iter().collect()
}

/// The operators of more than one character a token can be, longest first.
const OPERATORS: [&str; 5] = ["\\/", "/\\", "<<", ">>", "=="];

/// Every token of `source`, which has no comments; or, where a token would take no characters,
/// why it can't be read, naming the byte it stopped at.
pub(crate) fn of(source: &str) -> Result<Vec<Token>, String> {
    read(source, token_length)
}

/// Every token of `source`, each as long as `length` says: a token of no characters would leave
/// the reader where it was, taking that token for ever, so it ends the read, an error.
pub(super) fn read(source: &str, length: fn(&str) -> usize) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let (mut line, mut line_start, mut last_line) = (1, 0, 0);
    let mut at = 0;
    while let Some(c) = source[at..].chars().next() {
        if c == '\n' {
            line += 1;
            line_start = at + 1;
        }
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        let length = length(&source[at..]);
        if length == 0 {
            return Err(format!(
                "the spec can't be read past byte {at}, `{c}`: no token there takes a character"
            ));
        }
        tokens.push(Token {
            text: source[at..at + length].to_string(),
            start: at,
            end: at + length,
            line,
            column: at - line_start,
            first: line != last_line,
        });
        last_line = line;
        at += length;
    }
    Ok(tokens)
}

/// How long the token at the start of `rest` is: an operator, a `\` word, a name, digits, a string,
/// or one character.
fn token_length(rest: &str) -> usize {
    if let Some(operator) = OPERATORS
        .iter()
        .find(|operator| rest.starts_with(**operator))
    {
        return operator.len();
    }
    let word = |from: usize, inside: fn(char) -> bool| {
        rest[from..]
            .find(|c: char| !inside(c))
            .map_or(rest.len(), |end| from + end)
    };
    let first = rest.chars().next().unwrap_or(' ');
    // `\E`, `\in`: a backslash and the letters after it, or a backslash alone.
    if first == '\\' {
        return word(1, |c| c.is_ascii_alphabetic());
    }
    if first.is_ascii_alphabetic() || first == '_' {
        return word(0, |c| c.is_ascii_alphanumeric() || c == '_');
    }
    if first.is_ascii_digit() {
        return word(0, |c| c.is_ascii_digit());
    }
    if first == '"' {
        let mut escaped = false;
        let close = rest[1..].char_indices().find_map(|(at, c)| {
            let closes = c == '"' && !escaped;
            escaped = c == '\\' && !escaped;
            closes.then_some(at)
        });
        if let Some(close) = close {
            return close + 2;
        }
    }
    first.len_utf8()
}
