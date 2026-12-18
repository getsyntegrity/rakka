// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Props.scala, actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! `Actor`, `Props`, `ActorContext` and the built-in messages (Classic).

use std::any::Any;
use std::sync::Arc;

use crate::actor::actor_ref::ActorRef;
use crate::actor::behavior::Behavior;
use crate::actor::behavior::UnbecomeError;
pub use crate::actor::behavior::{ActorAsAny, CurrentReceive, empty_behavior, ignoring_behavior};
use crate::actor::cell::{ActorCell, DEFAULT_DISPATCHER_ID};
use crate::actor::deploy::{Deploy, NO_MAILBOX_GIVEN};
use crate::actor::errors::IllegalArgumentError;
use crate::actor::failure::{Failure, RuntimeError};
pub use crate::actor::receive_timeout::ReceiveTimeout;
use crate::actor::supervision::{OneForOneStrategy, SupervisorStrategy};
use crate::actor::watching::CustomTermination;
use crate::actor::watching::WatchError;
use crate::dispatch::dispatcher::Dispatcher;
use crate::dispatch::mailboxes::{MailboxSelectionError, Mailboxes};
use crate::dispatch::message_queue::{MailboxType, MessageQueue, UnboundedMailbox};
use crate::dispatch::queue_semantics::{MessageQueueSemantics, ProducedQueue};
use crate::dispatch::sysmsg::Terminated;
use crate::event::UnhandledMessage;

/// A user-level message (`Any` in Pekko). Messages are immutable and shared, so the same message can
/// be fanned out (event stream, dead letters) without copying.
pub type AnyMessage = Arc<dyn Any + Send + Sync>;

/// `org.apache.pekko.actor.PoisonPill`: stops the actor once all earlier messages were processed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoisonPill;

/// `org.apache.pekko.actor.Kill`: makes the actor fail as [`FailureKind::Killed`](crate::actor::failure::FailureKind), which the default strategy answers with a stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kill;

/// `org.apache.pekko.actor.Identify`: every actor answers it with an [`ActorIdentity`] without it reaching `receive`.
#[derive(Debug, Clone)]
pub struct Identify {
    /// `messageId`: returned untouched as the correlation id of the reply.
    pub message_id: AnyMessage,
}

/// `org.apache.pekko.actor.ActorIdentity`: the reply to [`Identify`].
#[derive(Debug, Clone)]
pub struct ActorIdentity {
    /// `correlationId`: the `message_id` of the request.
    pub correlation_id: AnyMessage,
    /// `ref`: the actor that answered, `None` when there is none (stopped actor or `deadLetters`).
    pub actor_ref: Option<ActorRef>,
}

/// Whether a behavior handled its message. `No` is Pekko's `unhandled`, which publishes an `UnhandledMessage` on the event stream.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handled {
    Yes,
    No,
}

