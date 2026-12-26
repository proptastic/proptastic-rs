//! `#[derive(Arbitrary)]`: a struct drawn field by field, an enum as a `one_of` of its variants in
//! the order declared, and a field token for each of a struct's fields, `Trade::QUANTITY`.

use crate::tree::{Delim, Tree, split_commas, written};

/// A struct or an enum as the derive reads it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub name: String,
    pub body: Body,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Body {
    Struct(Fields),
    Enum(Vec<Variant>),
}

/// An enum's variant: its name, its weight, and its fields.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Variant {
    pub name: String,
    pub weight: u32,
    pub fields: Fields,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fields {
    Named(Vec<Field>),
    Unnamed(Vec<Field>),
    Unit,
}

/// A field: its name (`quantity`, or its place, `0`), its visibility as written, and its type.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Field {
    pub name: String,
    pub visibility: String,
    pub ty: String,
}

/// The `Arbitrary` impl and field tokens for the item `trees` declare, or why they can't be
/// derived.
pub(crate) fn derive(trees: &[Tree]) -> Result<String, String> {
    Ok(implemented(&item(trees)?))
}

/// The item `trees` declare: a struct or an enum without generics.
pub(crate) fn item(trees: &[Tree]) -> Result<Item, String> {
    let keyword = trees
        .iter()
        .position(|tree| tree.is_ident("struct") || tree.is_ident("enum"))
        .ok_or("derive(Arbitrary) is for a struct or an enum")?;
    let attributes = attributes(&trees[..keyword]).0;
    if attributes.iter().any(|attribute| ours(attribute)) {
        return Err(
            "derive(Arbitrary) takes `#[proptastic(…)]` only on an enum's variant, as \
             `#[proptastic(weighted = 3)]`"
                .into(),
        );
    }
    let Some(Tree::Ident(name)) = trees.get(keyword + 1) else {
        return Err("derive(Arbitrary) needs the type's name".into());
    };
    let body = trees.get(keyword + 2);
    if body.is_some_and(|tree| tree.is_punct('<')) {
        return Err(format!(
            "derive(Arbitrary) doesn't take a generic type yet: write `impl Arbitrary for \
             {name}<…>` by hand"
        ));
    }
    let body = if trees[keyword].is_ident("struct") {
        Body::Struct(fields(body)?)
    } else {
        Body::Enum(variants(name, body)?)
    };
    Ok(Item {
        name: name.clone(),
        body,
    })
}

/// The attributes in front of `trees`, each the inside of its `#[…]`, and what follows them.
fn attributes(trees: &[Tree]) -> (Vec<&[Tree]>, &[Tree]) {
    let mut found = Vec::new();
    let mut rest = trees;
    while let [hash, Tree::Group(Delim::Bracket, inner), after @ ..] = rest {
        if !hash.is_punct('#') {
            break;
        }
        found.push(inner.as_slice());
        rest = after;
    }
    (found, rest)
}

/// Whether an attribute's inside is proptastic's: `proptastic(…)`.
fn ours(attribute: &[Tree]) -> bool {
    attribute
        .first()
        .is_some_and(|word| word.is_ident("proptastic"))
}

/// The visibility in front of `trees`, as written, `pub(crate)` or none, and what follows it.
fn visibility(trees: &[Tree]) -> (String, &[Tree]) {
    match trees {
        [vis, group @ Tree::Group(Delim::Paren, _), after @ ..] if vis.is_ident("pub") => {
            (written(&[vis.clone(), group.clone()]), after)
        }
        [vis, after @ ..] if vis.is_ident("pub") => ("pub".into(), after),
        _ => (String::new(), trees),
    }
}

