//! A stateful try takes each step once (decision 167): steps drawn as the run goes are drawn in the
//! try's own play, on the one state `start` made, so what outlives `start` sees each step once.

use std::cell::RefCell;

use tokio::runtime::Builder;

use super::*;
use crate::{from_state, handles};

/// A state that counts the steps taken on it, and says how many in `log` once it's dropped.
struct Counted {
    taken: usize,
    log: Rc<RefCell<Vec<usize>>>,
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.log.borrow_mut().push(self.taken);
    }
}

/// What outlives `start`: every step's take counted, and each state's count once it's dropped.
#[derive(Default)]
struct Outside {
    takes: Rc<Cell<usize>>,
    log: Rc<RefCell<Vec<usize>>>,
}

impl Outside {
    /// A new state, counting into `log`.
    fn start(&self) -> impl Fn() -> Counted + 'static {
        let log = Rc::clone(&self.log);
        move || Counted {
            taken: 0,
            log: Rc::clone(&log),
        }
    }

    /// A step taken on `counted`, counted outside it and in it.
    fn took(takes: &Cell<usize>, counted: &mut Counted) {
        takes.set(takes.get() + 1);
        counted.taken += 1;
    }

    /// Whether every try made one state, and the steps taken outside are those taken on them.
    fn once_each(&self, tries: usize) {
        let log = self.log.borrow();
        assert_eq!(log.len(), tries, "a state a try: {log:?}");
        assert_eq!(log.iter().sum::<usize>(), self.takes.get(), "{log:?}");
        assert!(self.takes.get() > tries, "{log:?}");
    }
}

/// Steps drawn as the run goes: `open` keeps a slot, `use` draws one it kept.
fn slots(outside: &Outside) -> Steps<Counted> {
    let kept = handles::<usize>("slot");
    let keeping = kept.clone();
    let (opens, uses) = (Rc::clone(&outside.takes), Rc::clone(&outside.takes));
    steps(outside.start())
        .step("open", (), move |counted: &mut Counted, ()| {
            Outside::took(&opens, counted);
            keeping.keep(counted.taken);
        })
        .step("use", kept, move |counted: &mut Counted, _slot| {
            Outside::took(&uses, counted);
        })
}

#[test]
fn a_try_takes_each_step_drawn_as_it_goes_once_on_its_one_state() {
    let outside = Outside::default();
    played(slots(&outside), |chain| chain.tries(40)).unwrap();
    outside.once_each(40);
}

#[test]
fn a_try_awaits_each_async_step_drawn_as_it_goes_once_on_its_one_state() {
    let outside = Outside::default();
    let (opens, uses) = (Rc::clone(&outside.takes), Rc::clone(&outside.takes));
    let kept = handles::<usize>("slot");
    let keeping = kept.clone();
    let slots = steps(outside.start())
        .step_async("open", (), async move |counted: &mut Counted, ()| {
            tokio::task::yield_now().await;
            Outside::took(&opens, counted);
            keeping.keep(counted.taken);
        })
        .step_async("use", kept, async move |counted: &mut Counted, _slot| {
            tokio::task::yield_now().await;
            Outside::took(&uses, counted);
        });
    let dir = scratch();
    let run = for_all(slots)
        .seed(0x5eed)
        .tries(40)
        .awaited(settings(&dir));
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(run).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    outside.once_each(40);
}

/// A server that outlives `start`: one session at a time, each login ending the one before, and a
/// spend on a session that ended refused. With a `limit`, a bug: a session's spend past it is
/// refused too.
#[derive(Default)]
struct Server {
    session: Cell<u32>,
    spent: Cell<u32>,
    limit: Option<u32>,
}

impl Server {
    fn login(&self) -> u32 {
        self.session.set(self.session.get() + 1);
        self.spent.set(0);
        self.session.get()
    }

    fn spend(&self, session: u32) -> Result<(), String> {
        if session != self.session.get() {
            return Err(format!("session {session} ended"));
        }
        self.spent.set(self.spent.get() + 1);
        match self.limit {
            Some(limit) if self.spent.get() > limit => Err("over the limit".to_string()),
            _ => Ok(()),
        }
    }
}