/// `org.apache.pekko.actor.Actor`. Hooks default to no-ops. What a hook or `receive` returns as an error is the failure of the actor and goes
/// to its supervisor; `?` takes any error.
pub trait Actor: ActorAsAny + Send {
    /// `getClass.getName` of the running instance, as the runtime reports it in `logClass`. A JVM class name has no Rust
    /// equivalent: the default is the type path of the implementor.
    ///
    /// It is only the label of reports. It is asked once per instance, when the cell takes it (creation and restart). If an
    /// override panics (recoverable panics only), the actor is neither failed nor restarted: the type `Props` were made
    /// with becomes the label, and the same instance is used (Q-CELL-10), with whatever the override left half-done in it.
    fn class_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
    /// `RequiresMessageQueue[T]`: the semantics this actor needs of its message queue, which selects its mailbox when neither the props
    /// nor a deployment name one (`Mailboxes.getRequiredType`). Declared on the type, so `Props` know it without making an instance.
    fn required_message_queue() -> Option<MessageQueueSemantics>
    where
        Self: Sized,
    {
        None
    }
    /// Called before the first message and after the actor is created (`preStart`); on a restart `post_restart` calls it by default.
    fn pre_start(&mut self, _ctx: &mut ActorContext) -> Result<(), Failure> {
        Ok(())
    }
    /// Called when the actor stops, for any reason (`postStop`).
    fn post_stop(&mut self, _ctx: &mut ActorContext) -> Result<(), Failure> {
        Ok(())
    }
    /// `supervisorStrategy`: how this actor handles the failures of its children.
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        OneForOneStrategy::default_strategy().into()
    }
    /// Called on the failed instance before a restart. Default: [`default_pre_restart`]. An override replaces all of it: one that also
    /// wants the default calls that function.
    fn pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
        message: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        default_pre_restart(self, ctx, reason, message)
    }
    /// Called on the new instance after a restart. Default: `pre_start`.
    fn post_restart(&mut self, ctx: &mut ActorContext, _reason: &Failure) -> Result<(), Failure> {
        self.pre_start(ctx)
    }
    /// Handles one message. A panic inside `receive` is a failure of the actor too, but never a way to report one.
    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
    /// `unhandled(message)`: called for a message the current behavior did not handle. Default: [`default_unhandled`]. An
    /// override replaces all of it.
    fn unhandled(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<(), Failure> {
        default_unhandled(ctx, msg)
    }

    // The `around*` methods are `protected[pekko]` in Pekko: the cell calls them, never the hook itself, so that the
    // toolkit can wrap the hooks. They are public only for the crates of the toolkit.

    /// `aroundReceive`. Default: [`default_around_receive`].
    #[doc(hidden)]
    fn around_receive(
        &mut self,
        ctx: &mut ActorContext,
        receive: &CurrentReceive,
        msg: &AnyMessage,
    ) -> Result<(), Failure> {
        default_around_receive(self, ctx, receive, msg)
    }
    /// `aroundPreStart`: `pre_start`.
    #[doc(hidden)]
    fn around_pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.pre_start(ctx)
    }
    /// `aroundPostStop`: `post_stop`.
    #[doc(hidden)]
    fn around_post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.post_stop(ctx)
    }
    /// `aroundPreRestart`: `pre_restart`.
    #[doc(hidden)]
    fn around_pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
        message: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.pre_restart(ctx, reason, message)
    }
    /// `aroundPostRestart`: `post_restart`.
    #[doc(hidden)]
    fn around_post_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
    ) -> Result<(), Failure> {
        self.post_restart(ctx, reason)
    }
}

/// The default `aroundReceive`, for an override to call: the current behavior, then [`Actor::unhandled`] if it did not
/// handle the message.
#[doc(hidden)]
pub fn default_around_receive<A: Actor + ?Sized>(
    actor: &mut A,
    ctx: &mut ActorContext,
    receive: &CurrentReceive,
    msg: &AnyMessage,
) -> Result<(), Failure> {
    match receive.apply(actor, ctx, msg)? {
        Handled::Yes => Ok(()),
        Handled::No => actor.unhandled(ctx, msg),
    }
}

/// The default [`Actor::unhandled`], for an override to call (`super.unhandled`): a [`Terminated`] fails the actor with
/// [`FailureKind::DeathPact`](crate::actor::failure::FailureKind); anything else is published as an `UnhandledMessage` on the event stream.
pub fn default_unhandled(ctx: &mut ActorContext, msg: &AnyMessage) -> Result<(), Failure> {
    if let Some(terminated) = msg.downcast_ref::<Terminated>() {
        return Err(Failure::death_pact(terminated.actor.clone()));
    }
    ctx.cell.system.events.publish_unhandled(UnhandledMessage {
        message: msg.clone(),
        sender: ctx.sender(),
        recipient: ctx.self_ref(),
    });
    Ok(())
}

