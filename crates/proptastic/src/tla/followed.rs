//! `Followed`, ported (D10): the module TLC checks so a stateful test can follow a spec, the spec
//! as its author wrote it with a history variable proptastic adds (decision 34). `last` records
//! each step's action and arguments, `last' = <<"Reserve", A>>`, so the state graph says which
//! step each edge is, and a step the code silently drops can't pass for one the spec didn't take.
//! It records the past and constrains nothing, so the spec allows the same behaviour of its own
//! variables (Lamport and Merz, "Auxiliary Variables in TLA+"). A spec that keeps `last` itself is
//! checked as it is.
//!
//! The spec's `Next` must be actions joined by `\/`, each perhaps under `\E`: `\E o \in Orders :
//! Reserve(o) \/ Execute(o)`. Any other shape is refused, saying where.

mod next;
mod tokens;

use next::Parser;
use tokens::Token;

/// The names proptastic adds: to the module TLC checks, the one it dumps the graph of, and the one
/// it judges a property's steps by when there's no graph.
const ADDED: [&str; 13] = [
    "last",
    "FollowedInit",
    "FollowedNext",
    "FollowedTLC",
    "FollowedStates",
    "traced",
    "TracedStates",
    "TracedLasts",
    "TracedSteps",
    "TracedInit",
    "TracedNext",
    "TracedVerdict",
    "TracedJudged",
];

/// The most states a graph is dumped with: about 3 MB of `.dot`, as much as is worth committing
/// (decision 110).
pub(crate) const MOST_STATES: u32 = 10_000;

/// A module to check and its config, whether proptastic added `last` to them, and the actions
/// `last` names, in the order `Next` has them: none when the spec keeps `last` itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Written {
    pub name: String,
    pub module: String,
    pub config: String,
    pub added: bool,
    pub actions: Vec<String>,
}

/// The module and config TLC checks for `spec`, given the config it's checked with, which names
/// its `INIT` and `NEXT`; or why the spec can't be followed.
pub(crate) fn of(spec: &str, config: &str) -> Result<Written, String> {
    let source = tokens::uncommented(spec);
    let tokens = tokens::of(&source);
    let module = module_name(&tokens)?;
    let name = format!("{module}Followed");
    if declares_last(&tokens) {
        return Ok(Written {
            module: header(&name, &module) + "====\n",
            name,
            config: config.to_string(),
            added: false,
            actions: Vec::new(),
        });
    }
    refuse_clashes(&tokens)?;
    let init = configured(config, "INIT")?;
    let defined = definition(&tokens, &configured(config, "NEXT")?)?;
    let relation = Parser::new(&source, defined).parse()?;
    let mut actions: Vec<String> = Vec::new();
    for action in relation.actions() {
        if !actions.contains(&action) {
            actions.push(action);
        }
    }
    Ok(Written {
        module: format!(
            "{}VARIABLE last\n\nFollowedInit == {init} /\\ last = <<\"Init\">>\n\nFollowedNext == \
             {}\n====\n",
            header(&name, &module),
            relation.followed()
        ),
        name,
        config: rewritten(config),
        added: true,
        actions,
    })
}

/// The module TLC dumps `followed`'s graph from, `<Spec>Graph`: the same states and steps, and an
/// invariant that stops TLC past [`MOST_STATES`], so a graph too big to commit isn't explored to
/// the end only to be thrown away.
pub(crate) fn graph(followed: &Written) -> Written {
    let spec = followed
        .name
        .strip_suffix("Followed")
        .unwrap_or(&followed.name);
    let name = format!("{spec}Graph");
    let module = format!(
        "---- MODULE {name} ----\n\\* Written by proptastic: spec {spec}'s graph, dumped only up \
         to {} states.\nEXTENDS {}\n\nFollowedTLC == INSTANCE TLC\n\nFollowedStates == \
         FollowedTLC!TLCGet(\"distinct\") <= {MOST_STATES}\n====\n",
        crate::run::grouped(u64::from(MOST_STATES)),
        followed.name
    );
    Written {
        name,
        module,
        config: followed.config.clone() + "INVARIANT FollowedStates\n",
        added: followed.added,
        actions: followed.actions.clone(),
    }
}

