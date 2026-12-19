// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSelection.scala, ActorRefProvider.scala and ActorRef.scala (Apache-2.0).
//! `ActorSelection`: a path into the actor tree, looked up each time a message is sent through it.
//!
//! An element with `*` or `?` is a pattern over the names of the children. In a string path `?` starts the URI query, which is
//! dropped, so only `*` can be written there. Not ported yet: `resolveOne`, `actorSelection(ActorPath)` and `/temp`. A `#uid` that
//! is no number throws from `tell` in Pekko; here `try_tell` returns the error and `tell` reports it with `tracing`, delivering
//! nothing in both (Q-REF-8, authorized by the Owner).

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::path::split_name_and_uid;
use crate::actor::props::{ActorContext, ActorIdentity, AnyMessage, Identify};
use crate::actor::system::SystemInner;
use crate::actor::{
    ActorPath, ChildError, NumberFormatError, actor_path_extractor, relative_actor_path_elements,
};
use crate::dispatch::sysmsg::SystemMessage;
use crate::event::{DeadLetter, SuppressedDeadLetter};
use crate::util::glob_matches;

/// `SelectionPathElement`.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Element {
    /// `SelectChildName`
    Name(String),
    /// `SelectChildPattern`
    Pattern(String),
    /// `SelectParent`
    Parent,
}

impl Element {
    /// `toString`: the name or the pattern as written, `..` for the parent.
    fn text(&self) -> &str {
        match self {
            Element::Name(name) | Element::Pattern(name) => name,
            Element::Parent => "..",
        }
    }
}

/// `org.apache.pekko.actor.ActorSelection`, made by `actor_selection` of an [`ActorSystem`](crate::actor::system::ActorSystem) or
/// an [`ActorContext`]. Nothing is looked up until a message is sent. A message that reaches no actor becomes a [`DeadLetter`]
/// whose recipient is the selected path, or `deadLetters` for a URI of another system, unparseable text and anything under
/// `/deadLetters`; an [`Identify`] is answered with an [`ActorIdentity`] without a reference. A pattern reaches every child it
/// matches. After a single match a miss is addressed below that actor; after two or more it is silent, except that a walk
/// going on below `/deadLetters` still publishes its dead letter (only [`Identify`] stays unanswered).
#[derive(Clone)]
pub struct ActorSelection {
    system: Arc<SystemInner>,
    anchor: ActorRef,
    elements: Vec<Element>,
}

impl ActorSelection {
    /// `ActorRefFactory.actorSelection(path)`: a relative path starts at `lookup_root`, one that begins with `/` or is a URI of
    /// this system at the root guardian; a URI of another system, or text that is no path, selects under `deadLetters`.
    /// An out-of-range IPv4 octet embedded in an IPv6 literal is a `NumberFormatException`, and no selection.
    pub(crate) fn new(
        system: &Arc<SystemInner>,
        lookup_root: &ActorRef,
        path: &str,
    ) -> Result<Self, NumberFormatError> {
        let root = system.root_guardian();
        let dead_letters = system.dead_letters.clone();
        let (anchor, names) = if let Some(names) = relative_actor_path_elements(path)? {
            let absolute = names.first().is_some_and(String::is_empty);
            let anchor = if absolute { root } else { lookup_root.clone() };
            (anchor, names)
        } else if let Some((address, names)) = actor_path_extractor(path)? {
            let ours = address == *root.path().address();
            (if ours { root } else { dead_letters }, names)
        } else {
            (dead_letters, Vec::new())
        };
        Ok(Self::from_elements(system, anchor, names))
    }

    /// `ActorSelection(anchorRef, elements)`: empty elements are dropped.
    fn from_elements(
        system: &Arc<SystemInner>,
        anchor: ActorRef,
        names: impl IntoIterator<Item = String>,
    ) -> Self {
        let elements = names.into_iter().filter(|name| !name.is_empty());
        ActorSelection {
            system: system.clone(),
            anchor,
            elements: elements
                .map(|name| match name.as_str() {
                    _ if name.contains(['*', '?']) => Element::Pattern(name),
                    ".." => Element::Parent,
                    _ => Element::Name(name),
                })
                .collect(),
        }
    }

    /// `anchorPath`: the path of the actor the elements are walked from, with its uid.
    pub fn anchor_path(&self) -> &ActorPath {
        self.anchor.path()
    }

    /// `pathString`: the elements, each after a `/`; `/` when there is none.
    pub fn path_string(&self) -> String {
        format!("/{}", self.joined_elements())
    }

    /// `toSerializationFormat`: the anchor's path with its address and without uid, followed by the elements. A local anchor
    /// already prints the address of its system, which is all Pekko adds for an anchor with a cell.
    pub fn to_serialization_format(&self) -> String {
        let mut text = self.anchor.path().to_string();
        if !self.elements.is_empty() {
            // the text of a root ends in `/`
            if !text.ends_with('/') {
                text.push('/');
            }
            text.push_str(&self.joined_elements());
        }
        text
    }

