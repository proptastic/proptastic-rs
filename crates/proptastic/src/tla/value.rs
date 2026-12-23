//! A TLA+ value as TLC prints it, and a state's value as the code gives it, in one form both are
//! compared in (the `tlaValues` binding, E30): a number by its digits, a string or a model value
//! as its text, a boolean, a sequence, a set, and a function or a record as its keys' text and
//! values, sorted by key. The code's values are written through serde, as a model's JSON writes
//! them, without a sum type's tag; they're compared by the spec's own value, so a TLA+ set is the
//! same as an array holding its members, each once, in any order.

use std::collections::BTreeMap;

use crate::json::Json;
use crate::source_form::Plain;

/// A value as both sides compare it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Value {
    /// A whole number, its digits.
    Number(String),
    /// A string, or a model value, by its text.
    Text(String),
    Bool(bool),
    /// A sequence, or an array the code gave.
    Seq(Vec<Value>),
    /// A set, in the order it was read.
    Set(Vec<Value>),
    /// A function or a record, each key as its text, sorted by it.
    Map(Vec<(String, Value)>),
    /// A value TLA+ has none of, as the code's JSON shows it: `null`, or a number with a fraction.
    Other(String),
}

/// A state: each variable by its name, its value.
pub(crate) type State = BTreeMap<String, Value>;

impl Value {
    /// A function or a record, its keys sorted, the last of a key given twice kept.
    pub(crate) fn map(entries: impl IntoIterator<Item = (String, Value)>) -> Self {
        let sorted: BTreeMap<String, Value> = entries.into_iter().collect();
        Self::Map(sorted.into_iter().collect())
    }

    /// The code's value, as serde wrote it.
    pub(crate) fn of(json: &Json) -> Self {
        match json {
            Json::Bool(truth) => Self::Bool(*truth),
            Json::Whole(digits) => Self::Number(digits.clone()),
            Json::Text(text) => Self::Text(text.clone()),
            Json::Array(items) => Self::Seq(items.iter().map(Self::of).collect()),
            Json::Set(members) => Self::Set(members.iter().map(Self::of).collect()),
            Json::Object(members) => Self::map(
                members
                    .iter()
                    .map(|(key, value)| (key.clone(), Self::of(value))),
            ),
            Json::Null | Json::Float(_) => Self::Other(json.shown()),
        }
    }

    /// `{A=approved, B=new}`, `[1, 2]`, `80`, `approved`: the value, for people.
    pub(crate) fn plainly(&self) -> String {
        match self {
            Self::Number(text) | Self::Text(text) | Self::Other(text) => text.clone(),
            Self::Bool(truth) => truth.to_string(),
            Self::Seq(items) | Self::Set(items) => {
                let items: Vec<String> = items.iter().map(Self::plainly).collect();
                format!("[{}]", items.join(", "))
            }
            Self::Map(entries) => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| format!("{key}={}", value.plainly()))
                    .collect();
                format!("{{{}}}", entries.join(", "))
            }
        }
    }
}

/// Whether the code's value `code` is the spec's `spec`: a set the same members, each once, in
/// any order; a sequence the same items in order; a function or a record the same keys, each its
/// value; anything else the same value. A function and a sequence with nothing in them are the
/// same, as TLA+ prints either as `<<>>`.
pub(crate) fn allows(spec: &Value, code: &Value) -> bool {
    match (spec, code) {
        (Value::Set(members), Value::Seq(items) | Value::Set(items)) => {
            items.len() == members.len()
                && members
                    .iter()
                    .all(|member| items.iter().any(|item| allows(member, item)))
                && items
                    .iter()
                    .all(|item| members.iter().any(|member| allows(member, item)))
        }
        (Value::Seq(said), Value::Seq(items)) => {
            said.len() == items.len() && said.iter().zip(items).all(|(one, item)| allows(one, item))
        }
        (Value::Map(said), Value::Map(entries)) => {
            said.len() == entries.len()
                && said
                    .iter()
                    .zip(entries)
                    .all(|((key, one), (named, it))| key == named && allows(one, it))
        }
        (Value::Seq(none), Value::Map(empty)) | (Value::Map(empty), Value::Seq(none)) => {
            none.is_empty() && empty.is_empty()
        }
        (Value::Other(_), _) => false,
        _ => spec == code,
    }
}

/// Whether the code's `state` is the spec's state `spec`: each variable the code names has the
/// spec's value, the spec's others left out.
pub(crate) fn is_state(spec: &State, state: &State) -> bool {
    state.iter().all(|(name, value)| {
        spec.get(name)
            .is_some_and(|expected| allows(expected, value))
    })
}

/// `position = 80, status = {A=approved, B=new}`: a state's variables, for people.
pub(crate) fn variables(state: &State) -> String {
    let variables: Vec<String> = state
        .iter()
        .map(|(name, value)| format!("{name} = {}", value.plainly()))
        .collect();
    variables.join(", ")
}

