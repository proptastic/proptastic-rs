//! How the commands name a property (decision 180): from its test's outermost class, module or
//! suite, as its events' `property` does, its package, crate or module left out; its innermost
//! one's alone, as proptastic named it before; and the name its framework shows, where the code
//! gives one, quoted after the name as the edition's string literal.
//!
//! A property's edition is told from its id, as the manifests' ids differ: Java's has a `#`,
//! `com.example.NestedTest$Inner#keepsSize()`; Rust's the binary id and a space,
//! `bank tests::inner::keeps_size`, or a path or an `.id(…)` alone; Swift's a `/`,
//! `LedgerTests.Outer.Inner/keepsSize()`; C#'s a `#` and no parenthesis,
//! `Bank.AccountTests+Transfers#KeepsTotal`.

use proptastic_files::escaping;
use proptastic_files::manifest::Property;

use crate::select::Named;

/// The edition whose manifest a property is in, as its id tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edition {
    Java,
    Rust,
    Swift,
    Csharp,
}

impl Edition {
    fn of(property: &Property) -> Self {
        Self::of_id(&property.id)
    }

    /// The edition whose manifest has the id `id`.
    fn of_id(id: &str) -> Self {
        if id.contains('#') && id.ends_with(')') {
            Self::Java
        } else if id.contains('#') {
            Self::Csharp
        } else if id.contains(' ') || !id.contains('/') {
            Self::Rust
        } else {
            Self::Swift
        }
    }
}

/// The name a property goes by, from its outermost class, module or suite: Java's class's binary
/// name after its package, and the method, `NestedTest$Inner$Deeper#keepsSizeDeep`; Rust's test
/// path within its binary, `tests::inner::keeps_size_deep`, as its id has it after the binary id,
/// or the function's name alone at the binary's top;
/// Swift's suites after the module, `/` and the test's name, `Outer.Inner/keepsSizeDeep()`, or the
/// name alone for a test in no suite.
pub fn header(property: &Property) -> String {
    match Edition::of(property) {
        Edition::Java => {
            let class = &property.class;
            let outermost = class.find('$').unwrap_or(class.len());
            let package = class[..outermost].rfind('.').map_or(0, |dot| dot + 1);
            format!("{}#{}", &class[package..], property.method)
        }
        Edition::Rust => match rust_module(property) {
            "" => property.method.clone(),
            module => format!("{module}::{}", property.method),
        },
        Edition::Swift => match property.class.split_once('.') {
            Some((_, suites)) => format!("{suites}/{}", property.method),
            None => property.method.clone(),
        },
        Edition::Csharp => {
            let class = &property.class;
            let outermost = class.find(['+', '`']).unwrap_or(class.len());
            let namespace = class[..outermost].rfind('.').map_or(0, |dot| dot + 1);
            format!("{}#{}", &class[namespace..], property.method)
        }
    }
}

/// The name of the innermost class, module or suite a property is in, and its test's, as
/// proptastic named it before decision 180, which `--only` still takes: `Deeper#keepsSizeDeep`,
/// `inner::keeps_size_deep`, `Inner/keepsSizeDeep()`.
pub fn innermost(property: &Property) -> String {
    let class = &property.class;
    match Edition::of(property) {
        Edition::Java => {
            let last = class.rfind(['.', '$']).map_or(0, |at| at + 1);
            format!("{}#{}", &class[last..], property.method)
        }
        Edition::Rust => {
            match rust_module(property)
                .rsplit("::")
                .next()
                .filter(|last| !last.is_empty())
            {
                Some(last) => format!("{last}::{}", property.method),
                None => property.method.clone(),
            }
        }
        Edition::Swift => match class.split_once('.') {
            Some((_, suites)) => {
                let last = suites.rsplit('.').next().unwrap_or(suites);
                format!("{last}/{}", property.method)
            }
            None => property.method.clone(),
        },
        Edition::Csharp => {
            let named = class.find('`').unwrap_or(class.len());
            let last = class[..named].rfind(['.', '+']).map_or(0, |at| at + 1);
            format!("{}#{}", &class[last..], property.method)
        }
    }
}

/// `name` spelled as a C# id spells a test's, for a property of C#'s manifest: each space, comma or
/// parenthesis a `_`, as the id of an F# test written `any bytes read as a header or none` has
/// `any_bytes_read_as_a_header_or_none`. `None` for another edition's property, as a Java id's
/// parentheses and commas and a Rust id's space are its own.
pub fn spelled_as_id(property: &Property, name: &str) -> Option<String> {
    (Edition::of(property) == Edition::Csharp).then(|| name.replace([' ', ',', '(', ')'], "_"))
}

/// A Rust property's module path within its test binary, its class after the binary id and a
/// space, `tests::inner`; empty at the binary's top, or where the class is the binary id alone.
fn rust_module(property: &Property) -> &str {
    property
        .class
        .split_once(' ')
        .map_or("", |(_, module)| module)
}

/// `name`, then the name `property`'s framework shows, quoted, when the code gives one:
/// `SortTest#keepsSize ("sorting keeps every element")`.
pub fn with_display(name: String, property: &Named) -> String {
    labelled(name, property.display_name.as_deref(), &property.id)
}

/// `name`, then `display`, the name the framework of the property whose id is `id` shows, quoted
/// as its edition's string literal, when there's one: as a report's `name` and `displayName` read.
pub fn labelled(name: String, display: Option<&str>, id: &str) -> String {
    match display {
        Some(display) => format!("{name} ({})", literal(display, Edition::of_id(id))),
        None => name,
    }
}

/// A property as people read it: its [`header`], then the name its framework shows, quoted.
pub fn shown(property: &Named) -> String {
    with_display(header(property), property)
}

/// `text` as `edition`'s string literal: quotes, backslashes, line feeds, tabs and returns by
/// their short escapes, and each character a reader can't see escaped, as each edition escapes a
/// drawn string: Java's `\u202e`, a UTF-16 unit each, Rust's and Swift's `\u{202e}`, C#'s
/// `\u202e`, or `\U0001f600` past the basic plane.
fn literal(text: &str, edition: Edition) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            _ if escaping::escaped(c) => out.push_str(&unicode(c, edition)),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `c` as `edition`'s escape for any character.
fn unicode(c: char, edition: Edition) -> String {
    match edition {
        Edition::Rust | Edition::Swift => format!("\\u{{{:x}}}", u32::from(c)),
        Edition::Csharp if u32::from(c) > 0xffff => format!("\\U{:08x}", u32::from(c)),
        Edition::Csharp => format!("\\u{:04x}", u32::from(c)),
        Edition::Java => {
            let mut units = [0_u16; 2];
            c.encode_utf16(&mut units)
                .iter()
                .map(|unit| format!("\\u{unit:04x}"))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests;