/// A client of the server, logged in when it starts.
struct Client {
    server: Rc<Server>,
    session: u32,
}

/// A client's steps: each spends on the session the state has, drawn from it as the run goes.
fn clients(server: Server) -> Steps<Client> {
    let server = Rc::new(server);
    steps(move || {
        let server = Rc::clone(&server);
        let session = server.login();
        Client { server, session }
    })
    .step(
        "spend",
        from_state(|client: &Client| client.session..=client.session),
        |client: &mut Client, session| client.server.spend(session),
    )
}

/// The settings for a run whose files go under `dir`, replaying what it saved there.
fn replaying(dir: &Path) -> Result<Settings, String> {
    let out = dir.join("out").display().to_string();
    let map: HashMap<String, String> = HashMap::from([
        ("PROPTASTIC_DIR".into(), out),
        ("PROPTASTIC_CORPUS".into(), "off".into()),
    ]);
    Settings::read(&|name| map.get(name).cloned())
}

#[test]
fn a_server_that_outlives_start_sees_each_step_once_so_a_try_passes() {
    // Drawn on a state of their own and then taken on another, the steps would spend on the
    // drawing's session, which the try's login ended.
    played(clients(Server::default()), |chain| chain.tries(50)).unwrap();
}

#[test]
fn a_bug_in_a_server_that_outlives_start_is_found_shrunk_and_replayed() {
    let buggy = || Server {
        limit: Some(2),
        ..Server::default()
    };
    let dir = scratch();
    let found = for_all(clients(buggy()))
        .seed(0x5eed)
        .played(replaying(&dir))
        .unwrap_err();
    assert!(found.starts_with("\"over the limit\""), "{found}");
    assert!(found.contains("step 3 threw: spend("), "{found}");
    assert!(found.contains("    3. spend("), "{found}");
    assert!(!found.contains("    4. "), "{found}");
    let again = for_all(clients(buggy()))
        .seed(0x5eed)
        .played(replaying(&dir))
        .unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(again.contains("on its saved counterexample"), "{again}");
    assert!(again.starts_with("\"over the limit\""), "{again}");
    // The same seed, the same counterexample: all but where its files went.
    let shown = || {
        let failure = failure(clients(buggy()), |chain| chain);
        failure.split("  saved:").next().unwrap().to_string()
    };
    assert_eq!(shown(), shown());
}

/// Steps drawn as the run goes that each count their take in `takes`: `note` draws from the state.
fn noted(takes: &Rc<Cell<usize>>) -> Steps<usize> {
    let takes = Rc::clone(takes);
    steps(|| 0_usize).step(
        "note",
        from_state(|taken: &usize| *taken..=*taken),
        move |taken: &mut usize, _| {
            takes.set(takes.get() + 1);
            *taken += 1;
        },
    )
}

/// How many steps a try of `steps` took, drawing them from `source` as it went.
fn tried_from(steps: &Steps<usize>, takes: &Cell<usize>, mut source: Source) -> usize {
    takes.set(0);
    let run = steps.draw_for_check(&mut source);
    let lent = source.lent();
    crate::checker::now(steps.play(run));
    source.returned(lent);
    takes.get()
}

#[test]
fn a_try_draws_at_most_50_steps_as_it_goes() {
    let takes = Rc::new(Cell::new(0));
    let steps = noted(&takes);
    let another = Choices::parse(&vec!["1/1"; 300].join(" ")).unwrap();
    assert_eq!(
        tried_from(&steps, &takes, Source::replay(&another)),
        LONGEST
    );
}

#[test]
fn a_run_whose_source_was_never_lent_draws_and_takes_nothing() {
    let takes = Rc::new(Cell::new(0));
    let steps = noted(&takes);
    let mut source = Source::random(1);
    let run = steps.draw_for_check(&mut source);
    crate::checker::now(steps.play(run));
    assert_eq!(takes.get(), 0);
    assert!(tried_from(&steps, &takes, Source::random(1)) > 0);
}
