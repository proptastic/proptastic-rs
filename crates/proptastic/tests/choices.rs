//! The typed choices' text, held to the contract's `counterexamples.choices`: every example reads
//! as its values and bounds and is written back as a writer writes it, every refusal is refused,
//! and a try's choices replay it.

use std::path::Path;

use proptastic::{Choice, Choices, Domain, Source};
use serde_json::Value;

// `cfg(test)` marks a helper as a test's, where clippy lets `unwrap` stand as its assertion.
#[cfg(test)]
fn contract_choices() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contract/v1.json");
    let text = std::fs::read_to_string(path).unwrap();
    let contract: Value = serde_json::from_str(&text).unwrap();
    contract["counterexamples"]["choices"].clone()
}

#[cfg(test)]
fn numbers(list: &Value) -> Vec<u64> {
    let list = list.as_array().unwrap();
    list.iter()
        .map(|n| n.as_str().unwrap().parse().unwrap())
        .collect()
}

#[test]
fn every_example_reads_as_its_values_and_bounds_and_writes_back() {
    let examples = contract_choices()["examples"].as_array().unwrap().clone();
    assert!(examples.len() >= 10, "{}", examples.len());
    for example in examples {
        let text = example["text"].as_str().unwrap();
        let choices = Choices::parse(text).unwrap();
        let values: Vec<u64> = choices.choices().iter().map(|c| c.value).collect();
        let bounds: Vec<u64> = choices.choices().iter().map(|c| c.bound).collect();
        assert_eq!(values, numbers(&example["values"]), "{text}");
        assert_eq!(bounds, numbers(&example["bounds"]), "{text}");
        let writes = example["writes"].as_str().unwrap_or(text);
        assert_eq!(choices.to_string(), writes, "{text}");
        assert_eq!(Choices::from(choices.choices().to_vec()).text(), writes);
    }
}

#[test]
fn every_refusal_is_refused() {
    let refused = contract_choices()["refused"].as_array().unwrap().clone();
    assert!(refused.len() >= 18, "{}", refused.len());
    for text in refused {
        let text = text.as_str().unwrap();
        assert!(Choices::parse(text).is_err(), "{text:?}");
    }
}

/// A list of digits: a flag before each, 1 for one more, then a digit.
struct Digits;

impl Domain<Vec<u64>> for Digits {
    fn draw(&self, source: &mut Source) -> Vec<u64> {
        let mut digits = Vec::new();
        while source.flag(0.8) {
            digits.push(source.choice(9));
        }
        digits
    }
}

#[test]
fn a_try_s_choices_written_and_read_back_draw_its_input_again() {
    for seed in 0..50 {
        let mut random = Source::random(seed);
        let drawn = random.draw(&Digits);
        let text = random.choices().to_string();
        let mut replay = Source::replay(&Choices::parse(&text).unwrap());
        assert_eq!(replay.draw(&Digits), drawn, "{text}");
        assert_eq!(replay.choices().text(), text);
    }
}

#[test]
fn a_hand_written_choice_fits_any_bound() {
    let mut source = Source::replay(&Choices::parse("1 7 0").unwrap());
    assert_eq!(source.draw(&Digits), vec![7]);
    assert_eq!(
        source.choices().choices(),
        [
            Choice { value: 1, bound: 1 },
            Choice { value: 7, bound: 9 },
            Choice { value: 0, bound: 1 },
        ]
    );
}
