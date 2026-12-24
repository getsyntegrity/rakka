// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala (Apache-2.0).
//! Deep and shared behaviors. What can overflow runs in a child process, on a stack of 64 KiB.

use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::behavior::{ActorContext, Behavior, Form, Receive, behaviors};
use crate::interpreter::{canonicalize, start};

type B = Behavior<()>;
type Count = Arc<AtomicUsize>;
type Log = Arc<Mutex<Vec<&'static str>>>;

const DEPTH: usize = 1_000_000;
/// Only a child whose scenario ran to its end exits with this.
const COMPLETED: i32 = 42;

/// Runs `scenario` in a child of this test binary, so that an abort fails one test only. libtest names the thread
/// after the test; a child that does not find it runs nothing and does not exit with `COMPLETED`.
fn isolated(scenario: fn()) {
    if std::env::var_os("RAKKA_ISOLATED_TEST").is_some() {
        let small = thread::Builder::new().stack_size(64 << 10);
        small.spawn(scenario).unwrap().join().unwrap();
        std::process::exit(COMPLETED);
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .arg(thread::current().name().unwrap())
        .args(["--exact", "--include-ignored", "--nocapture"])
        .env("RAKKA_ISOLATED_TEST", "1")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(child.wait().unwrap().code(), Some(COMPLETED));
}

fn ctx() -> ActorContext<()> {
    ActorContext(PhantomData)
}

fn setup(factory: impl Fn(&mut ActorContext<()>) -> B + Send + Sync + 'static) -> B {
    Behavior(Form::Deferred(Arc::new(factory)))
}

/// A behavior that owns `owned` through its handler.
fn owning(owned: impl Send + Sync + 'static) -> B {
    let on_message = Box::new(move |_: &mut ActorContext<()>, _| {
        let _ = &owned;
        behaviors::same()
    });
    Behavior(Form::Receive(Arc::new(Receive {
        on_message,
        on_signal: None,
    })))
}

/// Counted while its owner is alive.
struct Alive(Count, bool);

impl Alive {
    fn new(count: &Count, panics: bool) -> Self {
        count.fetch_add(1, SeqCst);
        Self(Arc::clone(count), panics)
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
        assert!(!self.1, "in a user Drop");
    }
}

/// Writes its name when it is released.
struct Note(Log, &'static str);

impl Drop for Note {
    fn drop(&mut self) {
        self.0.lock().unwrap().push(self.1);
    }
}

/// Setups one inside the other, in the closures.
fn nested(depth: usize, count: &Count, panics_every: usize) -> B {
    (0..depth).fold(behaviors::stopped(), |inner, n| {
        let alive = Alive::new(count, n % panics_every == panics_every - 1);
        setup(move |_| {
            let _ = &alive;
            inner.clone()
        })
    })
}

#[test]
fn a_deep_chain_of_setups_starts_on_a_small_stack() {
    isolated(|| {
        let count = Count::default();
        assert!(!start(nested(DEPTH, &count, usize::MAX), &mut ctx()).is_alive());
        let chain = nested(DEPTH, &count, usize::MAX);
        assert!(!canonicalize(chain, behaviors::same(), &mut ctx()).is_alive());
        assert_eq!(count.load(SeqCst), 0);
    });
}

#[test]
fn deep_ownership_through_setups_handlers_and_collections_is_released() {
    isolated(|| {
        let count = Count::default();
        let chain = (0..DEPTH).fold(nested(DEPTH, &count, usize::MAX), |inner, n| {
            let alive = Alive::new(&count, false);
            if n % 2 == 0 {
                owning((alive, inner))
            } else {
                owning((alive, vec![inner.clone(), behaviors::same(), inner]))
            }
        });
        drop(chain);
        assert_eq!(count.load(SeqCst), 0);
    });
}

#[test]
fn a_chain_kept_by_a_thread_local_is_released_when_the_thread_ends() {
    isolated(|| {
        thread_local!(static KEPT: Mutex<Option<B>> = const { Mutex::new(None) });
        let count = Count::default();
        let kept = Arc::clone(&count);
        let owner = thread::Builder::new().stack_size(64 << 10).spawn(move || {
            let chain = nested(DEPTH, &kept, usize::MAX);
            KEPT.with(|slot| *slot.lock().unwrap() = Some(chain));
        });
        owner.unwrap().join().unwrap();
        // `join` can return before the thread-locals are gone
        while count.load(SeqCst) != 0 {
            thread::sleep(Duration::from_millis(5));
        }
    });
}

#[test]
fn panics_of_user_drops_neither_abort_nor_stop_the_release() {
    isolated(|| {
        let count = Count::default();
        let chain = nested(1000, &count, 100);
        let caught = catch_unwind(AssertUnwindSafe(|| drop(chain))).unwrap_err();
        assert_eq!(caught.downcast_ref::<&str>(), Some(&"in a user Drop"));
        assert_eq!(count.load(SeqCst), 0);
        // released while another panic unwinds
        let chain = nested(1000, &count, 100);
        let unwound = catch_unwind(AssertUnwindSafe(move || {
            let _chain = chain;
            panic!("first");
        }));
        assert_eq!(unwound.unwrap_err().downcast_ref(), Some(&"first"));
        drop(nested(DEPTH, &count, usize::MAX)); // the thread goes on releasing
        assert_eq!(count.load(SeqCst), 0);
    });
}

#[test]
fn a_shared_part_is_released_by_its_last_owner_on_any_thread() {
    let count = Count::default();
    for _ in 0..50 {
        let shared = nested(20, &count, usize::MAX);
        let owners = [owning(shared.clone()), owning(shared.clone())];
        drop(shared);
        assert_eq!(count.load(SeqCst), 20);
        let [first, second] = owners;
        let other = thread::spawn(move || drop(first));
        drop(second);
        other.join().unwrap();
        assert_eq!(count.load(SeqCst), 0);
    }
}

#[test]
fn owned_behaviors_are_released_after_the_other_captures_in_declaration_order() {
    let log = Log::default();
    let note = |name| Note(Arc::clone(&log), name);
    let first = owning((note("first"), owning(note("first's own"))));
    let second = owning(note("second"));
    drop(owning((note("before"), first, note("after"), second)));
    let expected = ["before", "after", "first", "first's own", "second"];
    assert_eq!(*log.lock().unwrap(), expected);
}

#[test]
fn a_behavior_dropped_by_a_user_drop_waits_for_the_release_that_is_running() {
    struct Holder(Option<B>, Note);
    impl Drop for Holder {
        fn drop(&mut self) {
            drop(self.0.take());
            self.1.0.lock().unwrap().push("drop returned");
        }
    }
    let log = Log::default();
    let note = |name| Note(Arc::clone(&log), name);
    let holder = || Holder(Some(owning(note("held"))), note("holder"));
    drop(holder());
    drop(owning(holder()));
    let outside = ["held", "drop returned", "holder"];
    let inside = ["drop returned", "holder", "held"];
    assert_eq!(*log.lock().unwrap(), [outside, inside].concat());
}

#[test]
fn start_releases_a_factory_before_the_next_runs_and_canonicalize_keeps_it() {
    let log = Log::default();
    let chain = || {
        let (outer, ran) = (Note(Arc::clone(&log), "outer released"), Arc::clone(&log));
        setup(move |_| {
            let _ = &outer;
            let ran = Arc::clone(&ran);
            setup(move |_| {
                ran.lock().unwrap().push("inner runs");
                behaviors::stopped()
            })
        })
    };
    let _ = start(chain(), &mut ctx());
    let _ = canonicalize(chain(), behaviors::same(), &mut ctx());
    let started = ["outer released", "inner runs"];
    let canonicalized = ["inner runs", "outer released"]; // it is the `current` of `inner`
    assert_eq!(*log.lock().unwrap(), [started, canonicalized].concat());
}
