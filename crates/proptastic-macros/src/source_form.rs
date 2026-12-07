//! `#[derive(SourceForm)]`: a struct or an enum written as the literal that builds it.

use crate::tree::{Delim, Tree, split_commas, unadorned, written};

/// A struct's or an enum's name and shapes, read from its tokens.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub name: String,
    /// One shape for a struct, its name its path; one for each variant, `Side::Buy`.
    pub shapes: Vec<Shape>,
}

/// A struct, or one variant: its path and its fields.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Shape {
    pub path: String,
    pub fields: Fields,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fields {
    /// Each field's name.
    Named(Vec<String>),
    /// Each field's type, as its declaration writes it.
    Unnamed(Vec<String>),
    Unit,
}

/// The `SourceForm` impl for the item `trees` declare, or why it can't be derived.
pub(crate) fn derive(trees: &[Tree]) -> Result<String, String> {
    Ok(implemented(&item(trees)?))
}

/// The item `trees` declare: a struct or an enum without generics.
pub(crate) fn item(trees: &[Tree]) -> Result<Item, String> {
    let keyword = trees
        .iter()
        .position(|tree| tree.is_ident("struct") || tree.is_ident("enum"))
        .ok_or("derive(SourceForm) is for a struct or an enum")?;
    let Some(Tree::Ident(name)) = trees.get(keyword + 1) else {
        return Err("derive(SourceForm) needs the type's name".into());
    };
    let body = trees.get(keyword + 2);
    if body.is_some_and(|tree| tree.is_punct('<')) {
        return Err(format!(
            "derive(SourceForm) doesn't take a generic type yet: write `impl SourceForm for \
             {name}<…>` by hand"
        ));
    }
    let shapes = if trees[keyword].is_ident("struct") {
        vec![shape(name.clone(), body)]
    } else {
        variants(name, body)?
    };
    Ok(Item {
        name: name.clone(),
        shapes,
    })
}

/// An enum's variants, each with its path: `Side::Buy`.
fn variants(name: &str, body: Option<&Tree>) -> Result<Vec<Shape>, String> {
    let Some(Tree::Group(Delim::Brace, inner)) = body else {
        return Err("derive(SourceForm) needs the enum's variants".into());
    };
    let shapes: Vec<Shape> = split_commas(inner)
        .into_iter()
        .map(unadorned)
        .filter_map(|variant| match variant {
            [Tree::Ident(variant), rest @ ..] => {
                Some(shape(format!("{name}::{variant}"), rest.first()))
            }
            _ => None,
        })
        .collect();
    if shapes.is_empty() {
        return Err(format!(
            "{name} has no variants, so it has no values to write"
        ));
    }
    Ok(shapes)
}

/// The shape whose fields `body`, the group after its name, holds.
fn shape(path: String, body: Option<&Tree>) -> Shape {
    let fields = match body {
        Some(Tree::Group(Delim::Brace, inner)) => Fields::Named(names(inner)),
        Some(Tree::Group(Delim::Paren, inner)) => Fields::Unnamed(
            split_commas(inner)
                .into_iter()
                .map(|field| written(unadorned(field)))
                .collect(),
        ),
        _ => Fields::Unit,
    };
    Shape { path, fields }
}

