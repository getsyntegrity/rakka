// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/ReceiveTimeout.scala and actor-tests/src/test/scala/org/apache/pekko/actor/ReceiveTimeoutSpec.scala (Apache-2.0).
//! `context.setReceiveTimeout` (AC-CELL-017). Every test runs a real system and scheduler. Not ported: the specs with a message of the
//! user marked `NotInfluenceReceiveTimeout` (Q-CELL-12); `Identify`, which carries that mark, stands in where it can.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, owned_strings, snapshot_of, wait_until};

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{
    Actor, ActorContext, AnyMessage, Handled, Identify, Props, ReceiveTimeout,
};

type Log = Arc<Mutex<Vec<String>>>;
type OnMessage = Arc<dyn Fn(&mut ActorContext, &str) + Send + Sync>;

const SHORT: Duration = Duration::from_millis(200);
/// Long enough for a timeout of [`SHORT`] to have fired, used to observe that none does.
const QUIET: Duration = Duration::from_millis(600);

fn ms(millis: u64) -> Option<Duration> {
    Some(Duration::from_millis(millis))
}

/// Records every `ReceiveTimeout` (with its duration and sender) and text message, and then runs `on_message` with it.
#[derive(Clone)]
struct Recorder {
    log: Log,
    in_pre_start: Option<Duration>,
    on_message: OnMessage,
}

impl Recorder {
    fn new(log: &Log) -> Recorder {
        Recorder {
            log: log.clone(),
            in_pre_start: None,
            on_message: Arc::new(|_, _| {}),
        }
    }

    fn starting_with(mut self, timeout: Option<Duration>) -> Recorder {
        self.in_pre_start = timeout;
        self
    }

    fn then(mut self, act: impl Fn(&mut ActorContext, &str) + Send + Sync + 'static) -> Recorder {
        self.on_message = Arc::new(act);
        self
    }

    fn props(&self) -> Props {
        let recorder = self.clone();
        Props::new(move || recorder.clone())
    }
}

impl Actor for Recorder {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        if self.in_pre_start.is_some() {
            ctx.set_receive_timeout(self.in_pre_start);
        }
        Ok(())
    }

    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let seen = if let Some(received) = msg.downcast_ref::<ReceiveTimeout>() {
            let sender = ctx.sender().path().to_string();
            let from_dead_letters = sender.ends_with("/deadLetters");
            assert!(from_dead_letters, "sender of ReceiveTimeout: {sender}");
            format!("timeout {}", received.timeout.as_millis())
        } else if let Some(text) = msg.downcast_ref::<&str>() {
            (*text).to_owned()
        } else {
            return Ok(Handled::No);
        };
        self.log.lock().unwrap().push(seen.clone());
        (self.on_message)(ctx, &seen);
        Ok(Handled::Yes)
    }
}

fn count_of(log: &Log, entry: &str) -> usize {
    snapshot_of(log).iter().filter(|e| *e == entry).count()
}

/// Turns the timeout off as soon as it arrives.
fn once(ctx: &mut ActorContext, seen: &str) {
    if seen.starts_with("timeout") {
        ctx.set_receive_timeout(None);
    }
}

#[test]
fn the_timeout_arrives_carrying_its_duration_and_no_sender() {
    let system = RunningSystem::create("t-rt-fires");
    let log = Log::default();
    let asked = Instant::now();
    let actor = Recorder::new(&log).starting_with(Some(SHORT)).then(once);
    system.actor_of(actor.props()).unwrap();

    wait_until("timeout", || !snapshot_of(&log).is_empty());
    assert!(asked.elapsed() >= SHORT);
    std::thread::sleep(QUIET);
    assert_eq!(snapshot_of(&log), owned_strings(&["timeout 200"]));
}

#[test]
fn no_timeout_arrives_unless_one_is_set() {
    let system = RunningSystem::create("t-rt-unset");
    let log = Log::default();
    let actor = system.actor_of(Recorder::new(&log).props()).unwrap();
    actor.tell("hello", None);
    wait_until("hello", || !snapshot_of(&log).is_empty());
    std::thread::sleep(QUIET);
    assert_eq!(snapshot_of(&log), owned_strings(&["hello"]));
}

