//! C#'s chains, as the C# edition's `pin` binding (E20) has them: the pin goes in as in a Java
//! chain, in C#'s casing, `.Example(…).Via("proptastic: c4f1a2b9e")` on a line of its own, after the
//! chain's last `.Example(…)` or `.Examples(…)`, else after the `ForAll(…)` line, indented as the
//! line after it. The pin's own text is the failure's: one argument for each draw,
//! `.Example(0, 0)`, a list as a collection expression, `.Example([0, 1])`.
//!
//! A chain kept on one line, `ForAll(…).Check(x => …);` or a test's expression body
//! `=> ForAll(…).Check(…);`, is broken before the call the pin goes in front of: the rest on a line
//! of its own, four spaces in from the statement, C#'s indentation's unit, with the pin before it.
//! `--remove` finds the pin by its `.Via(…)`.
//!
//! A typed pin, a step builder's calls, `.Example(Deposit("alice", 1L))`, needs the `using static`
//! its failure's note names, `// using static Bank.BankingStep;`. Where the file hasn't one, it
//! goes in with the pin, after the file's last `using`, else before its `namespace`, else before
//! its first declaration, marked as proptastic's, `using static Bank.BankingStep; // proptastic:
//! c4f1a2b9e`. `--remove` takes the usings it marked out with the file's last pin, and no other.

use crate::{Chain, Found, Pinned, Refused, inserted};

/// The call a C# chain starts with.
pub const CALL: &str = "ForAll";

/// The calls that give a C# chain its examples.
const EXAMPLES: &[&str] = &[".Example(", ".Examples("];

/// The calls a pin goes after as well as after the examples: `.Threads(…)`, as an example of
/// steps on threads is `Thread(…)`s, which only the chain after it takes.
const AFTER: &[&str] = &[".Threads("];

/// How far in from its statement a chain's line after the first goes: C#'s indentation's unit,
/// four spaces.
const CONTINUED: &str = "    ";

/// The pin line's code, without its indent: the failure's pin line, then `.Via(…)` with the id.
pub fn pinned(pin: &str, id: &str) -> String {
    format!("{pin}.Via(\"{}\")", crate::via(id))
}

/// `source` with `pin` inserted for the counterexample `id`, in the chain whose `ForAll(` is on
/// line `at` (from 1), and `using static <owner>;` with it where `owner` is given and the file
/// hasn't that using.
pub fn insert(
    source: &str,
    at: usize,
    pin: &str,
    id: &str,
    owner: Option<&str>,
) -> Result<Pinned, Refused> {
    let chain = Chain {
        call: CALL,
        after: AFTER,
        examples: EXAMPLES,
    };
    let line = |indent: &str| vec![format!("{indent}{}", pinned(pin, id))];
    let split = threads_split(source, at);
    let source = split.as_str();
    let pinned = match inserted(source, at, &chain, line) {
        Err(Refused::OneLine) => {
            crate::broken(source, at, (CALL, AFTER), CONTINUED, &pinned(pin, id))?
        }
        inserted => inserted?,
    };
    Ok(match owner {
        Some(owner) if !has_using(source, owner) => with_using(pinned, owner, id),
        _ => pinned,
    })
}

/// `source` with the line of the chain on line `at` that starts with `.Threads(…)` and goes on past
/// it, `.Threads(2).Tries(50).Check();`, broken after it, the rest on a line of its own at its
/// indent, so the pin can go between; else `source` as it is.
fn threads_split(source: &str, at: usize) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let chained = lines
        .iter()
        .enumerate()
        .skip(at)
        .take_while(|(_, line)| line.trim_start().starts_with('.'));
    let found = chained.into_iter().find_map(|(index, line)| {
        let trimmed = line.trim_start();
        let close = trimmed.strip_prefix(".Threads").and_then(crate::closing)?;
        let end = line.len() - trimmed.len() + ".Threads".len() + close + 1;
        line[end..]
            .trim_start()
            .starts_with('.')
            .then_some((index, end))
    });
    let Some((index, end)) = found else {
        return source.to_string();
    };
    let line = lines[index];
    let indent = crate::indent_of(line);
    let head = line[..end].to_string();
    let rest = format!("{indent}{}", line[end..].trim_start());
    let mut split: Vec<&str> = lines.clone();
    split.splice(index..=index, [head.as_str(), rest.as_str()]);
    let ending = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut text = split.join(ending);
    if source.ends_with('\n') {
        text.push_str(ending);
    }
    text
}

/// The type whose `using static` a failure's typed pin needs, as the note after its `pin it:`
/// says it, on the line or under the pin: `Bank.BankingStep` for `// using static
/// Bank.BankingStep;`. `None` where the pin needs none.
pub fn using_of(rendered: &str) -> Option<String> {
    let lines: Vec<&str> = rendered.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim_start().starts_with("pin it:"))?;
    let depth = |line: &str| line.len() - line.trim_start().len();
    let fact = depth(lines[start]);
    let aligned = lines[start].rsplit_once("  // ").map(|(_, note)| note);
    let under = lines[start + 1..]
        .iter()
        .take_while(|line| depth(line) > fact)
        .find_map(|line| line.trim_start().strip_prefix("// "));
    let owner = aligned
        .or(under)?
        .strip_prefix("using static ")?
        .strip_suffix(';')?;
    named(owner).then(|| owner.to_string())
}

