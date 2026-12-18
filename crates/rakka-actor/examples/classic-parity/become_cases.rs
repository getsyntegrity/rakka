// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! The `become` command: drives Rakka as `BecomeOracle.java` drives Pekko; see there for the input.

use crate::jvm_view::Jvm;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{
    Actor, ActorContext, AnyMessage, CurrentReceive, Handled, Props, default_around_receive,
    default_unhandled,
};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, UnhandledMessage};

const WAIT: Duration = Duration::from_secs(10);

/// What one run records, and where it says that it is over.
struct Run {
    log: Mutex<Vec<String>>,
    unhandled: Mutex<Vec<String>>,
    instances: AtomicUsize,
    hooks: bool,
    ended: Mutex<Sender<()>>,
}

impl Run {
    fn log(&self, line: String) {
        self.log.lock().unwrap().push(line);
    }
    fn hook(&self, line: impl FnOnce() -> String) {
        if self.hooks {
            self.log(line());
        }
    }
    fn end(&self) {
        let _ = self.ended.lock().unwrap().send(());
    }
}

struct Hot(Arc<Run>, usize);

fn answer(
    actor: &mut Hot,
    ctx: &mut ActorContext,
    tag: &str,
    message: &str,
) -> Result<(), Failure> {
    actor.0.log(format!("{tag}:{message}"));
    if message == "done" {
        actor.0.end();
    }
    obey(ctx, message)
}

fn tagged(
    tag: &str,
) -> impl FnMut(&mut Hot, &mut ActorContext, &AnyMessage) -> Result<Handled, Failure> + Send + 'static
{
    let tag = tag.to_string();
    move |actor: &mut Hot, ctx: &mut ActorContext, msg: &AnyMessage| match msg
        .downcast_ref::<String>()
    {
        Some(message) if message != "unknown" => {
            answer(actor, ctx, &tag, message)?;
            Ok(Handled::Yes)
        }
        _ => Ok(Handled::No),
    }
}

fn obey(ctx: &mut ActorContext, command: &str) -> Result<(), Failure> {
    match command.split_once(' ') {
        Some(("set", tag)) => ctx.become_behavior(tagged(tag)),
        Some(("push", tag)) => ctx.become_stacked(tagged(tag)),
        _ if command == "unbecome" => ctx.unbecome()?,
        _ if command == "fail" => throw(Throwable::illegal_state("buh")),
        _ if command == "stop" => {
            let me = ctx.self_ref();
            ctx.stop(&me);
        }
        _ => {}
    }
    Ok(())
}

/// The message as the oracle prints it.
fn text(msg: &AnyMessage) -> String {
    msg.downcast_ref::<String>().cloned().unwrap_or_default()
}

impl Actor for Hot {
    fn around_receive(
        &mut self,
        ctx: &mut ActorContext,
        receive: &CurrentReceive,
        msg: &AnyMessage,
    ) -> Result<(), Failure> {
        self.0.hook(|| format!("before:{}", text(msg)));
        default_around_receive(self, ctx, receive, msg)?;
        self.0.hook(|| format!("after:{}", text(msg)));
        Ok(())
    }
    fn around_pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.0.hook(|| "around-pre-start".into());
        self.pre_start(ctx)
    }
    fn around_post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.0.hook(|| "around-post-stop".into());
        self.post_stop(ctx)
    }
    fn around_pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
        message: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        let told = message.map_or_else(|| "none".to_string(), text);
        self.0.hook(|| format!("around-pre-restart:{told}"));
        self.pre_restart(ctx, reason, message)
    }
    fn around_post_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
    ) -> Result<(), Failure> {
        self.0.hook(|| "around-post-restart".into());
        self.post_restart(ctx, reason)
    }
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.0.hook(|| "pre-start".into());
        Ok(())
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.0.hook(|| "post-stop".into());
        Ok(())
    }
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.0.hook(|| "pre-restart".into());
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.0.hook(|| "post-restart".into());
        Ok(())
    }
    fn unhandled(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<(), Failure> {
        self.0.hook(|| format!("unhandled:{}", text(msg)));
        default_unhandled(ctx, msg)
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(message) = msg.downcast_ref::<String>() else {
            return Ok(Handled::No);
        };
        let tag = format!("receive{}", self.1);
        answer(self, ctx, &tag, message)?;
        Ok(Handled::Yes)
    }
}

