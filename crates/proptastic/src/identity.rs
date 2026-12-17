//! Which test a property runs in (the `identity` binding, E2). libtest runs each test on a thread
//! named after its whole path in the crate, `cart::tests::total_never_negative`, under `cargo
//! test` and nextest alike. The random stream is keyed on the last part, the function's name, so
//! mutastic's renamed copies of a test draw the same inputs (decision 12); the id is the test
//! binary's id and the whole path, `cart cart::tests::total_never_negative`, since each of a
//! package's test binaries has paths of its own (decision 116, [`crate::binary`]). A doctest, a
//! `harness = false` test, or a thread the test spawned has no such name, and there a property
//! names itself with `.id(…)`, which names the property and never its binary (decision 125).

use std::panic::Location;

use proptastic_files::manifest::At;

/// What a doctest's or a custom harness's thread is called: no test's name.
const MAIN: &str = "main";

/// A property's place among the tests: the run's core keys the stream on its name and names it
/// in a failure; the files write the rest into the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identity {
    /// The manifest's `id`: the binary id, a space, and the test's path, `bank account::tests::total`
    /// (decision 116), or the property's own `.id(…)` where no test's name is seen.
    pub id: String,
    /// The manifest's `class`: the binary id, then a space and the module path before the name
    /// when there is one.
    pub class: String,
    /// The manifest's `method` and `signature`, and the failure's first word: the function's name.
    pub name: String,
    /// The module path before the name; empty at a crate's top.
    pub module: String,
    /// The test's whole path, as libtest names its thread, `cart::tests::total`: none where no
    /// test's name is seen, and the property goes by its own `.id(…)`.
    pub path: Option<String>,
    /// The test binary's id, as nextest names it ([`crate::binary`]): none where it can't be told,
    /// and then the id and class are the path's alone.
    pub binary: Option<String>,
    /// The manifest's `at`: where `for_all(…)` was called, its file as cargo passed it to rustc.
    pub at: At,
    /// The property's own `.id(…)`, which keys its corpus when it has one.
    pub own: Option<String>,
}

impl Identity {
    /// The identity of a property started at `at`, on a thread named `thread`, in the test binary
    /// `binary`, with its own `.id(…)` if it has one.
    pub(crate) fn of(
        thread: Option<&str>,
        own: Option<&str>,
        binary: Option<&str>,
        at: &Location<'_>,
    ) -> Result<Self, String> {
        let (path, module, name) = match (thread.filter(|name| *name != MAIN), own) {
            (Some(path), _) => {
                let (module, name) = path.rsplit_once("::").unwrap_or(("", path));
                (Some(path), module, name)
            }
            (None, Some(own)) => (None, "", own),
            (None, None) => return Err(unnamed(thread)),
        };
        let id = match path {
            Some(path) => spaced(binary, path),
            None => name.to_string(),
        };
        Ok(Self {
            id,
            class: spaced(binary, module),
            name: name.to_string(),
            module: module.to_string(),
            path: path.map(str::to_string),
            binary: binary.map(str::to_string),
            at: At {
                path: at.file().to_string(),
                line: at.line(),
            },
            own: own.map(str::to_string),
        })
    }

    /// The manifest's `key`, its corpus's: `id.` and its own `.id(…)`, which keeps the corpus
    /// through a rename or a move, else its id.
    pub(crate) fn key(&self) -> String {
        self.own
            .as_ref()
            .map_or_else(|| self.id.clone(), |own| format!("id.{own}"))
    }

    /// The property as its events name it, from its outermost module as Java's is from its
    /// outermost class (decision 180): the test's path within its binary, as its id has it after
    /// the binary, `tests::inner::total`, or its name alone at a crate's top or by its own
    /// `.id(…)`. Never the crate's name, which libtest's thread doesn't have.
    pub(crate) fn shown(&self) -> String {
        self.path.clone().unwrap_or_else(|| self.name.clone())
    }
}

/// The binary id, a space and `path`, as nextest shows a test; the binary id alone when the path
/// is empty, and the path alone without a binary id.
fn spaced(binary: Option<&str>, path: &str) -> String {
    match binary {
        Some(binary) if path.is_empty() => binary.to_string(),
        Some(binary) => format!("{binary} {path}"),
        None => path.to_string(),
    }
}

/// The name of a thread a property runs on, as [`Identity::of`] reads it: a test's path, as
/// libtest names the thread it runs the test on, or `main`, a doctest's, which is one too; none for
/// any other, a
/// thread the test started or a runtime's worker, `tokio-rt-worker`, which a property in a task
/// the test spawned runs on (decision 139).
pub(crate) fn tested(thread: Option<&str>) -> Option<&str> {
    thread.filter(|name| is_a_path(name))
}

/// Whether `name` is a Rust path, its parts identifiers between `::`, as a test's is.
fn is_a_path(name: &str) -> bool {
    let identifier = |part: &str| {
        let part = part.strip_prefix("r#").unwrap_or(part);
        part.chars().next().is_some_and(|c| !c.is_numeric())
            && part.chars().all(|c| c.is_alphanumeric() || c == '_')
    };
    name.split("::").all(identifier)
}