    fn joined_elements(&self) -> String {
        let texts: Vec<&str> = self.elements.iter().map(Element::text).collect();
        texts.join("/")
    }

    /// `selection.tell(msg, sender)`; without a sender the receiver sees `deadLetters`.
    ///
    /// A `#uid` that is no number makes Pekko throw a `NumberFormatException` from `tell`. Here the message is then not
    /// delivered, no dead letter is published, and a `tracing` warning (target `rakka_actor::actor::selection`) reports the
    /// error; use [`ActorSelection::try_tell`] to receive the error and handle it (Q-REF-8).
    pub fn tell<M: std::any::Any + Send + Sync>(&self, msg: M, sender: Option<&ActorRef>) {
        self.tell_any(Arc::new(msg), sender.cloned());
    }

    /// Type-erased [`ActorSelection::tell`].
    pub fn tell_any(&self, msg: AnyMessage, sender: Option<ActorRef>) {
        if let Err(error) = self.try_tell_any(msg, sender) {
            self.report_malformed_uid(&error);
        }
    }

    /// Like [`ActorSelection::tell`], but returns the `NumberFormatException` of a `#uid` that is no `int` to the caller, who can
    /// recover from it (Q-REF-8). The error is what Pekko throws from `tell`; the selection itself is created without it, as the
    /// uid is read only when sending. A recipient that does not exist is no error: the message is a dead letter, as with `tell`.
    pub fn try_tell<M: std::any::Any + Send + Sync>(
        &self,
        msg: M,
        sender: Option<&ActorRef>,
    ) -> Result<(), NumberFormatError> {
        self.try_tell_any(Arc::new(msg), sender.cloned())
    }

    /// Type-erased [`ActorSelection::try_tell`].
    pub fn try_tell_any(
        &self,
        msg: AnyMessage,
        sender: Option<ActorRef>,
    ) -> Result<(), NumberFormatError> {
        // `deliverSelection`, depth first over a stack of its own: recursing would exhaust the thread's on a long path. A walk
        // is the actor it starts at, its first element, and whether a pattern before it matched two or more (a miss is then silent)
        let mut walks = vec![(self.anchor.clone(), 0, false)];
        'walks: while let Some((anchor, start, fanned_out)) = walks.pop() {
            let mut current = anchor.clone();
            for (index, element) in self.elements.iter().enumerate().skip(start) {
                // `deadLetters` is the one reference without a cell that a walk can stand on
                if current == self.system.dead_letters {
                    let (msg, sender) = (msg.clone(), sender.clone());
                    answer_not_found(&self.system, current, msg, sender, fanned_out);
                    continue 'walks;
                }
                let next = match element {
                    Element::Parent => self.parent_of(&current),
                    Element::Name(name) => self.child_of(&current, name)?,
                    Element::Pattern(pattern) => {
                        let mut matching = current.0.children();
                        matching.retain(|child| glob_matches(pattern, child.path().name()));
                        if !matching.is_empty() {
                            let fanned_out = fanned_out || matching.len() > 1;
                            // reversed, so the first match is popped, and walked to its end, first
                            let below = matching.into_iter().rev();
                            walks.extend(below.map(|child| (child, index + 1, fanned_out)));
                            continue 'walks;
                        }
                        None
                    }
                };
                let Some(next) = next else {
                    if !fanned_out {
                        // after a single match the recipient is below that match, not below the selection's anchor
                        let missed = self.empty_ref(&anchor, &self.elements[start..])?;
                        answer_not_found(&self.system, missed, msg.clone(), sender.clone(), false);
                    }
                    continue 'walks;
                };
                current = next;
            }
            current.tell_any(msg.clone(), sender.clone());
        }
        Ok(())
    }

    /// The `tracing` warning of `tell` for the error that [`ActorSelection::try_tell`] returns. Built only when sent, and
    /// only if a subscriber wants it.
    fn report_malformed_uid(&self, error: &NumberFormatError) {
        tracing::warn!(
            selection = %self.to_serialization_format(),
            error = %error,
            "actor selection with a malformed uid: the message is not delivered"
        );
    }

    /// `selection.forward(msg)`: sends with the sender of the message the context is processing (`deadLetters` if it has none).
    /// A malformed `#uid` is reported as with [`ActorSelection::tell`].
    pub fn forward(&self, msg: AnyMessage, context: &ActorContext) {
        self.tell_any(msg, Some(context.sender()));
    }

    /// Like [`ActorSelection::forward`], returning the error of a malformed `#uid` as [`ActorSelection::try_tell`] does.
    pub fn try_forward(
        &self,
        msg: AnyMessage,
        context: &ActorContext,
    ) -> Result<(), NumberFormatError> {
        self.try_tell_any(msg, Some(context.sender()))
    }

    fn parent_of(&self, actor: &ActorRef) -> Option<ActorRef> {
        // the root guardian is its own parent
        if *actor == self.system.root_guardian() {
            return Some(actor.clone());
        }
        actor.0.parent()
    }

    /// `getSingleChild`: `name#uid` reaches only that incarnation, uid 0 any. `Ok(None)` is a recipient that does not exist;
    /// a uid that is no number is an error, whether or not the child exists (Q-REF-8).
    fn child_of(
        &self,
        actor: &ActorRef,
        name: &str,
    ) -> Result<Option<ActorRef>, NumberFormatError> {
        if name == "deadLetters" && *actor == self.system.root_guardian() {
            return Ok(Some(self.system.dead_letters.clone()));
        }
        let (name, uid) = split_name_and_uid(name)?;
        let found = actor.0.single_child(name);
        Ok(found.filter(|child| uid == 0 || uid == child.path().uid()))
    }

    /// The `EmptyLocalActorRef` of a miss: the anchor's path followed by every element that was to be walked from it. Like
    /// `anchor.path / elements` it reads the `#uid` of each of them, so one that is no number is an error even though the miss
    /// would have been a dead letter (Q-REF-8).
    fn empty_ref(
        &self,
        anchor: &ActorRef,
        elements: &[Element],
    ) -> Result<ActorRef, NumberFormatError> {
        let mut path = anchor.path().clone();
        for element in elements {
            let name = element.text();
            path = match path.child(name) {
                Ok(child) => child,
                Err(ChildError::NumberFormat(error)) => return Err(error),
                Err(ChildError::IllegalArgument(_)) => path.new_child(name, 0),
            };
        }
        Ok(ActorRef(Arc::new_cyclic(|me| EmptyLocalActorRef {
            path,
            system: Arc::downgrade(&self.system),
            me: me.clone(),
        })))
    }
}

