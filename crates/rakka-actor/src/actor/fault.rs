// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala and actor/src/main/scala/org/apache/pekko/japi/Throwables.scala (Apache-2.0).
//! Failures of actor code: the `Throwable` an actor "throws" and how the runtime reports it.
//! Rust has no checked exceptions, so an actor fails by unwinding with a [`Throwable`] payload
//! ([`throw`]) or with any ordinary panic, which is reported as a `java.lang.RuntimeException`.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use crate::actor::ActorRef;

/// The constructor arguments of a runtime exception that its class, message and cause do not already hold.
#[allow(dead_code)] // the runtime no longer raises an initialization failure as a `Throwable`; it goes with this file
#[derive(Clone)]
enum Payload {
    DeathPact {
        dead: ActorRef,
    },
    /// `ActorInitializationException` and its subtypes
    Initialization {
        actor: ActorRef,
        /// of the restart exceptions; shared, as it may itself be a restart exception with its own, to any length
        original_cause: Option<Arc<Throwable>>,
    },
}

/// Everything but what an original cause holds, which [`Throwable::eq`] compares without recursion.
impl PartialEq for Payload {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Payload::DeathPact { dead }, Payload::DeathPact { dead: other }) => dead == other,
            (
                Payload::Initialization {
                    actor,
                    original_cause,
                },
                Payload::Initialization {
                    actor: other_actor,
                    original_cause: other_cause,
                },
            ) => actor == other_actor && original_cause.is_some() == other_cause.is_some(),
            _ => false,
        }
    }
}

/// The original cause by its text (`toString`), so a chain of restarts does not nest.
impl fmt::Debug for Payload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Payload::DeathPact { dead } => f.debug_struct("DeathPact").field("dead", dead).finish(),
            Payload::Initialization {
                actor,
                original_cause,
            } => {
                let mut shown = f.debug_struct("Initialization");
                shown.field("actor", actor);
                if let Some(cause) = original_cause {
                    shown.field("original_cause", &cause.to_string());
                }
                shown.finish()
            }
        }
    }
}

/// A JVM exception as seen by Pekko: class name, optional message, optional cause and the superclasses deciders classify it by.
///
/// Classification is by subtype ([`is_a`](Throwable::is_a)). **A class that nobody declared anything about is an `Exception`**:
/// a user error needs no declaration. The superclasses are known only for the classes this runtime raises or names (see
/// `known_superclass`); for any other class, `java.lang` ones included, declare them with
/// [`with_superclasses`](Throwable::with_superclasses), e.g. `["java.lang.Error"]` for an error the default decider escalates.
///
/// **The hierarchy of a class the runtime knows is its own.** What is declared over such a class is ignored, whether it is
/// the class of the throwable or one of its declared superclasses: from the first known class on, only the runtime's
/// superclasses apply. For example a `PostRestartException` declared under `java.lang.Error` is still an
/// `ActorInitializationException` and not an `Error`. To classify differently, use another class name.
///
/// **The data of a runtime exception.** The exceptions the runtime raises also keep the constructor arguments Pekko
/// exposes, read by accessors that answer `None` for any other throwable: [`dead`](Throwable::dead),
/// [`actor`](Throwable::actor) and [`original_cause`](Throwable::original_cause), with the extractor
/// [`original_restart_cause`](Throwable::original_restart_cause). Only the runtime sets them (the constructors are
/// `private[pekko]`). Like the fields of a case class they take part in equality, so a `Throwable` built with the same
/// class and message as a runtime one is not equal to it; `Debug` prints them, an original cause by its text.
/// The references among them are **strong**, and nothing collects cycles: a `Throwable` that is kept keeps the cells of
/// the actors it names alive, and one that an actor's own cell holds for ever keeps that cell for ever.
/// `PreRestartException.messageOption` is **not** kept, although Pekko's equality compares it: two of them that differ
/// only in a message of the same class are equal here and not on the JVM.
///
/// A cause chain can be of any length: `Clone`, `PartialEq`, `Debug` and `Drop` walk it without a stack frame per cause. As
/// `PartialEq` is not derived, a `const Throwable` cannot be used as a pattern.
///
/// No field is public. A `Throwable` is built by [`new`](Throwable::new) or [`illegal_state`](Throwable::illegal_state)
/// and the `with_` methods, and read by
/// [`class`](Throwable::class), [`message`](Throwable::message), [`superclasses`](Throwable::superclasses) and
/// [`cause`](Throwable::cause). Its class cannot change once built. **Breaking change** with respect to the earlier public
/// fields: outside the crate a `Throwable` cannot be built by literal or destructured, and `thrown.class`, `thrown.message`
/// and `thrown.cause` become method calls; to give it another cause use [`with_cause`](Throwable::with_cause).
///
/// What compiles, the control of the three examples that must not:
///
/// ```
/// let mut thrown = rakka_actor::actor::fault::Throwable::new("a.B", None);
/// let _ = (thrown.class(), thrown.message(), thrown.cause());
/// thrown = thrown.with_cause(rakka_actor::actor::fault::Throwable::illegal_state("c"));
/// assert!(thrown.cause().is_some());
/// ```
///
/// A literal does not (the second line of each remaining example is what is refused):
///
/// ```compile_fail
/// use rakka_actor::actor::fault::Throwable;
/// let _ = Throwable { class: String::new(), message: None, superclasses: Vec::new(), cause: None };
/// ```
///
/// ```compile_fail
/// let thrown = rakka_actor::actor::fault::Throwable::new("a.B", None);
/// let _ = &thrown.class;
/// ```
///
/// ```compile_fail
/// let thrown = rakka_actor::actor::fault::Throwable::new("a.B", None);
/// let _ = &thrown.message;
/// ```
///
/// ```compile_fail
/// let mut thrown = rakka_actor::actor::fault::Throwable::new("a.B", None);
/// thrown.cause = None;
/// ```
pub struct Throwable {
    pub(crate) class: String,
    pub(crate) message: Option<String>,
    superclasses: Vec<String>,
    payload: Option<Box<Payload>>,
    pub(crate) cause: Option<Box<Throwable>>,
}