#[test]
fn every_ordinary_message_restarts_the_wait() {
    let system = RunningSystem::create("t-rt-reschedule");
    let log = Log::default();
    let actor = Recorder::new(&log).starting_with(ms(500)).then(once);
    let actor = system.actor_of(actor.props()).unwrap();

    // 1 s of messages 50 ms apart, twice the timeout
    for _ in 0..20 {
        actor.tell("tick", None);
        std::thread::sleep(Duration::from_millis(50));
    }
    wait_until("timeout", || count_of(&log, "timeout 500") == 1);
    let entries = snapshot_of(&log);
    assert_eq!(entries.len(), 21, "{entries:?}");
    assert_eq!(entries[20], "timeout 500");
}

#[test]
fn identify_does_not_restart_the_wait() {
    let system = RunningSystem::create("t-rt-identify");
    let log = Log::default();
    let actor = Recorder::new(&log).starting_with(ms(500)).then(once);
    let actor = system.actor_of(actor.props()).unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    while snapshot_of(&log).is_empty() {
        assert!(Instant::now() < deadline, "Identify kept the timeout away");
        let identify = Identify {
            message_id: Arc::new(1_i32),
        };
        actor.tell(identify, None);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(snapshot_of(&log), owned_strings(&["timeout 500"]));
}

#[test]
fn a_message_handler_can_turn_the_timeout_on() {
    let system = RunningSystem::create("t-rt-on");
    let log = Log::default();
    let read: Arc<Mutex<Vec<Option<Duration>>>> = Arc::default();
    let seen_inside = read.clone();
    let actor = Recorder::new(&log).then(move |ctx, seen| {
        seen_inside.lock().unwrap().push(ctx.receive_timeout());
        ctx.set_receive_timeout((seen == "on").then_some(SHORT));
        seen_inside.lock().unwrap().push(ctx.receive_timeout());
    });
    let actor = system.actor_of(actor.props()).unwrap();
    actor.tell("on", None);
    wait_until("timeout", || snapshot_of(&log).len() >= 2);
    assert_eq!(snapshot_of(&log), owned_strings(&["on", "timeout 200"]));
    // unset, set by "on", still set when the timeout arrives, then off
    assert_eq!(snapshot_of(&read), [None, Some(SHORT), Some(SHORT), None]);
}

#[test]
fn a_message_handler_can_turn_the_timeout_off() {
    let system = RunningSystem::create("t-rt-off");
    let log = Log::default();
    let read: Arc<Mutex<Vec<Option<Duration>>>> = Arc::default();
    let seen_inside = read.clone();
    let actor = Recorder::new(&log)
        .starting_with(ms(1000))
        .then(move |ctx, _| {
            seen_inside.lock().unwrap().push(ctx.receive_timeout());
            ctx.set_receive_timeout(None);
            seen_inside.lock().unwrap().push(ctx.receive_timeout());
        });
    let actor = system.actor_of(actor.props()).unwrap();
    actor.tell("off", None);
    wait_until("off", || !snapshot_of(&log).is_empty());
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(snapshot_of(&log), owned_strings(&["off"]));
    assert_eq!(snapshot_of(&read), [ms(1000), None]);
}

#[test]
fn it_repeats_while_the_actor_stays_idle_until_turned_off() {
    let system = RunningSystem::create("t-rt-repeats");
    let log = Log::default();
    let seen_log = log.clone();
    let actor = Recorder::new(&log)
        .starting_with(Some(SHORT))
        .then(move |ctx, _| {
            if count_of(&seen_log, "timeout 200") == 3 {
                ctx.set_receive_timeout(None);
            }
        });
    system.actor_of(actor.props()).unwrap();

    wait_until("three timeouts", || snapshot_of(&log).len() >= 3);
    std::thread::sleep(QUIET);
    assert_eq!(snapshot_of(&log).len(), 3);
}

#[test]
fn the_last_duration_set_in_a_turn_wins() {
    let system = RunningSystem::create("t-rt-last");
    let log = Log::default();
    let actor = Recorder::new(&log).then(|ctx, seen| match seen {
        "change" => {
            ctx.set_receive_timeout(Some(Duration::from_secs(60)));
            ctx.set_receive_timeout(Some(SHORT));
        }
        _ => ctx.set_receive_timeout(None),
    });
    let actor = system.actor_of(actor.props()).unwrap();
    actor.tell("change", None);
    wait_until("timeout", || snapshot_of(&log).len() >= 2);
    assert_eq!(snapshot_of(&log), owned_strings(&["change", "timeout 200"]));
}
