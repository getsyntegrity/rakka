// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! Cases of the AC-EVT-010 oracle (`UnhandledForwarderOracle.java`): the `Debug` of `pekko.actor.debug.unhandled` and the
//! actor that publishes it.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{
    Actor, ActorContext, ActorIdentity, AnyMessage, Handled, Identify, Props,
};
use rakka_actor::actor::system::{ActorSystem, Settings};
use rakka_actor::event::{Channel, DebugEvent, UnhandledMessage};

struct Probe(Sender<AnyMessage>);
impl Actor for Probe {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        // the receiver is gone once the case has its answer
        let _ = self.0.send(msg.clone());
        Ok(Handled::Yes)
    }
}

struct Silent;
impl Actor for Silent {}

struct Parent;
impl Actor for Parent {
    fn receive(&mut self, ctx: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        let kid = ctx.actor_of_named(Props::new(|| Silent), "kid").unwrap();
        ctx.sender().tell(kid, None);
        Ok(Handled::Yes)
    }
}

struct Run {
    system: ActorSystem,
    probe: ActorRef,
    told: Receiver<AnyMessage>,
}

impl Run {
    fn next(&self) -> AnyMessage {
        self.told
            .recv_timeout(Duration::from_secs(10))
            .expect("an event")
    }

    fn silent(&self) -> ActorRef {
        self.system
            .actor_of_named(Props::new(|| Silent), "silent")
            .unwrap()
    }

    /// The next `Debug` of an unhandled message.
    fn debug(&self) -> String {
        loop {
            let event = self.next();
            if let Some(d) = event.downcast_ref::<DebugEvent>()
                && d.message.starts_with("unhandled message from")
            {
                let message = without_uid(&d.message);
                return format!("{} {} {message}", d.log_source, d.log_class);
            }
        }
    }

    fn forwarder(&self) -> String {
        let path = "/system/UnhandledMessageForwarder";
        let identify = Identify {
            message_id: Arc::new(1),
        };
        let selection = self.system.actor_selection(path).unwrap();
        selection.tell(identify, Some(&self.probe));
        loop {
            if let Some(identity) = self.next().downcast_ref::<ActorIdentity>() {
                let found = identity.actor_ref.as_ref();
                return found.map_or_else(|| "none".to_owned(), |r| r.path().to_string());
            }
        }
    }
}

/// `#<uid>` as `#uid`: uids are random.
fn without_uid(text: &str) -> String {
    let Some((before, after)) = text.split_once('#') else {
        return text.to_owned();
    };
    let rest = after.trim_start_matches(|c: char| c == '-' || c.is_ascii_digit());
    format!("{before}#uid{rest}")
}

fn published(run: &Run) -> String {
    let none = run.system.dead_letters();
    run.system
        .event_stream()
        .publish_unhandled(UnhandledMessage {
            message: Arc::new(42),
            sender: none.clone(),
            recipient: none,
        });
    run.debug()
}

fn top_level(run: &Run) -> String {
    run.silent().tell("x", None);
    run.debug()
}

fn child(run: &Run) -> String {
    let silent = run.silent();
    let parent = run
        .system
        .actor_of_named(Props::new(|| Parent), "parent")
        .unwrap();
    parent.tell("child", Some(&run.probe));
    let kid = loop {
        if let Some(kid) = run.next().downcast_ref::<ActorRef>() {
            break kid.clone();
        }
    };
    kid.tell(true, Some(&silent));
    run.debug()
}

fn tell_user_guardian(run: &Run) {
    let user = run.system.actor_selection("/user").unwrap();
    user.tell("ignored", None);
}

fn user_guardian(run: &Run) -> String {
    tell_user_guardian(run);
    run.debug()
}

fn off(run: &Run) -> String {
    let events = run.system.event_stream();
    events.subscribe(&run.probe, Channel::UnhandledMessage);
    tell_user_guardian(run);
    while !run.next().is::<UnhandledMessage>() {}
    std::thread::sleep(Duration::from_millis(300));
    let debug = run.told.try_iter().any(|event| {
        let debug = event.downcast_ref::<DebugEvent>();
        debug.is_some_and(|d| d.message.starts_with("unhandled"))
    });
    format!("debug={debug}")
}

fn root_guardian(run: &Run) -> String {
    let root = run.system.actor_selection("/").unwrap();
    root.tell("ignored", None);
    run.debug()
}

type Case = fn(&Run) -> String;

const CASES: &[(&str, bool, Case)] = &[
    ("UF-PUBLISHED", true, published),
    ("UF-TOP-LEVEL", true, top_level),
    ("UF-CHILD", true, child),
    ("UF-USER-GUARDIAN", true, user_guardian),
    ("UF-OFF", false, off),
    ("UF-FORWARDER-ON", true, Run::forwarder),
    ("UF-FORWARDER-OFF", false, Run::forwarder),
    ("UF-ROOT-GUARDIAN", true, root_guardian),
];

fn run_case(debug_unhandled: bool, case: Case) -> String {
    let settings = Settings {
        debug_unhandled,
        ..Settings::default()
    };
    let system = ActorSystem::create_with_settings("sys", settings).unwrap();
    let (published, told) = channel();
    let probe = system
        .actor_of_named(Props::new(move || Probe(published.clone())), "probe")
        .unwrap();
    system.event_stream().subscribe(&probe, Channel::Debug);
    let run = Run {
        system,
        probe,
        told,
    };
    let result = case(&run);
    run.system.terminate().wait(Duration::from_secs(10));
    result
}

/// The line of the case `id`, and the ids of the others: each case starts a system, so only the asked one runs.
pub fn rust_lines_where(wanted: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    CASES
        .iter()
        .filter(|(id, _, _)| wanted(id))
        .map(|(id, flag, case)| {
            let line = format!("{id} -> ok {}", run_case(*flag, *case));
            ((*id).to_owned(), line)
        })
        .collect()
}
