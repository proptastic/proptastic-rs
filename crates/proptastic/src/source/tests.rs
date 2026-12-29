use super::*;
use crate::IntoDomain;

fn parsed(text: &str) -> Choices {
    Choices::parse(text).unwrap()
}

/// How many of `count` draws `draw` makes satisfy `test`.
fn share(count: u32, mut draw: impl FnMut() -> u64, test: impl Fn(u64) -> bool) -> f64 {
    let held = (0..count).filter(|_| test(draw())).count();
    held as f64 / f64::from(count)
}

#[test]
fn a_replay_draws_what_the_random_try_drew() {
    let mut first = Source::random(42);
    let drawn: Vec<u64> = (0..50).map(|i| first.choice(i * 7)).collect();
    let mut again = Source::replay(&first.choices());
    let replayed: Vec<u64> = (0..50).map(|i| again.choice(i * 7)).collect();
    assert_eq!(drawn, replayed);
    assert_eq!(again.choices(), first.choices());
}

#[test]
fn the_same_seed_draws_the_same_choices_and_another_seed_others() {
    let draws = |seed| {
        let mut source = Source::random(seed);
        (0..20).map(|_| source.choice(u64::MAX)).collect::<Vec<_>>()
    };
    assert_eq!(draws(7), draws(7));
    assert_ne!(draws(7), draws(8));
}

#[test]
fn each_choice_is_kept_with_its_bound() {
    let mut source = Source::random(7);
    source.choice(9);
    source.flag(0.5);
    source.even(4);
    let bounds: Vec<u64> = source.choices().choices().iter().map(|c| c.bound).collect();
    assert_eq!(bounds, [9, 1, 4]);
}

#[test]
fn random_choices_stay_within_their_bounds() {
    let mut source = Source::random(3);
    for bound in [0, 1, 2, 3, 4, 10, 255, 256, 1000, u64::MAX - 1] {
        for _ in 0..500 {
            assert!(source.choice(bound) <= bound, "{bound}");
            assert!(source.even(bound) <= bound, "{bound}");
        }
    }
}

#[test]
fn a_replay_past_its_choices_draws_zero() {
    let mut source = Source::replay(&parsed("5/9"));
    assert_eq!(source.choice(9), 5);
    assert_eq!(source.choice(9), 0);
    assert!(!source.flag(0.5));
    assert_eq!(source.even(9), 0);
    assert_eq!(source.choices().text(), "5/9 0/9 0/1 0/9");
}

#[test]
fn a_replayed_value_past_its_bound_is_clamped_to_it() {
    let mut source = Source::replay(&parsed("13/20 7 3/3 2/2"));
    assert_eq!(source.choice(9), 9);
    assert!(source.flag(0.0));
    assert_eq!(source.even(1), 1);
    assert_eq!(source.even(5), 2);
    assert_eq!(source.choices().text(), "9/9 1/1 1/1 2/5");
}

#[test]
fn random_choices_lean_to_the_bound_and_to_small_values() {
    let mut source = Source::random(11);
    let mut draw = || source.choice(u64::MAX);
    let tries = 32_000;
    // The bound one time in 16; up to 3 five times in 16; up to 255 five times; any five times.
    let largest = share(tries, &mut draw, |v| v == u64::MAX);
    assert!((0.05..0.075).contains(&largest), "{largest}");
    let tiny = share(tries, &mut draw, |v| v <= 3);
    assert!((0.29..0.335).contains(&tiny), "{tiny}");
    let small = share(tries, &mut draw, |v| (4..=255).contains(&v));
    assert!((0.29..0.335).contains(&small), "{small}");
    let rest = share(tries, &mut draw, |v| (256..u64::MAX).contains(&v));
    assert!((0.29..0.335).contains(&rest), "{rest}");
}

#[test]
fn a_leaning_choice_under_a_small_bound_takes_every_value() {
    let mut source = Source::random(5);
    let mut seen = [0_u32; 6];
    for _ in 0..6000 {
        seen[source.choice(5) as usize] += 1;
    }
    assert!(seen.iter().all(|&count| count > 300), "{seen:?}");
    // The bound comes up more often than its share, as the edge it is.
    assert!(seen[5] > seen[4], "{seen:?}");
}