/// `equals`: the same anchor (path and uid) and the same elements; the system is not compared.
impl PartialEq for ActorSelection {
    fn eq(&self, other: &Self) -> bool {
        self.anchor == other.anchor && self.elements == other.elements
    }
}

impl Eq for ActorSelection {}

impl Hash for ActorSelection {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.anchor.hash(state);
        self.elements.hash(state);
    }
}

/// `toString`: `ActorSelection[Anchor(path#uid), Path(/elements)]`, without `#uid` when the anchor has none.
impl fmt::Display for ActorSelection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let anchor = self.anchor.path().to_serialization_format();
        let path = self.path_string();
        write!(f, "ActorSelection[Anchor({anchor}), Path({path})]")
    }
}

/// The same text as `Display`.
impl fmt::Debug for ActorSelection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// What `EmptyLocalActorRef` and `DeadLetterActorRef` do with a selection that ends at them: an `Identify` is answered with no
/// actor and no sender (not at all once the selection fanned out); anything else is a dead letter addressed to `recipient`,
/// published as a `SuppressedDeadLetter` instead of a `DeadLetter` if it is a `DeadLetterSuppression` (Q-REF-10).
fn answer_not_found(
    system: &SystemInner,
    recipient: ActorRef,
    msg: AnyMessage,
    sender: Option<ActorRef>,
    fanned_out: bool,
) {
    if fanned_out && msg.is::<Identify>() {
        return;
    }
    if let (Some(identify), Some(asker)) = (msg.downcast_ref::<Identify>(), &sender) {
        let identity = ActorIdentity {
            correlation_id: identify.message_id.clone(),
            actor_ref: None,
        };
        asker.tell_any(Arc::new(identity), None);
    } else {
        let sender = sender.unwrap_or_else(|| system.dead_letters.clone());
        if system.events.suppresses(&msg) {
            let suppressed = SuppressedDeadLetter {
                message: msg,
                sender,
                recipient,
            };
            system.events.publish_suppressed_dead_letter(suppressed);
        } else {
            // (without a sender Pekko throws on an `Identify`; here it is published: Q-REF-9, open)
            system.events.publish_dead_letter(DeadLetter {
                message: msg,
                sender,
                recipient,
            });
        }
    }
}

/// `EmptyLocalActorRef`: the recipient of a missed selection.
struct EmptyLocalActorRef {
    path: ActorPath,
    system: Weak<SystemInner>,
    me: Weak<EmptyLocalActorRef>,
}

