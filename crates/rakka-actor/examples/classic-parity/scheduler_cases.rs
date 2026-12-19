// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala and actor/src/main/scala/org/apache/pekko/actor/Scheduler.scala (Apache-2.0).
//! Cases of the scheduler oracle (`SchedulerOracle.java`). Each script drives the Rust scheduler exactly as the oracle
//! drives Pekko's; see there for why no observation depends on a race.

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::scheduler::Cancellable;
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::actor::{ActorError, ActorRef};
use rakka_actor::config::Config;
use rakka_actor::event::{Channel, DeadLetter};

/// Oracle cases Rust does not produce, with the reason.
#[allow(dead_code)] // read by tests/recorded_pekko.rs
pub const PENDING: &[(&str, &str)] = &[
    (
        "SCH-SO-04 a negative delay behaves like zero",
        "Q-SCH-5 (proposed): std::time::Duration cannot express a negative delay",
    ),
    (
        "SCH-FD-05 a negative delay is rejected like zero",
        "Q-SCH-5 (proposed): std::time::Duration cannot express a negative delay",
    ),
    (
        "SCH-MC-01 manual clock: the sends of each tick of a fixed rate and a fixed delay around a timer that oversleeps",
        "needs the injected clock and waiter, internal to the crate: compared by actor::scheduler_tests with this line of cases/oracle-only/scheduler.golden, printed by Pekko 2.0.0",
    ),
    (
        "SCH-ST-01 a close past a shutdown-timeout of 250 ms is reported before whenTerminated and runs nothing pending",
        SHUTDOWN_TIMEOUT,
    ),
    (
        "SCH-ST-02 a close past a shutdown-timeout of 1 ms is reported before whenTerminated and runs nothing pending",
        SHUTDOWN_TIMEOUT,
    ),
    (
        "SCH-ST-03 a close past a shutdown-timeout of 0 s is reported before whenTerminated and runs nothing pending",
        SHUTDOWN_TIMEOUT,
    ),
    (
        "SCH-RC-01 close runs the run-on-close tasks: neither a non-fatal failure nor a SchedulerException stops it, and an ordinary task is not run",
        RUN_ON_CLOSE,
    ),
    (
        "SCH-RC-02 an InterruptedException of a run-on-close task ends close: of three tasks that all throw it, only the first to run does",
        RUN_ON_CLOSE,
    ),
    (
        "SCH-RC-03 close on a scheduler over a live system publishes one Logging.Error per non-fatal failure with its original cause, none for a SchedulerException",
        RUN_ON_CLOSE,
    ),
    (
        "SCH-TR-01 a failed timer thread is replaced by one that goes on with the same wheel",
        RECOVERY_S_C2_2,
    ),
    (
        "SCH-TR-02 a timer thread that fails once close has begun hands over what is pending and is not replaced",
        RECOVERY_CLOSING,
    ),
    (
        "SCH-TR-03 a replacement thread that cannot start shuts the scheduler down and nothing pending runs",
        RECOVERY_S_C2_3,
    ),
    (
        "SCH-TR-04 a close that begins while the replacement thread is refused times out",
        RECOVERY_S_C2_3,
    ),
    (
        "SCH-TR-05 a failure that leaves the publication before any close is asked times out the first close only",
        RECOVERY_ESCAPED,
    ),
    (
        "SCH-TR-06 a non-fatal failure that leaves the publication once close has begun leaves close waiting until it times out",
        RECOVERY_ESCAPED,
    ),
    (
        "SCH-TR-07 a fatal failure that leaves the publication once close has begun leaves close waiting until it times out",
        RECOVERY_ESCAPED,
    ),
    (
        "SCH-TR-10 close hands over what is left in the wheel and then what is queued, each in its order",
        RECOVERY_ESCAPED,
    ),
    (
        "SCH-TR-08 a subscriber whose queue fails to take the timer failure does not change the hand-over",
        RECOVERY_CELL,
    ),
    (
        "SCH-TR-09 a subscriber whose queue is interrupted taking the timer failure does not change the hand-over",
        RECOVERY_CELL,
    ),
];

