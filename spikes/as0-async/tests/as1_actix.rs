//! AS1 on actix: a property over an actix-web handler, `init_service` and `call_service` inside
//! the check, in `#[actix_web::test]`'s single-threaded system.

use actix_web::{App, HttpResponse, test, web};
use as0_async::engine::for_all;
use proptastic::{integers, strings};

/// The handler under test: echoes a name, but trims one character too many past 20.
async fn greet(name: web::Path<String>) -> HttpResponse {
    let name = name.into_inner();
    let shown = if name.chars().count() > 20 {
        name.chars().take(19).collect()
    } else {
        name
    };
    HttpResponse::Ok().body(format!("hello {shown}"))
}

#[actix_web::test]
async fn a_handler_property_runs_inside_actix_web_s_test_system() {
    // The service is built once and borrowed by every try: an async closure (Rust 1.85) may
    // borrow what it captures across its `.await`s, which a closure returning a future can't.
    let app = test::init_service(App::new().route("/greet/{name}", web::get().to(greet))).await;
    let ran = for_all(strings().from("abc").of_length(1..=30))
        .seed(3)
        .ran_async(async |name: String| {
            let request = test::TestRequest::get()
                .uri(&format!("/greet/{name}"))
                .to_request();
            let response = test::call_service(&app, request).await;
            assert!(response.status().is_success());
            let body = test::read_body(response).await;
            assert_eq!(body, format!("hello {name}"));
        })
        .await;
    let failed = ran.failed.expect("the trim is found");
    // Shrunk to the shortest name past 20, all `a`s.
    assert_eq!(failed.counterexample, format!("{:?}", "a".repeat(21)));
    assert_eq!(
        ran.identity.thread.as_deref(),
        Some("a_handler_property_runs_inside_actix_web_s_test_system")
    );
}

#[actix_web::test]
async fn a_handler_property_passes_where_the_handler_is_right() {
    let app = test::init_service(App::new().route(
        "/double/{n}",
        web::get().to(async |n: web::Path<u32>| {
            HttpResponse::Ok().body((n.into_inner() * 2).to_string())
        }),
    ))
    .await;
    let ran = for_all(integers::<u32>().at_most(1_000_000))
        .ran_async(async |n: u32| {
            let request = test::TestRequest::get()
                .uri(&format!("/double/{n}"))
                .to_request();
            let body = test::call_and_read_body(&app, request).await;
            assert_eq!(body, (n * 2).to_string());
        })
        .await;
    assert_eq!(ran.failed, None);
    assert_eq!(ran.tries, 100);
}