// Stated, as they were before a throwable could hold references: it is never changed through a shared reference, and what
// its references reach guards itself (the locks of a cell).
impl std::panic::UnwindSafe for Throwable {}
impl std::panic::RefUnwindSafe for Throwable {}

/// `scala.util.control.NoStackTrace`, a trait rather than a superclass: see [`has_no_stack_trace`].
const NO_STACK_TRACE: &str = "scala.util.control.NoStackTrace";

/// Whether the runtime's `class` has the [`NO_STACK_TRACE`] trait (`Actor.scala:177,281-284`; Q-CELL-11).
fn has_no_stack_trace(class: &str) -> bool {
    matches!(
        class,
        "org.apache.pekko.actor.ActorKilledException" | "org.apache.pekko.actor.DeathPactException"
    )
}

/// The direct superclass of a class this runtime raises or names, and of the roots of the categories (`Some(None)` for
/// `java.lang.Throwable`); `None` for any other class. Not a model of the JDK.
fn known_superclass(class: &str) -> Option<Option<&'static str>> {
    Some(Some(match class {
        "java.lang.Throwable" => return Some(None),
        "java.lang.RuntimeException" | "java.lang.ReflectiveOperationException" => {
            "java.lang.Exception"
        }
        "java.lang.Error"
        | "java.lang.Exception"
        | "org.apache.pekko.event.Logging$Error$NoCause$" => "java.lang.Throwable",
        "java.lang.InterruptedException" => "java.lang.Exception",
        "java.lang.IllegalStateException"
        | "java.lang.IllegalArgumentException"
        | "java.util.concurrent.RejectedExecutionException"
        | "org.apache.pekko.PekkoException" => "java.lang.RuntimeException",
        "java.lang.reflect.InvocationTargetException" => "java.lang.ReflectiveOperationException",
        "org.apache.pekko.ConfigurationException"
        | "org.apache.pekko.actor.ActorInitializationException"
        | "org.apache.pekko.actor.ActorKilledException"
        | "org.apache.pekko.actor.ActorInterruptedException"
        | "org.apache.pekko.actor.DeathPactException"
        | "org.apache.pekko.actor.InvalidActorNameException" => "org.apache.pekko.PekkoException",
        "org.apache.pekko.actor.PreRestartException"
        | "org.apache.pekko.actor.PostRestartException" => {
            "org.apache.pekko.actor.ActorInitializationException"
        }
        _ => return None,
    }))
}

/// As [`known_superclass`], with the default category: an unknown class is a direct subclass of `Exception`.
fn superclass_of(class: &str) -> Option<&'static str> {
    known_superclass(class).unwrap_or(Some("java.lang.Exception"))
}