#[test]
fn an_even_choice_takes_every_value_alike() {
    let mut source = Source::random(9);
    let mut seen = [0_u32; 4];
    for _ in 0..8000 {
        seen[source.even(3) as usize] += 1;
    }
    assert!(
        seen.iter().all(|&count| (1800..2200).contains(&count)),
        "{seen:?}"
    );
    let mut wide = Source::random(10);
    let halves = share(4000, || wide.even(u64::MAX), |v| v > u64::MAX / 2);
    assert!((0.45..0.55).contains(&halves), "{halves}");
}

#[test]
fn an_even_choice_has_no_bias_toward_small_values() {
    // A bound just past half of 2^64 is where a remainder would draw the low half twice as often.
    let bound = u64::MAX / 2 + u64::MAX / 4;
    let mut source = Source::random(12);
    let low = share(8000, || source.even(bound), |v| v <= bound / 2);
    assert!((0.47..0.53).contains(&low), "{low}");
}

#[test]
fn an_even_choice_is_redrawn_where_a_product_would_favour_some_values() {
    // Under 3 * 2^62 values, a draw kept without redrawing gives every third value two of the 64
    // bits' patterns where the rest get one: half the draws would be a multiple of 3.
    let bound = 3 * (1_u64 << 62) - 1;
    let mut source = Source::random(13);
    let thirds = share(9000, || source.even(bound), |v| v % 3 == 0);
    assert!((0.30..0.37).contains(&thirds), "{thirds}");
}

#[test]
fn a_flag_comes_up_true_with_its_chance() {
    let mut source = Source::random(1);
    let mut flags = |p| share(4000, || u64::from(source.flag(p)), |v| v == 1);
    assert_eq!(flags(0.0), 0.0);
    assert_eq!(flags(1.0), 1.0);
    let half = flags(0.5);
    assert!((0.45..0.55).contains(&half), "{half}");
    let tenth = flags(0.1);
    assert!((0.08..0.12).contains(&tenth), "{tenth}");
}

#[test]
fn a_unit_is_below_one_and_spread_from_zero() {
    let mut random = SplitMix64(4);
    let units: Vec<f64> = (0..4000).map(|_| random.unit()).collect();
    assert!(units.iter().all(|u| (0.0..1.0).contains(u)));
    let mean = units.iter().sum::<f64>() / units.len() as f64;
    assert!((0.48..0.52).contains(&mean), "{mean}");
}

