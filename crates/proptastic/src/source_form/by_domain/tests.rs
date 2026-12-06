use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use crate::domains::{bytes, ibans, lists, maps, optionals, sets, strings};
use crate::internet::{domains_under, emails_at, ip_addresses, urls_at};
use crate::{
    Domain, IntoDomain, SourceForm, Writes, any, booleans, domain, doubles, elements, integers,
    one_of, weighted,
};

/// Another crate's type, as a test crate sees it: `Debug`, and no source form it can be given.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Cents(u64);

/// A tuple struct whose source doesn't name its fields.
#[derive(Debug, Clone, PartialEq, Eq, Hash, SourceForm)]
struct Point(i64, i64);

fn cents() -> impl Writes<Cents> + Clone {
    integers::<u64>()
        .map(Cents)
        .written_as(|cents| format!("Cents::of({})", cents.0))
}

/// `value` as `domain` shows it and writes it, on one line.
fn written<T>(domain: &impl Writes<T>, value: &T) -> (String, Option<String>) {
    let source = domain.source(value).map(|form| form.flat());
    (domain.shown(value).flat(), source)
}

fn pair(shown: &str, source: &str) -> (String, Option<String>) {
    (shown.to_string(), Some(source.to_string()))
}

/// The types `domain` names whose source doesn't name their fields, in `value`.
fn unnamed<T>(domain: &impl Writes<T>, value: &T) -> Vec<String> {
    let mut shapes = Vec::new();
    domain.unnamed(value, &mut shapes);
    shapes
}

#[test]
fn a_form_writes_a_value_its_type_can_t_and_its_debug_shows_it() {
    assert_eq!(
        written(&cents(), &Cents(7)),
        pair("Cents(7)", "Cents::of(7)")
    );
    let broken = integers::<u64>()
        .map(Cents)
        .written_as(|_| -> String { panic!("can't write it") });
    assert_eq!(written(&broken, &Cents(7)), ("Cents(7)".to_string(), None));
    assert_eq!(cents().each_shown(&Cents(7)).len(), 1);
    assert_eq!(cents().byte_string(&[Cents(1)]), None);
    assert!(unnamed(&cents(), &Cents(7)).is_empty());
}

#[test]
fn a_list_is_written_through_its_elements_domain() {
    let prices = lists(cents());
    let two = vec![Cents(1), Cents(2)];
    let said = pair("[Cents(1), Cents(2)]", "vec![Cents::of(1), Cents::of(2)]");
    assert_eq!(written(&prices, &two), said);
    assert_eq!(written(&prices, &Vec::new()), pair("[]", "vec![]"));
    let broken = lists(integers::<u64>().written_as(|_| -> String { panic!("no") }));
    assert_eq!(written(&broken, &vec![1]).1, None);
}

#[test]
fn a_list_of_bytes_is_a_byte_string_either_way() {
    let bytes_by_parts = lists(integers::<u8>());
    let byte_string = "b\"\\x00\\xff\".to_vec()";
    assert_eq!(
        written(&bytes_by_parts, &vec![0, 255]),
        pair(byte_string, byte_string)
    );
    assert_eq!(
        written(&bytes(), &vec![0, 255]),
        pair(byte_string, byte_string)
    );
    assert_eq!(vec![0_u8, 255].source_form().unwrap().flat(), byte_string);
}

#[test]
fn a_set_is_written_through_its_elements_domain_in_a_stable_order() {
    let set = HashSet::from([Cents(10), Cents(2), Cents(1)]);
    let said = pair(
        "{Cents(1), Cents(2), Cents(10)}",
        "HashSet::from([Cents::of(1), Cents::of(2), Cents::of(10)])",
    );
    assert_eq!(written(&sets(cents()), &set), said);
    assert_eq!(
        written(&sets(cents()), &HashSet::new()),
        pair("{}", "HashSet::new()")
    );
    let broken = sets(integers::<u8>().written_as(|_| -> String { panic!("no") }));
    assert_eq!(written(&broken, &HashSet::from([1])).1, None);
}

