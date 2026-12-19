// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! An error a callback returns takes the road an exception takes in Pekko: the supervisor decides about it, or it is published, and the
//! failure that goes up is always the very same one (ADR-0002, "Semantics that do not change").

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::{Failure, FailureKind, InitializationPhase};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::event::{Activity, Channel, ErrorEvent};

/// Where the child returns an error.
#[derive(Debug, Clone, Copy, PartialEq)]
enum In {
    Receive,
    Behavior,
    Unhandled,
    PreStart,
    PostStop,
    PreRestart,
    PostRestart,
}

#[derive(Debug, PartialEq)]
struct Broken(In);
impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is broken", self.0)
    }
}
impl std::error::Error for Broken {}

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// Fails with a typed error in one place; `"ping"` is answered, `"fail"` fails in `receive` wherever the actor is broken.
#[derive(Clone)]
struct Child(In, Sender<&'static str>);
impl Child {
    fn at(&self, place: In) -> Result<(), Broken> {
        if self.0 == place {
            Err(Broken(place))
        } else {
            Ok(())
        }
    }
}
impl Actor for Child {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        if self.0 == In::Behavior {
            ctx.become_behavior(|_: &mut Child, _, _| Err(Broken(In::Behavior).into()));
        }
        Ok(self.at(In::PreStart)?)
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        Ok(self.at(In::PostStop)?)
    }
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(self.at(In::PreRestart)?)
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        Ok(self.at(In::PostRestart)?)
    }
    fn unhandled(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<(), Failure> {
        Ok(self.at(In::Unhandled)?)
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"fail") => Err(Broken(In::Receive).into()),
            Some(&"ping") => {
                self.1.send("pong")?;
                Ok(Handled::Yes)
            }
            _ => Ok(Handled::No),
        }
    }
}

/// Reports what it decides about and answers with `directive`.
struct Decides {
    child: Props,
    directive: Directive,
    decided: Sender<Failure>,
    born: Option<Sender<ActorRef>>,
}
impl Actor for Decides {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let child = ctx.actor_of(self.child.clone())?;
        if let Some(born) = &self.born {
            born.send(child)?;
        }
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let (decided, directive) = (self.decided.clone(), self.directive);
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            decided.send(cause.clone()).unwrap();
            directive
        })
        .into()
    }
}

struct Errors(Sender<ErrorEvent>);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            self.0.send(error.clone())?;
        }
        Ok(Handled::Yes)
    }
}

struct Family {
    system: RunningSystem,
    child: ActorRef,
    decided: Receiver<Failure>,
    errors: Receiver<ErrorEvent>,
    answers: Receiver<&'static str>,
}

fn family(place: In, directive: Directive) -> Family {
    let system = RunningSystem::create("returned-failures");
    let (errors_in, errors) = channel();
    let listener = Props::new(move || Errors(errors_in.clone()));
    let listener = system.actor_of(listener).unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    let (decided_in, decided) = channel();
    let (born_in, born) = channel();
    let (answers_in, answers) = channel();
    let child = Child(place, answers_in);
    let child = Props::new(move || child.clone());
    let supervisor = Props::new(move || Decides {
        child: child.clone(),
        directive,
        decided: decided_in.clone(),
        born: Some(born_in.clone()),
    });
    system.actor_of(supervisor).unwrap();
    Family {
        child: next(&born),
        system,
        decided,
        errors,
        answers,
    }
}

fn event_of(errors: &Receiver<ErrorEvent>, wanted: fn(&Activity) -> bool) -> Failure {
    loop {
        let event = next(errors);
        if wanted(&event.activity) {
            return event.cause.expect("a cause");
        }
    }
}

#[test]
fn an_error_returned_while_a_message_is_handled_reaches_the_supervisor_and_the_actor_goes_on() {
    for (place, message) in [
        (In::Receive, "fail"),
        (In::Behavior, "anything"),
        (In::Unhandled, "unknown"),
    ] {
        let family = family(place, Directive::Restart);
        family.child.tell(message, None);
        let failure = next(&family.decided);
        assert!(matches!(failure.kind(), FailureKind::Recoverable));
        assert_eq!(failure.downcast_ref(), Some(&Broken(place)));
        family.child.tell("ping", None);
        assert_eq!(next(&family.answers), "pong", "{place:?}");
    }
}

#[test]
fn an_error_returned_by_pre_start_fails_the_creation() {
    let family = family(In::PreStart, Directive::Stop);
    let failure = next(&family.decided);
    let FailureKind::Initialization {
        actor,
        phase,
        cause,
    } = failure.kind()
    else {
        panic!("another kind: {failure}");
    };
    assert_eq!(*actor, family.child);
    assert!(matches!(phase, InitializationPhase::Creation));
    assert_eq!(cause.downcast_ref(), Some(&Broken(In::PreStart)));
}

#[test]
fn an_error_returned_by_post_restart_fails_the_restart_and_keeps_the_original_failure() {
    let family = family(In::PostRestart, Directive::Restart);
    family.child.tell("fail", None);
    let first = next(&family.decided);
    let failure = next(&family.decided);
    let FailureKind::Initialization {
        phase: InitializationPhase::PostRestart { original },
        cause,
        ..
    } = failure.kind()
    else {
        panic!("another kind: {failure}");
    };
    assert!(original.is_same(&first));
    assert_eq!(cause.downcast_ref(), Some(&Broken(In::PostRestart)));
}

#[test]
fn an_error_returned_by_pre_restart_is_published_and_the_restart_goes_on() {
    let family = family(In::PreRestart, Directive::Restart);
    family.child.tell("fail", None);
    let first = next(&family.decided);
    let published = event_of(&family.errors, |activity| {
        matches!(activity, Activity::PreRestart)
    });
    let FailureKind::Initialization {
        phase: InitializationPhase::PreRestart { original, message },
        cause,
        ..
    } = published.kind()
    else {
        panic!("another kind: {published}");
    };
    assert!(original.is_same(&first));
    assert!(message.unwrap().is::<&str>());
    assert_eq!(cause.downcast_ref(), Some(&Broken(In::PreRestart)));
    family.child.tell("ping", None);
    assert_eq!(next(&family.answers), "pong");
}

#[test]
fn an_error_returned_by_post_stop_is_published_and_the_actor_terminates() {
    let family = family(In::PostStop, Directive::Stop);
    family.system.stop(&family.child);
    let published = event_of(&family.errors, |activity| {
        matches!(activity, Activity::PostStop)
    });
    assert_eq!(published.downcast_ref(), Some(&Broken(In::PostStop)));
    common::wait_until("the child to terminate", || family.child.is_terminated());
}

#[test]
fn an_escalated_failure_is_the_very_same_one_up_to_the_grandparent() {
    let system = RunningSystem::create("escalated-failure");
    let (answers, _answers) = channel();
    let child = Child(In::Receive, answers);
    let (born_in, born) = channel();
    let (by_parent, parent) = channel();
    let (by_grandparent, grandparent) = channel();
    let child = Props::new(move || child.clone());
    let escalates = Props::new(move || Decides {
        child: child.clone(),
        directive: Directive::Escalate,
        decided: by_parent.clone(),
        born: Some(born_in.clone()),
    });
    let top = Props::new(move || Decides {
        child: escalates.clone(),
        directive: Directive::Stop,
        decided: by_grandparent.clone(),
        born: None,
    });
    system.actor_of(top).unwrap();
    next(&born).tell("fail", None);
    assert!(next(&parent).is_same(&next(&grandparent)));
}
