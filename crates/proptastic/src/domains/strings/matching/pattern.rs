//! A regular expression read into what [`Matching`](super::Matching) draws from: the `regex`
//! crate's syntax, read by `regex-syntax`, the parser that crate uses, for the parts that draw a
//! character (decision 42). Literals and escapes, `.`, classes with ranges and negation, the
//! shorthands `\d \w \s` and their capitals, groups (plain, non-capturing and named), alternation,
//! and the quantifiers `* + ? {n} {n,} {n,m}`, greedy or lazy alike; `^` at the start and `$` at
//! the end. A part that limits a match without drawing a character is refused, naming it, rather
//! than drawn wrong.

use regex_syntax::ast::parse::Parser;
use regex_syntax::ast::{
    self, AssertionKind, Ast, ClassSet, ClassSetBinaryOpKind, ClassSetItem, ErrorKind, GroupKind,
    RepetitionKind, RepetitionRange, Span,
};
use regex_syntax::hir::translate::Translator;
use regex_syntax::hir::{self, Hir, HirKind};

use super::class::Class;

/// What a part of the expression draws: a character, a sequence, a choice or a repeat.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Node {
    /// One character of a class.
    Chars(Class),
    /// Each part in turn.
    Sequence(Vec<Node>),
    /// One of the alternatives, the first the simplest.
    Either(Vec<Node>),
    /// `node` at least `least` times, and at most `most`, or with no most.
    Repeat {
        node: Box<Node>,
        least: u32,
        most: Option<u32>,
    },
}

/// `pattern` read, or the message refusing it: the `regex` crate's own reason for one it can't
/// parse, or the part it holds that draws no character.
pub(super) fn parse(pattern: &str) -> Result<Node, String> {
    let ast = Parser::new()
        .parse(pattern)
        .map_err(|error| unparsed(pattern, &error))?;
    Reader { pattern }.node(&ast)
}

/// The message for an expression the `regex` crate can't compile.
pub(super) fn needs(error: &impl std::fmt::Display) -> String {
    format!("proptastic: matching() needs a regular expression: {error}")
}

/// The message for `pattern` the parser refused: a lookaround or a back reference is a part that
/// draws no character, the rest the crate's own reason.
fn unparsed(pattern: &str, error: &ast::Error) -> String {
    let what = match error.kind() {
        ErrorKind::UnsupportedLookAround => "a lookaround",
        ErrorKind::UnsupportedBackreference => "a back reference",
        _ => return needs(error),
    };
    refused(pattern, what, error.span())
}

/// The message refusing `what`, written at `span` of `pattern`, with the character it starts at.
fn refused(pattern: &str, what: &str, span: &Span) -> String {
    let part = &pattern[span.start.offset..span.end.offset];
    let at = pattern[..span.start.offset].chars().count();
    format!("proptastic: matching() can't draw {what}, {part}, at {at} in {pattern}")
}

/// Reads an expression's syntax tree into nodes.
struct Reader<'a> {
    pattern: &'a str,
}

