//! "Follow a model": the desk checked against a model of its decision.

use docs::desk::{Order, can_execute};
use proptastic::{Domain, Model, command, domain_of, for_all, integers};

/// The desk's model, `src/bin/desk-model.rs`, run as a process of its own.
fn desk_model() -> Model {
    command([env!("CARGO_BIN_EXE_desk-model")])
}

// snippet: follows-orders
/// Orders whose limit is drawn near what they'd hold, so one that
/// exactly fills it comes up.
fn orders() -> impl Domain<Order> {
    let held = integers::<i64>().at_least(0).at_most(100);
    let quantity = integers::<i64>().at_least(1).at_most(20);
    let slack = integers::<i64>().at_least(-2).at_most(2);
    domain_of((held, quantity, slack), |(held, quantity, slack)| {
        let limit = held + quantity + slack;
        Order {
            held,
            quantity,
            limit,
        }
    })
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: follows-check
#[test]
fn the_desk_follows_the_model() {
    let model = desk_model();
    for_all(orders()).follows(model, approves);
}

/// What the desk says of an order: the answer the model is asked for.
fn approves(order: Order) -> bool {
    can_execute(order.held, order.quantity, order.limit)
}
// end snippet

// snippet: follows-unreachable
/// Orders far below their limit: none can breach it.
fn small_orders() -> impl Domain<Order> {
    let held = integers::<i64>().at_least(0).at_most(10);
    let quantity = integers::<i64>().at_least(1).at_most(10);
    domain_of((held, quantity), |(held, quantity)| Order {
        held,
        quantity,
        limit: 1_000,
    })
}

#[ignore = "its page shows what it prints, run by its test"]
#[test]
fn small_orders_all_fit() {
    for_all(small_orders())
        .unreachable("breach", "these orders are all far below the limit")
        .follows(desk_model(), approves);
}
// end snippet

mod support;

#[test]
fn the_failure_is_the_pages() {
    support::failures(
        "follows",
        &[support::Failing {
            name: "the-desk",
            test: "the_desk_follows_the_model",
            seed: "0x5eed",
            under: &[],
        }],
    );
}

#[test]
fn the_pass_is_the_pages() {
    support::passes(
        "follows-passes",
        &[support::Passing {
            name: "small-orders",
            test: "small_orders_all_fit",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