/// The names of the fields `inner` declares, each `name: Type`.
fn names(inner: &[Tree]) -> Vec<String> {
    split_commas(inner)
        .into_iter()
        .filter_map(|field| match unadorned(field) {
            [Tree::Ident(name), colon, ..] if colon.is_punct(':') => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// The impl: each method a `match` over the item's shapes.
pub(crate) fn implemented(item: &Item) -> String {
    let arms = |arm: fn(&Shape) -> String| item.shapes.iter().map(arm).collect::<String>();
    format!(
        "#[automatically_derived]\n\
         impl ::proptastic::SourceForm for {name} {{\n\
         fn source_form(&self) -> ::core::option::Option<::proptastic::Form> {{\n\
         ::core::option::Option::Some(match self {{\n{source}}})\n}}\n\
         fn shown(&self) -> ::proptastic::Form {{\n\
         match self {{\n{shown}}}\n}}\n\
         fn unnamed(&self, shapes: &mut ::std::vec::Vec<::std::string::String>) {{\n\
         match self {{\n{unnamed}}}\n}}\n\
         fn plain(&self) -> ::core::option::Option<::proptastic::Plain> {{\n\
         match self {{\n{plain}}}\n}}\n\
         }}\n",
        name = item.name,
        source = arms(|shape| arm(shape, "pinned", "?")),
        shown = arms(|shape| arm(shape, "shown", "")),
        unnamed = arms(unnamed_arm),
        plain = arms(plain_arm),
    )
}

/// The pattern that binds `shape`'s fields: `Order { held, limit }`, `Point(f0, f1)`, `Side::Buy`.
fn pattern(shape: &Shape) -> String {
    match &shape.fields {
        Fields::Named(names) => format!("{} {{ {} }}", shape.path, names.join(", ")),
        Fields::Unnamed(types) => format!("{}({})", shape.path, bindings(types.len()).join(", ")),
        Fields::Unit => shape.path.clone(),
    }
}

/// `f0`, `f1`, … for a shape's unnamed fields.
fn bindings(count: usize) -> Vec<String> {
    (0..count).map(|index| format!("f{index}")).collect()
}

/// The arm that writes `shape` with the trait's method `method`, each field's form followed by
/// `then` (`?`, where a field with no source form leaves the whole without one).
fn arm(shape: &Shape, method: &str, then: &str) -> String {
    let form = |binding: &str| format!("::proptastic::SourceForm::{method}({binding}){then}");
    let path = &shape.path;
    let written = match &shape.fields {
        Fields::Named(names) => {
            let fields: Vec<String> = names
                .iter()
                .map(|name| {
                    format!(
                        "::proptastic::Form::field({:?}, {})",
                        format!("{name}: "),
                        form(name)
                    )
                })
                .collect();
            format!("::proptastic::Form::fields({path:?}, {})", listed(&fields))
        }
        Fields::Unnamed(types) => {
            let items: Vec<String> = bindings(types.len()).iter().map(|b| form(b)).collect();
            format!(
                "::proptastic::Form::call({:?}, {}, \")\")",
                format!("{path}("),
                listed(&items)
            )
        }
        Fields::Unit => format!("::proptastic::Form::text({path:?})"),
    };
    format!("{} => {written},\n", pattern(shape))
}

/// The arm that adds the types in `shape` whose source doesn't name their fields: `shape` itself
/// when its fields are unnamed, then those in its fields.
fn unnamed_arm(shape: &Shape) -> String {
    let each = |binding: &str| format!("::proptastic::SourceForm::unnamed({binding}, shapes);");
    let body = match &shape.fields {
        Fields::Named(names) => names.iter().map(|name| each(name)).collect(),
        Fields::Unnamed(types) => {
            let declared = format!("{}({})", shape.path, types.join(", "));
            let fields: String = bindings(types.len()).iter().map(|b| each(b)).collect();
            format!("::proptastic::unnamed_shape(shapes, {declared:?});{fields}")
        }
        Fields::Unit => String::new(),
    };
    format!("{} => {{{body}}}\n", pattern(shape))
}

/// The arm that gives `shape` as a plain value, as a TLA+ spec's `last` compares it: an enum's
/// unit variant as the text of its name; anything else, a struct among them, none.
fn plain_arm(shape: &Shape) -> String {
    let plain = match (&shape.fields, shape.path.rsplit_once("::")) {
        (Fields::Unit, Some((_, variant))) => format!(
            "::core::option::Option::Some(::proptastic::Plain::Text({:?}.to_string()))",
            variant
        ),
        _ => "::core::option::Option::None".to_string(),
    };
    let binding = match &shape.fields {
        Fields::Named(_) => format!("{} {{ .. }}", shape.path),
        Fields::Unnamed(_) => format!("{}(..)", shape.path),
        Fields::Unit => shape.path.clone(),
    };
    format!("{binding} => {plain},\n")
}

/// `items` as a `Vec`'s source: `Vec::new()` when there are none.
fn listed(items: &[String]) -> String {
    if items.is_empty() {
        "::std::vec::Vec::new()".to_string()
    } else {
        format!("::std::vec![{}]", items.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::lexed;

    fn read(text: &str) -> Result<Item, String> {
        item(&lexed(text))
    }

    #[test]
    fn a_struct_s_named_fields_are_read_past_attributes_and_visibility() {
        let item = read(
            "#[derive(SourceForm)] pub struct Order { #[doc = 1] pub held: i64, quantity: Vec<u8>, }",
        )
        .unwrap();
        assert_eq!(
            item,
            Item {
                name: "Order".into(),
                shapes: vec![Shape {
                    path: "Order".into(),
                    fields: Fields::Named(vec!["held".into(), "quantity".into()]),
                }],
            }
        );
    }

    #[test]
    fn a_tuple_struct_keeps_its_fields_types() {
        let item = read("struct Point(pub(crate) i64, HashMap<u8, u8>);").unwrap();
        assert_eq!(
            item.shapes[0].fields,
            Fields::Unnamed(vec!["i64".into(), "HashMap<u8, u8>".into()])
        );
        assert_eq!(
            read("struct Marker;").unwrap().shapes[0].fields,
            Fields::Unit
        );
    }

    #[test]
    fn an_enum_s_variants_take_its_name_as_their_path() {
        let item =
            read("enum Side { Buy, #[doc] Limit(u32), Stop { at: u32 }, Zero = 0 }").unwrap();
        let paths: Vec<&str> = item
            .shapes
            .iter()
            .map(|shape| shape.path.as_str())
            .collect();
        assert_eq!(
            paths,
            ["Side::Buy", "Side::Limit", "Side::Stop", "Side::Zero"]
        );
        assert_eq!(item.shapes[1].fields, Fields::Unnamed(vec!["u32".into()]));
        assert_eq!(item.shapes[2].fields, Fields::Named(vec!["at".into()]));
        assert_eq!(item.shapes[3].fields, Fields::Unit);
    }

    #[test]
    fn what_can_t_be_derived_is_refused() {
        assert_eq!(
            read("fn f() {}").unwrap_err(),
            "derive(SourceForm) is for a struct or an enum"
        );
        assert_eq!(
            read("struct").unwrap_err(),
            "derive(SourceForm) needs the type's name"
        );
        assert!(
            read("struct Pair<T>(T, T);")
                .unwrap_err()
                .contains("impl SourceForm for Pair<…>")
        );
        assert_eq!(
            read("enum Never {}").unwrap_err(),
            "Never has no variants, so it has no values to write"
        );
        assert_eq!(
            read("enum Never;").unwrap_err(),
            "derive(SourceForm) needs the enum's variants"
        );
        assert_eq!(
            read("enum Odd { 1 }").unwrap_err(),
            "Odd has no variants, so it has no values to write"
        );
    }

    #[test]
    fn a_field_without_a_name_is_skipped() {
        assert_eq!(names(&lexed("held: u8, 1, quantity u8")), ["held"]);
    }

    #[test]
    fn the_impl_matches_each_shape() {
        let item = read("enum Side { Buy, Limit(u32), Stop { at: u32 } }").unwrap();
        let code = implemented(&item);
        assert!(
            code.starts_with("#[automatically_derived]\nimpl ::proptastic::SourceForm for Side {"),
            "{code}"
        );
        assert!(
            code.contains("Side::Buy => ::proptastic::Form::text(\"Side::Buy\"),"),
            "{code}"
        );
        assert!(
            code.contains(
                "Side::Limit(f0) => ::proptastic::Form::call(\"Side::Limit(\", \
                 ::std::vec![::proptastic::SourceForm::pinned(f0)?], \")\"),"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "Side::Stop { at } => ::proptastic::Form::fields(\"Side::Stop\", \
                 ::std::vec![::proptastic::Form::field(\"at: \", ::proptastic::SourceForm::shown(at))]),"
            ),
            "{code}"
        );
        assert!(
            code.contains(
                "Side::Limit(f0) => {::proptastic::unnamed_shape(shapes, \"Side::Limit(u32)\");\
                 ::proptastic::SourceForm::unnamed(f0, shapes);}"
            ),
            "{code}"
        );
        assert!(
            code.contains("Side::Stop { at } => {::proptastic::SourceForm::unnamed(at, shapes);}"),
            "{code}"
        );
        assert!(code.contains("Side::Buy => {}"), "{code}");
    }

    #[test]
    fn a_struct_with_no_fields_writes_an_empty_list() {
        let code = derive(&lexed("struct Empty {}")).unwrap();
        assert!(
            code.contains("::proptastic::Form::fields(\"Empty\", ::std::vec::Vec::new())"),
            "{code}"
        );
        assert!(derive(&lexed("union U {}")).is_err());
    }
}