/// An enum's variants, in the order declared, each with its weight.
fn variants(name: &str, body: Option<&Tree>) -> Result<Vec<Variant>, String> {
    let Some(Tree::Group(Delim::Brace, inner)) = body else {
        return Err("derive(Arbitrary) needs the enum's variants".into());
    };
    let mut variants = Vec::new();
    for declared in split_commas(inner) {
        let (attributes, rest) = attributes(declared);
        let [Tree::Ident(variant), rest @ ..] = rest else {
            continue;
        };
        variants.push(Variant {
            name: variant.clone(),
            weight: weight(&attributes)?,
            fields: fields(rest.first())?,
        });
    }
    if variants.is_empty() {
        return Err(format!(
            "{name} has no variants, so it has no values to draw"
        ));
    }
    Ok(variants)
}

/// A variant's weight: 1, unless `#[proptastic(weighted = n)]` says, `n` at least 1.
fn weight(attributes: &[&[Tree]]) -> Result<u32, String> {
    let mut weight = 1;
    for attribute in attributes.iter().filter(|attribute| ours(attribute)) {
        let said = match attribute {
            [_, Tree::Group(Delim::Paren, inside)] => match inside.as_slice() {
                [key, equals, Tree::Literal(n)]
                    if key.is_ident("weighted") && equals.is_punct('=') =>
                {
                    n.replace('_', "").parse::<u32>().ok().filter(|n| *n >= 1)
                }
                _ => None,
            },
            _ => None,
        };
        weight = said.ok_or(
            "derive(Arbitrary) reads `#[proptastic(weighted = n)]` on a variant, n a whole number \
             of 1 or more",
        )?;
    }
    Ok(weight)
}

/// The fields `body`, the group after a name, declares.
fn fields(body: Option<&Tree>) -> Result<Fields, String> {
    Ok(match body {
        Some(Tree::Group(Delim::Brace, inner)) => Fields::Named(declared(inner, true)?),
        Some(Tree::Group(Delim::Paren, inner)) => Fields::Unnamed(declared(inner, false)?),
        _ => Fields::Unit,
    })
}

/// Each field `inner` declares, `name: Type` when `named`, else `Type` named by its place.
fn declared(inner: &[Tree], named: bool) -> Result<Vec<Field>, String> {
    let mut fields = Vec::new();
    for (place, field) in split_commas(inner).into_iter().enumerate() {
        let (attributes, rest) = attributes(field);
        if attributes.iter().any(|attribute| ours(attribute)) {
            return Err(
                "derive(Arbitrary) takes no `#[proptastic(…)]` on a field: give the \
                 field a domain with `.with(…)`"
                    .into(),
            );
        }
        let (visibility, rest) = visibility(rest);
        let (name, ty) = match rest {
            [Tree::Ident(name), colon, ty @ ..] if named && colon.is_punct(':') => {
                (name.clone(), ty)
            }
            _ if named => continue,
            _ => (place.to_string(), rest),
        };
        fields.push(Field {
            name,
            visibility,
            ty: written(ty),
        });
    }
    Ok(fields)
}

/// The field token's name: `quantity` as `QUANTITY`, `tradeDate` as `TRADE_DATE`, `r#type` as
/// `TYPE`, and a tuple struct's `0` as `_0`.
pub(crate) fn token(field: &str) -> String {
    let field = field.strip_prefix("r#").unwrap_or(field);
    if field.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{field}");
    }
    let mut out = String::new();
    let mut lower = false;
    for c in field.chars() {
        if c.is_uppercase() && lower {
            out.push('_');
        }
        lower = c.is_lowercase() || c.is_ascii_digit();
        out.extend(c.to_uppercase());
    }
    out
}