/// Each of `to`'s variables that differs from `from`'s, down to the value that does: `reserved
/// 15 → 30`, `status[B] rejected → approved`. A function or a record with the same keys, and a
/// sequence of the same length, are told apart key by key; anything else as a whole.
pub(crate) fn differences(from: &State, to: &State) -> Vec<String> {
    let mut out = Vec::new();
    for (name, value) in to {
        differ(&mut out, name, from.get(name), value);
    }
    out
}

fn differ(out: &mut Vec<String>, path: &str, from: Option<&Value>, to: &Value) {
    let Some(from) = from else {
        out.push(format!("{path} null → {}", to.plainly()));
        return;
    };
    if allows(from, to) {
        return;
    }
    match (from, to) {
        (Value::Map(before), Value::Map(after)) if same_keys(before, after) => {
            for ((key, was), (_, is)) in before.iter().zip(after) {
                differ(out, &format!("{path}[{key}]"), Some(was), is);
            }
        }
        (Value::Seq(before), Value::Seq(after)) if before.len() == after.len() => {
            for (index, (was, is)) in before.iter().zip(after).enumerate() {
                differ(out, &format!("{path}[{}]", index + 1), Some(was), is);
            }
        }
        _ => out.push(format!("{path} {} → {}", from.plainly(), to.plainly())),
    }
}

fn same_keys(one: &[(String, Value)], other: &[(String, Value)]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(a, b)| a.0 == b.0)
}

/// Whether a step's argument is the spec's value `spec` in its `last`, each only of its own kind
/// (decision 133):
/// a number a whole number of the same digits, a string or a model value a string of the same
/// text or an enum's unit variant of that name, a boolean a boolean, a sequence a list of the
/// same items in order, a set a set of the same members, each once, in any order, and a function
/// or a record a map of the same keys, by their text, each its value. So `"1"` is never `1`, nor
/// `"true"` `true`, nor `1` `1.0`, which has no plain kind. A function with nothing in it is an
/// empty map too, though TLC prints it as it prints an empty sequence, `<<>>`.
pub(crate) fn is_argument(spec: &Value, argument: &Plain) -> bool {
    match (spec, argument) {
        (Value::Number(digits), Plain::Whole(whole)) => digits == whole,
        (Value::Text(text), Plain::Text(given)) => text == given,
        (Value::Bool(truth), Plain::Bool(given)) => truth == given,
        (Value::Seq(items), Plain::List(given)) => {
            items.len() == given.len()
                && items
                    .iter()
                    .zip(given)
                    .all(|(item, it)| is_argument(item, it))
        }
        (Value::Set(members), Plain::Set(given)) => {
            members
                .iter()
                .all(|member| given.iter().any(|it| is_argument(member, it)))
                && given
                    .iter()
                    .all(|it| members.iter().any(|member| is_argument(member, it)))
        }
        (Value::Map(said), Plain::Map(given)) => {
            said.len() == given.len()
                && given.iter().all(|(key, value)| {
                    let key = Value::from(key).plainly();
                    said.iter()
                        .any(|(named, one)| *named == key && is_argument(one, value))
                })
        }
        (Value::Seq(none), Plain::Map(empty)) => none.is_empty() && empty.is_empty(),
        _ => false,
    }
}

impl From<&Plain> for Value {
    /// A step's argument as the spec's values are, to write it back as TLA+.
    fn from(plain: &Plain) -> Self {
        match plain {
            Plain::Whole(digits) => Self::Number(digits.clone()),
            Plain::Text(text) => Self::Text(text.clone()),
            Plain::Bool(truth) => Self::Bool(*truth),
            Plain::List(items) => Self::Seq(items.iter().map(Self::from).collect()),
            Plain::Set(members) => Self::Set(members.iter().map(Self::from).collect()),
            Plain::Map(entries) => Self::map(
                entries
                    .iter()
                    .map(|(key, value)| (Self::from(key).plainly(), Self::from(value))),
            ),
        }
    }
}

/// A value read from TLC's text: `<<"Reserve", A>>`, `(A :> "new" @@ B :> "new")`, `[a |-> 1]`,
/// `{1, 2}`, `"text"`, `TRUE`, `-3`, or a model value's name.
pub(crate) fn read(text: &str) -> Result<Value, String> {
    let mut reader = Reader { text, at: 0 };
    let value = reader.value()?;
    reader.space();
    if reader.at != text.len() {
        return Err(reader.wrong("the end"));
    }
    Ok(value)
}

