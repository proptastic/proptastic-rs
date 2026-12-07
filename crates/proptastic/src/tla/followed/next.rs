//! A spec's next-state relation, in the one shape proptastic can add a history variable to:
//! actions joined by `\/`, each perhaps under `\E`. Each action, written again, also records
//! itself and its arguments in `last`. A bulleted `\/` list is read by its column, as TLA+ reads
//! it: a token that starts a line at or left of the list's column ends the list's item.

use super::tokens::Token;

/// Words that start an expression, never an action.
const KEYWORDS: [&str; 16] = [
    "IF",
    "THEN",
    "ELSE",
    "LET",
    "IN",
    "CASE",
    "OTHER",
    "UNCHANGED",
    "TRUE",
    "FALSE",
    "ENABLED",
    "CHOOSE",
    "EXCEPT",
    "DOMAIN",
    "SUBSET",
    "UNION",
];

/// The relation, or a part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Next {
    /// Any of several: `A \/ B`.
    Or(Vec<Next>),
    /// `\E o \in Orders : body`: the binders as the spec wrote them.
    Exists(String, Box<Next>),
    /// `Reserve(o)`, or `Write`: an action, and its arguments as the spec wrote them.
    Action(String, String),
}

impl Next {
    /// The relation written again, each action recording itself in `last`.
    pub(crate) fn followed(&self) -> String {
        match self {
            Self::Or(choices) => {
                let each: Vec<String> = choices.iter().map(Self::followed).collect();
                format!("({})", each.join(" \\/ "))
            }
            Self::Exists(binders, body) => format!("(\\E {binders} : {})", body.followed()),
            Self::Action(name, arguments) if arguments.is_empty() => {
                format!("({name} /\\ last' = <<\"{name}\">>)")
            }
            Self::Action(name, arguments) => {
                format!("({name}({arguments}) /\\ last' = <<\"{name}\", {arguments}>>)")
            }
        }
    }

    /// The actions it's made of, by name, in the order it has them.
    pub(crate) fn actions(&self) -> Vec<String> {
        match self {
            Self::Or(choices) => choices.iter().flat_map(Self::actions).collect(),
            Self::Exists(_, body) => body.actions(),
            Self::Action(name, _) => vec![name.clone()],
        }
    }
}

/// Reads a relation's tokens into [`Next`], or says where it isn't that shape.
pub(crate) struct Parser<'a> {
    source: &'a str,
    tokens: &'a [Token],
    at: usize,
}

/// The column a bulleted list's items end at; none outside one.
type Limit = Option<usize>;

impl<'a> Parser<'a> {
    pub(crate) fn new(source: &'a str, tokens: &'a [Token]) -> Self {
        Self {
            source,
            tokens,
            at: 0,
        }
    }

    /// The whole relation.
    pub(crate) fn parse(mut self) -> Result<Next, String> {
        let next = self.disjunction(None)?;
        if self.at < self.tokens.len() {
            return Err(self.unexpected());
        }
        Ok(next)
    }

    fn disjunction(&mut self, limit: Limit) -> Result<Next, String> {
        if self.peek_is("\\/") {
            return self.bullets(limit);
        }
        let mut choices = vec![self.term(limit)?];
        while self.peek_is("\\/") && !self.ends(limit) {
            self.at += 1;
            choices.push(self.term(limit)?);
        }
        Ok(one_or_all(choices))
    }

    /// `\/ A \/ B`, a bullet each, at the first bullet's column.
    fn bullets(&mut self, limit: Limit) -> Result<Next, String> {
        let column = self.tokens[self.at].column;
        let mut choices = Vec::new();
        loop {
            self.at += 1;
            choices.push(self.disjunction(Some(column))?);
            let bullet = self
                .tokens
                .get(self.at)
                .is_some_and(|token| token.is("\\/") && token.first && token.column == column);
            if !bullet {
                break;
            }
        }
        if self.ends(limit) {
            return Ok(one_or_all(choices));
        }
        Err(self.unexpected())
    }

    fn term(&mut self, limit: Limit) -> Result<Next, String> {
        if self.ends(limit) {
            return Err("Next ends where an action was expected".to_string());
        }
        let token = &self.tokens[self.at];
        if token.is("\\E") {
            self.at += 1;
            let binders = self.until(":")?;
            return Ok(Next::Exists(binders, Box::new(self.disjunction(limit)?)));
        }
        if token.is("(") {
            self.at += 1;
            let inside = self.disjunction(None)?;
            self.expect(")")?;
            return Ok(inside);
        }
        if token.identifier() && !KEYWORDS.contains(&token.text.as_str()) {
            self.at += 1;
            let arguments = if self.peek_is("(") {
                self.arguments()?
            } else {
                String::new()
            };
            return Ok(Next::Action(token.text.clone(), arguments));
        }
        Err(self.unexpected())
    }

    /// The source up to `end` at depth zero, which is read too.
    fn until(&mut self, end: &str) -> Result<String, String> {
        let from = self.at;
        let mut depth = 0_i32;
        while let Some(token) = self.tokens.get(self.at) {
            if depth == 0 && token.is(end) {
                break;
            }
            depth += match token.text.as_str() {
                "(" | "[" | "{" | "<<" => 1,
                ")" | "]" | "}" | ">>" => -1,
                _ => 0,
            };
            self.at += 1;
        }
        if from == self.at || self.at == self.tokens.len() {
            return Err(self.unexpected());
        }
        let text = &self.source[self.tokens[from].start..self.tokens[self.at - 1].end];
        self.at += 1;
        Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// `(o, p)`: what's inside the brackets.
    fn arguments(&mut self) -> Result<String, String> {
        self.at += 1;
        if self.peek_is(")") {
            self.at += 1;
            return Ok(String::new());
        }
        self.until(")")
    }

    fn expect(&mut self, text: &str) -> Result<(), String> {
        if !self.peek_is(text) {
            return Err(self.unexpected());
        }
        self.at += 1;
        Ok(())
    }

    fn peek_is(&self, text: &str) -> bool {
        self.tokens.get(self.at).is_some_and(|token| token.is(text))
    }

    /// Whether the next token ends an item of a list at column `limit`, or there's none.
    fn ends(&self, limit: Limit) -> bool {
        let Some(token) = self.tokens.get(self.at) else {
            return true;
        };
        token.is(")") || limit.is_some_and(|limit| token.first && token.column <= limit)
    }

    fn unexpected(&self) -> String {
        match self.tokens.get(self.at) {
            None => "Next ends early".to_string(),
            Some(token) => format!(
                "Next has `{}` at line {}, where it can have only actions joined by \\/, each \
                 perhaps under \\E",
                token.text, token.line
            ),
        }
    }
}

/// One choice as itself, several as any of them.
fn one_or_all(mut choices: Vec<Next>) -> Next {
    if choices.len() == 1 {
        choices.remove(0)
    } else {
        Next::Or(choices)
    }
}
