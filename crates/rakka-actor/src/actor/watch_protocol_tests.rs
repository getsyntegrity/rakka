// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala (Apache-2.0).
//! The system `Watch`/`Unwatch` protocol (`addWatcher`/`remWatcher`), each script compared with the line of
//! `cases/oracle-only/mailbox.golden` that the Pekko 2.0.0 JVM printed (`MBX-WA-02..05`). In the crate because the cases send
//! the internal `Watch`/`Unwatch`. Integration: real actors and dispatcher.

use crate::actor::actor_ref::ActorRef;
use crate::actor::async_creation_tests::recorded;
use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use crate::actor::system::{ActorSystem, Settings};
use crate::actor::watching::WatchError;
use crate::dispatch::Terminated;
use crate::dispatch::sysmsg::SystemMessage;
use crate::event::{Channel, DebugEvent, WarningEvent};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(5);

struct Mark;

/// The watched actor `w`: "mark" tells the listener, after whatever `w` published before.
struct Target(ActorRef);

impl Actor for Target {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        self.0.tell(Mark, None);
        Ok(Handled::Yes)
    }
}

/// Passes on the paths of the actors it is told have terminated.
struct Watching(Sender<String>);

impl Actor for Watching {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(terminated) = msg.downcast_ref::<Terminated>() {
            let name = terminated.actor.path().name().to_owned();
            Ok(if self.0.send(name).is_ok() {
                Handled::Yes
            } else {
                Handled::No
            })
        } else {
            Ok(Handled::No)
        }
    }
}

/// `...#uid]` without the uid, which no two runs share.
fn without_uids(text: &str) -> String {
    let mut parts = text.split('#');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str(part.trim_start_matches(|c: char| c == '-' || c.is_ascii_digit()));
    }
    out
}

/// What `w` published about watching, in the oracle's words; `mark` for the mark.
struct Listener(Sender<String>, String);

impl Listener {
    fn pass(&self, level: &str, source: &str, class: &str, message: &str) {
        if source == self.1 && (message.contains("watched") || message.starts_with("BUG")) {
            let class = if class == std::any::type_name::<Target>() {
                String::new()
            } else {
                format!(" of {class}")
            };
            let _ = self
                .0
                .send(format!("{level}{class}: {}", without_uids(message)));
        }
    }
}

impl Actor for Listener {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(debug) = msg.downcast_ref::<DebugEvent>() {
            self.pass("debug", &debug.log_source, &debug.log_class, &debug.message);
        } else if let Some(warning) = msg.downcast_ref::<WarningEvent>() {
            let text = warning.message.as_deref().unwrap_or_default();
            self.pass("warning", &warning.log_source, &warning.log_class, text);
        } else if msg.is::<Mark>() {
            let _ = self.0.send("mark".to_owned());
        }
        Ok(Handled::Yes)
    }
}

struct Scene {
    system: ActorSystem,
    target: ActorRef,
    watcher: ActorRef,
    other: ActorRef,
    published: Receiver<String>,
    terminated: Receiver<String>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        self.system.terminate().wait(WAIT);
    }
}

fn scene(debug_lifecycle: bool) -> Scene {
    let settings = Settings {
        debug_lifecycle,
        ..Settings::default()
    };
    let system = ActorSystem::create_with_settings("mbx", settings).unwrap();
    let (to_test, published) = channel();
    let listener = {
        let source = "pekko://mbx/user/w".to_owned();
        let props = Props::new(move || Listener(to_test.clone(), source.clone()));
        system.actor_of_named(props, "listener").unwrap()
    };
    system.event_stream().subscribe(&listener, Channel::Debug);
    system.event_stream().subscribe(&listener, Channel::Warning);
    let target = {
        let props = Props::new(move || Target(listener.clone()));
        system.actor_of_named(props, "w").unwrap()
    };
    let (to_terminated, terminated) = channel();
    let watching = |name: &str| {
        let seen = to_terminated.clone();
        let props = Props::new(move || Watching(seen.clone()));
        system.actor_of_named(props, name).unwrap()
    };
    let (watcher, other) = (watching("o"), watching("x"));
    Scene {
        system,
        target,
        watcher,
        other,
        published,
        terminated,
    }
}

impl Scene {
    fn next(&self) -> String {
        self.published.recv_timeout(WAIT).expect("an event")
    }

