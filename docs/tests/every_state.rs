//! Every state: a stateful test of a small model visits each state once in place of random runs.

mod support;

use proptastic::{for_all, steps};
use support::{Failing, Passing};

// snippet: every-state-crossing
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Light {
    Red,
    Green,
    Amber,
}

/// Two lights at a crossing, each stepping red, green, amber.
struct Crossing {
    north: Light,
    east: Light,
}

impl Crossing {
    fn new() -> Self {
        Self {
            north: Light::Red,
            east: Light::Red,
        }
    }

    fn north(&mut self) {
        self.north = next(self.north, self.east);
    }

    fn east(&mut self) {
        self.east = next(self.east, self.north);
    }

    fn one_is_red(&self) -> bool {
        self.north == Light::Red || self.east == Light::Red
    }
}

/// What `light` steps to: green has to wait for the other's red.
fn next(light: Light, other: Light) -> Light {
    match light {
        Light::Red if other == Light::Red => Light::Green,
        Light::Green => Light::Amber,
        Light::Red | Light::Amber => Light::Red,
    }
}
// end snippet

/// A crossing where a light goes green as soon as the other isn't.
struct HastyCrossing(Crossing);

impl HastyCrossing {
    fn new() -> Self {
        Self(Crossing::new())
    }

    fn north(&mut self) {
        self.0.north = hasty(self.0.north, self.0.east);
    }

    fn east(&mut self) {
        self.0.east = hasty(self.0.east, self.0.north);
    }

    fn one_is_red(&self) -> bool {
        self.0.one_is_red()
    }

    fn lights(&self) -> (Light, Light) {
        (self.0.north, self.0.east)
    }
}

fn hasty(light: Light, other: Light) -> Light {
    if light == Light::Red && other != Light::Green {
        Light::Green
    } else {
        next(light, other)
    }
}

#[ignore = "the page shows what it prints"]
// snippet: every-state-passes
#[test]
#[proptastic::property]
fn one_light_is_always_red() {
    for_all(
        steps(Crossing::new)
            .step("north", (), |crossing, ()| crossing.north())
            .step("east", (), |crossing, ()| crossing.east())
            .invariant("one light is red", Crossing::one_is_red),
    )
    .in_every_state(|crossing| (crossing.north, crossing.east))
    .check();
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: every-state-hasty
#[test]
#[proptastic::property]
fn one_hasty_light_is_always_red() {
    for_all(
        steps(HastyCrossing::new)
            .step("north", (), |crossing, ()| crossing.north())
            .step("east", (), |crossing, ()| crossing.east())
            .invariant("one light is red", HastyCrossing::one_is_red),
    )
    .in_every_state(HastyCrossing::lights)
    .check();
}
// end snippet

#[ignore = "fails on purpose: the page shows its failure"]
// snippet: every-state-left-out
#[test]
#[proptastic::property]
fn one_light_is_always_red_by_the_north_alone() {
    for_all(
        steps(Crossing::new)
            .step("north", (), |crossing, ()| crossing.north())
            .step("east", (), |crossing, ()| crossing.east())
            .invariant("one light is red", Crossing::one_is_red),
    )
    .in_every_state(|crossing| crossing.north)
    .check();
}
// end snippet

#[test]
fn the_pages_runs_print_what_it_shows() {
    support::failures(
        "every-state",
        &[
            Failing {
                name: "hasty",
                test: "one_hasty_light_is_always_red",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "left-out",
                test: "one_light_is_always_red_by_the_north_alone",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
    support::passes(
        "every-state-passes",
        &[Passing {
            name: "crossing",
            test: "one_light_is_always_red",
            seed: "0x5eed",
            under: &[],
        }],
    );
}
