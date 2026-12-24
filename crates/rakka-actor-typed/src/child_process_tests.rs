// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala (Apache-2.0).
//! Runs what can end the process (overflow, abort) in a child of this test binary, within a time limit.

use std::io::{BufRead, BufReader, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

/// Only a child whose scenario ran to its end exits with this.
const COMPLETED: i32 = 42;
pub(crate) const LIMIT: Duration = Duration::from_secs(60);

/// This test binary, running the test `name` only.
fn this_test(name: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([name, "--exact", "--include-ignored"]);
    command
}

/// Ends and reaps its child however the parent leaves the scope, a panic included.
struct Reaped<'a>(&'a mut Child);

impl Drop for Reaped<'_> {
    fn drop(&mut self) {
        // neither signals nor fails for a child that was already waited for
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Runs `scenario` in a child of this test binary, so that an abort fails one test only. libtest names the thread
/// after the test; a child that does not find it runs nothing and does not exit with `COMPLETED`.
pub(crate) fn isolated_within(limit: Duration, scenario: fn()) {
    if std::env::var_os("RAKKA_ISOLATED_TEST").is_some() {
        // The parent never writes: this read returns when the parent's end of the pipe closes, also when it is killed.
        thread::spawn(|| {
            let _ = std::io::stdin().read(&mut [0]);
            std::process::abort();
        });
        let small = thread::Builder::new().stack_size(64 << 10);
        small.spawn(scenario).unwrap().join().unwrap();
        std::process::exit(COMPLETED);
    }
    let mut child = this_test(thread::current().name().unwrap());
    child.arg("--nocapture").env("RAKKA_ISOLATED_TEST", "1");
    let (status, _) = run_within(&mut child, limit);
    let status = status.unwrap_or_else(|| panic!("the child exceeded its limit of {limit:?}"));
    assert_eq!(status.code(), Some(COMPLETED), "child: {status}");
}

/// The text a pipe carried, sent when it closes: when every process holding it has ended.
fn drained(pipe: Option<impl Read + Send + 'static>) -> Receiver<String> {
    let (send, text) = channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.map(|mut pipe| pipe.read_to_end(&mut bytes));
        send.send(String::from_utf8_lossy(&bytes).into_owned())
    });
    text
}

/// Runs `command` for at most `limit` and never leaves it behind. Returns its status, `None` if it was killed at the
/// limit, and what it wrote to stdout and, when piped, to stderr.
fn run_within(command: &mut Command, limit: Duration) -> (Option<ExitStatus>, [String; 2]) {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let child = Reaped(&mut child);
    let _lifeline = child.0.stdin.take(); // held until the child is reaped; `wait` would otherwise close it first
    let output = drained(child.0.stdout.take());
    let errors = drained(child.0.stderr.take());
    let output = output.recv_timeout(limit);
    let in_time = output.is_ok();
    if !in_time {
        eprintln!("RAKKA_TEST_INFRA_CHILD_TIMEOUT"); // scripts/mutate reads this line: a timeout is never a kill
        child.0.kill().unwrap();
    }
    let status = child.0.wait().unwrap();
    let errors = errors.recv_timeout(limit).unwrap_or_default();
    (
        in_time.then_some(status),
        [output.unwrap_or_default(), errors],
    )
}

/// Keeps the thread that holds it from ending for `LIMIT`.
struct Lingers;

impl Drop for Lingers {
    fn drop(&mut self) {
        thread::sleep(LIMIT); // the hang under test; unlike a park it cannot end early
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

#[test]
#[should_panic(expected = "child: ")]
fn a_child_whose_scenario_fails_fails_its_test() {
    isolated_within(LIMIT, || panic!("the scenario fails"));
}

/// Never print what was read here: an echoed marker line would turn this test's failure into a TIMEOUT.
#[test]
fn only_a_timeout_of_the_parent_shows_the_marker_line() {
    let lines = |test: &str, show: &[&str]| {
        let mut run = this_test(&format!("child_process_tests::{test}"));
        let (status, [out, err]) = run_within(run.args(show).stderr(Stdio::piped()), LIMIT);
        assert!(
            status.is_some_and(|status| status.success()) && out.contains("1 passed"),
            "the observed test did not run and pass"
        );
        let count = |text: &str| {
            text.lines()
                .filter(|line| *line == "RAKKA_TEST_INFRA_CHILD_TIMEOUT")
                .count()
        };
        (
            count(&out),
            count(&err),
            out.contains("RAKKA_TEST_INFRA") || err.contains("RAKKA_TEST_INFRA"),
        )
    };
    let timed_out = "a_child_still_ending_its_thread_at_the_limit_fails_its_test";
    // shown captured output is what a failing test prints: the parent's line, and nothing from the child's stderr
    assert!(
        lines(timed_out, &["--show-output"]) == (1, 0, true),
        "a timeout shows one exact marker line"
    );
    assert!(
        lines(timed_out, &[]) == (0, 0, false),
        "an expected timeout does not leak the marker"
    );
    let failed = "a_child_whose_scenario_fails_fails_its_test";
    assert!(
        lines(failed, &["--show-output"]) == (0, 0, false),
        "a functional failure shows no marker"
    );
}

#[test]
fn a_parent_that_panics_ends_and_reaps_its_child() {
    if std::env::var_os("RAKKA_PARKED_CHILD").is_some() {
        return thread::sleep(LIMIT); // the child: still running when its parent panics
    }
    let mut command = this_test(thread::current().name().unwrap());
    let mut child = command
        .env("RAKKA_PARKED_CHILD", "1")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let parent = catch_unwind(AssertUnwindSafe(|| {
        let _reaped = Reaped(&mut child);
        panic!("the parent fails while its child runs");
    }));
    let ended = child.try_wait().unwrap().is_some();
    let _ = child.kill().and_then(|()| child.wait().map(drop)); // leave nothing behind when this test fails
    assert!(
        parent.is_err() && ended,
        "the child outlived the parent's scope"
    );
}

/// The parent dies by SIGKILL, so none of its code runs: only the closing of its pipe can end its child.
#[test]
fn a_child_ends_when_its_parent_is_killed() {
    if std::env::var_os("RAKKA_KILLED_PARENT").is_some() {
        return isolated_within(LIMIT, || {
            eprintln!("the child is running");
            thread::sleep(LIMIT);
        });
    }
    let mut command = this_test(thread::current().name().unwrap());
    command.env("RAKKA_KILLED_PARENT", "1").arg("--nocapture");
    let mut parent = command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // the child inherits this pipe, so it stays open while either of them lives
    let errors = BufReader::new(parent.stderr.take().unwrap());
    let parent = Reaped(&mut parent);
    let (seen, events) = channel();
    thread::spawn(move || {
        for line in errors.lines().map_while(Result::ok) {
            if line == "the child is running" {
                let _ = seen.send("running");
            }
        }
        let _ = seen.send("ended");
    });
    let next = || events.recv_timeout(Duration::from_secs(10));
    assert_eq!(next(), Ok("running"), "the child did not start");
    drop(parent); // SIGKILL, then reaped
    assert_eq!(next(), Ok("ended"), "the orphaned child is still running");
}