/// What Scala's `NonFatal` rejects, with the subclasses the Java SE and Scala APIs document, so that those need no
/// declaration. Only [`is_fatal`](Throwable::is_fatal) reads it: deciders classify as before (Q-SUP-19).
const FATAL: &[&str] = &[
    "java.lang.VirtualMachineError",
    "java.lang.InternalError",
    "java.lang.OutOfMemoryError",
    "java.lang.StackOverflowError",
    "java.lang.UnknownError",
    "java.util.zip.ZipError",
    "java.lang.ThreadDeath",
    "java.lang.InterruptedException",
    "java.lang.LinkageError",
    "java.lang.BootstrapMethodError",
    "java.lang.ClassCircularityError",
    "java.lang.ClassFormatError",
    "java.lang.UnsupportedClassVersionError",
    "java.lang.reflect.GenericSignatureFormatError",
    "java.lang.ExceptionInInitializerError",
    "java.lang.IncompatibleClassChangeError",
    "java.lang.AbstractMethodError",
    "java.lang.IllegalAccessError",
    "java.lang.InstantiationError",
    "java.lang.NoSuchFieldError",
    "java.lang.NoSuchMethodError",
    "java.lang.NoClassDefFoundError",
    "java.lang.UnsatisfiedLinkError",
    "java.lang.VerifyError",
    "scala.util.control.ControlThrowable",
    "scala.util.control.BreakControl",
    "scala.runtime.NonLocalReturnControl",
];

impl Throwable {
    /// A throwable of `class` with an optional `message`.
    pub fn new(class: impl Into<String>, message: Option<&str>) -> Self {
        Throwable {
            class: class.into(),
            message: message.map(str::to_string),
            superclasses: Vec::new(),
            payload: None,
            cause: None,
        }
    }

    /// The JVM class name, e.g. `java.lang.IllegalStateException`.
    pub fn class(&self) -> &str {
        &self.class
    }

    /// `getMessage`; `None` when the exception has no message.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// `getCause`: what this exception wraps. Equality compares it too; [`Display`](fmt::Display), like `toString`, leaves it out.
    pub fn cause(&self) -> Option<&Throwable> {
        self.cause.as_deref()
    }

    /// What [`with_superclasses`](Throwable::with_superclasses) declared, nearest first, as stored; empty when nothing was
    /// declared. [`is_a`](Throwable::is_a), not this list, says what the throwable is: it adds what the runtime knows and
    /// ignores a declaration past a known class.
    pub fn superclasses(&self) -> &[String] {
        &self.superclasses
    }

    /// `DeathPactException.dead`: the watched actor whose `Terminated` was not handled; `None` for anything but the death
    /// pact the runtime raises.
    pub fn dead(&self) -> Option<&ActorRef> {
        match self.payload.as_deref()? {
            Payload::DeathPact { dead } => Some(dead),
            Payload::Initialization { .. } => None,
        }
    }

    /// `ActorInitializationException.getActor`, its subtypes `PreRestartException` and `PostRestartException` included;
    /// `None` for anything the runtime did not raise as one.
    pub fn actor(&self) -> Option<&ActorRef> {
        match self.payload.as_deref()? {
            Payload::Initialization { actor, .. } => Some(actor),
            Payload::DeathPact { .. } => None,
        }
    }

    /// `originalCause` of `PreRestartException` and `PostRestartException`: the failure that caused the restart; `None`
    /// for anything the runtime did not raise as one of them.
    pub fn original_cause(&self) -> Option<&Throwable> {
        match self.payload.as_deref()? {
            Payload::Initialization { original_cause, .. } => original_cause.as_deref(),
            Payload::DeathPact { .. } => None,
        }
    }

    /// `OriginalRestartException.unapply`: for a `PostRestartException`, the first failure behind it, found through the
    /// original causes that are themselves `PostRestartException`s; `None` for any other throwable.
    pub fn original_restart_cause(&self) -> Option<&Throwable> {
        const POST_RESTART: &str = "org.apache.pekko.actor.PostRestartException";
        if self.class != POST_RESTART {
            return None;
        }
        let mut found = self.original_cause()?;
        while found.class == POST_RESTART
            && let Some(earlier) = found.original_cause()
        {
            found = earlier;
        }
        Some(found)
    }

    /// The `actor` argument of the exception, set by the runtime when it raises one (`private[pekko]`).
    #[allow(dead_code)] // as `Payload`
    pub(crate) fn of_actor(mut self, actor: ActorRef) -> Self {
        self.payload = Some(Box::new(Payload::Initialization {
            actor,
            original_cause: None,
        }));
        self
    }

