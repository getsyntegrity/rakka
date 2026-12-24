// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala (Apache-2.0).
//! Deep and shared behaviors. What can overflow runs in a child process, on a stack of 64 KiB.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::behavior::{ActorContext, Behavior, Form, Receive, behaviors};

type B = Behavior<()>;
type Count = Arc<AtomicUsize>;
type Log = Arc<Mutex<Vec<&'static str>>>;

const DEPTH: usize = 1_000_000;
/// Only a child whose scenario ran to its end exits with this.
const COMPLETED: i32 = 42;
const TIMED_OUT: i32 = 124;
const LIMIT: Duration = Duration::from_secs(60);

/// Runs `scenario` in a child of this test binary, so that an abort fails one test only. libtest names the thread
/// after the test; a child that does not find it runs nothing and does not exit with `COMPLETED`.
fn isolated(scenario: fn()) {
    if std::env::var_os("RAKKA_ISOLATED_TEST").is_some() {
        let (done, ended) = channel();
        let small = thread::Builder::new().stack_size(64 << 10);
        let running = small.spawn(move || {
            scenario();
            done.send(()).unwrap();
        });
        if ended.recv_timeout(LIMIT) == Err(RecvTimeoutError::Timeout) {
            std::process::exit(TIMED_OUT);
        }
        running.unwrap().join().unwrap();
        std::process::exit(COMPLETED);
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .arg(thread::current().name().unwrap())
        .args(["--exact", "--include-ignored", "--nocapture"])
        .env("RAKKA_ISOLATED_TEST", "1")
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(COMPLETED), "child: {status}");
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
struct Alive(Count, Option<usize>);

impl Alive {
    fn new(count: &Count, panics: Option<usize>) -> Self {
        count.fetch_add(1, SeqCst);
        Self(Arc::clone(count), panics)
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
        if let Some(panic) = self.1 {
            std::panic::panic_any(panic);
        }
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
        let alive = Alive::new(count, (n % panics_every == panics_every - 1).then_some(n));
        setup(move |_| {
            let _ = &alive;
            inner.clone()
        })
    })
}

#[test]
fn deep_ownership_through_setups_handlers_and_collections_is_released() {
    isolated(|| {
        let count = Count::default();
        let chain = (0..DEPTH).fold(nested(DEPTH, &count, usize::MAX), |inner, n| {
            let alive = Alive::new(&count, None);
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
            // the queue is first used after the slot, so it would be destroyed first if it had a destructor
            drop(owning(()));
        });
        owner.unwrap().join().unwrap();
        // an explicit `join` also waits for the destructors of the thread-locals
        assert_eq!(count.load(SeqCst), 0);
    });
}

#[test]
fn panics_of_user_drops_neither_abort_nor_stop_the_release() {
    isolated(|| {
        let count = Count::default();
        // shallow, so that without the queue it is the second panic that aborts, not the depth
        let chain = nested(40, &count, 10);
        let caught = catch_unwind(AssertUnwindSafe(|| drop(chain))).unwrap_err();
        assert_eq!(caught.downcast_ref(), Some(&39_usize)); // the outermost goes first
        assert_eq!(count.load(SeqCst), 0);
        // released while another panic unwinds
        let chain = nested(40, &count, 10);
        let unwound = catch_unwind(AssertUnwindSafe(move || {
            let _chain = chain;
            panic!("first");
        }));
        assert_eq!(unwound.unwrap_err().downcast_ref(), Some(&"first"));
        drop(nested(DEPTH, &count, usize::MAX)); // the thread goes on releasing
        assert_eq!(count.load(SeqCst), 0);
    });
}

/// A panic payload whose own `Drop` panics with another one, this many more times.
struct Chained(u8);

impl Drop for Chained {
    fn drop(&mut self) {
        if self.0 > 0 {
            std::panic::panic_any(Chained(self.0 - 1));
        }
    }
}

#[test]
fn a_payload_that_panics_when_dropped_does_not_leave_the_release_open() {
    isolated(|| {
        let count = Count::default();
        let panics = owning(Alive::new(&count, Some(1)));
        let last = owning(Alive::new(&count, None));
        let held = owning((panics, owning(Chained(3)), last));
        let caught = catch_unwind(AssertUnwindSafe(|| drop(held))).unwrap_err();
        assert_eq!(caught.downcast_ref(), Some(&1_usize));
        drop(owning(Alive::new(&count, None)));
        assert_eq!(count.load(SeqCst), 0);
    });
}

#[test]
fn a_payload_that_panics_when_dropped_during_an_unwind_does_not_abort() {
    isolated(|| {
        let unwound = catch_unwind(|| {
            let _held = owning(Chained(3));
            panic!("first");
        });
        assert_eq!(unwound.unwrap_err().downcast_ref(), Some(&"first"));
        let count = Count::default();
        drop(owning(Alive::new(&count, None)));
        assert_eq!(count.load(SeqCst), 0);
    });
}

/// Says that its release started, and does not end it until told to.
struct Blocks(Sender<()>, Mutex<Receiver<()>>);

impl Drop for Blocks {
    fn drop(&mut self) {
        self.0.send(()).unwrap();
        let _ = self.1.lock().unwrap().recv_timeout(LIMIT);
    }
}

#[test]
fn a_release_running_in_one_thread_does_not_hold_back_another() {
    let (started, has_started) = channel();
    let (go_on, told) = channel();
    let blocked = owning(Blocks(started, Mutex::new(told)));
    let other = thread::spawn(move || drop(blocked));
    has_started.recv_timeout(LIMIT).unwrap();
    let count = Count::default();
    drop(owning(Alive::new(&count, None)));
    assert_eq!(count.load(SeqCst), 0);
    go_on.send(()).unwrap();
    other.join().unwrap();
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