#[test]
fn a_map_is_written_through_its_keys_and_values_domains_in_a_stable_order() {
    let prices = maps(integers::<u8>(), cents());
    let map = HashMap::from([(10, Cents(3)), (2, Cents(4))]);
    let said = pair(
        "{2: Cents(4), 10: Cents(3)}",
        "HashMap::from([(2_u8, Cents::of(4)), (10_u8, Cents::of(3))])",
    );
    assert_eq!(written(&prices, &map), said);
    let many: HashMap<u8, Cents> = (0..20).map(|key| (key, Cents(u64::from(key)))).collect();
    let keys: Vec<String> = (0..20).map(|key| format!("{key}: Cents({key})")).collect();
    let in_order = format!("{{{}}}", keys.join(", "));
    assert_eq!(written(&prices, &many).0, in_order);
    let unwritable = maps(
        integers::<u8>(),
        integers::<u8>().written_as(|_| -> String { panic!("no") }),
    );
    assert_eq!(written(&unwritable, &HashMap::from([(1, 2)])).1, None);
}

#[test]
fn an_option_is_written_through_its_value_s_domain() {
    let maybe = optionals(cents());
    assert_eq!(
        written(&maybe, &Some(Cents(5))),
        pair("Some(Cents(5))", "Some(Cents::of(5))")
    );
    assert_eq!(written(&maybe, &None), pair("None", "None"));
    let broken = optionals(integers::<u8>().written_as(|_| -> String { panic!("no") }));
    assert_eq!(written(&broken, &Some(1)).1, None);
}

#[test]
fn a_tuple_is_written_part_by_part_and_shown_as_its_draws() {
    let both = (integers::<u8>(), cents()).into_domain();
    let value = (1, Cents(2));
    assert_eq!(
        written(&both, &value),
        pair("(1, Cents(2))", "(1_u8, Cents::of(2))")
    );
    let each: Vec<String> = both.each_shown(&value).iter().map(|f| f.flat()).collect();
    assert_eq!(each, ["1", "Cents(2)"]);
    let one = (cents(),).into_domain();
    assert_eq!(
        written(&one, &(Cents(3),)),
        pair("(Cents(3),)", "(Cents::of(3),)")
    );
    let broken = (integers::<u8>().written_as(|_| -> String { panic!("no") }),).into_domain();
    assert_eq!(written(&broken, &(1,)).1, None);
}

#[test]
fn a_type_whose_source_doesn_t_name_its_fields_is_named_through_every_part() {
    let points = || domain(|source| Point(source.draw(integers()), source.draw(integers())));
    let shape = vec!["Point(i64, i64)".to_string()];
    assert_eq!(unnamed(&points(), &Point(1, 2)), shape);
    assert_eq!(unnamed(&lists(points()), &vec![Point(1, 2)]), shape);
    assert_eq!(unnamed(&optionals(points()), &Some(Point(1, 2))), shape);
    assert!(unnamed(&optionals(points()), &None).is_empty());
    let tuple = (points(), integers::<u8>()).into_domain();
    assert_eq!(unnamed(&tuple, &(Point(1, 2), 3)), shape);
    let by_key = maps(integers::<u8>(), points());
    assert_eq!(unnamed(&by_key, &HashMap::from([(1, Point(1, 2))])), shape);
    let spread = sets(points());
    assert_eq!(unnamed(&spread, &HashSet::from([Point(1, 2)])), shape);
    let by_point = maps(points(), integers::<u8>());
    assert_eq!(
        unnamed(&by_point, &HashMap::from([(Point(1, 2), 3)])),
        shape
    );
    let flagged = sets(booleans());
    assert!(unnamed(&flagged, &HashSet::from([true])).is_empty());
    let made = integers::<i64>().map(|n| Point(n, n));
    assert_eq!(unnamed(&made, &Point(1, 1)), shape);
    assert_eq!(unnamed(&points().filter(|_| true), &Point(1, 2)), shape);
}

