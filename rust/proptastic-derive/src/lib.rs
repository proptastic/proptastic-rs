//! `#[derive(Arbitrary)]` and `#[derive(SourceForm)]`, read straight from
//! the token stream: no syn, no quote, so the derive costs almost nothing
//! to compile. It covers structs (named, tuple, unit) and enums without
//! generics, which is what a spike needs.

use proc_macro::{Delimiter, TokenStream, TokenTree};

/// Derives `Arbitrary` (every field drawn by type, the first enum variant
/// the simplest) and `SourceForm` with it.
#[proc_macro_derive(Arbitrary)]
pub fn derive_arbitrary(input: TokenStream) -> TokenStream {
    emit(input, |item| {
        format!("{}\n{}", arbitrary(item), source_form(item))
    })
}

/// Derives `SourceForm`: the value prints as the literal that builds it.
#[proc_macro_derive(SourceForm)]
pub fn derive_source_form(input: TokenStream) -> TokenStream {
    emit(input, source_form)
}

fn emit(input: TokenStream, write: impl Fn(&Item) -> String) -> TokenStream {
    let code = match parse(input) {
        Ok(item) => write(&item),
        Err(why) => format!("compile_error!({why:?});"),
    };
    code.parse().expect("derived code parses")
}

enum Fields {
    Named(Vec<String>),
    Tuple(usize),
    Unit,
}

struct Item {
    name: String,
    /// One `(None, fields)` for a struct; `(Some(variant), fields)` per variant.
    shapes: Vec<(Option<String>, Fields)>,
    is_enum: bool,
}

fn parse(input: TokenStream) -> Result<Item, String> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let mut i = 0;
    let keyword = loop {
        match tokens.get(i) {
            Some(TokenTree::Ident(id))
                if id.to_string() == "struct" || id.to_string() == "enum" =>
            {
                break id.to_string();
            }
            Some(_) => i += 1,
            None => return Err("derive works on a struct or an enum".into()),
        }
    };
    let name = match tokens.get(i + 1) {
        Some(TokenTree::Ident(id)) => id.to_string(),
        _ => return Err("expected a type name".into()),
    };
    let body = tokens.get(i + 2);
    if matches!(body, Some(TokenTree::Punct(p)) if p.as_char() == '<') {
        return Err("the spike's derive doesn't take generic types yet".into());
    }
    if keyword == "struct" {
        let fields = match body {
            Some(TokenTree::Group(g)) => fields(g.delimiter(), g.stream()),
            _ => Fields::Unit,
        };
        return Ok(Item {
            name,
            shapes: vec![(None, fields)],
            is_enum: false,
        });
    }
    let Some(TokenTree::Group(g)) = body else {
        return Err("expected the enum's variants".into());
    };
    let mut shapes = Vec::new();
    for variant in split_commas(g.stream()) {
        let variant = skip_attributes(variant);
        let Some(TokenTree::Ident(id)) = variant.first() else {
            continue;
        };
        let fields = match variant.get(1) {
            Some(TokenTree::Group(g)) => fields(g.delimiter(), g.stream()),
            _ => Fields::Unit,
        };
        shapes.push((Some(id.to_string()), fields));
    }
    if shapes.is_empty() {
        return Err("an enum with no variants has no values to draw".into());
    }
    Ok(Item {
        name,
        shapes,
        is_enum: true,
    })
}

fn fields(delimiter: Delimiter, stream: TokenStream) -> Fields {
    let parts = split_commas(stream);
    match delimiter {
        Delimiter::Parenthesis => Fields::Tuple(parts.len()),
        Delimiter::Brace => Fields::Named(
            parts
                .into_iter()
                .filter_map(|field| {
                    // [attributes] [pub[(…)]] name : type
                    let field = skip_attributes(field);
                    let colon = field
                        .iter()
                        .position(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ':'))?;
                    match &field[colon - 1] {
                        TokenTree::Ident(id) => Some(id.to_string()),
                        _ => None,
                    }
                })
                .collect(),
        ),
        _ => Fields::Unit,
    }
}