    /// The `actor` and `originalCause` arguments of `PreRestartException` and `PostRestartException`.
    #[allow(dead_code)] // as `Payload`
    pub(crate) fn of_restart(mut self, actor: ActorRef, original_cause: Throwable) -> Self {
        let original_cause = Some(Arc::new(original_cause));
        self.payload = Some(Box::new(Payload::Initialization {
            actor,
            original_cause,
        }));
        self
    }

    /// `DeathPactException(dead)`, which only the runtime builds (`private[pekko]`).
    #[allow(dead_code)] // as `Payload`
    pub(crate) fn death_pact(dead: ActorRef) -> Self {
        let message = format!("Monitored actor [{dead:?}] terminated");
        let mut thrown =
            Throwable::new("org.apache.pekko.actor.DeathPactException", Some(&message));
        thrown.payload = Some(Box::new(Payload::DeathPact { dead }));
        thrown
    }

    /// Whether this is a `java.lang.InterruptedException`. Only the exception means something here: the interrupt flag of
    /// a JVM thread, which Pekko sets again wherever it catches one, has no counterpart.
    pub(crate) fn is_interruption(&self) -> bool {
        self.is_a("java.lang.InterruptedException")
    }

    /// What a supervisor is told of `thrown`: an interruption goes wrapped in `ActorInterruptedException(cause)`, whose
    /// message is that of its cause; anything else goes as it is.
    #[allow(dead_code)] // as `Payload`
    pub(crate) fn reported_to_supervisor(thrown: Throwable) -> Throwable {
        if !thrown.is_interruption() {
            return thrown;
        }
        let class = "org.apache.pekko.actor.ActorInterruptedException";
        Throwable::new(class, thrown.message()).with_cause(thrown)
    }

    /// The same exception caused by `cause` (the constructor argument of the same name on the JVM).
    pub fn with_cause(mut self, cause: Throwable) -> Self {
        self.cause = Some(Box::new(cause));
        self
    }

    /// Declares the superclasses of this class, nearest first; what the last one extends follows from it, by the same rules as
    /// for a class (an unknown one is an `Exception`). Replaces an earlier declaration; an empty one declares nothing.
    /// The declaration is stored as given (equality and `Debug` see it), but [`is_a`](Throwable::is_a) does not follow it
    /// past a class the runtime knows.
    pub fn with_superclasses<S: Into<String>>(
        mut self,
        superclasses: impl IntoIterator<Item = S>,
    ) -> Self {
        self.superclasses = superclasses.into_iter().map(Into::into).collect();
        self
    }

    /// `isInstanceOf`: whether `class` (a fully qualified name) is the class of this throwable or one of its superclasses.
    ///
    /// Interfaces are not modelled, with one exception: `ActorKilledException` and `DeathPactException`, and what is
    /// declared under them, are also `scala.util.control.NoStackTrace` (Q-CELL-11). A class that declares that name with
    /// [`with_superclasses`](Throwable::with_superclasses) is one too, as for any other name.
    pub fn is_a(&self, class: &str) -> bool {
        let declared = std::iter::once(&self.class)
            .chain(&self.superclasses)
            .map(String::as_str);
        let mut furthest = self.class.as_str();
        for name in declared {
            if name == class || class == NO_STACK_TRACE && has_no_stack_trace(name) {
                return true;
            }
            furthest = name;
            if known_superclass(name).is_some() {
                break; // its own superclasses apply, not the declared ones
            }
        }
        std::iter::successors(superclass_of(furthest), |c| superclass_of(c)).any(|c| c == class)
    }

    /// `japi.Throwables.isFatal` (`Throwables.scala:36-42`).
    pub fn is_fatal(&self) -> bool {
        FATAL.iter().any(|class| self.is_a(class))
    }

    /// `japi.Throwables.isNonFatal`: what Scala's `NonFatal` catches.
    pub fn is_non_fatal(&self) -> bool {
        !self.is_fatal()
    }

    /// `new IllegalStateException(message)`.
    pub fn illegal_state(message: &str) -> Self {
        Throwable::new("java.lang.IllegalStateException", Some(message))
    }

    /// This throwable, its cause, the cause of that one and so on.
    fn chain(&self) -> impl Iterator<Item = &Throwable> {
        std::iter::successors(Some(self), |link| link.cause.as_deref())
    }

    /// The original cause this link alone holds.
    fn shared_original_cause(&self) -> Option<&Arc<Throwable>> {
        match self.payload.as_deref()? {
            Payload::Initialization { original_cause, .. } => original_cause.as_ref(),
            Payload::DeathPact { .. } => None,
        }
    }