#[test]
fn splitmix_walks_from_its_seed_as_published() {
    // The first outputs of SplitMix64 from seed 0, as its reference implementation gives them.
    let mut random = SplitMix64(0);
    assert_eq!(random.next(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(random.next(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(mixed(0), 0);
    assert_eq!(mixed(1), 0x5692_161D_100B_05E5);
}

#[test]
fn a_domain_draws_through_its_source() {
    struct Pair;
    impl Domain<(u64, bool)> for Pair {
        fn draw(&self, source: &mut Source) -> (u64, bool) {
            (source.choice(9), source.flag(0.5))
        }
    }
    let mut source = Source::replay(&parsed("4/9 1/1"));
    assert_eq!(source.draw(&Pair), (4, true));
}

/// The spans `domain` records drawing `text` as a shrinker's replay, as their text, and how many
/// choices it drew.
fn spanned<T>(domain: impl IntoDomain<T>, text: &str) -> (String, usize) {
    let mut source = Source::spanned(parsed(text).choices());
    source.draw_in(Label::Draw, &domain.into_domain());
    let drawn = source.drawn();
    (drawn.spans.text(), drawn.choices.len())
}

#[test]
fn a_replay_for_the_shrinker_keeps_each_draw_s_span() {
    use crate::{booleans, integers, lists, maps, one_of, optionals, sets};
    let digits = || integers::<u8>().at_most(9);
    assert_eq!(
        spanned(lists(digits()), "1 4 1 5 0"),
        ("draw[0,5){list[0,5){element[0,2) element[2,4)}}".into(), 5)
    );
    assert_eq!(
        spanned(lists(digits()).of_size(1..=2), "4 1 5"),
        ("draw[0,3){list[0,3){element[0,1) element[1,3)}}".into(), 3)
    );
    assert_eq!(
        spanned(sets(digits()).of_size(1..=2), "4 0"),
        ("draw[0,2){set[0,2){element[0,1)}}".into(), 2)
    );
    assert_eq!(
        spanned(maps(digits(), booleans()).of_size(1..=2), "4 1 1 5 0"),
        ("draw[0,5){map[0,5){entry[0,2) entry[2,5)}}".into(), 5)
    );
    assert_eq!(
        spanned(optionals(digits()), "1 3"),
        ("draw[0,2){optional[0,2)}".into(), 2)
    );
    assert_eq!(
        spanned(one_of((digits(), digits())), "1 3"),
        ("draw[0,2){variant[0,2)}".into(), 2)
    );
    assert_eq!(
        spanned((digits(), booleans()), "3 1"),
        ("draw[0,2){record[0,2){field[0,1) field[1,2)}}".into(), 2)
    );
    let odd = digits().filter(|n| n % 2 == 1);
    assert_eq!(
        spanned(odd, "2 3"),
        (
            "draw[0,2){filter[0,2){attempt[0,1) attempt[1,2)}}".into(),
            2
        )
    );
}

#[test]
fn a_string_s_spans_are_the_contract_s() {
    use crate::{domain_of, integers, maps, one_of, strings};
    let whole = || integers::<i32>();
    assert_eq!(
        spanned(
            maps(whole(), strings()),
            "1/1 0/4294967295 1/1 1/1112063 0/1 0/1"
        ),
        (
            "draw[0,6){map[0,6){entry[0,5){string[2,5){element[2,4)}}}}".into(),
            6
        )
    );
    assert_eq!(
        spanned(strings(), "1/1 0/1112063 1/1 1/1112063 0/1"),
        (
            "draw[0,5){string[0,5){element[0,2) element[2,4)}}".into(),
            5
        )
    );
    let record = domain_of((whole(), strings()), |(n, text)| (n, text));
    assert_eq!(
        spanned(record, "3/4294967295 1/1 2/1112063 0/1"),
        (
            "draw[0,4){record[0,4){field[0,1) field[1,4){string[1,4){element[1,3)}}}}".into(),
            4
        )
    );
    assert_eq!(
        spanned(
            one_of((whole().map(|n| n.to_string()), strings())),
            "1/1 0/1"
        ),
        ("draw[0,2){variant[0,2){string[1,2)}}".into(), 2)
    );
}

#[test]
fn an_edge_choice_is_drawn_at_random_where_it_s_within_the_bound() {
    let mut always = Source::random(3);
    let edges = (0..50).map(|_| always.choice_or(9, &[9], 1.0));
    assert!(edges.into_iter().all(|edge| edge == 9));
    let mut past = Source::random(3);
    let drawn: Vec<u64> = (0..200).map(|_| past.choice_or(9, &[10], 1.0)).collect();
    assert!(drawn.iter().all(|&n| n <= 9), "{drawn:?}");
    assert!(drawn.iter().any(|&n| n < 9), "{drawn:?}");
    let mut never = Source::random(3);
    let plain: Vec<u64> = (0..200).map(|_| never.choice_or(1000, &[7], 0.0)).collect();
    assert!(plain.iter().filter(|&&n| n == 7).count() < 10, "{plain:?}");
    let mut none = Source::random(3);
    assert!((0..20).all(|_| none.choice_or(0, &[], 1.0) == 0));
    let mut replay = Source::replay(&parsed("5 12"));
    assert_eq!(replay.choice_or(9, &[1], 1.0), 5);
    assert_eq!(replay.choice_or(9, &[1], 1.0), 9);
    assert_eq!(replay.choices().text(), "5/9 9/9");
}

#[test]
fn each_span_ends_where_its_draw_does_inside_a_domain_of_your_own() {
    use crate::{booleans, domain, integers, lists, maps, one_of, optionals, sets};
    let digit = || integers::<u8>().at_most(9);
    let each = domain(move |source: &mut Source| {
        source.draw(lists(digit()));
        source.draw(sets(digit()));
        source.draw(maps(digit(), booleans()));
        source.draw(optionals(digit()));
        source.draw(one_of((digit(), digit())));
        source.draw(digit().filter(|n| n % 2 == 1));
        source.draw(digit())
    });
    assert_eq!(
        spanned(each, "1 4 0 0 0 0 0 3 3"),
        (
            "draw[0,10){list[0,3){element[0,2)} set[3,4) map[4,5) optional[5,6) variant[6,8) \
             filter[8,9){attempt[8,9)}}"
                .into(),
            10
        )
    );
}

#[test]
fn a_string_s_span_ends_where_it_does_inside_a_domain_of_your_own() {
    use crate::{domain, integers, strings};
    let each = domain(|source: &mut Source| {
        let text = source.draw(strings());
        (text, source.draw(integers::<u8>()))
    });
    assert_eq!(
        spanned(each, "1 0 0 5"),
        ("draw[0,4){string[0,3){element[0,2)}}".into(), 4)
    );
}

#[test]
fn a_draw_for_a_check_keeps_its_span_as_any_draw_does() {
    let digits = crate::integers::<u8>().at_most(9);
    let mut source = Source::spanned(parsed("4 5").choices());
    let first = source.draw_for_check_in(Label::Draw, &digits);
    let second = source.draw_for_check_in(Label::Draw, &digits);
    assert_eq!((first, second), (4, 5));
    // Each closed where its draw ends, so the next is beside it, not inside it.
    assert_eq!(source.drawn().spans.text(), "draw[0,1) draw[1,2)");
}

#[test]
fn a_recursive_value_s_branches_are_the_contract_s_spans() {
    use crate::{domain_of, integers, recursive, recursive_from};
    let sums = recursive(integers::<i32>(), |inner| {
        domain_of((inner.clone(), inner), |(one, two): (i32, i32)| {
            one.wrapping_add(two)
        })
    });
    assert_eq!(
        spanned(sums, "1/1 0/1 1/4294967295 0/1 3/4294967295"),
        (
            "draw[0,5){branch[0,5){record[1,5){field[1,3){branch[1,3)} field[3,5){branch[3,5)}}}}"
                .into(),
            5
        )
    );
    let told = recursive_from(1, |left, inner| {
        crate::domain(move |source| match left {
            0 => source.draw(integers::<i32>()),
            _ => source.draw(inner(left - 1)),
        })
    });
    assert_eq!(
        spanned(told, "7/4294967295"),
        ("draw[0,1){branch[0,1){branch[0,1)}}".into(), 1)
    );
}

#[test]
fn a_random_try_and_a_plain_replay_keep_no_spans() {
    let list = crate::lists(crate::booleans());
    let mut random = Source::random(3);
    random.draw_in(Label::Draw, &list);
    assert_eq!(random.drawn().spans.text(), "");
    let mut replay = Source::replay(&parsed("1 1 0"));
    replay.draw_in(Label::Draw, &list);
    assert_eq!(replay.drawn().spans.text(), "");
    assert_eq!(replay.drawn().choices, replay.choices().choices());
}

#[test]
fn a_source_marks_where_the_next_choice_goes() {
    let mut source = Source::replay(&parsed("3 4"));
    assert_eq!(source.mark(), 0);
    source.choice(9);
    assert_eq!(source.mark(), 1);
}

/// Digits, drawn plainly as one choice, with 7 also an edge drawn as `9 9`.
struct Sevens;

impl Domain<u64> for Sevens {
    fn draw(&self, source: &mut Source) -> u64 {
        let mark = source.mark();
        let first = source.choice(9);
        if first < 9 {
            source.as_edge(mark, self, &first, (first == 7).then(|| vec![9, 9]));
            return first;
        }
        source.choice(9);
        source.plainly(mark, self, &7, Some(vec![7]));
        7
    }
}

#[test]
fn an_edge_says_its_plain_choices_and_a_plain_edge_its_edge_s() {
    let mut edge = Source::replay(&parsed("9 9"));
    assert_eq!(edge.draw(Sevens), 7);
    let drawn = edge.drawn();
    assert_eq!(Choices::from(drawn.plain.unwrap()).text(), "7/9");
    assert_eq!(drawn.as_edges, None);
    let mut plain = Source::replay(&parsed("7"));
    plain.draw(Sevens);
    let drawn = plain.drawn();
    assert_eq!(Choices::from(drawn.as_edges.unwrap()).text(), "9/9 9/9");
    assert_eq!(drawn.plain, None);
    let mut other = Source::replay(&parsed("4"));
    other.draw(Sevens);
    assert_eq!((other.drawn().plain, other.drawn().as_edges), (None, None));
}

/// Digits whose edge 7 says choices that draw something else, or that can't be drawn.
struct Wrong(Vec<u64>);

impl Domain<u64> for Wrong {
    fn draw(&self, source: &mut Source) -> u64 {
        let mark = source.mark();
        let digit = source.choice(9);
        crate::assume(digit != 5);
        source.plainly(mark, self, &digit, Some(self.0.clone()));
        digit
    }
}

#[test]
fn a_form_is_said_only_when_its_choices_draw_the_same_value() {
    let said = |wrong: Wrong| {
        let mut source = Source::replay(&parsed("7"));
        source.draw(wrong);
        source
            .drawn()
            .plain
            .map(|plain| Choices::from(plain).text().to_string())
    };
    assert_eq!(said(Wrong(vec![7])), Some("7/9".into()));
    assert_eq!(said(Wrong(vec![6])), None);
    assert_eq!(said(Wrong(vec![5])), None);
}

#[test]
fn an_edge_is_kept_with_itself_as_its_bound() {
    let mut source = Source::replay(&parsed("1 0 7"));
    assert!(source.edge(0.5));
    assert!(!source.edge(0.5));
    assert!(source.edge(0.5));
    assert_eq!(source.choices().text(), "1/1 0/0 1/1");
    let mut random = Source::random(1);
    let edges = share(4000, || u64::from(random.edge(0.125)), |v| v == 1);
    assert!((0.11..0.14).contains(&edges), "{edges}");
    let mut never = Source::random(2);
    assert_eq!(share(100, || u64::from(never.edge(0.0)), |v| v == 1), 0.0);
}

#[test]
fn the_choices_from_a_mark_read_back_draw_the_same_again() {
    let mut source = Source::random(7);
    source.choice(9);
    let mark = source.mark();
    let first = (source.choice(1_000), source.choice(5));
    let mut again = source.again(mark);
    assert_eq!((again.choice(1_000), again.choice(5)), first);
    assert_eq!(again.choice(3), 0);
    assert!(again.checking);
    assert_eq!(source.again(source.mark()).choice(9), 0);
}

#[cfg(feature = "jiff")]
#[test]
fn the_values_since_a_mark_are_the_choices_drawn_after_it() {
    let mut source = Source::replay(&parsed("4 7 2"));
    source.choice(9);
    let mark = source.mark();
    assert_eq!(source.since(mark), Vec::<u64>::new());
    source.choice(9);
    source.flag(0.5);
    assert_eq!(source.since(mark), [7, 1]);
    assert!(!source.drew_region_zones());
    source.drew_region_zone();
    assert!(source.drew_region_zones());
}

/// A lean picks at random only, with its chance, and records no choice; what it writes ahead the
/// flags and wide choices take next, each clamped to its bound, then fresh ones again.
#[test]
fn a_lean_picks_at_random_only_and_what_it_writes_is_drawn_next() {
    let mut replay = Source::replay(&parsed("1 1 1"));
    assert_eq!(replay.lean(1.0, || 4), None);
    let mut source = Source::random(3);
    assert_eq!(source.lean(0.0, || 4), None);
    let picked: Vec<usize> = (0..400).filter_map(|_| source.lean(1.0, || 4)).collect();
    assert_eq!(picked.len(), 400);
    assert!((0..4).all(|at| picked.contains(&at)));
    assert!(picked.iter().all(|&at| at < 4));
    assert_eq!(source.choices().text(), "");
    source.write(&[7, 300, 0]);
    assert!(source.flag(0.0));
    assert_eq!(source.wider(&[255], (None, 0.0), &[]), [255]);
    assert!(!source.flag(1.0));
    assert_eq!(source.choices().text(), "1/1 255/255 0/1");
    assert!(source.flag(1.0));
}

/// A lean is taken when what's drawn is below its chance, not at it.
#[test]
fn a_lean_at_its_chance_is_not_taken() {
    let first = SplitMix64(3).unit();
    assert_eq!(Source::random(3).lean(first, || 4), None);
    assert!(Source::random(3).lean(first.next_up(), || 4).is_some());
}

/// The bounds a wide draw up to `bound` asks each limb of a replay by, which has `limbs`.
fn asked(bound: &[u64], limbs: &[u64]) -> Vec<u64> {
    let (mut asked, mut limbs) = (vec![], limbs.iter());
    let next = |most| {
        asked.push(most);
        *limbs.next().unwrap()
    };
    wide::replayed(bound, next);
    asked
}

#[test]
fn a_limb_is_held_to_the_bound_s_while_those_before_it_are_the_bound_s() {
    assert_eq!(asked(&[3, 9, 7], &[3, 9, 1]), [3, 9, 7]);
    assert_eq!(asked(&[3, 9, 7], &[2, 9, 1]), [3, u64::MAX, u64::MAX]);
    assert_eq!(asked(&[3, 9, 7], &[3, 8, 1]), [3, 9, u64::MAX]);
}
