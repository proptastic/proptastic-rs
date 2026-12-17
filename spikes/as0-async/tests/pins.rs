//! `example` in an async test: the CLI's pin inserter finds the chain by its `for_all(` line and
//! its test function, so a chain ending `.check_async(…).await` in an `async fn` under
//! `#[tokio::test]` or `#[actix_web::test]` takes a pin as a sync one does.

const ASYNC_TEST: &str = r#"#[tokio::test(flavor = "multi_thread")]
async fn totals_add_up() {
    let app = start().await;
    for_all(lists(integers::<u32>()))
        .check_async(async |values| {
            assert_eq!(app.total(&values).await, values.iter().sum());
        })
        .await;
}
"#;

#[test]
fn a_pin_goes_into_a_chain_awaited_in_an_async_test() {
    let pinned = proptastic_pin::rust::insert(
        ASYNC_TEST,
        4,
        ".example(vec![40_u32, 60])",
        "c1234abcd",
        "totals_add_up",
    )
    .expect("pinned");
    assert!(
        pinned.text.contains(
            "    for_all(lists(integers::<u32>()))\n        .example(vec![40_u32, 60]).via(\"proptastic: c1234abcd\")\n        .check_async("
        ),
        "{}",
        pinned.text
    );
    // And it finds it again to remove it.
    assert!(proptastic_pin::find(&pinned.text, "c1234abcd").is_some());
}