    /// Moves what this link holds of other throwables, and nobody else holds, to `detached`.
    fn detach_into(&mut self, detached: &mut Vec<Throwable>) {
        if let Some(cause) = self.cause.take() {
            detached.push(*cause);
        }
        if let Some(Payload::Initialization { original_cause, .. }) = self.payload.as_deref_mut()
            && let Some(last) = original_cause.take().and_then(Arc::into_inner)
        {
            detached.push(last);
        }
    }

    /// A copy of this link alone, caused by `cause`.
    fn link_caused_by(&self, cause: Option<Box<Throwable>>) -> Throwable {
        Throwable {
            class: self.class.clone(),
            message: self.message.clone(),
            superclasses: self.superclasses.clone(),
            payload: self.payload.clone(),
            cause,
        }
    }

    /// `{:#?}` as `#[derive(Debug)]` writes it: each cause sits eight spaces to the right of what it causes.
    fn fmt_indented(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (mut link, mut depth) = (self, 0);
        loop {
            // no `..`: a new field must be printed here, so it does not compile until it is
            let Throwable {
                class,
                message,
                superclasses,
                payload,
                cause,
            } = link;
            let pad = 8 * depth;
            f.write_str("Throwable {\n")?;
            indent(f, pad)?;
            writeln!(f, "    class: {class:?},")?;
            indent(f, pad)?;
            match message {
                Some(message) => {
                    f.write_str("    message: Some(\n")?;
                    indent(f, pad)?;
                    writeln!(f, "        {message:?},")?;
                    indent(f, pad)?;
                    f.write_str("    ),\n")?;
                }
                None => f.write_str("    message: None,\n")?,
            }
            indent(f, pad)?;
            if superclasses.is_empty() {
                f.write_str("    superclasses: [],\n")?;
            } else {
                f.write_str("    superclasses: [\n")?;
                for superclass in superclasses {
                    indent(f, pad)?;
                    writeln!(f, "        {superclass:?},")?;
                }
                indent(f, pad)?;
                f.write_str("    ],\n")?;
            }
            if let Some(payload) = payload {
                indent(f, pad)?;
                writeln!(f, "    payload: {payload:?},")?; // on one line; absent for what has none
            }
            indent(f, pad)?;
            let Some(cause) = cause else {
                f.write_str("    cause: None,\n")?;
                break;
            };
            f.write_str("    cause: Some(\n")?;
            indent(f, pad + 8)?;
            (link, depth) = (cause, depth + 1);
        }
        for outer in (0..depth).rev() {
            indent(f, 8 * outer + 8)?;
            f.write_str("},\n")?;
            indent(f, 8 * outer + 4)?;
            f.write_str("),\n")?;
        }
        f.write_str("}")
    }
}

/// `width` spaces. A format width cannot do it: it is limited to `u16::MAX`.
fn indent(f: &mut fmt::Formatter<'_>, mut width: usize) -> fmt::Result {
    const SPACES: &str = "                                                                ";
    while width > 0 {
        let some = width.min(SPACES.len());
        f.write_str(&SPACES[..some])?;
        width -= some;
    }
    Ok(())
}

impl Drop for Throwable {
    /// Unlinks the causes and original causes one by one: each is dropped when it no longer holds one of its own.
    fn drop(&mut self) {
        let mut detached = Vec::new();
        self.detach_into(&mut detached);
        while let Some(mut link) = detached.pop() {
            link.detach_into(&mut detached);
        }
    }
}

impl Clone for Throwable {
    fn clone(&self) -> Self {
        // built from the innermost cause outwards
        let causes: Vec<&Throwable> = self.chain().skip(1).collect();
        let cause = causes.into_iter().rev().fold(None, |cause, link| {
            Some(Box::new(link.link_caused_by(cause)))
        });
        self.link_caused_by(cause)
    }
}