#[test]
fn a_domain_that_wraps_another_writes_as_it_does() {
    let kept = cents().filter(|cents| cents.0 > 1);
    assert_eq!(written(&kept, &Cents(7)), pair("Cents(7)", "Cents::of(7)"));
    let edged = cents().edges([Cents(100)]);
    assert_eq!(
        written(&edged, &Cents(100)),
        pair("Cents(100)", "Cents::of(100)")
    );
    let heavy = weighted(3, cents());
    assert_eq!(written(&heavy, &Cents(7)), pair("Cents(7)", "Cents::of(7)"));
    let boxed: Box<dyn Writes<Cents>> = Box::new(cents());
    assert_eq!(written(&boxed, &Cents(7)), pair("Cents(7)", "Cents::of(7)"));
    assert_eq!(
        written(&&cents(), &Cents(7)),
        pair("Cents(7)", "Cents::of(7)")
    );
    let kept_bytes = lists(integers::<u8>()).filter(|_| true);
    assert!(written(&kept_bytes, &vec![1]).0.starts_with("b\""));
    let pairs = (integers::<u8>(), integers::<u8>())
        .into_domain()
        .filter(|_| true);
    assert_eq!(pairs.each_shown(&(1, 2)).len(), 2);
    let edged_bytes = integers::<u8>().edges([7]);
    assert_eq!(
        edged_bytes.byte_string(&[7]),
        Some("b\"\\x07\"".to_string())
    );
    let edged_pairs = (integers::<u8>(), integers::<u8>())
        .into_domain()
        .edges([(1, 2)]);
    assert_eq!(edged_pairs.each_shown(&(1, 2)).len(), 2);
}

#[test]
fn proptastic_s_own_domains_write_their_values_by_their_type() {
    assert_eq!(written(&integers::<i32>(), &-7), pair("-7", "-7_i32"));
    assert_eq!(written(&doubles(), &1.5), pair("1.5", "1.5_f64"));
    let text = pair("\"a\"", "\"a\".to_string()");
    assert_eq!(written(&strings(), &"a".to_string()), text);
    assert_eq!(written(&strings().matching("a"), &"a".to_string()), text);
    assert_eq!(written(&ibans(), &"a".to_string()), text);
    assert_eq!(written(&bytes().in_base64(), &"a".to_string()), text);
    assert_eq!(written(&bytes().in_hex(), &"a".to_string()), text);
    assert_eq!(
        written(&bytes().in_hex().non_canonical(), &"a".to_string()),
        text
    );
    assert_eq!(
        written(&domains_under(elements(["io"])), &"a".to_string()),
        text
    );
    assert_eq!(
        written(&emails_at(elements(["io"])), &"a".to_string()),
        text
    );
    assert_eq!(written(&urls_at(elements(["io"])), &"a".to_string()), text);
    assert_eq!(written(&booleans(), &true), pair("true", "true"));
    let home: IpAddr = [127, 0, 0, 1].into();
    let address = pair("127.0.0.1", "\"127.0.0.1\".parse::<IpAddr>().unwrap()");
    assert_eq!(written(&ip_addresses(), &home), address);
    assert_eq!(written(&elements([3_u8]), &3), pair("3", "3_u8"));
    assert_eq!(written(&any::<u8>(), &3), pair("3", "3_u8"));
    assert_eq!(written(&domain(|_| 3_u8), &3), pair("3", "3_u8"));
    assert_eq!(written(&(), &()), pair("()", "()"));
    assert_eq!(written(&one_of((integers::<u8>(),)), &3), pair("3", "3_u8"));
    let flat = integers::<u8>().flat_map(|n| integers::<u8>().at_most(n));
    assert_eq!(written(&flat, &3), pair("3", "3_u8"));
    assert_eq!(
        written(&integers::<u8>().map(|n| n + 1), &3),
        pair("3", "3_u8")
    );
}