#[derive(Clone)]
struct Parent {
    run: Arc<Run>,
    resume: bool,
    constructor: Vec<String>,
    messages: Vec<String>,
}

impl Actor for Parent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let (run, constructor) = (self.run.clone(), self.constructor.clone());
        let props = Props::try_new(move |ctx| {
            let instance = run.instances.fetch_add(1, Ordering::SeqCst) + 1;
            for command in &constructor {
                match command.strip_prefix("again ") {
                    None => obey(ctx, command)?,
                    Some(later) if instance > 1 => obey(ctx, later)?,
                    Some(_) => {}
                }
            }
            Ok(Hot(run.clone(), instance))
        });
        let child = ctx.actor_of_named(props, "hot").expect("a free name");
        ctx.watch(&child)?;
        let me = ctx.self_ref();
        for message in self.messages.iter().map(String::as_str).chain(["done"]) {
            child.tell(message.to_string(), Some(&me));
        }
        Ok(())
    }

    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let (run, resume) = (self.run.clone(), self.resume);
        OneForOneStrategy::new(3, move |cause: &Failure| {
            let cause = Jvm::of(cause);
            let class = cause.class().rsplit('.').next().unwrap_or_default();
            let root = cause
                .cause()
                .filter(|_| class == "ActorInitializationException");
            let root = root.map_or_else(String::new, |root| {
                format!(":{}", root.message().unwrap_or("null"))
            });
            run.log(format!("failed:{class}{root}"));
            match class {
                "ActorInitializationException" => Directive::Stop,
                _ if resume => Directive::Resume,
                _ => Directive::Restart,
            }
        })
        .into()
    }

    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.is::<Terminated>() {
            self.run.end();
        }
        Ok(Handled::Yes)
    }
}

/// Records the unhandled messages and answers the `end` the harness tells it after the last of them was published.
struct Unhandled(Arc<Run>, Sender<()>);

impl Actor for Unhandled {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<UnhandledMessage>() {
            Some(event) => {
                let text = event.message.downcast_ref::<String>().cloned();
                self.0
                    .unhandled
                    .lock()
                    .unwrap()
                    .push(text.unwrap_or_default());
            }
            None => self.1.send(()).expect("the harness waits"),
        }
        Ok(Handled::Yes)
    }
}

fn list(field: &str) -> Vec<String> {
    field
        .split(',')
        .filter(|e| !e.is_empty())
        .map(str::to_string)
        .collect()
}

fn array(items: &Mutex<Vec<String>>) -> String {
    let quoted: Vec<String> = items
        .lock()
        .unwrap()
        .iter()
        .map(|i| format!("{i:?}"))
        .collect();
    format!("[{}]", quoted.join(","))
}

/// One case: `<resume|restart>;<constructor commands>;<messages>[;hooks]`.
pub fn run(input: &str) -> Result<String, String> {
    let fields: Vec<&str> = input.trim().split(';').collect();
    let [directive, constructor, messages, ref rest @ ..] = fields[..] else {
        return Err(format!("expected three fields or more, got {input:?}"));
    };
    let (ended, finished) = channel();
    let run = Arc::new(Run {
        log: Mutex::default(),
        unhandled: Mutex::default(),
        instances: AtomicUsize::new(0),
        hooks: rest == ["hooks"],
        ended: Mutex::new(ended),
    });
    let system = ActorSystem::create("sys").map_err(|e| e.to_string())?;
    let (drained, listened) = channel();
    let record = run.clone();
    let listener: ActorRef = system
        .actor_of_named(
            Props::new_with_context(move |_| Unhandled(record.clone(), drained.clone())),
            "unhandled",
        )
        .map_err(|e| e.to_string())?;
    system
        .event_stream()
        .subscribe(&listener, Channel::UnhandledMessage);
    let parent = Parent {
        run: run.clone(),
        resume: directive == "resume",
        constructor: list(constructor),
        messages: list(messages),
    };
    system
        .actor_of_named(Props::new(move || parent.clone()), "p")
        .map_err(|e| e.to_string())?;
    finished
        .recv_timeout(WAIT)
        .map_err(|_| "neither done nor terminated".to_string())?;
    listener.tell((), None);
    listened
        .recv_timeout(WAIT)
        .map_err(|_| "the listener did not end".to_string())?;
    let line = format!(
        "{{\"log\":{},\"unhandled\":{}}}",
        array(&run.log),
        array(&run.unhandled)
    );
    system.terminate();
    Ok(line)
}
