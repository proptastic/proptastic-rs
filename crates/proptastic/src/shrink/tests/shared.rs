//! Shrinks held to the contract's `shrinks.traces` (decision 176): each from the same start as the
//! Java edition's, through the same candidates in the same order, to the same choices.

use std::collections::HashSet;
use std::path::Path;

use serde_json::Value;

use super::*;

/// The shrinks by the contract's names for them, each from a start's choices.
type Shared = (&'static str, fn(&str) -> Trace);

type Six = (u32, u32, u32, u32, u32, u32);

fn from<T>(domain: impl IntoDomain<T>, start: &str, fails: impl Fn(&T) -> bool) -> Trace {
    traced(&domain.into_domain(), start, &fails, BUDGET)
}

/// The shrink of a property's two draws of `domain`.
fn two_draws<T>(domain: impl IntoDomain<T>, start: &str, fails: impl Fn(&T, &T) -> bool) -> Trace {
    let domain = domain.into_domain();
    let draws = |source: &mut Source| {
        let first = source.draw_in(Label::Draw, &domain);
        (first, source.draw_in(Label::Draw, &domain))
    };
    traced_by(&draws, start, &|(a, b)| fails(a, b), BUDGET)
}

fn small() -> impl Domain<u32> + Clone {
    integers::<u32>().at_most(1000)
}

fn digit() -> impl Domain<u32> + Clone {
    integers::<u32>().at_most(9)
}

const SHARED: &[Shared] = &[
    ("sum", |start| {
        from(lists(small()), start, |items: &Vec<u32>| {
            items.iter().sum::<u32>() >= 3_500
        })
    }),
    ("distinct", |start| {
        from(lists(small()), start, |items: &Vec<u32>| {
            items.iter().collect::<HashSet<_>>().len() >= 8
        })
    }),
    ("falls", |start| {
        from(lists(small()), start, |items: &Vec<u32>| {
            items.windows(2).any(|pair| pair[0] > pair[1] + 100)
        })
    }),
    ("first above last", |start| {
        from(lists(small()), start, |items: &Vec<u32>| {
            items.len() >= 4 && items[0] > items[items.len() - 1]
        })
    }),
    ("echoed", |start| {
        from(lists(digit()), start, |items: &Vec<u32>| {
            items.len() >= 3 && items[0] == items[2] && items[0] > 3
        })
    }),
    ("two equal", |start| {
        from(
            (digit(), digit(), digit()),
            start,
            |&(a, b, c): &(u32, u32, u32)| a == b && a >= 3 && c < 5,
        )
    }),
    ("two that differ", |start| {
        from(
            (small(), small(), small()),
            start,
            |&(a, b, c): &(u32, u32, u32)| a != b && b + c > 900,
        )
    }),
    ("pairs", |start| {
        from(
            lists((digit(), booleans())),
            start,
            |pairs: &Vec<(u32, bool)>| {
                [(3, true), (5, false)]
                    .iter()
                    .all(|pair| pairs.contains(pair))
            },
        )
    }),
    ("two or more pairs", |start| {
        from(
            lists((digit(), booleans())).of_size(at_least(2)),
            start,
            |pairs: &Vec<(u32, bool)>| {
                [(3, true), (5, false)]
                    .iter()
                    .all(|pair| pairs.contains(pair))
            },
        )
    }),
    ("picked size", |start| {
        from(
            digit().flat_map(|n| lists(digit()).of_size(n as usize)),
            start,
            |row: &Vec<u32>| row.len() >= 2 && row.iter().any(|&n| n >= 5),
        )
    }),
    ("picked size that may pick no list", |start| {
        from(
            digit().flat_map(|n| {
                let four_on = lists(digit()).of_size(n.max(4) as usize);
                domain(move |source: &mut Source| match n {
                    0..4 => vec![7; 2],
                    _ => source.draw(&four_on),
                })
            }),
            start,
            |row: &Vec<u32>| row.iter().any(|&n| n >= 5),
        )
    }),
    ("rows", |start| {
        from(
            lists(lists(digit()).of_size(at_most(6))),
            start,
            |rows: &Vec<Vec<u32>>| rows.iter().map(Vec::len).sum::<usize>() >= 10,
        )
    }),
    ("long rows", |start| {
        let six = (digit(), digit(), digit(), digit(), digit(), digit());
        from(
            lists((six, (small(), small(), small()))),
            start,
            |rows: &Vec<(Six, (u32, u32, u32))>| rows.len() >= 2 && rows[1].0.0 > 4,
        )
    }),
    ("map", |start| {
        from(
            maps(digit(), small()),
            start,
            |map: &std::collections::HashMap<u32, u32>| map.values().sum::<u32>() >= 1_500,
        )
    }),
    ("one of two", |start| {
        from(
            lists(one_of((small(), small().map(|n| n + 2_000)))),
            start,
            |items: &Vec<u32>| items.iter().filter(|&&n| n >= 2_000).count() >= 2,
        )
    }),
    ("centuries", |start| {
        from(
            lists(
                integers::<i32>()
                    .at_least(0)
                    .at_most(3_000)
                    .edges([1_900, 2_000, 2_100]),
            ),
            start,
            |years: &Vec<i32>| {
                years
                    .iter()
                    .filter(|&&year| year > 0 && year % 100 == 0)
                    .count()
                    >= 2
            },
        )
    }),
    ("evens", |start| {
        from(
            lists(small().filter(|n| n % 2 == 0)),
            start,
            |items: &Vec<u32>| items.iter().sum::<u32>() >= 1_101,
        )
    }),
    ("four characters", |start| {
        from(strings(), start, |text: &String| text.chars().count() >= 4)
    }),
    ("words that differ", |start| {
        from(
            (strings(), strings()),
            start,
            |(a, b): &(String, String)| a != b,
        )
    }),
    ("longs", |start| {
        from(
            (integers::<i64>(), integers::<i64>()),
            start,
            |&(a, b): &(i64, i64)| a.wrapping_add(b) % 7 == 3 && a > b,
        )
    }),
    ("in order or not", |start| {
        from(lists(digit()).of_size(2), start, |pair: &Vec<u32>| {
            [[2, 1], [1, 2]].contains(&[pair[0], pair[1]])
        })
    }),
    ("only side by side", |start| {
        from(lists(digit()).of_size(3), start, |three: &Vec<u32>| {
            [[3, 2, 1], [2, 3, 1], [2, 1, 3]].contains(&[three[0], three[1], three[2]])
        })
    }),
    ("uneven rows side by side", |start| {
        from(
            lists(lists(digit()).of_size(at_most(6))),
            start,
            |rows: &Vec<Vec<u32>>| {
                let (one, twos, three) = (vec![1], vec![2, 2], vec![3]);
                [
                    [&three, &twos, &one],
                    [&twos, &three, &one],
                    [&twos, &one, &three],
                ]
                .iter()
                .any(|order| rows.iter().eq(order.iter().copied()))
            },
        )
    }),
    ("two items or one", |start| {
        from(lists(small()), start, |items: &Vec<u32>| {
            *items == [400, 400] || *items == [800]
        })
    }),
    ("nine alike, then one", |start| {
        from(
            (lists(digit()).of_size(9), digit()),
            start,
            |(nine, one): &(Vec<u32>, u32)| (*nine == [3; 9] || *nine == [0; 9]) && *one == 1,
        )
    }),
    ("two eights", |start| {
        let eight = || lists(digit()).of_size(8);
        from(
            (eight(), eight()),
            start,
            |(a, b): &(Vec<u32>, Vec<u32>)| {
                [a, b].iter().all(|eight| eight.iter().any(|&n| n >= 5))
            },
        )
    }),
    ("an eight with two", |start| {
        let eight = || lists(digit()).of_size(8);
        from(
            (eight(), eight()),
            start,
            |(a, b): &(Vec<u32>, Vec<u32>)| a[0] >= 5 && a[7] >= 5 && b.iter().any(|&n| n >= 5),
        )
    }),
    ("lists in a record in order or not", |start| {
        from(
            (lists(digit()), lists(digit())),
            start,
            |pair: &(Vec<u32>, Vec<u32>)| {
                [
                    (vec![2, 2], vec![1]),
                    (vec![1], vec![2, 2]),
                    (vec![], vec![2, 2]),
                ]
                .contains(pair)
            },
        )
    }),
    ("drawn lists in order or not", |start| {
        two_draws(lists(digit()), start, |a, b| {
            [
                (vec![2, 2], vec![1]),
                (vec![1], vec![2, 2]),
                (vec![], vec![2, 2]),
            ]
            .contains(&(a.clone(), b.clone()))
        })
    }),
    ("fields in order or not", |start| {
        from((digit(), digit()), start, |pair: &(u32, u32)| {
            [(2, 1), (1, 2)].contains(pair)
        })
    }),
    ("draws in order or not", |start| {
        two_draws(digit(), start, |a, b| [(2, 1), (1, 2)].contains(&(*a, *b)))
    }),
    ("draws that differ", |start| {
        two_draws(strings(), start, |a, b| a != b)
    }),
    ("two long rows or one", |start| {
        from(
            lists(lists(digit()).of_size(9)),
            start,
            |rows: &Vec<Vec<u32>>| {
                (1..=2).contains(&rows.len()) && rows.iter().all(|row| *row == [3; 9])
            },
        )
    }),
    ("a field and the next one's", |start| {
        from(
            (digit(), (digit(), digit())),
            start,
            |&(a, (b, c)): &(u32, (u32, u32))| [(5, 3, 0), (3, 5, 0)].contains(&(a, b, c)),
        )
    }),
    ("one century", |start| {
        from(
            integers::<i32>()
                .at_least(0)
                .at_most(3_000)
                .edges([1_900, 2_000, 2_100]),
            start,
            |&year: &i32| year == 2_000 || year == 2_100,
        )
    }),
    ("three flags", |start| {
        from(lists(booleans()).of_size(3), start, |flags: &Vec<bool>| {
            flags.iter().filter(|&&flag| flag).count() >= 2
        })
    }),
    ("two flagged digits", |start| {
        from(
            lists((booleans(), digit())).of_size(2),
            start,
            |two: &Vec<(bool, u32)>| two.contains(&(true, 2)) && two.contains(&(false, 5)),
        )
    }),
    ("two pairs of digits", |start| {
        from(
            lists((digit(), digit())).of_size(2),
            start,
            |two: &Vec<(u32, u32)>| two.contains(&(1, 9)) && two.contains(&(0, 3)),
        )
    }),
    ("two digits, then an eight", |start| {
        from(
            (digit(), digit(), lists(digit()).of_size(8)),
            start,
            |(_, second, eight): &(u32, u32, Vec<u32>)| {
                *second >= 1 && eight[0] >= 5 && eight[7] >= 5
            },
        )
    }),
];

fn traces() -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let contract: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    contract["shrinks"]["traces"].as_array().unwrap().clone()
}

#[test]
fn each_shrink_follows_the_contract_s_trace() {
    let traces = traces();
    for (scenario, _) in SHARED {
        assert!(
            traces.iter().any(|trace| trace["scenario"] == *scenario),
            "{scenario}"
        );
    }
    let (ran, expected): (Vec<String>, Vec<String>) = traces
        .iter()
        .map(|trace| {
            let name = trace["scenario"].as_str().unwrap();
            let (_, shrink) = SHARED.iter().find(|(shared, _)| *shared == name).unwrap();
            let (runs, steps, found, hash) =
                shrink(trace["start"].as_str().unwrap()).typed_summary();
            let expected = [
                &trace["runs"],
                &trace["steps"],
                &trace["found"],
                &trace["candidates"],
            ];
            (
                format!("{name}: {runs} {steps} \"{found}\" \"{hash:016x}\""),
                format!("{name}: {}", expected.map(Value::to_string).join(" ")),
            )
        })
        .unzip();
    assert_eq!(ran, expected);
}
