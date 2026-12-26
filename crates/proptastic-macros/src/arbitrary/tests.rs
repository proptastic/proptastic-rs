use super::*;
use crate::tree::lexed;

fn read(text: &str) -> Result<Item, String> {
    item(&lexed(text))
}

fn field(name: &str, visibility: &str, ty: &str) -> Field {
    Field {
        name: name.into(),
        visibility: visibility.into(),
        ty: ty.into(),
    }
}

#[test]
fn a_struct_s_fields_keep_their_visibility_and_type() {
    let item = read(
        "#[derive(Arbitrary)] #[doc = 1] pub struct Trade { #[doc = 2] pub quantity: u32, \
         pub(crate) held: Vec<u8>, side: Side, }",
    )
    .unwrap();
    assert_eq!(
        item,
        Item {
            name: "Trade".into(),
            body: Body::Struct(Fields::Named(vec![
                field("quantity", "pub", "u32"),
                field("held", "pub(crate)", "Vec<u8>"),
                field("side", "", "Side"),
            ])),
        }
    );
}

#[test]
fn a_tuple_struct_s_fields_are_named_by_their_place() {
    let item = read("struct Pair(pub u8, HashMap<u8, u8>);").unwrap();
    assert_eq!(
        item.body,
        Body::Struct(Fields::Unnamed(vec![
            field("0", "pub", "u8"),
            field("1", "", "HashMap<u8, u8>"),
        ]))
    );
    assert_eq!(
        read("struct Marker;").unwrap().body,
        Body::Struct(Fields::Unit)
    );
}

#[test]
fn an_enum_s_variants_keep_their_order_and_weight() {
    let item = read(
        "enum Shape { Dot, #[doc] #[proptastic(weighted = 1_0)] Circle(u8), \
         Rect { w: u8 }, Zero = 0, 1 }",
    )
    .unwrap();
    let Body::Enum(variants) = item.body else {
        panic!("not an enum");
    };
    let read: Vec<(&str, u32)> = variants
        .iter()
        .map(|variant| (variant.name.as_str(), variant.weight))
        .collect();
    assert_eq!(read, [("Dot", 1), ("Circle", 10), ("Rect", 1), ("Zero", 1)]);
    assert_eq!(
        variants[1].fields,
        Fields::Unnamed(vec![field("0", "", "u8")])
    );
    assert_eq!(
        variants[2].fields,
        Fields::Named(vec![field("w", "", "u8")])
    );
    assert_eq!(variants[3].fields, Fields::Unit);
}

#[test]
fn a_field_without_a_name_is_skipped() {
    let item = read("struct Odd { held: u8, 1, quantity u8 }").unwrap();
    assert_eq!(
        item.body,
        Body::Struct(Fields::Named(vec![field("held", "", "u8")]))
    );
}

#[test]
fn what_can_t_be_derived_is_refused() {
    assert_eq!(
        read("fn f() {}").unwrap_err(),
        "derive(Arbitrary) is for a struct or an enum"
    );
    assert_eq!(
        read("struct").unwrap_err(),
        "derive(Arbitrary) needs the type's name"
    );
    assert!(
        read("struct Pair<T>(T, T);")
            .unwrap_err()
            .contains("impl Arbitrary for Pair<…>")
    );
    assert_eq!(
        read("enum Never {}").unwrap_err(),
        "Never has no variants, so it has no values to draw"
    );
    assert_eq!(
        read("enum Never;").unwrap_err(),
        "derive(Arbitrary) needs the enum's variants"
    );
}

