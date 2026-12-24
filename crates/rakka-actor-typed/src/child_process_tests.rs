// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala (Apache-2.0).
//! Runs what can end the process (overflow, abort) in a child of this test binary, within a time limit.

use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// Only a child whose scenario ran to its end exits with this.
const COMPLETED: i32 = 42;
pub(crate) const LIMIT: Duration = Duration::from_secs(60);

/// Runs `scenario` in a child of this test binary, so that an abort fails one test only. libtest names the thread
/// after the test; a child that does not find it runs nothing and does not exit with `COMPLETED`.
pub(crate) fn isolated_within(limit: Duration, scenario: fn()) {
    if std::env::var_os("RAKKA_ISOLATED_TEST").is_some() {
        let small = thread::Builder::new().stack_size(64 << 10);
        small.spawn(scenario).unwrap().join().unwrap();
        std::process::exit(COMPLETED);
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .arg(thread::current().name().unwrap())
        .args(["--exact", "--include-ignored", "--nocapture"])
        .env("RAKKA_ISOLATED_TEST", "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // the pipe closes when the child ends, whatever it was doing
    let mut output = child.stdout.take().unwrap();
    let (closed, ended) = channel();
    thread::spawn(move || closed.send(std::io::copy(&mut output, &mut std::io::sink()).is_ok()));
    let in_time = ended.recv_timeout(limit).is_ok();
    if !in_time {
        child.kill().unwrap();
    }
    let status = child.wait().unwrap(); // always reaped
    assert!(in_time, "the child exceeded its limit of {limit:?}");
    assert_eq!(status.code(), Some(COMPLETED), "child: {status}");
}

/// Keeps the thread that holds it from ending for `LIMIT`.
struct Lingers;

impl Drop for Lingers {
    fn drop(&mut self) {
        thread::park_timeout(LIMIT);
    }
}

#[test]
#[should_panic(expected = "the child exceeded its limit")]
fn a_child_still_ending_its_thread_at_the_limit_fails_its_test() {
    isolated_within(Duration::from_secs(1), || {
        thread_local!(static LINGERS: Lingers = const { Lingers });
        LINGERS.with(|_| {});
    });
}
