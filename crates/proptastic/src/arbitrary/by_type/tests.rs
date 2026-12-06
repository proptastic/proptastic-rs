use std::collections::HashMap;

use super::*;

/// A type that says it holds itself through a `Vec`.
struct Tree;

impl Arbitrary for Tree {
    fn arbitrary(_source: &mut Source, _by_type: &ByType<'_>) -> Self {
        Tree
    }

    fn holds(parts: &mut Parts) {
        parts.holds::<Vec<Tree>>();
    }
}

/// `levels` ways back into `Tree`, then what `look` says.
fn inside<T>(levels: usize, look: impl Fn(&ByType<'_>) -> T) -> T {
    let overrides = HashMap::new();
    let by_type = ByType::new(&overrides);
    let backs: Vec<bool> = (0..=levels).map(|_| by_type.enter::<Tree>()).collect();
    assert_eq!(by_type.deep.get(), levels);
    let seen = look(&by_type);
    backs.into_iter().rev().for_each(|back| by_type.leave(back));
    assert_eq!((by_type.deep.get(), by_type.drawing.borrow().len()), (0, 0));
    seen
}

#[test]
fn a_collection_of_a_type_being_drawn_draws_a_quarter_as_many_each_level() {
    let more = |levels| inside(levels, |by_type| by_type.more::<Tree>());
    let average = |p: f64| p / (1.0 - p);
    assert_eq!(more(0), MORE);
    assert!((average(more(1)) - 1.75).abs() < 1e-9, "{}", more(1));
    assert!((average(more(2)) - 0.4375).abs() < 1e-9, "{}", more(2));
    assert!((average(more(3)) - 0.109_375).abs() < 1e-9, "{}", more(3));
    assert_eq!(more(5), more(3));
    // A collection of a type not being drawn draws as many as ever.
    assert_eq!(inside(2, |by_type| by_type.more::<u8>()), MORE);
}

#[test]
fn a_type_being_drawn_further_out_counts_as_much_as_the_innermost() {
    let overrides = HashMap::new();
    let by_type = ByType::new(&overrides);
    by_type.enter::<Tree>();
    by_type.enter::<Tree>();
    by_type.enter::<u8>();
    let average = |p: f64| p / (1.0 - p);
    assert!((average(by_type.more::<Tree>()) - 1.75).abs() < 1e-9);
}

#[test]
fn an_option_of_a_type_being_drawn_is_too_deep_from_four_levels() {
    let too_deep = |levels| inside(levels, |by_type| by_type.too_deep::<Box<Tree>>());
    assert_eq!((too_deep(3), too_deep(4), too_deep(5)), (false, true, true));
    assert!(!inside(4, |by_type| by_type.too_deep::<u8>()));
}

#[test]
fn a_type_met_again_is_a_way_back_only_while_it_s_drawn() {
    let overrides = HashMap::new();
    let by_type = ByType::new(&overrides);
    assert!(!by_type.enter::<Tree>());
    assert!(!by_type.enter::<u8>());
    assert!(by_type.enter::<Tree>());
    by_type.leave(true);
    by_type.leave(false);
    assert!(by_type.enter::<Tree>());
    assert_eq!(by_type.deep.get(), 1);
}