#[test]
fn proptastic_s_attribute_goes_only_on_a_variant_with_a_weight() {
    assert_eq!(
        read("#[proptastic(weighted = 2)] enum Side { Buy }").unwrap_err(),
        "derive(Arbitrary) takes `#[proptastic(…)]` only on an enum's variant, as \
         `#[proptastic(weighted = 3)]`"
    );
    assert_eq!(
        read("struct Line { #[proptastic(with = q)] quantity: u8 }").unwrap_err(),
        "derive(Arbitrary) takes no `#[proptastic(…)]` on a field: give the field a domain \
         with `.with(…)`"
    );
    for wrong in [
        "weighted = 0",
        "weighted = x",
        "weight = 2",
        "weighted 2",
        "weighted = 2 = 3",
    ] {
        let refused = read(&format!("enum Side {{ #[proptastic({wrong})] Buy }}")).unwrap_err();
        assert!(
            refused.starts_with("derive(Arbitrary) reads `#[proptastic(weighted = n)]` on a"),
            "{refused}"
        );
    }
    assert!(read("enum Side { #[proptastic] Buy }").is_err());
    assert!(read("enum Side { #[serde(x)] #[doc] Buy }").is_ok());
    // Only `#[…]` is an attribute.
    assert!(read("x [proptastic(weighted = 2)] struct Line;").is_ok());
}

#[test]
fn a_field_token_is_its_name_in_upper_snake_case() {
    assert_eq!(token("quantity"), "QUANTITY");
    assert_eq!(token("trade_date"), "TRADE_DATE");
    assert_eq!(token("tradeDate"), "TRADE_DATE");
    assert_eq!(token("r#type"), "TYPE");
    assert_eq!(token("0"), "_0");
    assert_eq!(token("12"), "_12");
    assert_eq!(token("x2y"), "X2Y");
    assert_eq!(token("v2Max"), "V2_MAX");
    assert_eq!(token("URL"), "URL");
}

#[test]
fn a_struct_draws_each_field_by_its_token_in_a_record() {
    let code = derive(&lexed("struct Line { pub quantity: u32, side: Side }")).unwrap();
    assert!(
        code.starts_with("#[automatically_derived]\nimpl Line {\n"),
        "{code}"
    );
    assert!(
        code.contains(
            "pub const QUANTITY: ::proptastic::Field<Line, u32> = \
             ::proptastic::Field::new(0, \"Line::QUANTITY\");"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "\nconst SIDE: ::proptastic::Field<Line, Side> = \
             ::proptastic::Field::new(1, \"Line::SIDE\");"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "by_type.record::<Self>(source, |source| Line { quantity: by_type.field(source, \
             Line::QUANTITY), side: by_type.field(source, Line::SIDE) })"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "fn holds(parts: &mut ::proptastic::Parts) {\nparts.holds::<u32>();\n\
             parts.holds::<Side>();\n}"
        ),
        "{code}"
    );
    let pair = derive(&lexed("struct Pair(u8, i16);")).unwrap();
    assert!(
        pair.contains("Pair(by_type.field(source, Pair::_0), by_type.field(source, Pair::_1))"),
        "{pair}"
    );
}

#[test]
fn a_struct_with_no_fields_has_no_tokens_and_holds_nothing() {
    for text in ["struct Marker;", "struct Empty {}"] {
        let code = derive(&lexed(text)).unwrap();
        assert!(
            code.starts_with("#[automatically_derived]\nimpl ::proptastic::Arbitrary"),
            "{code}"
        );
        assert!(code.contains("|_source|"), "{code}");
        assert!(!code.contains("fn holds"), "{code}");
    }
}

#[test]
fn an_enum_is_a_one_of_its_variants() {
    let code = derive(&lexed(
        "enum Shape { Dot, #[proptastic(weighted = 3)] Circle(u8), Rect { w: u8 } }",
    ))
    .unwrap();
    assert!(!code.contains("impl Shape {"), "{code}");
    assert!(
        code.contains("by_type.one_of::<Self>(source, &[\n"),
        "{code}"
    );
    assert!(
        code.contains(
            "::proptastic::Variant::new(1, |_parts| {\n}, |_source, _by_type| Shape::Dot),"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "::proptastic::Variant::new(3, |parts| {\nparts.holds::<u8>();\n}, |source, by_type| \
             by_type.fields(source, |source| Shape::Circle(by_type.part(source)))),"
        ),
        "{code}"
    );
    assert!(
        code.contains("Shape::Rect { w: by_type.part(source) }"),
        "{code}"
    );
    let unit = derive(&lexed("enum Side { Buy, Sell }")).unwrap();
    assert!(
        unit.contains("fn holds(parts: &mut ::proptastic::Parts) {\nparts.cases(2);\n}"),
        "{unit}"
    );
}
