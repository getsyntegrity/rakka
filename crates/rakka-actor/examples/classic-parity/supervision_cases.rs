// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! The `supervision` command: drives Rakka as `SupervisionOracle.java` drives Pekko; stdin is the name of one scenario.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{
    AllForOneStrategy, ChildRestartStats, Directive, OneForOneStrategy, SupervisorStrategy,
};
use rakka_actor::actor::system::{ActorSystem, Settings};

use crate::json;
use crate::supervision_hooks_cases as hooks;

const WAIT: Duration = Duration::from_secs(10);

pub fn run(stdin: &str) -> Result<String, String> {
    let name = stdin.strip_suffix('\n').unwrap_or(stdin);
    let system =
        ActorSystem::create_with_settings("sup", Settings::default()).map_err(|e| e.to_string())?;
    let mut log = Vec::new();
    let ran = scenario(name, &system, &mut log);
    system.terminate().wait(WAIT).ok_or("not terminated")?.ok();
    ran?;
    let mut out = String::from("{\"lines\":[");
    for (i, line) in log.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json::write_text(&mut out, line);
    }
    Ok(out + "]}")
}

fn scenario(name: &str, system: &ActorSystem, log: &mut Vec<String>) -> Result<(), String> {
    let minute = Duration::from_secs(60);
    match name {
        "window-limit" => {
            let strategy = restarting(2).with_within_time_range(minute);
            Office::open(system, strategy, &["a"])?.crash(log, 3)
        }
        "window-reset" => {
            let strategy = restarting(2).with_within_time_range(Duration::from_millis(500));
            let office = Office::open(system, strategy, &["a"])?;
            office.crash(log, 2)?;
            std::thread::sleep(Duration::from_millis(700));
            log.push("window closed".to_owned());
            office.crash(log, 3)
        }
        "window-only" => {
            let strategy = restarting(-1).with_within_time_range(minute);
            Office::open(system, strategy, &["a"])?.crash(log, 2)
        }
        "window-zero-retries" => {
            let strategy = restarting(0).with_within_time_range(minute);
            Office::open(system, strategy, &["a"])?.crash(log, 1)
        }
        "window-zero-length" => {
            let strategy = restarting(1).with_within_time_range(Duration::ZERO);
            let office = Office::open(system, strategy, &["a"])?;
            (0..4).try_for_each(|_| {
                std::thread::sleep(Duration::from_millis(5));
                office.crash(log, 1)
            })
        }
        "window-all-for-one" => {
            let strategy =
                AllForOneStrategy::new(1, |_| Directive::Restart).with_within_time_range(minute);
            let office = Office::open(system, strategy, &["a", "b"])?;
            for _ in 0..2 {
                office.children[0].tell("crash", None);
                let mut seen = [office.next()?, office.next()?];
                seen.sort();
                log.extend(seen);
            }
            Ok(())
        }
        "restart-stats" => {
            restart_stats(system, log);
            Ok(())
        }
        _ => hooks::run(name, system, log),
    }
}

fn restarting(max_nr_of_retries: i32) -> OneForOneStrategy {
    OneForOneStrategy::new(max_nr_of_retries, |_| Directive::Restart)
}

fn restart_stats(system: &ActorSystem, log: &mut Vec<String>) {
    let child = system.dead_letters();
    let mut request = |stats: &ChildRestartStats, retries: Option<i32>, millis: Option<u64>| {
        let granted = stats
            .request_restart_permission(retries.unwrap_or(-1), millis.map(Duration::from_millis));
        let text = |value: Option<String>| value.unwrap_or_else(|| "null".to_owned());
        log.push(format!(
            "retries={} window={} granted={granted} count={}",
            text(retries.map(|r| r.to_string())),
            text(millis.map(|m| m.to_string())),
            stats.max_nr_of_retries_count()
        ));
    };
    let counted = ChildRestartStats::new(child.clone());
    for (retries, millis) in [
        (None, None),
        (Some(0), None),
        (Some(0), Some(60_000)),
        (Some(1), None),
        (Some(1), None),
    ] {
        request(&counted, retries, millis);
    }
    let windowed = ChildRestartStats::new(child.clone());
    request(&windowed, None, Some(60_000));
    request(&windowed, None, Some(60_000));
    let full = || ChildRestartStats::with_count(child.clone(), i32::MAX);
    request(&full(), Some(i32::MAX), None);
    request(&full(), Some(1), Some(60_000));
}

/// A child that fails on every message and reports `restarted` and `stopped`.
#[derive(Clone)]
struct Employee(Sender<String>);

impl Employee {
    fn report(&self, ctx: &ActorContext, event: &str) {
        let me = ctx.self_ref();
        let _ = self.0.send(format!("{} {event}", me.path().name()));
    }
}

impl Actor for Employee {
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.report(ctx, "restarted");
        Ok(())
    }
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.report(ctx, "stopped");
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        throw(Throwable::new(
            "java.lang.RuntimeException",
            Some("Crashing..."),
        ))
    }
}

struct Boss {
    strategy: SupervisorStrategy,
    names: Vec<&'static str>,
    events: Sender<String>,
    refs: Sender<ActorRef>,
}

impl Actor for Boss {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.strategy.clone()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for name in &self.names {
            let employee = Employee(self.events.clone());
            let child = ctx.actor_of_named(Props::new(move || employee.clone()), name);
            let _ = child.map(|child| self.refs.send(child));
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

/// A supervisor with its children and what they report.
struct Office {
    children: Vec<ActorRef>,
    events: Receiver<String>,
}

impl Office {
    fn open(
        system: &ActorSystem,
        strategy: impl Into<SupervisorStrategy>,
        names: &[&'static str],
    ) -> Result<Office, String> {
        let strategy = strategy.into();
        let (events_in, events) = channel();
        let (refs_in, refs) = channel();
        let boss_names = names.to_vec();
        system
            .actor_of_named(
                Props::new(move || Boss {
                    strategy: strategy.clone(),
                    names: boss_names.clone(),
                    events: events_in.clone(),
                    refs: refs_in.clone(),
                }),
                "boss",
            )
            .map_err(|e| e.to_string())?;
        let children = names
            .iter()
            .map(|_| refs.recv_timeout(WAIT).map_err(|e| e.to_string()))
            .collect::<Result<_, _>>()?;
        Ok(Office { children, events })
    }

    fn next(&self) -> Result<String, String> {
        self.events.recv_timeout(WAIT).map_err(|e| e.to_string())
    }

    /// Fails the first child `times` times, one event each.
    fn crash(&self, log: &mut Vec<String>, times: usize) -> Result<(), String> {
        for _ in 0..times {
            self.children[0].tell("crash", None);
            log.push(self.next()?);
        }
        Ok(())
    }
}
