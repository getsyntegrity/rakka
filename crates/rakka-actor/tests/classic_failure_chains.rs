// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! A user error can hold a `Failure`, so a chain of any length can go through user code: dropping, showing and walking it must not
//! cost a stack frame per link. Each scenario runs on a small stack in a child: this test binary again.

use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use rakka_actor::actor::failure::Failure;

const CHILD: &str = "RAKKA_FAILURE_USER_CHAIN";
const LINKS: usize = 100_000;

fn in_a_child_on_a_small_stack(test: &str, scenario: fn()) {
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        return assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }
    std::thread::Builder::new()
        .stack_size(128 << 10)
        .spawn(scenario)
        .unwrap()
        .join()
        .unwrap();
}

/// A user error that keeps the failure that caused it; its `Drop` counts, and panics when it is the `bomb`.
struct Link {
    cause: Option<Failure>,
    dropped: Arc<AtomicUsize>,
    bomb: bool,
}

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("link")
    }
}
impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("link")
    }
}
impl Error for Link {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause
            .as_ref()
            .map(Failure::as_error)
            .map(|cause| cause as _)
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
        assert!(!self.bomb, "a user Drop that panics");
    }
}

/// `links` failures, each holding the next in a user error; the one at `bomb_at` (from the outside) panics when dropped.
fn chain(links: usize, dropped: &Arc<AtomicUsize>, bomb_at: Option<usize>) -> Failure {
    let mut chain = None;
    for position in (0..links).rev() {
        let link = Link {
            cause: chain,
            dropped: dropped.clone(),
            bomb: bomb_at == Some(position),
        };
        chain = Some(Failure::from(link));
    }
    chain.unwrap()
}

#[test]
fn a_very_long_chain_through_user_errors_is_dropped() {
    in_a_child_on_a_small_stack("a_very_long_chain_through_user_errors_is_dropped", || {
        let dropped = Arc::new(AtomicUsize::new(0));
        drop(chain(LINKS, &dropped, None));
        assert_eq!(dropped.load(Ordering::SeqCst), LINKS);
    });
}

#[test]
fn a_very_long_chain_through_user_errors_is_shown_and_walked() {
    in_a_child_on_a_small_stack(
        "a_very_long_chain_through_user_errors_is_shown_and_walked",
        || {
            let failure = chain(LINKS, &Arc::default(), None);
            assert_eq!(
                (failure.to_string(), format!("{failure:?}")),
                ("link".into(), "link".into())
            );
            let (mut walked, mut link) = (1, failure.as_error() as &dyn Error);
            while let Some(cause) = link.source() {
                (walked, link) = (walked + 1, cause);
            }
            assert_eq!(walked, LINKS);
        },
    );
}

#[test]
fn a_user_drop_that_panics_in_the_middle_of_a_chain_leaves_every_other_link_released() {
    in_a_child_on_a_small_stack(
        "a_user_drop_that_panics_in_the_middle_of_a_chain_leaves_every_other_link_released",
        || {
            let dropped = Arc::new(AtomicUsize::new(0));
            drop(chain(LINKS, &dropped, Some(LINKS / 2)));
            assert_eq!(dropped.load(Ordering::SeqCst), LINKS);
            // the thread is not left half way through a drop: the next failure of it is released too
            drop(chain(LINKS, &dropped, None));
            assert_eq!(dropped.load(Ordering::SeqCst), 2 * LINKS);
        },
    );
}

#[test]
fn two_threads_dropping_the_last_two_clones_of_a_chain_release_it_once() {
    in_a_child_on_a_small_stack(
        "two_threads_dropping_the_last_two_clones_of_a_chain_release_it_once",
        || {
            let dropped = Arc::new(AtomicUsize::new(0));
            for round in 1..=50 {
                let (one, other) = (chain(20_000, &dropped, None), Arc::new(Barrier::new(2)));
                let (two, start) = (one.clone(), other.clone());
                let racer = std::thread::Builder::new()
                    .stack_size(128 << 10)
                    .spawn(move || {
                        start.wait();
                        drop(two);
                    });
                other.wait();
                drop(one);
                racer.unwrap().join().unwrap();
                assert_eq!(dropped.load(Ordering::SeqCst), round * 20_000);
            }
        },
    );
}