impl PartialEq for Throwable {
    /// Chains of the same length whose classes, messages, declared superclasses and runtime data match link by link.
    fn eq(&self, other: &Self) -> bool {
        // no `..`: a new field must be compared here, so it does not compile until it is. The causes are the rest of the chain.
        type Own<'a> = (
            &'a String,
            &'a Option<String>,
            &'a Vec<String>,
            &'a Option<Box<Payload>>,
        );
        fn own_fields(link: &Throwable) -> Own<'_> {
            let Throwable {
                class,
                message,
                superclasses,
                payload,
                cause: _,
            } = link;
            (class, message, superclasses, payload)
        }
        // chains still to compare, and the pairs of shared original causes that have been queued
        let mut pending = vec![(self, other)];
        let mut queued = HashSet::new();
        while let Some((left, right)) = pending.pop() {
            let own = left.chain().map(own_fields);
            if !own.eq(right.chain().map(own_fields)) {
                return false;
            }
            for (left, right) in left.chain().zip(right.chain()) {
                // equal `own_fields` say that both have an original cause or neither does
                if let Some(left) = left.shared_original_cause()
                    && let Some(right) = right.shared_original_cause()
                    && !Arc::ptr_eq(left, right)
                    && queued.insert((Arc::as_ptr(left), Arc::as_ptr(right)))
                {
                    pending.push((left, right));
                }
            }
        }
        true
    }
}

impl Eq for Throwable {}

impl fmt::Debug for Throwable {
    /// The text of `#[derive(Debug)]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            return self.fmt_indented(f);
        }
        let mut open_causes = 0;
        for link in self.chain() {
            let Throwable {
                class,
                message,
                superclasses,
                payload,
                cause,
            } = link; // no `..`, as in `fmt_indented`
            write!(
                f,
                "Throwable {{ class: {class:?}, message: {message:?}, superclasses: {superclasses:?}, "
            )?;
            if let Some(payload) = payload {
                write!(f, "payload: {payload:?}, ")?;
            }
            f.write_str("cause: ")?;
            if cause.is_some() {
                f.write_str("Some(")?;
                open_causes += 1;
            }
        }
        f.write_str("None }")?;
        for _ in 0..open_causes {
            f.write_str(") }")?;
        }
        Ok(())
    }
}

impl fmt::Display for Throwable {
    /// `reason.getClass.getName` plus `": message"` when there is one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.message {
            Some(m) => write!(f, "{}: {m}", self.class),
            None => f.write_str(&self.class),
        }
    }
}

/// Until it is removed, what old code throws is the user error of a [`Failure`](crate::actor::failure::Failure).
impl std::error::Error for Throwable {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause().map(|cause| cause as _)
    }
}

/// `throw t`: unwinds the current actor callback without invoking the panic hook (nothing is printed).
pub fn throw(t: Throwable) -> ! {
    std::panic::resume_unwind(Box::new(t))
}

#[cfg(test)]
mod tests {
    use super::Throwable;

    /// The standard derives on a type of the same shape and name: the output users have been seeing.
    mod derived {
        #[allow(dead_code)] // read only by the derived `Debug`
        #[derive(Debug)]
        pub struct Throwable {
            pub class: String,
            pub message: Option<String>,
            pub superclasses: Vec<String>,
            pub cause: Option<Box<Throwable>>,
        }
    }

    fn as_derived(t: &Throwable) -> derived::Throwable {
        derived::Throwable {
            class: t.class.clone(),
            message: t.message.clone(),
            superclasses: t.superclasses.clone(),
            cause: t.cause.as_deref().map(|c| Box::new(as_derived(c))),
        }
    }

    fn three_links() -> Throwable {
        Throwable::new("a.B", Some("say \"x\"\n")).with_cause(
            Throwable::new("c.D", None)
                .with_superclasses(["g.H", "java.lang.Error"])
                .with_cause(Throwable::new("e.F", Some(""))),
        )
    }

    #[test]
    fn debug_matches_the_standard_derive_at_any_depth_and_indentation() {
        for t in [Throwable::new("A", None), three_links()] {
            let mirror = as_derived(&t);
            assert_eq!(format!("{t:?}"), format!("{mirror:?}"));
            assert_eq!(format!("{t:#?}"), format!("{mirror:#?}"));
            assert_eq!(format!("{t:>40.2?}"), format!("{mirror:>40.2?}"));
            // inside another value, which indents what it holds
            assert_eq!(
                format!("{:#?}", [Some(&t)]),
                format!("{:#?}", [Some(&mirror)])
            );
        }
    }