/// The default [`Actor::pre_restart`], for an override to call (`super.preRestart`): `unwatch` and `stop` every child, so no termination
/// of those children is told to the new instance, then call the `post_stop` of `actor`, an override of it included.
pub fn default_pre_restart<A: Actor + ?Sized>(
    actor: &mut A,
    ctx: &mut ActorContext,
    _reason: &Failure,
    _message: Option<&AnyMessage>,
) -> Result<(), Failure> {
    for child in ctx.children() {
        ctx.unwatch(&child);
        ctx.stop(&child);
    }
    actor.post_stop(ctx)
}

/// The user's factory as the cell runs it: with the context of the cell that gets the instance.
type ActorFactory = Arc<dyn Fn(&mut ActorContext) -> Result<Box<dyn Actor>, Failure> + Send + Sync>;

/// The actor type of [`Props::terminated`], of which there is never an instance.
struct Terminating;

impl Actor for Terminating {}

/// `props.deploy.dispatcher` of a deployed actor, and the dispatcher it stands for.
#[derive(Clone)]
pub(crate) struct DeployedDispatcher {
    pub(crate) id: Arc<str>,
    /// The id of its section, which `verifyRequirements` names (not an alias).
    pub(crate) section: Arc<str>,
    pub(crate) dispatcher: Arc<Dispatcher>,
}

/// `org.apache.pekko.actor.Props`: how to create an actor instance.
#[derive(Clone)]
pub struct Props {
    factory: ActorFactory,
    /// `Props.mailbox`: the type that builds the queue of the actor's mailbox; `None` is the default `UnboundedMailbox`.
    mailbox: Option<Arc<dyn MailboxType>>,
    /// `Props.deploy.mailbox`: the id of the mailbox to resolve when the actor is created.
    mailbox_id: Option<String>,
    /// `RequiresMessageQueue[T]` of the actor class.
    required_queue: Option<MessageQueueSemantics>,
    /// The class of the actor, which `verifyRequirements` names when its queue does not fit.
    actor_class: &'static str,
    /// The dispatcher a deployment gave; `None` is the default one. Boxed: few actors have one.
    deployed_dispatcher: Option<Box<DeployedDispatcher>>,
}

