use super::*;
use crate::step_builder::{Argument, Keeps, StepMethod, step_trait};
use crate::tree::lexed;

/// Each refusal `text` gets, its message and the token it's at, as written.
fn refused_in(text: &str) -> Vec<(String, String)> {
    let trees = lexed(text);
    let refusals = step_trait(&trees).unwrap_err();
    refusals
        .into_iter()
        .map(|refusal| {
            let at = refusal.at.map(std::slice::from_ref).unwrap_or_default();
            (refusal.why, written(at))
        })
        .collect()
}

fn pair(why: &str, at: &str) -> (String, String) {
    (why.to_string(), at.to_string())
}

#[test]
fn a_method_keeps_what_it_returns_and_an_argument_draws_from_its_handles() {
    let read = step_trait(&lexed(
        "trait Branching {
             #[doc = 1] #[handle(\"account\")]
             fn open(&mut self) -> AccountId where Self: Sized;
             fn deposit(&mut self, #[handle(\"account\")] account: AccountId, amount: i64);
         }",
    ))
    .unwrap();
    assert_eq!(
        read.steps,
        [
            StepMethod {
                name: "open".into(),
                arguments: Vec::new(),
                returns: true,
                keeps: Some(Keeps {
                    handles: "account".into(),
                    ty: "AccountId".into(),
                }),
                awaits: false,
            },
            StepMethod {
                name: "deposit".into(),
                arguments: vec![
                    Argument {
                        name: "account".into(),
                        ty: "AccountId".into(),
                        handle: Some("account".into()),
                    },
                    Argument {
                        name: "amount".into(),
                        ty: "i64".into(),
                        handle: None,
                    },
                ],
                returns: false,
                keeps: None,
                awaits: false,
            },
        ]
    );
}

#[test]
fn handles_misnamed_or_of_two_types_are_refused_at_their_names() {
    assert_eq!(
        refused_in(
            "trait T {
                 #[handle(\"9lives\")] fn a(&mut self) -> u8;
                 #[handle(\"type\")] fn b(&mut self) -> u8;
                 #[handle(\"a\")] fn c(&mut self) -> u8;
                 #[handle(\"account\")] fn d(&mut self) -> u8;
                 fn e(&mut self, #[handle(\"account\")] account: u16);
                 fn f(&mut self, #[handle(\"account\")] account: u8);
             }"
        ),
        [
            pair(
                "handles are named as a word a number can follow, such as \"account\": \
                 \"9lives\"",
                "\"9lives\""
            ),
            pair(
                "handles can't be called type: their reference, type(1), is a function",
                "\"type\""
            ),
            pair(
                "a step is called a too: the handles' reference, a(1), takes the step's name",
                "\"a\""
            ),
            pair(
                "the handles \"account\" hold u8 and u16: give each name one type",
                "\"account\""
            ),
        ]
    );
}

#[test]
fn a_handle_s_attribute_names_its_handles_as_a_string_on_a_step_that_returns() {
    assert_eq!(
        refused_in(
            "trait T {
                 #[handle] fn a(&mut self) -> u8;
                 fn b(&mut self, #[handle(account)] account: u8);
             }"
        ),
        [
            pair(
                "#[handle] takes the handles' name as a string: #[handle(\"account\")]",
                "handle"
            ),
            pair(
                "#[handle] takes the handles' name as a string: #[handle(\"account\")]",
                "handle"
            ),
        ]
    );
    assert_eq!(
        refused_in("trait T { #[handle(\"account\")] fn open(&mut self); }"),
        [pair(
            "#[handle(\"account\")] keeps what a step returns, and open returns nothing",
            "\"account\""
        )]
    );
}

#[test]
fn an_attribute_but_a_handle_s_is_read_as_before() {
    let trees = lexed("#[doc = 1] #[handle(\"a\")] x: u8");
    assert_eq!(written(attributes(&trees)), "#[doc=1]#[handle(\"a\")]");
    assert_eq!(written(unmarked(&trees)), "#[doc=1]#[handle(\"a\")]x:u8");
    let handled = lexed("#[handle(\"a\")] x: u8");
    assert_eq!(written(unmarked(&handled)), "x:u8");
    assert_eq!(written(unmarked(&lexed("x: u8"))), "x:u8");
    assert!(marked(&lexed("#[doc = 1] #[other]")).is_none());
    assert!(marked(&lexed("#[] x")).is_none());
    assert_eq!(attributes(&lexed("# x")), []);
    assert_eq!(
        marked(&lexed("#[handle(\"a\")]")).unwrap().unwrap().name,
        "a"
    );
    assert!(marked(&lexed("#[handle(\"a\", \"b\")]")).unwrap().is_err());
    assert!(marked(&lexed("#[handle(a\")]")).unwrap().is_err());
}

#[test]
fn a_method_s_return_is_the_type_after_its_arrow() {
    assert_eq!(returned(&lexed("-> Vec<u8> where Self: Sized;")), "Vec<u8>");
    assert_eq!(returned(&lexed("-> u8;")), "u8");
    assert_eq!(returned(&lexed("-> u8")), "u8");
    assert_eq!(returned(&lexed(";")), "");
    assert_eq!(returned(&lexed("- u8;")), "");
    assert_eq!(returned(&lexed("> u8;")), "");
}

#[test]
fn a_name_is_a_word_a_number_can_follow() {
    for word in ["account", "a", "A_b", "a1b"] {
        assert!(is_word(word), "{word}");
    }
    for not in ["", "1a", "a1", "_a", "a-b", "ü"] {
        assert!(!is_word(not), "{not}");
    }
}

#[test]
fn a_trait_s_name_is_a_module_s_in_snake_case() {
    assert_eq!(snake("Banking"), "banking");
    assert_eq!(snake("BankBranch"), "bank_branch");
    assert_eq!(snake("HTTPClient"), "http_client");
    assert_eq!(snake("Ledger2Way"), "ledger2_way");
    assert_eq!(snake("ABC"), "abc");
    assert_eq!(snake("aB"), "a_b");
}