/// Splits at commas outside `<…>`; groups are single tokens already.
fn split_commas(stream: TokenStream) -> Vec<Vec<TokenTree>> {
    let (mut parts, mut current, mut angles) = (Vec::new(), Vec::new(), 0i32);
    for token in stream {
        match &token {
            TokenTree::Punct(p) if p.as_char() == '<' => angles += 1,
            TokenTree::Punct(p) if p.as_char() == '>' => angles -= 1,
            TokenTree::Punct(p) if p.as_char() == ',' && angles == 0 => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(token);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn skip_attributes(tokens: Vec<TokenTree>) -> Vec<TokenTree> {
    let mut i = 0;
    while matches!(tokens.get(i), Some(TokenTree::Punct(p)) if p.as_char() == '#') {
        i += 2;
    }
    tokens.into_iter().skip(i).collect()
}

fn path(item: &Item, variant: &Option<String>) -> String {
    match variant {
        Some(v) => format!("{}::{v}", item.name),
        None => item.name.clone(),
    }
}

/// Combines the fields' default domains in the combined form, the same way
/// a person would: `domain_of((any(), any()), |(a, b)| Self { a, b })`. More
/// than six fields nest in tuples of six.
fn arbitrary(item: &Item) -> String {
    let build = |variant: &Option<String>, fields: &Fields| {
        let path = path(item, variant);
        let (names, value) = match fields {
            Fields::Named(names) => (names.clone(), format!("{path} {{ {} }}", names.join(", "))),
            Fields::Tuple(n) => {
                let names: Vec<String> = (0..*n).map(|i| format!("f{i}")).collect();
                let value = format!("{path}({})", names.join(", "));
                (names, value)
            }
            Fields::Unit => (Vec::new(), path),
        };
        if names.is_empty() {
            return format!("::proptastic::domain_of((), |()| {value})");
        }
        let chunks: Vec<&[String]> = names.chunks(6).collect();
        let tuple = |part: &[String], each: &dyn Fn(&String) -> String| {
            format!(
                "({},)",
                part.iter().map(each).collect::<Vec<_>>().join(", ")
            )
        };
        let any = |_: &String| "::proptastic::any()".to_string();
        let name = |n: &String| n.clone();
        let (domains, pattern) = if chunks.len() == 1 {
            (tuple(chunks[0], &any), tuple(chunks[0], &name))
        } else {
            let nest = |each: &dyn Fn(&String) -> String| {
                let parts: Vec<String> = chunks.iter().map(|c| tuple(c, each)).collect();
                format!("({},)", parts.join(", "))
            };
            (nest(&any), nest(&name))
        };
        format!("::proptastic::domain_of({domains}, |{pattern}| {value})")
    };
    let body = if item.is_enum {
        let last = item.shapes.len() - 1;
        let arms: String = item
            .shapes
            .iter()
            .enumerate()
            .map(|(i, (v, f))| {
                let pattern = if i == last { "_".into() } else { i.to_string() };
                format!("{pattern} => ::std::boxed::Box::new({}),\n", build(v, f))
            })
            .collect();
        format!(
            "::proptastic::Domain::flat_map(\n\
             ::proptastic::integers::<usize>().at_most({last}),\n\
             |i| -> ::std::boxed::Box<dyn ::proptastic::Domain<Self>> {{ match i {{ {arms} }} }},\n)"
        )
    } else {
        let (v, f) = &item.shapes[0];
        build(v, f)
    };
    format!(
        "impl ::proptastic::Arbitrary for {} {{\n\
         fn arbitrary() -> impl ::proptastic::Domain<Self> {{ {body} }}\n}}",
        item.name
    )
}

fn source_form(item: &Item) -> String {
    let arms: String = item
        .shapes
        .iter()
        .map(|(variant, fields)| {
            let path = path(item, variant);
            let form = |name: &str| format!("::proptastic::SourceForm::source_form({name})?");
            match fields {
                Fields::Named(names) => {
                    let parts: Vec<String> = names
                        .iter()
                        .map(|n| format!("format!(\"{n}: {{}}\", {})", form(n)))
                        .collect();
                    format!(
                        "{path} {{ {} }} => format!(\"{path} {{{{ {{}} }}}}\", [{}].join(\", \")),\n",
                        names.join(", "),
                        parts.join(", ")
                    )
                }
                Fields::Tuple(n) => {
                    let names: Vec<String> = (0..*n).map(|i| format!("f{i}")).collect();
                    let args: Vec<String> = names.iter().map(|n| form(n)).collect();
                    format!(
                        "{path}({}) => format!(\"{path}({{}})\", [{}].join(\", \")),\n",
                        names.join(", "),
                        args.join(", ")
                    )
                }
                Fields::Unit => format!("{path} => \"{path}\".to_string(),\n"),
            }
        })
        .collect();
    format!(
        "impl ::proptastic::SourceForm for {} {{\n\
         #[allow(unused_variables)]\n\
         fn source_form(&self) -> ::std::option::Option<String> {{\n\
         ::std::option::Option::Some(match self {{ {arms} }})\n}}\n}}",
        item.name
    )
}