const RUN_ON_CLOSE: &str = "needs run-on-close tasks, internal to the crate: actor::scheduler_tests compares the scheduler part of this line of cases/oracle-only/scheduler.golden, printed by Pekko 2.0.0 (AC-SCH-009 S-C1); of SCH-RC-02 also the failure of whenTerminated, without the ExecutionException that the oracle's CompletableFuture.get adds around Scala's (AC-SYS-005 S-C1t)";

const RECOVERY_S_C2_2: &str = "fails the timer thread on a manual clock with internal tasks, out of reach of the public API: recorded from Pekko 2.0.0, to be compared by actor::scheduler_tests in S-C2-2 (AC-SCH-009; replay exception OD-2)";

const RECOVERY_CLOSING: &str = "fails the timer thread on a manual clock with internal tasks, out of reach of the public API: compared by actor::scheduler_tests with the contract part of this line of cases/oracle-only/scheduler.golden, printed by Pekko 2.0.0 (AC-SCH-009 S-C2-A2; replay exception OD-2)";

const RECOVERY_S_C2_3: &str = "fails the timer thread on a manual clock with internal tasks, out of reach of the public API: recorded from Pekko 2.0.0, to be compared by actor::scheduler_tests in S-C2-3 (AC-SCH-009; replay exception OD-2)";

const RECOVERY_ESCAPED: &str = "internal to the crate (timer thread failed on a manual clock): compared by actor::scheduler_tests with the contract part of this line of cases/oracle-only/scheduler.golden, printed by Pekko 2.0.0 (AC-SCH-009 S-C2-A2-O-1; replay exception OD-2 extended, OWNER-SC2-A2-O-20261215)";

const RECOVERY_CELL: &str = "fails the timer thread on a manual clock with internal tasks, internal to the crate: compared by actor::scheduler_tests with the contract part of this line of cases/oracle-only/scheduler.golden, printed by Pekko 2.0.0 (AC-SCH-009 S-C2-A2-O-2; replay exception OD-2 extended, OWNER-SC2-A2-O-20261215)";

const SHUTDOWN_TIMEOUT: &str = "holds the timer with an internal task and reads the report outside the actors, internal to the crate: compared by actor::scheduler_tests with this line of cases/oracle-only/scheduler.golden, printed by Pekko 2.0.0 (AC-SCH-014)";

const WAIT: Duration = Duration::from_secs(10);
/// `Int.MaxValue` ticks of 10 ms.
const LARGEST: Duration = Duration::from_millis(i32::MAX as u64 * 10);

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn text(message: &AnyMessage) -> &str {
    message.downcast_ref::<&str>().copied().unwrap_or("?")
}

struct Recorder(Mutex<Sender<String>>);

impl Actor for Recorder {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let line = match msg.downcast_ref::<DeadLetter>() {
            Some(dead) => format!(
                "dead {} sender={} recipient={}",
                text(&dead.message),
                dead.sender.path().name(),
                dead.recipient.path().name()
            ),
            None => format!("{} from {}", text(msg), ctx.sender().path().name()),
        };
        self.0.lock().unwrap().send(line).ok();
        Ok(Handled::Yes)
    }
}

fn recorder(sys: &ActorSystem, name: &str) -> (ActorRef, Receiver<String>) {
    let (tx, rx) = channel();
    let props = Props::new(move || Recorder(Mutex::new(tx.clone())));
    (sys.actor_of_named(props, name).unwrap(), rx)
}

struct Env {
    sys: ActorSystem,
    target: ActorRef,
    asker: ActorRef,
    seen: Receiver<String>,
}

impl Env {
    fn new(name: &str) -> Env {
        let sys = ActorSystem::create(name).unwrap();
        let (target, seen) = recorder(&sys, "target");
        let (asker, _) = recorder(&sys, "asker");
        Env {
            sys,
            target,
            asker,
            seen,
        }
    }

    fn once(
        &self,
        delay: Duration,
        to: &ActorRef,
        message: &'static str,
        sender: Option<&ActorRef>,
    ) -> Result<Cancellable, ActorError> {
        self.sys
            .scheduler()
            .schedule_once(delay, to, message, sender)
    }