impl Reader<'_> {
    fn node(&self, ast: &Ast) -> Result<Node, String> {
        match ast {
            Ast::Empty(_) => Ok(Node::Sequence(Vec::new())),
            Ast::Flags(flags) => Err(self.refuse("a flag", &flags.span)),
            Ast::Literal(literal) => Ok(Node::Chars(Class::of([(literal.c, literal.c)]))),
            Ast::Dot(_) => Ok(Node::Chars(Class::of([('\0', '\t'), ('\u{b}', char::MAX)]))),
            Ast::Assertion(assertion) => self.anchor(assertion),
            Ast::ClassUnicode(class) => Err(self.refuse("a Unicode property", &class.span)),
            Ast::ClassPerl(class) => self.class(ast, &class.span),
            Ast::ClassBracketed(class) => {
                self.set(&class.kind)?;
                self.class(ast, &class.span)
            }
            Ast::Repetition(repetition) => self.repeat(repetition),
            Ast::Group(group) => self.group(group),
            Ast::Alternation(alternation) => Ok(Node::Either(self.nodes(&alternation.asts)?)),
            Ast::Concat(concat) => Ok(Node::Sequence(self.nodes(&concat.asts)?)),
        }
    }

    fn nodes(&self, asts: &[Ast]) -> Result<Vec<Node>, String> {
        asts.iter().map(|ast| self.node(ast)).collect()
    }

    /// `^` at the start or `$` at the end, which draw nothing, as the whole match is anchored
    /// anyway; any other anchor or boundary is refused.
    fn anchor(&self, assertion: &ast::Assertion) -> Result<Node, String> {
        let span = &assertion.span;
        let at_start = span.start.offset == 0;
        let at_end = span.end.offset == self.pattern.len();
        match assertion.kind {
            AssertionKind::StartLine | AssertionKind::StartText if at_start => {
                Ok(Node::Sequence(Vec::new()))
            }
            AssertionKind::EndLine | AssertionKind::EndText if at_end => {
                Ok(Node::Sequence(Vec::new()))
            }
            AssertionKind::StartLine
            | AssertionKind::StartText
            | AssertionKind::EndLine
            | AssertionKind::EndText => Err(self.refuse("an anchor inside the expression", span)),
            _ => Err(self.refuse("a boundary", span)),
        }
    }

    /// The characters `ast`, a class, holds, read by the crate's own translator, refused when
    /// it holds none.
    fn class(&self, ast: &Ast, span: &Span) -> Result<Node, String> {
        let hir = Translator::new()
            .translate(self.pattern, ast)
            .map_err(|error| needs(&error))?;
        let class = Class::of(ranges(&hir));
        if class.is_empty() {
            return Err(self.refuse("a class that holds no character", span));
        }
        Ok(Node::Chars(class))
    }

    /// Refuses what a bracketed class holds that draws no character of its own: a Unicode
    /// property, or an intersection, difference or symmetric difference of classes.
    fn set(&self, set: &ClassSet) -> Result<(), String> {
        match set {
            ClassSet::Item(item) => self.item(item),
            ClassSet::BinaryOp(operation) => {
                let what = match operation.kind {
                    ClassSetBinaryOpKind::Intersection => "a class intersection",
                    ClassSetBinaryOpKind::Difference => "a class difference",
                    ClassSetBinaryOpKind::SymmetricDifference => "a class symmetric difference",
                };
                Err(self.refuse(what, &operation.span))
            }
        }
    }

    fn item(&self, item: &ClassSetItem) -> Result<(), String> {
        match item {
            ClassSetItem::Unicode(class) => Err(self.refuse("a Unicode property", &class.span)),
            ClassSetItem::Bracketed(class) => self.set(&class.kind),
            ClassSetItem::Union(union) => union.items.iter().try_for_each(|item| self.item(item)),
            _ => Ok(()),
        }
    }

    /// The node under its quantifier. A quantifier on a quantifier is refused, as decision 42
    /// says, though the `regex` crate reads `a{2}{3}` as `(?:a{2}){3}`: a group says that plainly.
    fn repeat(&self, repetition: &ast::Repetition) -> Result<Node, String> {
        if let Ast::Repetition(_) = *repetition.ast {
            return Err(self.refuse("a quantifier on a quantifier", &repetition.op.span));
        }
        let (least, most) = match repetition.op.kind {
            RepetitionKind::ZeroOrOne => (0, Some(1)),
            RepetitionKind::ZeroOrMore => (0, None),
            RepetitionKind::OneOrMore => (1, None),
            RepetitionKind::Range(RepetitionRange::Exactly(n)) => (n, Some(n)),
            RepetitionKind::Range(RepetitionRange::AtLeast(n)) => (n, None),
            RepetitionKind::Range(RepetitionRange::Bounded(least, most)) => (least, Some(most)),
        };
        Ok(Node::Repeat {
            node: Box::new(self.node(&repetition.ast)?),
            least,
            most,
        })
    }

    /// A group's inside: a capture, named or not, or a non-capturing group without flags.
    fn group(&self, group: &ast::Group) -> Result<Node, String> {
        if let GroupKind::NonCapturing(flags) = &group.kind {
            if !flags.items.is_empty() {
                return Err(self.refuse("a flag", &flags.span));
            }
        }
        self.node(&group.ast)
    }

    fn refuse(&self, what: &str, span: &Span) -> String {
        refused(self.pattern, what, span)
    }
}

/// The code point ranges `hir`, a translated class, holds: a class of one character is a literal,
/// and one of none the crate's empty class of bytes.
fn ranges(hir: &Hir) -> Vec<(char, char)> {
    match hir.kind() {
        HirKind::Class(hir::Class::Unicode(class)) => class
            .ranges()
            .iter()
            .map(|range| (range.start(), range.end()))
            .collect(),
        HirKind::Literal(hir::Literal(bytes)) => String::from_utf8_lossy(bytes)
            .chars()
            .map(|c| (c, c))
            .collect(),
        _ => Vec::new(),
    }
}
