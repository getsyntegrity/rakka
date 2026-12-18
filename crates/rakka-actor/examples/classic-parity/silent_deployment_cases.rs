// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala (Apache-2.0).
//! The `deployment-dispatcher` scenario of the `silent` command: what a deployment asks for and an actor gets.

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::event::{Channel, WarningEvent};

use crate::silent_cases::{BOUNDED_ONE, Log, configured, dead_texts, overflow, path, terminate};

/// The name of the current thread without its number.
fn threads() -> String {
    let current = std::thread::current();
    let name = current.name().unwrap_or_default();
    name.trim_end_matches(|c: char| c.is_ascii_digit())
        .to_owned()
}

/// Logs where it is on `where`; makes a child of itself on `child`.
struct Located(Log);

impl Actor for Located {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"where") => {
                let me = path(&ctx.self_ref());
                self.0.line(format!("{me} on {}", threads()));
            }
            Some(&"child") => match ctx.actor_of_named(props(&self.0), "c") {
                Ok(child) => child.tell("where", None),
                Err(e) => self.0.line(e.to_string()),
            },
            _ => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

fn props(log: &Log) -> Props {
    let log = log.clone();
    Props::new(move || Located(log.clone()))
}

/// Logs the warnings that mention a router.
struct Warnings(Log);

impl Actor for Warnings {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(warning) = msg.downcast_ref::<WarningEvent>() else {
            return Ok(Handled::No);
        };
        let class = warning.log_class.rsplit('.').next().unwrap_or_default();
        match &warning.message {
            Some(message) if message.contains("router") => {
                self.0.line(format!("warning {class}: {message}"));
            }
            _ => {}
        }
        Ok(Handled::Yes)
    }
}

fn located(system: &ActorSystem, log: &Log, name: &str) -> Result<ActorRef, String> {
    system
        .actor_of_named(props(log), name)
        .map_err(|e| e.to_string())
}

fn ask(log: &Log, actor: &ActorRef, message: &'static str) -> Result<(), String> {
    let before = log.len();
    actor.tell(message, None);
    log.await_lines(before + 1)
}

fn refused(log: &Log, system: &ActorSystem, name: &str) {
    match system.actor_of_named(props(log), name) {
        Ok(_) => log.line(format!("{name}: created")),
        Err(e) => log.line(format!(
            "{name}: ConfigurationException: {} cause={}",
            e.message(),
            e.cause().unwrap_or("null")
        )),
    }
}

fn configuration() -> String {
    let deployment = "pekko.actor.deployment.";
    let pool = "type = Dispatcher, executor = thread-pool-executor, thread-pool-executor.fixed-pool-size = 1";
    let bounded = "org.apache.pekko.dispatch.BoundedMessageQueueSemantics";
    format!(
        "own {{ {pool} }}\n\
         boxed {{ {pool}, {BOUNDED_ONE} }}\n\
         unboxed {{ {pool}, mailbox-type = \"app.NoSuchMailbox\" }}\n\
         strict {{ {pool}, mailbox-requirement = \"{bounded}\" }}\n\
         fifo {{ mailbox-type = \"org.apache.pekko.dispatch.UnboundedMailbox\" }}\n\
         alias = own\nstrictAlias = strict\n\
         loop = loop2\nloop2 = loop\n\
         dangling = nowhere\nnumber = 1\n\
         pekko.actor.debug.router-misconfiguration = on\n\
         {deployment}\"/a\".dispatcher = own\n\
         {deployment}\"/b\".dispatcher = alias\n\
         {deployment}\"/p\".dispatcher = own\n\
         {deployment}\"/p/c\".dispatcher = \"..\"\n\
         {deployment}\"/top\".dispatcher = \"..\"\n\
         {deployment}\"/missing\".dispatcher = nowhere\n\
         {deployment}\"/looped\".dispatcher = loop\n\
         {deployment}\"/dangling\".dispatcher = dangling\n\
         {deployment}\"/number\".dispatcher = number\n\
         {deployment}\"/unboxed\".dispatcher = unboxed\n\
         {deployment}\"/strict\" {{ dispatcher = strictAlias, mailbox = fifo }}\n\
         {deployment}\"/boxed\".dispatcher = boxed\n\
         {deployment}\"/pool\" {{ router = round-robin-pool, nr-of-instances = 3 }}"
    )
}

pub fn run(log: &Log) -> Result<(), String> {
    let system = configured("disp", &configuration())?;
    let recorded = log.clone();
    let warnings = system
        .actor_of_named(Props::new(move || Warnings(recorded.clone())), "warnings")
        .map_err(|e| e.to_string())?;
    system.event_stream().subscribe(&warnings, Channel::Warning);
    for name in ["a", "b", "top", "plain"] {
        ask(log, &located(&system, log, name)?, "where")?;
    }
    ask(log, &located(&system, log, "p")?, "child")?;
    for name in [
        "missing", "missing", "looped", "dangling", "number", "unboxed", "strict",
    ] {
        refused(log, &system, name);
    }
    let dead = dead_texts(&system)?;
    let taken = overflow(&system, &dead, "boxed", |props| props, 2)?;
    log.line(format!("the mailbox of a dispatcher: dead={taken}"));
    let before = log.len();
    let routed = located(&system, log, "pool")?;
    log.await_lines(before + 1)?;
    for _ in 0..2 {
        ask(log, &routed, "where")?;
    }
    terminate(&system)
}