    fn repeat(
        &self,
        initial_delay: Duration,
        delay: Duration,
        to: &ActorRef,
        message: &'static str,
        sender: Option<&ActorRef>,
    ) -> Result<Cancellable, ActorError> {
        let scheduler = self.sys.scheduler();
        if AT_RATE.get() {
            return scheduler.schedule_at_fixed_rate(initial_delay, delay, to, message, sender);
        }
        scheduler.schedule_with_fixed_delay(initial_delay, delay, to, message, sender)
    }

    fn next(&self) -> String {
        self.seen
            .recv_timeout(WAIT)
            .unwrap_or_else(|_| "nothing".into())
    }

    fn close(&self) {
        self.sys.terminate().wait(WAIT);
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        self.close();
    }
}

fn state(task: &Cancellable) -> String {
    let (first, after, second) = (task.cancel(), task.is_cancelled(), task.cancel());
    format!(
        "cancel={first} isCancelled={after} cancel={second} isCancelled={}",
        task.is_cancelled()
    )
}

fn attempt(env: &Env, delay: Duration) -> String {
    outcome(env.once(delay, &env.target, "far", None))
}

fn attempt_repeat(env: &Env, initial_delay: Duration, delay: Duration) -> String {
    outcome(env.repeat(initial_delay, delay, &env.target, "far", None))
}

fn outcome(scheduled: Result<Cancellable, ActorError>) -> String {
    match scheduled {
        Ok(task) => state(&task),
        Err(error) => {
            let class = error.class().java_name().rsplit('.').next().unwrap();
            format!("ERR {class} [{}]", error.message())
        }
    }
}

fn delivered_once() -> String {
    let env = Env::new("sch");
    let start = Instant::now();
    let task = env
        .once(ms(50), &env.target, "tick", Some(&env.asker))
        .unwrap();
    let first = env.next();
    let early = start.elapsed() < ms(50);
    env.once(ms(50), &env.target, "marker", None).unwrap();
    let after = state(&task);
    format!("{first} | early={early} | {after} | next={}", env.next())
}

fn cancelled_before() -> String {
    let env = Env::new("sch");
    let task = env.once(ms(1000), &env.target, "cancelled", None).unwrap();
    let before = format!("isCancelled={} {}", task.is_cancelled(), state(&task));
    env.once(ms(1500), &env.target, "marker", None).unwrap();
    format!("{before} | next={}", env.next())
}

fn zero_delay() -> String {
    let env = Env::new("sch");
    let task = env.once(Duration::ZERO, &env.target, "now", None).unwrap();
    format!("{} | {}", env.next(), state(&task))
}

fn largest_delay() -> String {
    let env = Env::new("sch");
    let largest = attempt(&env, LARGEST);
    let beyond = attempt(&env, LARGEST + Duration::from_nanos(1));
    format!("largest => {largest} | largest+1ns => {beyond}")
}

fn stopped_target() -> String {
    let env = Env::new("sch");
    let (listener, letters) = recorder(&env.sys, "listener");
    env.sys
        .event_stream()
        .subscribe(&listener, Channel::DeadLetter);
    env.once(ms(1000), &env.target, "late", Some(&env.asker))
        .unwrap();
    env.sys.stop(&env.target);
    if !await_terminated(&env.target) {
        return "target did not stop".into();
    }
    letters.recv_timeout(WAIT).unwrap_or_else(|_| "null".into())
}

fn termination() -> String {
    let other = Env::new("other");
    let closing = Env::new("closing");
    let pending = closing
        .once(ms(1000), &other.target, "pending", None)
        .unwrap();
    closing.close();
    other.once(ms(1500), &other.target, "marker", None).unwrap();
    let next = other.next();
    format!(
        "next={next} | pending: {} | zero => {} | 1s => {} | too far => {}",
        state(&pending),
        attempt(&closing, Duration::ZERO),
        attempt(&closing, ms(1000)),
        attempt(&closing, LARGEST + Duration::from_nanos(1))
    )
}

fn await_terminated(actor: &ActorRef) -> bool {
    let deadline = Instant::now() + ms(5000);
    while !actor.is_terminated() {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(ms(2));
    }
    true
}

fn repeats_until_cancelled() -> String {
    let env = Env::new("sch");
    let start = Instant::now();
    let task = env
        .repeat(ms(50), ms(600), &env.target, "tick", Some(&env.asker))
        .unwrap();
    let seen = format!("{} | {} | {}", env.next(), env.next(), env.next());
    let early = start.elapsed() < ms(1250);
    let after = state(&task);
    env.once(ms(900), &env.target, "marker", None).unwrap();
    format!("{seen} | early={early} | {after} | next={}", env.next())
}