/// The field tokens, then the impl.
pub(crate) fn implemented(item: &Item) -> String {
    let name = &item.name;
    let (tokens, draw, holds) = match &item.body {
        Body::Struct(fields) => {
            let value = built(name, fields, &|field| {
                format!("by_type.field(source, {name}::{})", token(&field.name))
            });
            let draw = format!(
                "by_type.record::<Self>(source, |{}| {value})",
                used("source", fields)
            );
            (tokens(name, fields), draw, holding(fields))
        }
        Body::Enum(variants) => {
            let each: String = variants.iter().map(|v| variant_drawn(name, v)).collect();
            let draw = format!("by_type.one_of::<Self>(source, &[\n{each}])");
            let parts: String = variants.iter().map(|v| holding(&v.fields)).collect();
            let holds = format!("parts.cases({});\n{parts}", variants.len());
            (String::new(), draw, holds)
        }
    };
    let holds = if holds.is_empty() {
        String::new()
    } else {
        format!("fn holds(parts: &mut ::proptastic::Parts) {{\n{holds}}}\n")
    };
    format!(
        "{tokens}#[automatically_derived]\n\
         impl ::proptastic::Arbitrary for {name} {{\n\
         fn arbitrary(source: &mut ::proptastic::Source, by_type: &::proptastic::ByType<'_>) -> Self {{\n\
         {draw}\n}}\n\
         {holds}\
         }}\n"
    )
}

/// `name` as a closure's parameter: `_name` where `fields` has none to use it.
fn used(name: &str, fields: &Fields) -> String {
    match fields {
        Fields::Named(fields) | Fields::Unnamed(fields) if !fields.is_empty() => name.to_string(),
        _ => format!("_{name}"),
    }
}

/// A struct's field tokens, each with its field's visibility, in an impl of the struct's own.
fn tokens(name: &str, fields: &Fields) -> String {
    let (Fields::Named(fields) | Fields::Unnamed(fields)) = fields else {
        return String::new();
    };
    if fields.is_empty() {
        return String::new();
    }
    let constants: String = fields
        .iter()
        .enumerate()
        .map(|(place, field)| {
            let token = token(&field.name);
            let visibility = &field.visibility;
            let space = if visibility.is_empty() { "" } else { " " };
            format!(
                "/// The field token for `{name}`'s `{field}`, for `any::<{name}>().with({name}::{token}, …)`.\n\
                 {visibility}{space}const {token}: ::proptastic::Field<{name}, {ty}> = \
                 ::proptastic::Field::new({place}, \"{name}::{token}\");\n",
                field = field.name,
                ty = field.ty,
            )
        })
        .collect();
    format!("#[automatically_derived]\nimpl {name} {{\n{constants}}}\n")
}

/// The value at `path`, each field drawn by `each`: `Trade { quantity: … }`, `Pair(…, …)`.
fn built(path: &str, fields: &Fields, each: &dyn Fn(&Field) -> String) -> String {
    match fields {
        Fields::Named(fields) => {
            let drawn: Vec<String> = fields
                .iter()
                .map(|field| format!("{}: {}", field.name, each(field)))
                .collect();
            format!("{path} {{ {} }}", drawn.join(", "))
        }
        Fields::Unnamed(fields) => {
            let drawn: Vec<String> = fields.iter().map(each).collect();
            format!("{path}({})", drawn.join(", "))
        }
        Fields::Unit => path.to_string(),
    }
}

/// The variant as `one_of` takes it: its weight, the types it holds, and how it's drawn, its
/// fields in a record's span.
fn variant_drawn(name: &str, variant: &Variant) -> String {
    let fields = &variant.fields;
    let path = format!("{name}::{}", variant.name);
    let drawn = match fields {
        Fields::Unit => format!("|_source, _by_type| {path}"),
        _ => format!(
            "|source, by_type| by_type.fields(source, |{}| {})",
            used("source", fields),
            built(&path, fields, &|_| "by_type.part(source)".to_string())
        ),
    };
    format!(
        "::proptastic::Variant::new({}, |{}| {{\n{}}}, {drawn}),\n",
        variant.weight,
        used("parts", fields),
        holding(fields),
    )
}

/// `parts.holds::<T>();` for each field's type.
fn holding(fields: &Fields) -> String {
    let (Fields::Named(fields) | Fields::Unnamed(fields)) = fields else {
        return String::new();
    };
    fields
        .iter()
        .map(|field| format!("parts.holds::<{}>();\n", field.ty))
        .collect()
}

#[cfg(test)]
mod tests;