    #[test]
    fn debug_stops_at_the_first_error_of_the_writer() {
        use std::fmt::Write;
        /// Accepts `left` bytes, then fails and counts how often it is asked again.
        struct Short {
            left: usize,
            refused: usize,
        }
        impl Write for Short {
            fn write_str(&mut self, text: &str) -> std::fmt::Result {
                match self.left.checked_sub(text.len()) {
                    Some(left) if self.refused == 0 => {
                        self.left = left;
                        Ok(())
                    }
                    _ => {
                        self.refused += 1;
                        Err(std::fmt::Error)
                    }
                }
            }
        }
        let t = three_links();
        for alternate in [false, true] {
            let whole = if alternate {
                format!("{t:#?}")
            } else {
                format!("{t:?}")
            };
            for left in 0..whole.len() {
                let mut short = Short { left, refused: 0 };
                let written = if alternate {
                    write!(short, "{t:#?}")
                } else {
                    write!(short, "{t:?}")
                };
                assert!(written.is_err(), "{left}");
                assert_eq!(short.refused, 1, "{left}");
            }
        }
    }

    #[test]
    fn equality_compares_every_link_and_a_clone_is_equal_but_separate() {
        let t = three_links();
        let mut copy = t.clone();
        assert_eq!(copy, t);
        let innermost = copy.cause.as_mut().unwrap().cause.as_mut().unwrap();
        innermost.message = None;
        assert_ne!(copy, t);
        assert_eq!(t, three_links());

        let mut other_class = three_links();
        other_class.class = "z".into();
        assert_ne!(other_class, t);

        let mut shorter = three_links();
        shorter.cause.as_mut().unwrap().cause = None;
        assert_ne!(shorter, t);
        assert_ne!(t, shorter);
    }

    /// `restarts` failed restarts after a first failure with the message `root`, each the original cause of the next, whose
    /// `postRestart` threw what `thrown` makes of it.
    fn failed_restarts(
        restarts: usize,
        root: &str,
        thrown: impl Fn(&Throwable) -> Throwable,
    ) -> Throwable {
        let actor = crate::dispatch::test_support::recorder("pekko://t/user/a").1;
        (0..restarts).fold(Throwable::new("E", Some(root)), |original, _| {
            Throwable::new("org.apache.pekko.actor.PostRestartException", None)
                .with_cause(thrown(&original))
                .of_restart(actor.clone(), original)
        })
    }

    /// A stack overflow aborts the test run: an original cause must not cost a stack frame.
    #[test]
    fn a_long_chain_of_failed_restarts_is_walked_without_recursion() {
        let on_a_small_stack = std::thread::Builder::new().stack_size(128 << 10);
        let scenario = || {
            let chain = |restarts, root| {
                failed_restarts(restarts, root, |_| Throwable::illegal_state("again"))
            };
            let one = chain(100_000, "root");
            assert!(one == chain(100_000, "root"));
            assert!(one != chain(100_000, "toor"));
            assert!(one != chain(99_999, "root"));
            assert!(one.clone() == one);
            let first = one.original_restart_cause().unwrap();
            assert_eq!(first.message(), Some("root"));
            // the original cause is shown by its text alone
            assert!(format!("{one:?}{one:#?}").len() < 2_000);
        };
        on_a_small_stack.spawn(scenario).unwrap().join().unwrap();
    }

    /// A `postRestart` that wraps the failure it was given refers to it twice: comparing must visit it once, not 2^60 times.
    #[test]
    fn an_original_cause_referred_to_twice_is_compared_once() {
        let wrapping = |root| {
            failed_restarts(60, root, |original| {
                Throwable::illegal_state("again").with_cause(original.clone())
            })
        };
        assert!(wrapping("root") == wrapping("root"));
        assert!(wrapping("root") != wrapping("toor"));
    }

    #[test]
    fn an_undeclared_class_is_an_exception_and_the_classes_of_the_runtime_keep_their_parents() {
        let user = Throwable::new("com.example.Failure", None);
        assert!(user.is_a("com.example.Failure"));
        assert!(user.is_a("java.lang.Exception") && user.is_a("java.lang.Throwable"));
        assert!(!user.is_a("java.lang.RuntimeException") && !user.is_a("java.lang.Error"));

        let state = Throwable::illegal_state("x");
        for parent in [
            "java.lang.RuntimeException",
            "java.lang.Exception",
            "java.lang.Throwable",
        ] {
            assert!(state.is_a(parent), "{parent}");
        }
        assert!(!state.is_a("java.lang.IllegalArgumentException"));

        for root in ["java.lang.Error", "java.lang.Throwable"] {
            let thrown = Throwable::new(root, None);
            assert!(thrown.is_a("java.lang.Throwable"), "{root}");
            assert!(!thrown.is_a("java.lang.Exception"), "{root}");
        }

        let post = Throwable::new("org.apache.pekko.actor.PostRestartException", None);
        for parent in [
            "org.apache.pekko.actor.ActorInitializationException",
            "org.apache.pekko.PekkoException",
            "java.lang.RuntimeException",
        ] {
            assert!(post.is_a(parent), "{parent}");
        }
    }