fn repetition_cancelled_before() -> String {
    let env = Env::new("sch");
    let task = env
        .repeat(ms(1000), ms(100), &env.target, "cancelled", None)
        .unwrap();
    let before = format!("isCancelled={} {}", task.is_cancelled(), state(&task));
    env.once(ms(1500), &env.target, "marker", None).unwrap();
    format!("{before} | next={}", env.next())
}

fn repetition_from_zero() -> String {
    let env = Env::new("sch");
    let task = env
        .repeat(Duration::ZERO, ms(1000), &env.target, "now", None)
        .unwrap();
    let (first, after) = (env.next(), state(&task));
    env.once(ms(1500), &env.target, "marker", None).unwrap();
    format!("{first} | {after} | next={}", env.next())
}

fn repetition_validation() -> String {
    let env = Env::new("sch");
    let beyond = LARGEST + Duration::from_nanos(1);
    let report = format!(
        "zero => {} | zero, initial too far => {} | delay too far => {} | initial too far => {} | largest => {}",
        attempt_repeat(&env, Duration::ZERO, Duration::ZERO),
        attempt_repeat(&env, beyond, Duration::ZERO),
        attempt_repeat(&env, Duration::ZERO, beyond),
        attempt_repeat(&env, beyond, ms(1000)),
        attempt_repeat(&env, LARGEST, LARGEST)
    );
    env.once(Duration::ZERO, &env.target, "marker", None)
        .unwrap();
    format!("{report} | next={}", env.next())
}

/// A listener of dead letters.
fn dead_letter_listener(env: &Env) -> (ActorRef, Receiver<String>) {
    let (listener, letters) = recorder(&env.sys, "listener");
    env.sys
        .event_stream()
        .subscribe(&listener, Channel::DeadLetter);
    (listener, letters)
}

/// The first dead letter, what the listener gets next and the state of the repetition.
fn ended(
    env: &Env,
    listener: &ActorRef,
    letters: &Receiver<String>,
    task: &Cancellable,
    margin: Duration,
) -> String {
    let next = || letters.recv_timeout(WAIT).unwrap_or_else(|_| "null".into());
    let letter = next();
    env.once(margin, listener, "marker", None).unwrap();
    let after = next();
    format!(
        "{letter} | next={after} | isCancelled={} {}",
        task.is_cancelled(),
        state(task)
    )
}

fn repetition_to_a_target_that_stops() -> String {
    let env = Env::new("sch");
    let (listener, letters) = dead_letter_listener(&env);
    let task = env
        .repeat(
            Duration::ZERO,
            ms(600),
            &env.target,
            "late",
            Some(&env.asker),
        )
        .unwrap();
    let first = env.next();
    env.sys.stop(&env.target);
    if !await_terminated(&env.target) {
        return "target did not stop".into();
    }
    format!(
        "{first} | {}",
        ended(&env, &listener, &letters, &task, ms(1500))
    )
}

fn repetition_to_dead_letters() -> String {
    let env = Env::new("sch");
    let (listener, letters) = dead_letter_listener(&env);
    let dead = env.sys.dead_letters();
    let terminated = dead.is_terminated();
    let task = env
        .repeat(ms(100), ms(100), &dead, "gone", Some(&env.asker))
        .unwrap();
    format!(
        "isTerminated={terminated} | {}",
        ended(&env, &listener, &letters, &task, ms(600))
    )
}

fn repetition_at_termination() -> String {
    let other = Env::new("other");
    let closing = Env::new("closing");
    let pending = closing
        .repeat(ms(1000), ms(1000), &other.target, "pending", None)
        .unwrap();
    closing.close();
    other.once(ms(1500), &other.target, "marker", None).unwrap();
    let next = other.next();
    format!(
        "next={next} | pending: isCancelled={} {} | initial zero => {} | initial 1s => {} | initial too far => {} | delay zero => {}",
        pending.is_cancelled(),
        state(&pending),
        attempt_repeat(&closing, Duration::ZERO, ms(1000)),
        attempt_repeat(&closing, ms(1000), ms(1000)),
        attempt_repeat(&closing, LARGEST + Duration::from_nanos(1), ms(1000)),
        attempt_repeat(&closing, ms(1000), Duration::ZERO)
    )
}