impl Props {
    /// Props that build a new instance with `f` every time the actor is created or restarted.
    pub fn new<A: Actor, F: Fn() -> A + Send + Sync + 'static>(f: F) -> Props {
        Props::new_with_context(move |_| f())
    }

    /// Props whose factory is the actor's constructor: `f` gets the context of the actor being created or restarted, as a Scala
    /// constructor sees `context`. `self_ref` is the actor's own, `sender` is `deadLetters`, and a child made here is registered and
    /// supervised at once; `pre_start` runs after `f` has returned.
    ///
    /// If `f` fails after it made children, they stay, suspended, until the supervisor decides: `Stop` stops them with the actor;
    /// `Restart` and `Resume` of an actor that never got created stop them before `f` runs again. When `f` fails during a restart,
    /// no later restart calls `pre_restart`, so the children it had made survive and keep their names.
    pub fn new_with_context<A: Actor, F: Fn(&mut ActorContext) -> A + Send + Sync + 'static>(
        f: F,
    ) -> Props {
        Props::try_new(move |ctx| Ok(f(ctx)))
    }

    /// Props whose factory can fail, with the context of [`new_with_context`](Self::new_with_context): the error it returns is the cause
    /// of a failed creation, or of a failed restart.
    pub fn try_new<A: Actor>(
        f: impl Fn(&mut ActorContext) -> Result<A, Failure> + Send + Sync + 'static,
    ) -> Props {
        Props {
            factory: Arc::new(move |ctx| Ok(Box::new(f(ctx)?))),
            mailbox: None,
            mailbox_id: None,
            required_queue: A::required_message_queue(),
            actor_class: std::any::type_name::<A>(),
            deployed_dispatcher: None,
        }
    }

    /// `Props.withMailbox(id)`: the mailbox is the one registered under `id` in [`Mailboxes`], resolved when the actor is created;
    /// an unknown id makes `actorOf` fail. The empty id is `NoMailboxGiven`: the default mailbox. The last selection wins.
    pub fn with_mailbox_id(mut self, id: impl Into<String>) -> Props {
        self.mailbox = None;
        self.mailbox_id = Some(id.into()).filter(|id| !id.is_empty());
        self
    }

    /// `Props.withMailbox` with the type given directly: the actor's user messages go to the queue `mailbox` creates (for example
    /// `NonBlockingBoundedMailbox`, which never blocks the sender and dead-letters what does not fit). The last selection wins.
    pub fn with_mailbox(mut self, mailbox: impl MailboxType) -> Props {
        self.mailbox = Some(Arc::new(mailbox));
        self.mailbox_id = None;
        self
    }

    /// The props of a guardian: the mailbox type is the one given, whatever the props select (the provider hands the guardians
    /// `mailboxes.lookup(DefaultMailboxId)` directly, without `getMailboxType`).
    pub(crate) fn with_resolved_mailbox(mut self, mailbox: Arc<dyn MailboxType>) -> Props {
        self.mailbox = Some(mailbox);
        self
    }

    /// `ActorCell.terminatedProps`: what a terminated actor has instead of the props it was made with. Making an actor
    /// with them fails.
    pub(crate) fn terminated() -> Props {
        Props::try_new(|_| -> Result<Terminating, Failure> { Err(RuntimeError::Terminated.into()) })
    }

    /// The type path of the actor these props make.
    pub(crate) fn actor_class(&self) -> &'static str {
        self.actor_class
    }

    /// The mailbox type these props carry, shared: for a caller that is about to replace it.
    pub(crate) fn mailbox_type(&self) -> Option<Arc<dyn MailboxType>> {
        self.mailbox.clone()
    }

    /// `Props.mailbox`: the id selected, or the default mailbox id when none was given.
    pub(crate) fn mailbox_id(&self) -> &str {
        self.mailbox_id
            .as_deref()
            .unwrap_or(Mailboxes::DEFAULT_MAILBOX_ID)
    }

    /// The id of the dispatcher a deployment gave these props.
    pub(crate) fn dispatcher_id(&self) -> Option<Arc<str>> {
        self.deployed_dispatcher.as_ref().map(|d| d.id.clone())
    }

    /// `props.withDispatcher(id)`, with the dispatcher the id was looked up to.
    pub(crate) fn with_dispatcher(mut self, deployed: Option<DeployedDispatcher>) -> Props {
        self.deployed_dispatcher = deployed.map(Box::new);
        self
    }

    /// `getMailboxType` of a dispatcher whose section names a `mailbox-type`: props that select no mailbox take that
    /// section as their mailbox.
    pub(crate) fn with_mailbox_of_dispatcher(self, section: &str) -> Props {
        if self.mailbox.is_some() || self.mailbox_id.is_some() {
            self
        } else {
            self.with_mailbox_id(section)
        }
    }

    /// The dispatcher of the actor these props make: the one a deployment gave them, else `default`.
    pub(crate) fn dispatcher_or(&self, default: &Arc<Dispatcher>) -> Arc<Dispatcher> {
        let deployed = self.deployed_dispatcher.as_ref();
        deployed.map_or_else(|| default.clone(), |d| d.dispatcher.clone())
    }

    /// `ActorRefProvider.actorOf` (`:692-701`): the mailbox of the deployment found for the path overrides the one of the props
    /// (`props.withMailbox(mbx)`); a deployment without a mailbox leaves them alone.
    pub(crate) fn deployed_over(self, deploy: Option<&Deploy>) -> Props {
        match deploy.map(Deploy::mailbox) {
            Some(mailbox) if mailbox != NO_MAILBOX_GIVEN => self.with_mailbox_id(mailbox),
            _ => self,
        }
    }

    /// `Mailboxes.getMailboxType`: the props whose mailbox is the type registered under the selected id; else the one bound to the
    /// queue semantics the actor requires (or, when that has no usable binding, to the one the dispatcher requires); else the one bound
    /// to the semantics the dispatcher requires; else the one registered under `pekko.actor.default-mailbox`. Props that carry a
    /// mailbox type directly come back unchanged.
    pub(crate) fn resolve_mailbox(
        mut self,
        mailboxes: &Mailboxes,
        dispatcher_requirement: Option<MessageQueueSemantics>,
    ) -> Result<Props, MailboxSelectionError> {
        if self.mailbox.is_none() {
            // `hasMailboxRequirement`: a dispatcher that requires `MessageQueue` requires nothing (`Mailboxes.scala:165`)
            let dispatcher_requirement = dispatcher_requirement
                .filter(|semantics| *semantics != MessageQueueSemantics::MESSAGE_QUEUE);
            let dispatcher_requirement_as_fallback = |error| match dispatcher_requirement {
                Some(semantics) => mailboxes.select_by_queue_type(semantics),
                None => Err(error),
            };
            self.mailbox = Some(
                match (
                    &self.mailbox_id,
                    self.required_queue,
                    dispatcher_requirement,
                ) {
                    (Some(_), _, _) => mailboxes.select(self.mailbox_id())?,
                    (None, Some(semantics), _) => mailboxes
                        .select_by_queue_type(semantics)
                        .or_else(dispatcher_requirement_as_fallback)?,
                    (None, None, Some(semantics)) => mailboxes.select_by_queue_type(semantics)?,
                    (None, None, None) => mailboxes.select(self.mailbox_id())?,
                },
            );
            if let Some(selected) = self.mailbox.take() {
                self.mailbox = Some(self.verified(selected, mailboxes, dispatcher_requirement)?);
            }
        }
        Ok(self)
    }

    /// `verifyRequirements` of the selected type. Only the binding of the actor's own requirement has a fallback: when it does not
    /// fit, the binding of the dispatcher's requirement is tried and verified (`getMailboxType` catches the failure of the first).
    fn verified(
        &self,
        selected: Arc<dyn MailboxType>,
        mailboxes: &Mailboxes,
        dispatcher_requirement: Option<MessageQueueSemantics>,
    ) -> Result<Arc<dyn MailboxType>, MailboxSelectionError> {
        let unfit = match self.verify_requirements(&*selected, dispatcher_requirement) {
            Ok(()) => return Ok(selected),
            Err(unfit) => unfit,
        };
        match (
            &self.mailbox_id,
            self.required_queue,
            dispatcher_requirement,
        ) {
            (None, Some(_), Some(semantics)) => {
                let fallback = mailboxes.select_by_queue_type(semantics)?;
                self.verify_requirements(&*fallback, dispatcher_requirement)?;
                Ok(fallback)
            }
            _ => Err(unfit),
        }
    }

    /// The queue `mailbox` promises must satisfy what the dispatcher requires and what the actor requires (dispatcher first).
    fn verify_requirements(
        &self,
        mailbox: &dyn MailboxType,
        dispatcher_requirement: Option<MessageQueueSemantics>,
    ) -> Result<(), MailboxSelectionError> {
        let produced = mailbox.produced_queue();
        let check = |requirement: Option<MessageQueueSemantics>, owner: String| match requirement {
            Some(required) if !produced.satisfies(required) => Err(
                MailboxSelectionError::IncompatibleQueue(IllegalArgumentError::new(format!(
                    "produced message queue type [{produced}] does not fulfill requirement for {owner}. Must be a subclass of [{required}]."
                ))),
            ),
            _ => Ok(()),
        };
        let deployed = self.deployed_dispatcher.as_ref();
        let dispatcher = deployed.map_or(DEFAULT_DISPATCHER_ID, |d| &d.section);
        check(dispatcher_requirement, format!("dispatcher [{dispatcher}]"))?;
        check(
            self.required_queue,
            format!("actor class [class {}]", self.actor_class),
        )
    }

    /// `Dispatch.init`: a mailbox type that promises its queue is checked again against the queue it really created, when the actor requires
    /// a type. The requirement that queue does not satisfy and its class (`Dispatch.init`: `requires mailbox type [req] got [class]`).
    pub(crate) fn unmet_queue_requirement(
        &self,
        queue: &dyn MessageQueue,
    ) -> Option<(MessageQueueSemantics, &'static str)> {
        let promise = self
            .mailbox
            .as_ref()
            .map(|mailbox| mailbox.produced_queue())
            .filter(|promise| *promise != ProducedQueue::PLAIN);
        let unmet = |required: &MessageQueueSemantics| {
            promise.is_some_and(|promise| {
                !queue
                    .satisfies(*required)
                    .unwrap_or_else(|| promise.satisfies(*required))
            })
        };
        self.required_queue
            .filter(unmet)
            .map(|required| (required, queue.class_name()))
    }

    /// The queue for one mailbox of this actor; what a bounded queue refuses is dead-lettered to `dead_letters`.
    pub(crate) fn new_message_queue(&self, dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        match &self.mailbox {
            Some(mailbox) => mailbox.create(dead_letters),
            None => UnboundedMailbox.create(),
        }
    }

    /// Runs the factory with the context of `cell`, the one getting the instance.
    pub(crate) fn new_actor(&self, cell: &Arc<ActorCell>) -> Result<Box<dyn Actor>, Failure> {
        (self.factory)(&mut ActorContext { cell })
    }
}