/// TLC's text, read from `at`.
struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn value(&mut self) -> Result<Value, String> {
        if self.take("<<") {
            return self.items(">>").map(Value::Seq);
        }
        match self.rest().chars().next() {
            Some('{') => {
                self.at += 1;
                self.items("}").map(Value::Set)
            }
            Some('(') => self.function(),
            Some('[') => self.record(),
            Some('"') => self.string(),
            _ => self.word(),
        }
    }

    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// The values up to `close`, separated by commas.
    fn items(&mut self, close: &str) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        if self.take(close) {
            return Ok(out);
        }
        loop {
            out.push(self.value()?);
            if !self.take(",") {
                break;
            }
        }
        self.expect(close)?;
        Ok(out)
    }

    /// `(a :> 1 @@ b :> 2)`, or a value in brackets.
    fn function(&mut self) -> Result<Value, String> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let key = self.value()?;
            if !self.take(":>") {
                self.expect(")")?;
                return Ok(key);
            }
            out.push((key.plainly(), self.value()?));
            if !self.take("@@") {
                break;
            }
        }
        self.expect(")")?;
        Ok(Value::map(out))
    }

    /// `[a |-> 1, b |-> 2]`.
    fn record(&mut self) -> Result<Value, String> {
        self.at += 1;
        let mut out = Vec::new();
        if self.take("]") {
            return Ok(Value::map(out));
        }
        loop {
            self.space();
            let field = self.name()?;
            self.expect("|->")?;
            out.push((field, self.value()?));
            if !self.take(",") {
                break;
            }
        }
        self.expect("]")?;
        Ok(Value::map(out))
    }

    /// `"text"`, a backslash escaping the character after it.
    fn string(&mut self) -> Result<Value, String> {
        self.at += 1;
        let mut out = String::new();
        let mut chars = self.rest().char_indices();
        while let Some((at, c)) = chars.next() {
            match c {
                '"' => {
                    self.at += at + 1;
                    return Ok(Value::Text(out));
                }
                '\\' => out.extend(chars.next().map(|(_, escaped)| escaped)),
                c => out.push(c),
            }
        }
        self.at = self.text.len();
        Err(self.wrong("'\"'"))
    }

    /// A number, `TRUE`, `FALSE`, or a model value's name.
    fn word(&mut self) -> Result<Value, String> {
        let word = self.name()?;
        if whole(&word) {
            return Ok(Value::Number(word));
        }
        Ok(match word.as_str() {
            "TRUE" => Value::Bool(true),
            "FALSE" => Value::Bool(false),
            _ => Value::Text(word),
        })
    }

    /// The letters, digits, `_` and `-` from here: a word, or what's wrong when there are none.
    fn name(&mut self) -> Result<String, String> {
        let length = self
            .rest()
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(self.rest().len());
        if length == 0 {
            return Err(self.wrong("a value"));
        }
        let word = self.rest()[..length].to_string();
        self.at += length;
        Ok(word)
    }

    fn space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start().len();
    }

    /// Whether `token` comes next, after any space: if it does, it's read.
    fn take(&mut self, token: &str) -> bool {
        self.space();
        let found = self.rest().starts_with(token);
        if found {
            self.at += token.len();
        }
        found
    }

    fn expect(&mut self, token: &str) -> Result<(), String> {
        if self.take(token) {
            Ok(())
        } else {
            Err(self.wrong(&format!("'{token}'")))
        }
    }

    fn wrong(&self, expected: &str) -> String {
        format!(
            "not a TLA+ value: expected {expected} at {} of {}",
            self.at, self.text
        )
    }
}

/// A value written back as TLA+, for TLC to read: a number as its digits, a string quoted, but a
/// model value the config declares bare, a set `{…}`, a sequence `<<…>>`, and a function `(A :>
/// "new" @@ B :> "new")`, a key of digits as a number. Refused for a value TLA+ has none of.
pub(crate) fn tla(value: &Value, models: &[String]) -> Result<String, String> {
    let all = |items: &[Value]| -> Result<String, String> {
        let written: Result<Vec<String>, String> =
            items.iter().map(|item| tla(item, models)).collect();
        Ok(written?.join(", "))
    };
    Ok(match value {
        Value::Bool(truth) => (if *truth { "TRUE" } else { "FALSE" }).to_string(),
        Value::Number(digits) => digits.clone(),
        Value::Text(text) if models.contains(text) => text.clone(),
        Value::Text(text) => quoted(text),
        Value::Set(members) => format!("{{{}}}", all(members)?),
        Value::Seq(items) => format!("<<{}>>", all(items)?),
        Value::Map(entries) if entries.is_empty() => "[key \\in {} |-> 0]".to_string(),
        Value::Map(entries) => {
            let written: Result<Vec<String>, String> = entries
                .iter()
                .map(|(key, value)| {
                    Ok(format!(
                        "{} :> {}",
                        tla_key(key, models),
                        tla(value, models)?
                    ))
                })
                .collect();
            format!("({})", written?.join(" @@ "))
        }
        Value::Other(text) => return Err(format!("TLA+ has no value {text}")),
    })
}

/// A function's key written back: digits as a number, anything else as text.
fn tla_key(key: &str, models: &[String]) -> String {
    if whole(key) || models.iter().any(|model| model == key) {
        key.to_string()
    } else {
        quoted(key)
    }
}

/// Whether `text` is a whole number: digits, perhaps after a `-`.
fn whole(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// `"text"`, its backslashes and quotes escaped as TLA+ reads them.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests;