fn header(name: &str, module: &str) -> String {
    format!(
        "---- MODULE {name} ----\n\\* Written by proptastic: spec {module}, as checked for a \
         stateful test.\nEXTENDS {module}\n\n"
    )
}

/// The config, its `INIT` and `NEXT` naming the module's.
fn rewritten(config: &str) -> String {
    let once = replaced(config, "INIT", "FollowedInit");
    replaced(&once, "NEXT", "FollowedNext")
}

/// `config` with the name after its first `keyword` as a word of its own replaced by `name`.
fn replaced(config: &str, keyword: &str, name: &str) -> String {
    let found = config.match_indices(keyword).find_map(|(at, _)| {
        let before = config[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        let after = &config[at + keyword.len()..];
        let spaces = after.len() - after.trim_start().len();
        let word = after[spaces..]
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(after.len() - spaces);
        (spaces > 0 && word > 0).then(|| (at + keyword.len() + spaces, word))
    });
    match found {
        Some((start, length)) => format!("{}{name}{}", &config[..start], &config[start + length..]),
        None => config.to_string(),
    }
}

/// The module's name, from its `MODULE` line.
fn module_name(tokens: &[Token]) -> Result<String, String> {
    tokens
        .windows(2)
        .find(|pair| pair[0].is("MODULE") && pair[1].identifier())
        .map(|pair| pair[1].text.clone())
        .ok_or_else(|| "the spec has no MODULE line".to_string())
}

/// Whether a `VARIABLE` or `VARIABLES` declaration names `last`.
fn declares_last(tokens: &[Token]) -> bool {
    tokens.iter().enumerate().any(|(at, token)| {
        (token.is("VARIABLE") || token.is("VARIABLES"))
            && declared(tokens, at + 1).contains(&"last")
    })
}

/// The names a declaration lists from token `from`: `a, b, c`.
fn declared(tokens: &[Token], from: usize) -> Vec<&str> {
    let mut names = Vec::new();
    let mut at = from;
    while let Some(token) = tokens.get(at).filter(|token| token.identifier()) {
        names.push(token.text.as_str());
        if !tokens.get(at + 1).is_some_and(|next| next.is(",")) {
            break;
        }
        at += 2;
    }
    names
}

/// Refused when the spec uses a name proptastic adds.
fn refuse_clashes(tokens: &[Token]) -> Result<(), String> {
    match tokens
        .iter()
        .find(|token| ADDED.contains(&token.text.as_str()))
    {
        Some(token) => Err(format!(
            "the spec uses `{}` at line {}, a name proptastic adds",
            token.text, token.line
        )),
        None => Ok(()),
    }
}

/// The operator the config names after `keyword`: `INIT Init`; refused for a `SPECIFICATION`,
/// which proptastic can't add a history variable to.
pub(crate) fn configured(config: &str, keyword: &str) -> Result<String, String> {
    let words = super::config::words(&tokens::uncommented(config));
    let mut named = None;
    for pair in words.windows(2) {
        if pair[0] == "SPECIFICATION" {
            return Err(
                "the config names a SPECIFICATION: name its INIT and NEXT instead, which \
                        proptastic can add a history variable to"
                    .to_string(),
            );
        }
        if pair[0] == keyword {
            named = Some(pair[1].clone());
        }
    }
    named.ok_or_else(|| format!("the config names no {keyword}"))
}

/// The tokens of `name`'s definition, from after its `==` to the next definition.
fn definition<'a>(tokens: &'a [Token], name: &str) -> Result<&'a [Token], String> {
    let start = tokens.windows(2).position(|pair| {
        pair[0].is(name) && pair[0].first && pair[0].column == 0 && pair[1].is("==")
    });
    let Some(start) = start else {
        return Err(format!(
            "the spec has no definition `{name} ==` at the start of a line"
        ));
    };
    let body = &tokens[start + 2..];
    let end = body
        .iter()
        .position(starts_definition)
        .unwrap_or(body.len());
    Ok(&body[..end])
}

/// Whether `token` starts the next definition, or the module's end: first on its line, at its
/// start, a name, `====` or `----`.
fn starts_definition(token: &Token) -> bool {
    let rule = matches!(token.text.chars().next(), Some('=' | '-'));
    token.first && token.column == 0 && (rule || token.identifier())
}

#[cfg(test)]
mod tests;