/// `org.apache.pekko.actor.ActorContext`, valid only inside the factory or a callback of the owning actor.
pub struct ActorContext<'a> {
    pub(crate) cell: &'a Arc<ActorCell>,
}

impl ActorContext<'_> {
    /// A reference to the actor this context belongs to (`self`).
    pub fn self_ref(&self) -> ActorRef {
        self.cell.self_ref()
    }

    /// `context.sender()`: the sender of `currentMessage`, `deadLetters` if there is none. In a lifecycle hook that can be an earlier
    /// message: one that failed, or the `Failed` of a child that was already handled.
    pub fn sender(&self) -> ActorRef {
        self.cell
            .current_sender()
            .unwrap_or_else(|| self.cell.system.dead_letters.clone())
    }

    /// `context.actorOf(props)`: a child with a generated name.
    pub fn actor_of(&mut self, props: Props) -> Result<ActorRef, crate::actor::ActorError> {
        self.cell.attach_child(props, None, false)
    }

    /// `context.actorOf(props, name)`.
    ///
    /// As with [`ActorSystem::actor_of_named`](crate::actor::system::ActorSystem::actor_of_named), an absent name cannot
    /// be written (Q-REF-14), where a name can:
    ///
    /// ```no_run
    /// # use rakka_actor::actor::props::{ActorContext, Props};
    /// # fn create(context: &mut ActorContext, props: Props) {
    /// let _ = context.actor_of_named(props, "kid");
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0308
    /// # use rakka_actor::actor::props::{ActorContext, Props};
    /// # fn create(context: &mut ActorContext, props: Props) {
    /// let _ = context.actor_of_named(props, None::<&str>);
    /// # }
    /// ```
    pub fn actor_of_named(
        &mut self,
        props: Props,
        name: &str,
    ) -> Result<ActorRef, crate::actor::ActorError> {
        self.cell.attach_child(props, Some(name), false)
    }

    /// `context.actorSelection(path)`: a relative path starts at this actor. Errors as
    /// [`ActorSystem::actor_selection`](crate::actor::system::ActorSystem::actor_selection) does.
    pub fn actor_selection(
        &self,
        path: &str,
    ) -> Result<crate::actor::selection::ActorSelection, crate::actor::NumberFormatError> {
        crate::actor::selection::ActorSelection::new(&self.cell.system, &self.self_ref(), path)
    }

    /// `context.child(name)`.
    pub fn child(&self, name: &str) -> Option<ActorRef> {
        self.cell.child(name)
    }

    /// `context.children`.
    pub fn children(&self) -> Vec<ActorRef> {
        self.cell.children()
    }

    /// `context.watch(actor)`: a `Terminated` message is delivered when `actor` terminates.
    ///
    /// Throws (`fault::throw`) `java.lang.IllegalStateException` if `actor` is watched with [`watch_with`](Self::watch_with).
    pub fn watch(&mut self, actor: &ActorRef) -> Result<(), WatchError> {
        self.cell.watch(actor, None)
    }

    /// `context.watchWith(actor, message)`: `message` is delivered through `receive`, as an ordinary message with `actor` as sender,
    /// when `actor` terminates. Watching oneself does nothing.
    ///
    /// Registering again is accepted only with an equal message; otherwise, or if `actor` is watched with [`watch`](Self::watch), it
    /// is refused and the first registration stays. Call
    /// [`unwatch`](Self::unwatch) first to change it.
    ///
    /// Equality is that of the concrete Rust type and value (`PartialEq`), which differs from Scala's `==`: `1_i32` and `1_i64`, or
    /// `"a"` and `String::from("a")`, are different messages, and a value that is not equal to itself (`NaN`) is never accepted twice.
    /// The text of the error shows `String` and `&str` messages by value and any other type by its Rust type name.
    pub fn watch_with<M: Any + PartialEq + Send + Sync>(
        &mut self,
        actor: &ActorRef,
        message: M,
    ) -> Result<(), WatchError> {
        self.cell
            .watch(actor, Some(CustomTermination::new(message)))
    }

    /// `context.unwatch(actor)`: no `Terminated` for `actor` is delivered after this returns.
    pub fn unwatch(&mut self, actor: &ActorRef) {
        self.cell.unwatch(actor);
    }

    /// `context.stop(actor)`.
    pub fn stop(&mut self, actor: &ActorRef) {
        self.cell.stop_actor(actor);
    }

    /// `context.become(behavior)`: `behavior` replaces the current one from the next message on. It gets the actor, whose
    /// type is `A`, and returns whether it handled the message, as [`Actor::receive`] does. A restart, like the actor's
    /// end, discards it.
    ///
    /// `A` is not checked here, because the context is not generic: when the behavior gets a message and the actor is not an
    /// `A`, the actor fails with [`WrongActorType`](crate::actor::WrongActorType), which its supervisor decides about.
    pub fn become_behavior<A: Actor>(
        &mut self,
        behavior: impl FnMut(&mut A, &mut ActorContext, &AnyMessage) -> Result<Handled, Failure>
        + Send
        + 'static,
    ) {
        self.cell.push_behavior(Behavior::of(behavior), true);
    }

    /// `context.become(behavior, discardOld = false)`: as [`become_behavior`](Self::become_behavior), keeping the current
    /// behavior below, for [`unbecome`](Self::unbecome) to return to.
    pub fn become_stacked<A: Actor>(
        &mut self,
        behavior: impl FnMut(&mut A, &mut ActorContext, &AnyMessage) -> Result<Handled, Failure>
        + Send
        + 'static,
    ) {
        self.cell.push_behavior(Behavior::of(behavior), false);
    }

    /// `context.unbecome()`: back to the behavior below the current one; with none below, to [`Actor::receive`].
    ///
    /// As in Pekko, a constructor that does this with nothing below fails the creation, and one that runs for a restart
    /// leaves the new instance running the `receive` of the instance it replaces.
    pub fn unbecome(&mut self) -> Result<(), UnbecomeError> {
        self.cell.pop_behavior()
    }

    /// `target.forward(msg)`: sends keeping the original sender.
    pub fn forward(&self, target: &ActorRef, msg: AnyMessage) {
        target.tell_any(msg, self.cell.current_sender());
    }
}