fn already_cancelled() -> String {
    let task = Cancellable::ALREADY_CANCELLED;
    format!("isCancelled={} {}", task.is_cancelled(), state(&task))
}

thread_local! {
    /// Whether `Env::repeat` schedules at a fixed rate, for the `SCH-FR` cases.
    static AT_RATE: Cell<bool> = const { Cell::new(false) };
}

fn at_rate(script: fn() -> String) -> String {
    AT_RATE.set(true);
    let line = script();
    AT_RATE.set(false);
    line
}

fn rate_cancelled_after_the_initial_delay() -> String {
    let env = Env::new("sch");
    let task = env
        .repeat(ms(90), ms(1000), &env.target, "tick", None)
        .unwrap();
    let (first, after) = (env.next(), state(&task));
    env.once(ms(1500), &env.target, "marker", None).unwrap();
    format!("{first} | {after} | next={}", env.next())
}

/// `wheelFrom`: the scheduler of a system built with the given `pekko.scheduler` overrides: its `maxFrequency` and the outcome
/// of a delay of 2147484 seconds, or the error that stops the system from starting.
fn wheel_from(overrides: &str) -> String {
    let config = Config::parse_string(overrides).expect("overrides parse");
    let sys = match ActorSystem::create_from_config("wheel", config) {
        Ok(sys) => sys,
        Err(error) => return format!("ERR {} [{}]", error.simple_class_name(), error.message()),
    };
    let far = Duration::from_secs(2_147_484);
    let far = match sys
        .scheduler()
        .schedule_once(far, &sys.dead_letters(), "far", None)
    {
        Ok(task) if task.cancel() => "ok".to_string(),
        Ok(_) => "not cancelled".to_string(),
        Err(error) => {
            let class = error.class().java_name().rsplit('.').next().unwrap();
            format!("ERR {class} [{}]", error.message())
        }
    };
    let line = format!(
        "maxFrequency={:?} far={far}",
        sys.scheduler().max_frequency()
    );
    sys.terminate().wait(WAIT);
    line
}

fn wheel_table(rows: &[(&str, &str)]) -> String {
    let row = |(label, overrides): &(&str, &str)| format!("{label} => {}", wheel_from(overrides));
    rows.iter().map(row).collect::<Vec<_>>().join(" | ")
}

fn wheel_ticks_per_wheel() -> String {
    wheel_table(&[
        ("default", ""),
        ("3", "pekko.scheduler.ticks-per-wheel = 3"),
        ("1024", "pekko.scheduler.ticks-per-wheel = 1024"),
        ("6", "pekko.scheduler.ticks-per-wheel = 6"),
        ("-3", "pekko.scheduler.ticks-per-wheel = -3"),
    ])
}

fn wheel_tick_duration() -> String {
    let adjusted = "pekko.scheduler.tick-duration = 1ns\n\
                    pekko.scheduler.error-on-tick-duration-verification-failed = off";
    wheel_table(&[
        ("1ms", "pekko.scheduler.tick-duration = 1ms"),
        ("20ms", "pekko.scheduler.tick-duration = 20ms"),
        ("1500us", "pekko.scheduler.tick-duration = 1500us"),
        ("1ns on", "pekko.scheduler.tick-duration = 1ns"),
        ("1ns off", adjusted),
        ("999us on", "pekko.scheduler.tick-duration = 999us"),
    ])
}

/// What the settings do to a system whose scheduler Pekko builds and cannot run with: Rakka refuses to start (Q-SCH-6, Q-SCH-7).
fn broken_wheel(overrides: &str) -> String {
    let config = Config::parse_string(overrides).expect("overrides parse");
    match ActorSystem::create_from_config("broken", config) {
        Ok(sys) => {
            sys.terminate().wait(WAIT);
            "system=started".to_string()
        }
        Err(error) => format!(
            "system=ERR {} [{}]",
            error.simple_class_name(),
            error.message()
        ),
    }
}

