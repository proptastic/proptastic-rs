//! AS2: a stateful model driving async APIs, a tokio service through a trait of `async fn`s and an
//! actix actor through its messages.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use actix::{Actor, Context, Handler, Message};
use as0_async::engine::for_all;
use as0_async::steps::{AsyncSteps, async_steps};
use proptastic::{IntoDomain, integers};
use tokio::sync::RwLock;

// --- A tokio service, through a trait of async fns ------------------------------------------

/// The service under test: a map behind tokio's lock, which keeps its own count, wrongly: a
/// remove of a key that isn't there still counts one down.
#[derive(Default)]
struct Service {
    entries: RwLock<BTreeMap<u8, u32>>,
    count: RwLock<usize>,
}

impl Service {
    async fn put(&self, key: u8, value: u32) {
        if self.entries.write().await.insert(key, value).is_none() {
            *self.count.write().await += 1;
        }
    }

    async fn remove(&self, key: u8) {
        self.entries.write().await.remove(&key);
        let mut count = self.count.write().await;
        *count = count.saturating_sub(1);
    }

    async fn len(&self) -> usize {
        *self.count.read().await
    }
}

/// The steps, as the user writes them: `#[step_builder]` on a trait of `async fn`s.
trait Store {
    async fn put(&mut self, key: u8, value: u32);
    async fn remove(&mut self, key: u8);
}

/// The service beside its model.
struct Checked {
    service: Arc<Service>,
    model: BTreeMap<u8, u32>,
    /// Not `Send`, and held across an `.await`: a step's future needn't be `Send`, as it's never
    /// spawned, so `async fn` in the trait needs no `Send` bound or `trait_variant`.
    log: Rc<RefCell<Vec<String>>>,
}

impl Store for Checked {
    async fn put(&mut self, key: u8, value: u32) {
        let log = Rc::clone(&self.log);
        self.service.put(key, value).await;
        log.borrow_mut().push(format!("put {key}"));
        self.model.insert(key, value);
        assert_eq!(self.service.len().await, self.model.len());
    }

    async fn remove(&mut self, key: u8) {
        self.service.remove(key).await;
        self.model.remove(&key);
        assert_eq!(self.service.len().await, self.model.len());
    }
}

/// What `#[step_builder]` would write for `trait Store`: a method per `async fn`, each taking a
/// domain for each argument and awaiting the trait's method on the state.
struct StoreSteps<S>(AsyncSteps<S>);

impl<S: Store + 'static> StoreSteps<S> {
    fn steps(start: impl Fn() -> S + 'static) -> Self {
        Self(async_steps(start))
    }

    fn put(
        self,
        key: impl IntoDomain<u8, Domain: 'static>,
        value: impl IntoDomain<u32, Domain: 'static>,
    ) -> Self {
        Self(self.0.step_async(
            "put",
            (key, value),
            async |state: &mut S, (key, value): (u8, u32)| state.put(key, value).await,
        ))
    }

    fn remove(self, key: impl IntoDomain<u8, Domain: 'static>) -> Self {
        Self(
            self.0
                .step_async("remove", key, async |state: &mut S, key: u8| {
                    state.remove(key).await
                }),
        )
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tokio_service_s_count_is_found_wrong_through_async_steps() {
    let steps = StoreSteps::steps(|| Checked {
        service: Arc::new(Service::default()),
        model: BTreeMap::new(),
        log: Rc::default(),
    })
    .put(integers::<u8>().at_most(3), integers::<u32>().at_most(9))
    .remove(integers::<u8>().at_most(3));
    let ran = for_all(steps.0)
        .seed(5)
        .ran_async(async |run| run.play().await)
        .await;
    let failed = ran.failed.expect("the count is found wrong");
    // Shrunk to the two steps that show it: a put, then a remove of another key.
    assert_eq!(failed.counterexample, "[put(1, 0), remove0]");
    // The step's own assertion: the service counts 0 where the model holds 1.
    assert!(
        failed.message.contains("left: 0\n right: 1"),
        "{}",
        failed.message
    );
}

// --- An actix actor, through its messages ---------------------------------------------------

/// The actor under test: an account that lets a withdrawal one past the balance through.
struct Account {
    balance: i64,
}

impl Actor for Account {
    type Context = Context<Self>;
}

#[derive(Message)]
#[rtype(result = "()")]
struct Deposit(i64);

#[derive(Message)]
#[rtype(result = "Result<(), String>")]
struct Withdraw(i64);

impl Handler<Deposit> for Account {
    type Result = ();

    fn handle(&mut self, Deposit(amount): Deposit, _: &mut Context<Self>) {
        self.balance += amount;
    }
}

impl Handler<Withdraw> for Account {
    type Result = Result<(), String>;

    fn handle(&mut self, Withdraw(amount): Withdraw, _: &mut Context<Self>) -> Self::Result {
        if self.balance + 1 >= amount {
            self.balance -= amount;
            Ok(())
        } else {
            Err("not enough".to_string())
        }
    }
}

/// The actor beside its model's balance.
struct Teller {
    account: actix::Addr<Account>,
    balance: i64,
}

#[actix_rt::test]
async fn an_actor_driven_by_its_messages_is_found_letting_an_overdraft_through() {
    // Each try starts its own actor on the test's system, from the steps' `start`, which runs
    // inside the try's poll, on the system's thread.
    let steps = async_steps(|| Teller {
        account: Account { balance: 0 }.start(),
        balance: 0,
    })
    .step_async(
        "deposit",
        integers::<i64>().at_least(1).at_most(50),
        async |teller: &mut Teller, amount: i64| {
            teller
                .account
                .send(Deposit(amount))
                .await
                .expect("delivered");
            teller.balance += amount;
        },
    )
    .step_async(
        "withdraw",
        integers::<i64>().at_least(1).at_most(50),
        async |teller: &mut Teller, amount: i64| -> Result<(), String> {
            let answer = teller
                .account
                .send(Withdraw(amount))
                .await
                .expect("delivered");
            let allowed = teller.balance >= amount;
            if allowed {
                teller.balance -= amount;
            }
            match (answer.is_ok(), allowed) {
                (true, false) => Err(format!("let {amount} through with {} in", teller.balance)),
                (false, true) => Err(format!("refused {amount} with {} in", teller.balance)),
                _ => Ok(()),
            }
        },
    );
    let ran = for_all(steps)
        .seed(9)
        .ran_async(async |run| run.play().await)
        .await;
    let failed = ran.failed.expect("the overdraft is found");
    assert_eq!(failed.counterexample, "[withdraw1]");
    assert!(
        failed.message.contains("let 1 through with 0 in"),
        "{}",
        failed.message
    );
}