/// Whether `source` has `using static <owner>;` already, global or not.
pub fn has_using(source: &str, owner: &str) -> bool {
    let wanted = format!("using static {owner};");
    let global = format!("using static global::{owner};");
    source.lines().any(|line| {
        let code = line.split("//").next().unwrap_or_default();
        let words = code.split_whitespace().collect::<Vec<_>>().join(" ");
        let directive = words.strip_prefix("global ").unwrap_or(&words);
        directive == wanted || directive == global
    })
}

/// Whether `owner` is a type's name as a `using static` names it: words a dot apart.
fn named(owner: &str) -> bool {
    owner.split('.').all(|word| {
        word.chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
            && word.chars().all(|c| c.is_alphanumeric() || c == '_')
    })
}

/// The `using static` proptastic adds for `owner` with the pin for `id`, marked as its own.
fn marked(owner: &str, id: &str) -> String {
    format!("using static {owner}; // {}", crate::via(id))
}

/// Whether `line` is a `using static` proptastic added with a pin, as it added it.
pub fn is_marked(line: &str) -> bool {
    let Some((owner, id)) = line
        .trim()
        .strip_prefix("using static ")
        .and_then(|rest| rest.split_once("; // proptastic: "))
    else {
        return false;
    };
    named(owner)
        && id
            .strip_prefix('c')
            .is_some_and(|hex| !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Whether `line` is a `using` directive, global or not.
fn is_using(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or_default().trim();
    let words: Vec<&str> = code.split_whitespace().collect();
    let directive = match words.as_slice() {
        ["global", rest @ ..] => rest,
        all => all,
    };
    directive.first() == Some(&"using") && code.ends_with(';') && !code.contains('(')
}

/// Where a using goes in `lines`: after the last `using` before the first declaration, indented as
/// it; else before the `namespace`, else before the first declaration, each indented as that line,
/// with a blank line after. The index, the indent, and whether a blank line follows.
fn using_place<'a>(lines: &[&'a str]) -> (usize, &'a str, bool) {
    let mut last = None;
    let mut first = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let skipped = ["//", "/*", "*", "#", "extern alias", "{"];
        if trimmed.is_empty() || skipped.iter().any(|start| trimmed.starts_with(start)) {
            continue;
        }
        if is_using(trimmed) {
            last = Some(index);
            continue;
        }
        first = first.or(Some(index));
        if !trimmed.starts_with("namespace ") {
            break;
        }
    }
    let indent = |index: usize| lines.get(index).map_or("", |line| crate::indent_of(line));
    match last {
        Some(last) => (last + 1, indent(last), false),
        None => {
            let first = first.unwrap_or(lines.len());
            (first, indent(first), true)
        }
    }
}

/// `pinned` with `using static <owner>;` put in among its file's usings, marked as the pin's for
/// `id`, its line moved down by what went in above it.
fn with_using(pinned: Pinned, owner: &str, id: &str) -> Pinned {
    let ending = if pinned.text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = pinned.text.lines().collect();
    let (place, indent, blank) = using_place(&lines);
    let using = format!("{indent}{}", marked(owner, id));
    let added: Vec<&str> = if blank {
        vec![using.as_str(), ""]
    } else {
        vec![using.as_str()]
    };
    let moved = added.len();
    lines.splice(place..place, added);
    let mut text = lines.join(ending);
    if pinned.text.ends_with('\n') {
        text.push_str(ending);
    }
    Pinned {
        text,
        line: pinned.line + moved,
        inserted: pinned.inserted,
        using: Some(Found {
            line: place + 1,
            text: using.clone(),
        }),
    }
}

/// The line proptastic pinned for `id` in `source`, as it inserted it: an `.Example(…)` alone on
/// its line, closed there, then `.Via("proptastic: <id>")` and nothing after it.
pub fn find(source: &str, id: &str) -> Option<Found> {
    crate::found(source, id, ".Example", ".Via")
}

/// `source` without the line proptastic pinned for `id`, and the line taken out; `None` when it
/// isn't there as inserted. Once no pin of proptastic's is left in the file, the usings it marked
/// go too, each with the blank line it added after it.
pub fn remove(source: &str, id: &str) -> Option<(String, Found)> {
    let removed = crate::without(source, find(source, id)?);
    removed.map(|(rest, found)| {
        if rest.contains(".Via(\"proptastic: ") {
            (rest, found)
        } else {
            (without_marked(&rest), found)
        }
    })
}

/// The usings proptastic marked in `source`, as they are: each line, from 1, and its text.
pub fn marked_usings(source: &str) -> Vec<Found> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| is_marked(line))
        .map(|(index, line)| Found {
            line: index + 1,
            text: line.to_string(),
        })
        .collect()
}

/// `source` without the usings proptastic marked, and the blank line after each that it added:
/// one that follows a using with no using above it.
fn without_marked(source: &str) -> String {
    let ending = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<&str> = source.lines().collect();
    let mut kept = Vec::with_capacity(lines.len());
    let mut skip_blank = false;
    for (index, line) in lines.iter().enumerate() {
        if skip_blank && line.trim().is_empty() {
            skip_blank = false;
            continue;
        }
        skip_blank = false;
        if is_marked(line) {
            let above = index.checked_sub(1).map(|above| lines[above]);
            skip_blank = !above.is_some_and(is_using);
            continue;
        }
        kept.push(*line);
    }
    let mut text = kept.join(ending);
    if source.ends_with('\n') {
        text.push_str(ending);
    }
    text
}

#[cfg(test)]
mod tests;