/// Why a property with no test's name to go by stops, and what to write.
fn unnamed(thread: Option<&str>) -> String {
    let place = match thread {
        Some(_) => "a doctest or a test with `harness = false`",
        None => "a thread the test started, or a runtime's worker",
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
    fn a_test_s_thread_and_binary_give_its_id_class_and_name() {
        let at = here();
        let identity = Identity::of(Some("cart::tests::total"), None, Some("shop"), at).unwrap();
        assert_eq!(
            identity,
            Identity {
                id: "shop cart::tests::total".into(),
                class: "shop cart::tests".into(),
                name: "total".into(),
                module: "cart::tests".into(),
                path: Some("cart::tests::total".into()),
                binary: Some("shop".into()),
                at: At {
                    path: file!().into(),
                    line: at.line(),
                },
                own: None,
            }
        );
        assert_eq!(identity.key(), "shop cart::tests::total");
        assert_eq!(identity.shown(), "cart::tests::total");
    }

    #[test]
    fn the_contract_s_ids_name_the_binary_then_the_path() {
        for (binary, thread, id, class) in [
            (
                "bank",
                "account::tests::sort_keeps_size",
                "bank account::tests::sort_keeps_size",
                "bank account::tests",
            ),
            (
                "bank::transfers",
                "a_transfer_keeps_the_total",
                "bank::transfers a_transfer_keeps_the_total",
                "bank::transfers",
            ),
            (
                "bank::bin/teller",
                "tests::prints_a_receipt",
                "bank::bin/teller tests::prints_a_receipt",
                "bank::bin/teller tests",
            ),
        ] {
            let identity = Identity::of(Some(thread), None, Some(binary), here()).unwrap();
            assert_eq!((identity.id.as_str(), identity.class.as_str()), (id, class));
        }
    }

    #[test]
    fn a_nested_test_is_shown_from_its_outermost_module_and_its_id_and_keys_stay() {
        let identity = Identity::of(
            Some("tests::inner::keeps_size_deep"),
            None,
            Some("bank"),
            here(),
        )
        .unwrap();
        assert_eq!(identity.shown(), "tests::inner::keeps_size_deep");
        assert_eq!(identity.id, "bank tests::inner::keeps_size_deep");
        assert_eq!(identity.class, "bank tests::inner");
        assert_eq!(identity.name, "keeps_size_deep");
        assert_eq!(identity.key(), "bank tests::inner::keeps_size_deep");
    }

    #[test]
    fn without_a_binary_id_the_id_is_the_path() {
        let identity = Identity::of(Some("cart::tests::total"), None, None, here()).unwrap();
        assert_eq!(identity.id, "cart::tests::total");
        assert_eq!(identity.class, "cart::tests");
        assert_eq!(identity.binary, None);
    }

    #[test]
    fn a_test_at_the_crate_s_top_has_the_binary_alone_as_its_class() {
        let identity = Identity::of(Some("total"), None, Some("shop::cart"), here()).unwrap();
        assert_eq!(
            (identity.id.as_str(), identity.class.as_str()),
            ("shop::cart total", "shop::cart")
        );
        assert_eq!(identity.name, "total");
        assert_eq!(identity.shown(), "total");
        let bare = Identity::of(Some("total"), None, None, here()).unwrap();
        assert_eq!((bare.id.as_str(), bare.class.as_str()), ("total", ""));
    }

    #[test]
    fn a_test_s_thread_wins_over_its_own_id_which_keys_its_corpus() {
        let identity =
            Identity::of(Some("cart::total"), Some("totals"), Some("shop"), here()).unwrap();
        assert_eq!(identity.id, "shop cart::total");
        assert_eq!(identity.name, "total");
        assert_eq!(identity.key(), "id.totals");
        assert_eq!(identity.shown(), "cart::total");
    }

    #[test]
    fn its_own_id_names_the_property_and_never_its_binary() {
        let at = here();
        let threaded = [Some("properties::reads_back"), Some("main"), None];
        for thread in threaded {
            let named = Identity::of(thread, Some("dates"), Some("time::tests"), at).unwrap();
            assert_eq!(named.binary.as_deref(), Some("time::tests"), "{thread:?}");
            assert!(named.class.starts_with("time::tests"), "{thread:?}");
        }
        let plain = Identity::of(threaded[0], None, Some("time::tests"), at).unwrap();
        let named = Identity::of(threaded[0], Some("dates"), Some("time::tests"), at).unwrap();
        assert_eq!((&named.id, &named.class), (&plain.id, &plain.class));
    }

    #[test]
    fn its_own_id_names_a_property_where_no_test_s_name_is_seen() {
        for thread in [Some("main"), None] {
            let identity = Identity::of(thread, Some("totals"), Some("shop"), here()).unwrap();
            assert_eq!(identity.id, "totals", "{thread:?}");
            assert_eq!(identity.path, None);
            assert_eq!(identity.name, "totals");
            assert_eq!(identity.class, "shop");
            assert_eq!(identity.key(), "id.totals");
            assert_eq!(identity.shown(), "totals");
        }
    }

    #[test]
    fn without_a_name_a_property_stops_and_says_how_to_give_one() {
        let doctest = Identity::of(Some("main"), None, None, here()).unwrap_err();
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
        let spawned = Identity::of(None, None, Some("shop"), here()).unwrap_err();
        assert!(
            spawned.starts_with(
                "proptastic: this property runs on a thread the test started, or a runtime's \
                 worker, where no test's name can be seen"
            ),
            "{spawned}"
        );
    }

    #[test]
    fn only_a_thread_named_as_a_test_s_path_or_main_is_read() {
        let tests = [
            "main",
            "total",
            "cart::tests::total",
            "r#match",
            "tests::é_total",
            "_9",
        ];
        for name in tests {
            assert_eq!(tested(Some(name)), Some(name));
        }
        let others = [
            "tokio-rt-worker",
            "actix-rt|system:0|arbiter:0",
            "",
            "cart::",
            "9lives",
            "cart::9",
            "a b",
        ];
        for name in others {
            assert_eq!(tested(Some(name)), None, "{name}");
        }
        assert_eq!(tested(None), None);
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