impl InternalActorRef for EmptyLocalActorRef {
    fn java_class(&self) -> &'static str {
        "org.apache.pekko.actor.EmptyLocalActorRef"
    }

    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, msg: AnyMessage, sender: Option<ActorRef>) {
        let (Some(system), Some(me)) = (self.system.upgrade(), self.me.upgrade()) else {
            return;
        };
        // a `DeadLetter` is never published again (that would loop): of what is inside it, only an `Identify` is answered
        // and a suppressed message published as such (`specialHandle(d.message, d.sender)`)
        let (msg, sender) = match msg.downcast_ref::<DeadLetter>() {
            Some(dead)
                if dead.message.is::<Identify>() || system.events.suppresses(&dead.message) =>
            {
                (dead.message.clone(), Some(dead.sender.clone()))
            }
            Some(_) => return,
            None => (msg, sender),
        };
        answer_not_found(&system, ActorRef(me), msg, sender, false);
    }
    /// `sendSystemMessage` goes to `specialHandle`: a `Watch` of this reference is answered as already dead; an `Unwatch`
    /// and the rest do nothing.
    fn send_system(&self, msg: SystemMessage) {
        let (SystemMessage::Watch { watchee, watcher }, Some(me)) = (msg, self.me.upgrade()) else {
            return;
        };
        let me = ActorRef(me);
        if watchee == me && watcher != me {
            watcher.send_system(SystemMessage::DeathWatchNotification {
                actor: watchee,
                existence_confirmed: false,
                address_terminated: false,
            });
        }
    }
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod identity_tests;

#[cfg(test)]
mod tests {
    use crate::actor::failure::Failure;
    use crate::actor::props::Handled;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use crate::actor::props::{Actor, ActorContext, AnyMessage, Props};
    use crate::actor::system::ActorSystem;

    const WAIT: Duration = Duration::from_secs(10);
    /// Reports each string it receives; `"hold"` then parks its thread until the gate is signalled.
    struct Recorder(Sender<String>, Arc<Mutex<Receiver<()>>>);

    impl Actor for Recorder {
        fn receive(
            &mut self,
            ctx: &mut ActorContext,
            msg: &AnyMessage,
        ) -> Result<Handled, Failure> {
            let message = *msg.downcast_ref::<&str>().unwrap();
            let heard = format!("{} {message}", ctx.self_ref().path().name());
            self.0.send(heard).unwrap();
            if message == "hold" {
                self.1.lock().unwrap().recv_timeout(WAIT).unwrap();
            }
            Ok(Handled::Yes)
        }
    }

    /// A string path cannot carry `?` (it starts the URI query), so the elements are given directly, as `ActorSelection(ref, "b?")`
    /// does; Pekko 2.0.0 was probed through `actorSelection(ActorPath)`.
    #[test]
    fn a_question_mark_matches_exactly_one_character() {
        let system = ActorSystem::create("question").unwrap();
        let (heard, hears) = channel();
        let (_open, gate) = channel();
        let gate = Arc::new(Mutex::new(gate));
        let props = Props::new(move || Recorder(heard.clone(), gate.clone()));
        let names = ["b1", "b2", "b33"];
        let actors = names.map(|name| system.actor_of_named(props.clone(), name).unwrap());
        let select = |pattern: &str| {
            let names = ["user".to_owned(), pattern.to_owned()];
            super::ActorSelection::from_elements(&system.0, system.0.root_guardian(), names)
        };
        select("b?").tell("one", None);
        select("b??").tell("two", None);
        // a barrier: a wrong match would be heard before it
        for actor in &actors {
            actor.tell("end", None);
        }

        let next = |_| hears.recv_timeout(WAIT).unwrap();
        let mut received: Vec<String> = (0..6).map(next).collect();
        received.sort();
        let expected = ["b1 end", "b1 one", "b2 end", "b2 one", "b33 end", "b33 two"];
        assert_eq!(received, expected);
        let ended = system.terminate().wait(WAIT);
        ended.expect("terminated").expect("terminated normally");
    }

    #[test]
    fn a_child_that_has_not_started_is_found_and_has_a_parent() {
        let system = ActorSystem::create("unstarted").unwrap();
        let (open, gate) = channel();
        let gate = Arc::new(Mutex::new(gate));
        let (heard, hears) = channel();
        let props = Props::new(move || Recorder(heard.clone(), gate.clone()));
        let parent = system.actor_of_named(props.clone(), "p").unwrap();
        parent.tell("hold", None);
        let next = || hears.recv_timeout(WAIT).unwrap();
        assert_eq!(next(), "p hold");
        // the parent is parked, so it cannot process the `Supervise` that would start this child
        parent.attach_child_for_tests(props, "lazy").unwrap();

        let select = |path| system.actor_selection(path).unwrap();
        select("/user/p/lazy/..").tell("to-parent", None);
        select("/user/p/lazy").tell("to-child", None);
        open.send(()).unwrap();

        let mut released = [next(), next()];
        released.sort();
        assert_eq!(released, ["lazy to-child", "p to-parent"]);
        let ended = system.terminate().wait(WAIT);
        ended.expect("terminated").expect("terminated normally");
    }
}