type Case = (&'static str, fn() -> String);

const CASES: &[Case] = &[
    (
        "SCH-SO-01 the message arrives once, not before the delay, with the given sender; it cannot be cancelled afterwards",
        delivered_once,
    ),
    (
        "SCH-SO-02 a message cancelled before the delay is never sent; only the first cancel succeeds",
        cancelled_before,
    ),
    (
        "SCH-SO-03 a delay of zero sends at once and gives a task that is not cancellable",
        zero_delay,
    ),
    (
        "SCH-SO-05 the largest delay is Int.MaxValue ticks; the delay is rounded up to the tick before the check",
        largest_delay,
    ),
    (
        "SCH-SO-06 a target that stopped before the delay elapsed gets nothing: the message is a dead letter",
        stopped_target,
    ),
    (
        "SCH-TE-01 termination discards what is pending without sending it, and the scheduler then rejects every delay",
        termination,
    ),
    (
        "SCH-FD-01 the message repeats with the given sender, never before the initial delay and the delays; cancel stops it",
        repeats_until_cancelled,
    ),
    (
        "SCH-FD-02 a repetition cancelled during the initial delay sends nothing",
        repetition_cancelled_before,
    ),
    (
        "SCH-FD-03 an initial delay of zero sends at once, and the repetition can still be cancelled",
        repetition_from_zero,
    ),
    (
        "SCH-FD-04 the delay must be positive and within the reach of the wheel, and is checked before the initial delay",
        repetition_validation,
    ),
    (
        "SCH-FD-06 a target that stops between two sends gets one more, a dead letter, and the repetition ends uncancelled",
        repetition_to_a_target_that_stops,
    ),
    (
        "SCH-FD-07 deadLetters counts as terminated: it gets the message once and the repetition ends",
        repetition_to_dead_letters,
    ),
    (
        "SCH-FD-08 termination discards a pending repetition, and the scheduler then rejects new ones",
        repetition_at_termination,
    ),
    (
        "SCH-FR-02 at a fixed rate: a repetition cancelled during the initial delay sends nothing",
        || at_rate(repetition_cancelled_before),
    ),
    (
        "SCH-FR-03 at a fixed rate: an initial delay of zero sends at once, and the repetition can still be cancelled",
        || at_rate(repetition_from_zero),
    ),
    (
        "SCH-FR-04 at a fixed rate: the interval is checked as the delay of a fixed-delay repetition",
        || at_rate(repetition_validation),
    ),
    (
        "SCH-FR-05 at a fixed rate: a repetition cancelled after the initial delay has sent once and sends no more",
        || at_rate(rate_cancelled_after_the_initial_delay),
    ),
    (
        "SCH-FR-06 at a fixed rate: a target that stops between two sends gets one more and the repetition ends uncancelled",
        || at_rate(repetition_to_a_target_that_stops),
    ),
    (
        "SCH-CF-01 ticks-per-wheel must be a power of two",
        wheel_ticks_per_wheel,
    ),
    (
        "SCH-CF-02 tick-duration is read in whole milliseconds, with a minimum of 1 ms that is an error or is adjusted",
        wheel_tick_duration,
    ),
    ("SCH-CF-03 ticks-per-wheel of 0", || {
        broken_wheel("pekko.scheduler.ticks-per-wheel = 0")
    }),
    ("SCH-CF-04 ticks-per-wheel of Int.MinValue", || {
        broken_wheel("pekko.scheduler.ticks-per-wheel = -2147483648")
    }),
    ("SCH-CF-05 a negative shutdown-timeout", || {
        broken_wheel("pekko.scheduler.shutdown-timeout = -1s")
    }),
    (
        "SCH-CA-01 Cancellable.alreadyCancelled is cancelled, and cancelling it never succeeds",
        already_cancelled,
    ),
];

/// The lines of the cases `wanted` selects (each case takes up to a few seconds).
pub fn rust_lines_where(wanted: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    CASES
        .iter()
        .filter(|(id, _)| wanted(id))
        .map(|(id, case)| (id.to_string(), format!("{id} -> {}", case())))
        .collect()
}

pub fn rust_ids() -> Vec<(String, String)> {
    CASES
        .iter()
        .map(|(id, _)| (id.to_string(), String::new()))
        .collect()
}
