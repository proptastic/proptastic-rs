//! Which test a property runs in (the `identity` binding, E2). libtest runs each test on a thread
//! named after its whole path in the crate, `cart::tests::total_never_negative`, under `cargo
//! test` and nextest alike. The random stream is keyed on the last part, the function's name, so
//! mutastic's renamed copies of a test draw the same inputs (decision 12); the id is the whole
//! path. A doctest, a `harness = false` test, or a thread the test spawned has no such name, and
//! there a property names itself with `.id(…)`.

use std::panic::Location;

use proptastic_files::manifest::At;

/// What a doctest's or a custom harness's thread is called: no test's name.
const MAIN: &str = "main";

/// A property's place among the tests: the run's core keys the stream on its name and names it
/// in a failure; the files write the rest into the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identity {
    /// The manifest's `id`: `path::name`, or the property's own `.id(…)` where no test's name is
    /// seen.
    pub id: String,
    /// The manifest's `class`: the module path before the name; empty at a crate's top.
    pub class: String,
    /// The manifest's `method` and `signature`, and the failure's first word: the function's name.
    pub name: String,
    /// The manifest's `at`: where `for_all(…)` was called, its file as cargo passed it to rustc.
    pub at: At,
    /// The property's own `.id(…)`, which keys its corpus when it has one.
    pub own: Option<String>,
}

impl Identity {
    /// The identity of a property started at `at`, on a thread named `thread`, with its own
    /// `.id(…)` if it has one.
    pub(crate) fn of(
        thread: Option<&str>,
        own: Option<&str>,
        at: &Location<'_>,
    ) -> Result<Self, String> {
        let at = At {
            path: at.file().to_string(),
            line: at.line(),
        };
        let mine = own.map(str::to_string);
        match (thread.filter(|name| *name != MAIN), own) {
            (Some(path), _) => {
                let (class, name) = path.rsplit_once("::").unwrap_or(("", path));
                Ok(Self {
                    id: path.to_string(),
                    class: class.to_string(),
                    name: name.to_string(),
                    at,
                    own: mine,
                })
            }
            (None, Some(own)) => Ok(Self {
                id: own.to_string(),
                class: String::new(),
                name: own.to_string(),
                at,
                own: mine,
            }),
            (None, None) => Err(unnamed(thread)),
        }
    }

    /// The manifest's `key`, its corpus's: `id.` and its own `.id(…)`, which keeps the corpus
    /// through a rename or a move, else its path.
    pub(crate) fn key(&self) -> String {
        self.own
            .as_ref()
            .map_or_else(|| self.id.clone(), |own| format!("id.{own}"))
    }

    /// The property as its events name it, after its module as Java's after its class: the last
    /// part of its module's path and its name, `tests::total`, or its name alone at a crate's top.
    pub(crate) fn shown(&self) -> String {
        match self
            .class
            .rsplit("::")
            .next()
            .filter(|module| !module.is_empty())
        {
            Some(module) => format!("{module}::{}", self.name),
            None => self.name.clone(),
        }
    }
}

/// Why a property with no test's name to go by stops, and what to write.
fn unnamed(thread: Option<&str>) -> String {
    let place = match thread {
        Some(_) => "a doctest or a test with `harness = false`",
        None => "a thread the test started",
    };
    format!(
        "proptastic: this property runs on {place}, where no test's name can be seen, and its \
         random stream and files are keyed on that name. Give it one of its own:\n  \
         for_all(…).id(\"total_never_negative\").check(…)"
    )
}

/// An `.id(…)` is letters, digits, `.`, `_` and `-`, as a directory's name is.
pub(crate) fn checked_id(id: &str) -> Result<(), String> {
    let plain = !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if plain {
        Ok(())
    } else {
        Err(format!(
            "proptastic: .id({id:?}) isn't an id, which is letters, digits, '.', '_' and '-', as a \
             directory's name is"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn here() -> &'static Location<'static> {
        Location::caller()
    }

    #[test]
    fn a_test_s_thread_gives_its_path_and_name() {
        let at = here();
        let identity = Identity::of(Some("cart::tests::total"), None, at).unwrap();
        assert_eq!(
            identity,
            Identity {
                id: "cart::tests::total".into(),
                class: "cart::tests".into(),
                name: "total".into(),
                at: At {
                    path: file!().into(),
                    line: at.line(),
                },
                own: None,
            }
        );
        assert_eq!(identity.key(), "cart::tests::total");
        assert_eq!(identity.shown(), "tests::total");
    }

    #[test]
    fn a_test_at_the_crate_s_top_has_no_class() {
        let identity = Identity::of(Some("total"), None, here()).unwrap();
        assert_eq!(
            (identity.id.as_str(), identity.class.as_str()),
            ("total", "")
        );
        assert_eq!(identity.name, "total");
        assert_eq!(identity.shown(), "total");
    }

    #[test]
    fn a_test_s_thread_wins_over_its_own_id_which_keys_its_corpus() {
        let identity = Identity::of(Some("cart::total"), Some("totals"), here()).unwrap();
        assert_eq!(identity.id, "cart::total");
        assert_eq!(identity.name, "total");
        assert_eq!(identity.key(), "id.totals");
        assert_eq!(identity.shown(), "cart::total");
    }

    #[test]
    fn its_own_id_names_a_property_where_no_test_s_name_is_seen() {
        for thread in [Some("main"), None] {
            let identity = Identity::of(thread, Some("totals"), here()).unwrap();
            assert_eq!(identity.id, "totals", "{thread:?}");
            assert_eq!(identity.name, "totals");
            assert_eq!(identity.class, "");
            assert_eq!(identity.key(), "id.totals");
            assert_eq!(identity.shown(), "totals");
        }
    }

    #[test]
    fn without_a_name_a_property_stops_and_says_how_to_give_one() {
        let doctest = Identity::of(Some("main"), None, here()).unwrap_err();
        assert!(
            doctest.starts_with(
                "proptastic: this property runs on a doctest or a test with `harness = false`, \
                 where no test's name can be seen"
            ),
            "{doctest}"
        );
        assert!(
            doctest.ends_with(".id(\"total_never_negative\").check(…)"),
            "{doctest}"
        );
        let spawned = Identity::of(None, None, here()).unwrap_err();
        assert!(
            spawned.starts_with("proptastic: this property runs on a thread the test started"),
            "{spawned}"
        );
    }

    #[test]
    fn an_id_is_what_a_directory_may_be_named() {
        for id in ["totals", "cart.total_v2-a", "A9"] {
            assert_eq!(checked_id(id), Ok(()), "{id}");
        }
        for id in ["", "cart::total", "a b", "a/b", "é"] {
            let error = checked_id(id).unwrap_err();
            assert_eq!(
                error,
                format!(
                    "proptastic: .id({id:?}) isn't an id, which is letters, digits, '.', '_' and \
                     '-', as a directory's name is"
                )
            );
        }
    }
}