    #[test]
    fn declared_superclasses_replace_the_default_and_continue_from_the_last_one() {
        let nested = Throwable::new("a.Child", None)
            .with_superclasses(["a.Parent", "java.lang.IllegalArgumentException"]);
        for parent in [
            "a.Child",
            "a.Parent",
            "java.lang.IllegalArgumentException",
            "java.lang.RuntimeException",
            "java.lang.Exception",
        ] {
            assert!(nested.is_a(parent), "{parent}");
        }
        assert!(!nested.is_a("a.Other"));

        let error =
            Throwable::new("java.lang.AssertionError", None).with_superclasses(["java.lang.Error"]);
        assert!(error.is_a("java.lang.Error") && !error.is_a("java.lang.Exception"));

        // a user superclass that says nothing more is itself an exception
        let open = Throwable::new("a.Child", None).with_superclasses(["a.Parent"]);
        assert!(open.is_a("java.lang.Exception"));

        // declaring nothing leaves the default of the class
        let none = Throwable::new("java.lang.Error", None).with_superclasses::<&str>([]);
        assert!(!none.is_a("java.lang.Exception"));
    }

    #[test]
    fn declared_superclasses_survive_a_clone_and_take_part_in_equality_and_debug() {
        let plain = Throwable::new("a.Child", None);
        let declared = plain.clone().with_superclasses(["java.lang.Error"]);
        assert_ne!(declared, plain);
        assert_eq!(declared.clone(), declared);
        assert!(declared.clone().is_a("java.lang.Error"));
        assert!(format!("{declared:?}").contains(r#"superclasses: ["java.lang.Error"]"#));
        // the declaration is not part of the text, as on the JVM
        assert_eq!(declared.to_string(), plain.to_string());
        let outer = Throwable::illegal_state("outer").with_cause(declared);
        let cause = outer.clone().cause.take().unwrap();
        assert!(cause.is_a("java.lang.Error"));
    }

    /// Q-CELL-11: `ActorKilledException` and `DeathPactException` are `NoStackTrace` (`Actor.scala:177,281-284`).
    #[test]
    fn the_kill_and_the_death_pact_are_no_stack_traces_beside_their_superclasses() {
        const TRAIT: &str = "scala.util.control.NoStackTrace";
        let actor = |name: &str| format!("org.apache.pekko.actor.{name}");
        for name in ["ActorKilledException", "DeathPactException"] {
            let own = Throwable::new(actor(name), None);
            let derived =
                Throwable::new("a.Child", None).with_superclasses(["a.Parent".into(), actor(name)]);
            for thrown in [own, derived] {
                for class in [
                    TRAIT,
                    &actor(name),
                    "org.apache.pekko.PekkoException",
                    "java.lang.RuntimeException",
                ] {
                    assert!(thrown.is_a(class), "{thrown} {class}");
                }
                assert!(!thrown.is_a("java.lang.Error"), "{thrown}");
            }
        }
        for name in [
            "ActorInitializationException",
            "PostRestartException",
            "ActorInterruptedException",
        ] {
            assert!(!Throwable::new(actor(name), None).is_a(TRAIT), "{name}");
        }
        assert!(!Throwable::new("org.apache.pekko.PekkoException", None).is_a(TRAIT));
        assert!(!Throwable::illegal_state("x").is_a(TRAIT));

        // a declared name counts as before, up to the first class the runtime knows
        let user = Throwable::new("a.Quiet", None).with_superclasses([TRAIT]);
        assert!(user.is_a(TRAIT) && user.is_a("java.lang.Exception"));
        let behind = Throwable::new("a.Quiet", None)
            .with_superclasses(["java.lang.RuntimeException", TRAIT]);
        assert!(!behind.is_a(TRAIT));
    }

    /// `Throwable.toString` leaves the cause out; equality of the Rust value does not.
    #[test]
    fn a_cause_changes_equality_but_not_the_text() {
        let plain = Throwable::illegal_state("outer");
        let caused = plain.clone().with_cause(Throwable::illegal_state("inner"));
        assert_eq!(caused.to_string(), "java.lang.IllegalStateException: outer");
        assert_ne!(caused, plain);
        assert_eq!(
            caused.cause.as_deref(),
            Some(&Throwable::illegal_state("inner"))
        );
    }
}