    /// What was published up to the second of two marks the target sends. The first one may overtake system messages that
    /// are still queued (user and system queues are two, as in Pekko): the second is sent once the first came back.
    fn up_to_mark(&self) -> Vec<String> {
        let mut events = Vec::new();
        for _ in 0..2 {
            self.target.tell("mark", None);
            events.extend(
                std::iter::from_fn(|| Some(self.next())).take_while(|event| event != "mark"),
            );
        }
        events
    }

    fn watch(&self, to: &ActorRef, watchee: &ActorRef, watcher: &ActorRef) {
        to.send_system(SystemMessage::Watch {
            watchee: watchee.clone(),
            watcher: watcher.clone(),
        });
    }

    fn unwatch(&self, to: &ActorRef, watchee: &ActorRef, watcher: &ActorRef) {
        to.send_system(SystemMessage::Unwatch {
            watchee: watchee.clone(),
            watcher: watcher.clone(),
        });
    }
}

fn listed(events: &[String]) -> String {
    format!("[{}]", events.join(", "))
}

#[test]
fn a_watcher_is_added_and_removed_once_and_only_that_change_is_logged() {
    let scene = scene(true);
    let (w, o) = (&scene.target, &scene.watcher);
    scene.unwatch(w, w, o);
    scene.watch(w, w, o);
    scene.watch(w, w, o);
    scene.unwatch(w, w, o);
    scene.unwatch(w, w, o);
    assert_eq!(listed(&scene.up_to_mark()), recorded("MBX-WA-02"));
}

#[test]
fn a_watch_that_names_the_actor_twice_or_not_at_all_is_a_bug_warning() {
    let scene = scene(true);
    let (w, o, x) = (&scene.target, &scene.watcher, &scene.other);
    scene.watch(w, w, w);
    scene.watch(w, o, x);
    scene.unwatch(w, w, w);
    scene.unwatch(w, o, x);
    assert_eq!(listed(&scene.up_to_mark()), recorded("MBX-WA-03"));
}

#[test]
fn a_watch_that_names_the_actor_as_watcher_makes_it_watch_and_unwatch() {
    let scene = scene(true);
    let (w, o) = (&scene.target, &scene.watcher);
    let mut published = Vec::new();
    scene.watch(o, w, o);
    published.push(scene.next());
    scene.unwatch(o, w, o);
    published.push(scene.next());
    scene.watch(o, w, o);
    published.push(scene.next());
    published.extend(scene.up_to_mark());
    scene.system.stop(w);
    let terminated = scene.terminated.recv_timeout(WAIT).expect("Terminated");
    let observed = format!("{} | watcher [terminated {terminated}]", listed(&published));
    assert_eq!(observed, recorded("MBX-WA-04"));
}

#[test]
fn without_debug_lifecycle_only_the_bug_warning_is_published() {
    let scene = scene(false);
    let (w, o) = (&scene.target, &scene.watcher);
    scene.watch(w, w, o);
    scene.unwatch(w, w, o);
    scene.watch(w, w, w);
    assert_eq!(listed(&scene.up_to_mark()), recorded("MBX-WA-05"));
}

/// Watches `other` with a message of its own, and reports what it fails with through its supervisor.
struct Registered(ActorRef);

impl Actor for Registered {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        Ok(ctx.watch_with(&self.0, "gone")?)
    }
}

struct Supervises(ActorRef, Sender<ActorRef>, Sender<Failure>);

impl Actor for Supervises {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let other = self.0.clone();
        self.1
            .send(ctx.actor_of(Props::new(move || Registered(other.clone())))?)?;
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let failed = self.2.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            failed.send(cause.clone()).unwrap();
            Directive::Stop
        })
        .into()
    }
}

/// `addWatcher` calls `context.watch`, whose `checkWatchingSame` throws: what a system message throws is a failure of the actor.
#[test]
fn a_system_watch_that_contradicts_the_registration_fails_the_watcher() {
    let system = ActorSystem::create("contradicting-watch").unwrap();
    let dead_letters = system.dead_letters();
    let other = system
        .actor_of(Props::new(move || Target(dead_letters.clone())))
        .unwrap();
    let ((born, child), (failed, failures)) = (channel(), channel());
    let subject = other.clone();
    let parent = Props::new(move || Supervises(subject.clone(), born.clone(), failed.clone()));
    system.actor_of(parent).unwrap();
    let child = child.recv_timeout(WAIT).unwrap();
    child.send_system(SystemMessage::Watch {
        watchee: other.clone(),
        watcher: child.clone(),
    });
    let failure = failures.recv_timeout(WAIT).expect("the watcher fails");
    let refused: &WatchError = failure.downcast_ref().unwrap();
    assert_eq!(refused.subject, other);
    system.terminate().wait(WAIT);
}
