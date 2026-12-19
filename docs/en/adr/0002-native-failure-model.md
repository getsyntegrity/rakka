# ADR-0002 — Native failure and supervision model
Status: accepted by the Owner on 2026-12-18 (Q-X-58 to Q-X-62, Q-MBX-24). It is the failure part of STR-003 (JVM/Rust adaptation) inside M0.1 and no implementation starts without a separate authorization. Corrected the same day after an independent review, without changing any of the six decisions and amended by Q-X-63 to Q-X-67, Q-SUP-20, Q-SUP-21, Q-SCH-15 and Q-SCH-16. Source inspected at `6c73965c924c7ccad78cafaa07d07d7a951739e4`; Rust paths are relative to `crates/rakka-actor/src`, Pekko paths to `upstream/pekko/actor/src/main/scala/org/apache/pekko/actor` (v2.0.0).

## Context
Pekko First (Q-X-11) fixes the observable contract, not the JVM mechanism. Before STR-003 an actor failed by unwinding with a `Throwable` (`actor/fault.rs:620`), hooks returned nothing and `receive` returned `bool` (`actor/props.rs:54-142`), and deciders matched JVM class names (`actor/supervision.rs:33-60`). In production there were 13 `throw` calls, 35 `catch_unwind` and 5 `resume_unwind`. There is no published release.

## Decision
| Topic | Decision | Id |
|---|---|---|
| Channel | A recoverable failure is a returned value in `receive`, behaviors, `unhandled`, lifecycle hooks, `SupervisorHooks` and fallible factories. `Handled` replaces `bool`. A panic is isolated at the cell boundary and is never a channel | Q-X-58 |
| Value | `Failure` with a non-exhaustive `FailureKind`; user errors enter with `?` | Q-X-59 |
| Panic | The default directive of `FailureKind::Panic` is Restart | Q-X-60 |
| JVM view | Once the old trait is removed, `Throwable` does not exist in the default build. JVM names and texts live only in the oracle harness, and no native module depends on it | Q-X-61, Q-X-63, Q-X-64 |
| Transition | One `Actor` trait, changed in place in one coordinated refactoring of six blocks, without a second trait or a bridge. `Throwable` is gone before the first Typed supervision slice, the end of M1 or any release, whichever comes first. Plan: `architecture/failure-migration.md`. It replaces the two traits of Q-X-62 and the 35 slices of Q-X-67 | Q-X-62, Q-X-67, Q-X-69, Q-X-70 |
| Stash | `StashError`, without a null envelope | Q-MBX-24 |

```rust
pub struct Failure(Arc<Inner>); // Clone, Send, Sync; does not implement Error
#[non_exhaustive]
pub enum FailureKind {
    Recoverable, Unrecoverable, Killed,
    Panic { message: Option<String> },
    DeathPact { dead: ActorRef },
    Initialization { actor: ActorRef, phase: InitializationPhase, cause: Failure },
}
#[non_exhaustive]
pub enum InitializationPhase { Creation, PreRestart { original: Failure, message: Option<MessageType> }, PostRestart { original: Failure } }
pub struct MessageType(TypeId); // Copy, opaque, with is::<T>(): the type of the message, never the message
impl<E: Error + Send + Sync + 'static> From<E> for Failure { /* Recoverable */ }
// Failure: kind(), downcast_ref::<E>(), as_error(), is_same(), unrecoverable(e), from_boxed(e)

#[must_use] pub enum Handled { Yes, No }
fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure>;
fn pre_restart(&mut self, ctx: &mut ActorContext, reason: &Failure, msg: Option<&AnyMessage>) -> Result<(), Failure>;
// pre_start, post_stop, post_restart and unhandled also return Result<(), Failure>
pub fn try_new<A: Actor>(f: impl Fn(&mut ActorContext) -> Result<A, Failure> + Send + Sync + 'static) -> Props;
pub type Decider = Arc<dyn Fn(&Failure) -> Directive + Send + Sync>; // SupervisorHooks::decide returns Result
```

## Representation
A compile-only prototype outside the repository (`rakka-pending-2026-12-18/str-003-native-failure/prototype`, rustc 1.100.0) accepted the proposed shape and refused ten negative controls. It was not run: there are no timings and no runtime evidence. It predates `MessageType`, which has not been compiled.

| Question | Result |
|---|---|
| Generic `From` and `Error` on the same type | Exclusive (E0119). The generic `From` wins, because without it every error of another crate needs `map_err` (E0277) |
| Interoperability | `as_error()` gives a `source()` link and `Failure` converts into `Box<dyn Error + Send + Sync>`; a boxed error enters with `from_boxed`, not with `?` (E0277) |
| Downcasting | By exact type, also on the original failure of a restart; it does not look through wrappers, which a decider walks with `source()` |
| Ownership | User errors must be `Send + Sync + 'static`. Cloning shares one allocation, where `Throwable` copies the whole chain, and `is_same` gives the identity an escalation keeps |
| Size and allocation | One word; `Result<(), Failure>` is one word and `Result<Handled, Failure>` two. Two allocations when a non-empty error is raised, none on success |
| Associated error type, or `impl Trait` return | Refused: the cell cannot hold a `dyn Actor` (E0191, E0038) |

## Classification
| `FailureKind` | Pekko 2.0.0 | Default directive | Data kept |
|---|---|---|---|
| `Initialization`, every phase | `ActorInitializationException` and its two subtypes | Stop | actor, cause, original failure, and the type of the message in `PreRestart` |
| `Killed` | `ActorKilledException` | Stop | — |
| `DeathPact` | `DeathPactException` | Stop | dead actor |
| `Recoverable` | any other `Exception` | Restart | user error |
| `Unrecoverable` (Q-SUP-20): the default strategies do not cover it. Declared with `unrecoverable(e)`, never by `?`; the runtime uses it for its broken invariants | a `Throwable` that is not an `Exception` | Escalate, also under the stopping strategy | typed error |
| `Panic` | no counterpart; treated as a `RuntimeException` | Restart | message |

Custom deciders match `kind()` or `downcast_ref`, and matching `Initialization { .. }` covers its subtypes, as in Pekko. Deciders stay total: the directive Pekko applies where a decider is undefined (`FaultHandling.scala:371`) is written by the author. A decider that can fail is written as `SupervisorHooks::decide`; its failure is one of the supervisor, as today. The class-list helpers of AC-SUP-012 have no native form; that row decides its adaptation in its own slice.

Approved divergence (Q-SUP-22): in Pekko a user exception that extends `ActorInitializationException`, `ActorKilledException` or `DeathPactException` stops its actor under the default decider. A Rust error cannot extend a `FailureKind`, so a user error is always recoverable and the default decider restarts it; whoever wants the stop writes a decider. Two recordings show it, `cl-init-subtype-stops` and `cl-init-subtype-cause`, and they replay with the decider of their scenario, in the oracle harness. The native default decider is tested without it.

A panic restarts the child, as today (`tests/classic_throwable_classification.rs:133`), and stops it under the stopping strategy, as today too. The bugs a Rust panic reports (index, arithmetic, absent value) are `RuntimeException` in Pekko and restart. Escalate was considered and rejected: one `unwrap` in a top-level actor would fail `/user` and end the whole system, as line 156 of that file shows for an `Error`, against the isolation behind Q-X-5. A strategy that wants to escalate matches `kind()`.

A panic keeps only its text, when the payload is a `&str` or a `String`. Any other payload type is dropped, `message` is `None` and `downcast_ref` finds nothing: that is what the runtime does today (`actor/cell.rs:115-127`), so it is not a new divergence. The only payload read by type today is `Throwable`, the old channel that Q-X-58 and Q-X-62 replace. A failure that a decider must recognize by type is returned as an `Err`.

## Message of a failed pre_restart
- Pekko keeps the message in `PreRestartException`, but its text uses only the class of the message, or `None` without one (`Actor.scala:225-236`). `PostRestartException` names no message. The failure goes to the event stream and never to a decider (`dungeon/FaultHandling.scala:101-108`). Rakka writes the same text today from the type of the message (`actor/cell.rs:203-215`, `:1164-1179`) and does not keep the message (`actor/fault.rs:86`).
- Eight recordings contain that text: `mr-stop-throws`, `xp-pre-restart-original`, `rc-ctor-and-hook-fail`, `rt-class-in-restart`, `tc-pre-restart`, `he-pre-restart`, `ie-pre-restart` and `cm-hook-error-class`. Between them they name a string, `Kill`, `ReceiveTimeout`, `Failed` and no message. Without this data they could not replay.
- The minimum is therefore whether there was a message, and its type. `MessageType` holds the `TypeId` of the value inside the `Arc`, read when the hook fails. The message itself is not kept, as today: no recording reads it from the failure, and it would prolong the life of user data. In Pekko a subscriber can read it and it takes part in equality; that known difference is Q-SUP-10, still proposed, which this ADR neither answers nor widens.
- The JVM name table turns the known types into today's class names and any other into `?` (Q-CELL-6). The native table gives the Rust names of the same types and `?` for the rest, because a `dyn Any` carries no name. Every conversion between the two models carries this data, so the eight recordings replay unchanged at each slice.

## What NonFatal does
- In Pekko it is behavior, not text: it decides whether a failure is supervised at all (`dungeon/FaultHandling.scala:353-359`). What it rejects leaves the actor and reaches the uncaught handler, which logs, exits the JVM or terminates the system (`ActorSystem.scala:875-900`).
- `InterruptedException` is a third route: supervised, but wrapped, and during creation it marks the actor as failed fatally (`ActorCell.scala:678`).
- It is independent of the decider: `AssertionError` is non-fatal and escalates; `InterruptedException` is fatal and is an `Exception`. `NoStackTrace` is another thing, and affects text and deciders that ask for it (Q-CELL-11).
- In rakka, `is_fatal` has no consumer in the runtime, but interruption is handled in `actor/cell.rs:956` and `:1133` and `actor/termination.rs:126`, and the scheduler stops closing on its own fatal list (`actor/scheduler.rs:541`, `:595`). Only a `Throwable` reaches these branches and no production code raises an interruption, so they go with the old trait; there is no native variant for it (Q-X-65). A task that ends the closing of the scheduler says so with a value (Q-SCH-15), and the fatal list is removed (Q-SCH-16). `isFatal`, `isNonFatal` and `sneakyThrow` have no native form: they go with `Throwable`, AC-JAPI-005.3 becomes not applicable to the native model and its 78 recorded verdicts, which are not replay cases, are kept (Q-SUP-21).
- There is no native kind for it: an abort, a stack overflow or exhausted memory ends the process and cannot be supervised (Q-SUP-6). `Unrecoverable` is not a fatal error of the process: it only says who can repair the failure.

## Semantics that do not change
- An `Err` and an isolated panic enter the same path: suspend, report to the supervisor, keep the current message (`actor/cell.rs:914-958`).
- Escalation passes the very same failure (`:1328`); supervision keeps the perpetrator and the suspension counts.
- `pre_restart` fails: published, and the restart goes on. The factory or `post_restart` fails: failed fatally, the supervisor is told, `pre_restart` never runs again and a later Resume restarts (`:1345-1430`, `:1563`).
- `post_stop` fails: published, and termination completes (`:1600`). A strategy fails: the supervisor fails with it (`:1231`). A survivor cannot be restarted: published, and the others go on (`:1551`).
- Handling a failure fails: emergency stop, without asking the supervisor (`:962`).
- A chain of any length is dropped, shown and walked without a stack frame per link, also through user errors that hold a `Failure`. The prototype queues nested drops per thread, without `unsafe`, but does not prove it: runtime tests on a small stack must.
- Failures keep strong references to the actors they name, as today.

## Diagnostics
- Native: `Display` is the text of the error; events show its Rust type name before it; `source()` gives the rest. The text is not a stable contract: tests assert on `kind()` and types. No public item of `Failure` names a JVM class.
- JVM: the oracle harness writes the class names and texts of Pekko from the public values of the event. The runtime selects nothing and does not know the harness. An event therefore carries the failure and what was being done as data, and never only a sentence: today seven messages embed the class or the text of a failure (`actor/cell.rs:713-723`, `:964-968`, `:1132-1190`, `:1353`, `:1433`).
- Evidence: from values without JVM names, a model rewrites the 1538 failure texts of 274 recordings with no difference, and fails without the type of the message, the original failure or the causes. It is a diagnostic model of what can be represented, not proof of the behavior of the runtime: compatibility is declared complete only after the replay of the Rust runtime.

## Access to the JVM view
- The renderer lives entirely in the oracle harness (`examples/classic-parity`) and reads only public values. The feature `__jvm-compat`, the dev-dependency on the crate itself and the change to `Cargo.toml` that Q-X-61 authorized are not needed (Q-X-64).
- Condition of the Owner: the replay of the native runtime must prove that the public data is enough. If a slice finds data that is missing and must not be public, the question returns to them.
- Unit tests that compare internal scenarios with the oracle, such as those of the scheduler, write the expected names in the test.
- `Throwable` and `throw` no longer exist (B6). A signature takes a `Failure` only where criterion 4 of the removal allows it, and an error of its own domain elsewhere. The Java names of domain errors (`java_class`, `java_name`) are outside this model: a separate initiative migrates them before the first release, without blocking M1 (Q-X-66).

## Boundaries outside the actor callbacks
These boundaries carried a `Throwable` and are not actor callbacks. Each one now has its own error, decided by Q-SCH-15 to Q-SCH-17, Q-MBX-17, Q-DSP-13, Q-SYS-11 and Q-EVT-13 and built in B5.
- Scheduler: an internal task returns `ControlFlow<Failure>`. `Break(cause)` on `close()` releases the rest without running it, reports nothing and ends the close with `CloseError::Stopped(cause)`, which fails the termination with `TerminationError::SchedulerStopped`; a panic of a task is reported and the next one runs (Q-SCH-15). `close()` can also end with `CloseError::TimedOut`. There is no list of fatal classes and no rule for `SchedulerException` (Q-SCH-16, Q-SCH-17). A failure of the timer thread is reported and ends the thread. `CloseError::Stopped` has no producer in production until S-B1: it is the one exception to criterion 10 that Q-SCH-15 names. A `Break` of a due task outside `close()` is reported as the failure of that task, where Pekko only sets the interrupt flag; nothing produces it, and it is settled before S-B1.
- Dispatcher: the panic of a pool task is contained and dropped, as before the migration. Q-MBX-17 (a), which changes nothing, concerns what the queue of the user throws in a send or a turn: it is contained and reported. A dispatcher with fewer than zero inhabitants is `RuntimeError::DispatcherCorrupted`, reported and then a real panic.
- `ExecutionContext::execute` returns `Result<(), RejectedExecution>`, and `actor_of` fails with `ActorError::Rejected` (Q-DSP-13). The panic of a task is reported.
- Termination: `TerminationError` has one variant, `SchedulerStopped`, which production builds only after S-B1 (Q-SYS-12 (b)); a failed root guardian leaves `when_terminated` pending, as in Pekko; registering a callback after the end is `AlreadyTerminated` (Q-SYS-11).
- Event subscribers: the cause of an `ErrorEvent` is data, an `Option<Failure>`. What a subscriber panics with is contained where the runtime publishes.
- Loggers: the cause is a `&(dyn Error + 'static)` and `notify_log` returns `UnsupportedLogLevel` for an invalid level (Q-EVT-13).
- `ByteStringBuilder`: an ordinary panic, as an index or an assertion of Rust.

## Stash
`stash()` returns `Result<(), StashError>` with `NoCurrentMessage` and `AlreadyStashed`; with `?` the second stash of a message reaches the supervisor and restarts by default, as in Pekko (`Stash.scala:181-186`). `unstash_all()` has no failure of its own over an unbounded deque. A context type that only exists inside `receive` was rejected: it changes 320 signatures and forbids stashing the failed message from `pre_restart`, which Pekko allows. Of the earlier Q-MBX-23, part (a), the thrown failure, is superseded by Q-MBX-24. Part (b) stays in force for the text of `AlreadyStashed`: the format `Envelope(<message>,<sender>)` of Pekko, strings by value, standard types by their Rust name and `<message without text>` for any other.

## Authorized divergences and recordings
- The original Pekko recordings are immutable: none is edited, deleted or regenerated, whether its case is applicable or not. An ordinary panic has no JVM recording.
- Every applicable case must replay unchanged, including those whose recorded output names a JVM exception class (491 outputs, with the two of the next point). A divergence is a row of `cases/approved-differences.tsv` with its decision and the expected Rust output; the only one this model adds is the null envelope of Stash, approved by Q-MBX-24.
- Q-X-65 authorizes exactly two cases to leave the replay: `ie-create-restart` and `ie-create-resume`, because an interrupted creation has no native form. Each gets a row in `cases/not-applicable.tsv` beside its untouched recording; until that row exists, it replays as today. The other 16 interruption cases stay applicable.
- No other case becomes a divergence or not applicable without the authorization of the Owner.

## Consequences and rejected alternatives
- An ignored failure is a compiler lint, and errors are handled with `match` where Pekko uses `catch`.
- Rejected: keeping unwinding as the channel; a side channel `ctx.fail(e)`, which loses `?`. The direct breaking change, first rejected only for the 400-line limit, is the one adopted since Q-X-69 and Q-X-70.
- Rejected: `try_*` methods in the same trait. Freeing the final names would touch 626 methods twice.
- Q-SUP-1, partly superseded by Q-X-59 and Q-X-61: keeping `Throwable` and declaring hierarchies of class names as the model of an application. In force: the classification, its default directives and matching by subtype.
- Q-SUP-7, partly superseded by Q-X-59 and Q-X-61: the public constructors and accessors of `Throwable`. In force for `Failure`: private fields, the invariants of Q-SUP-1, cause chains and API tests from outside the crate.
- Q-DW-5, partly superseded by Q-X-59: the typed payload inside `Throwable`, and its part in equality, since `Failure` offers identity (`is_same`) and not equality by value. In force: the data, `dead` and the original failure. Each of these three applies in full until the slice that replaces its part, and its Owner answer is not edited.
- Still open and limited to the JVM view: Q-SUP-4, Q-SUP-5, Q-SUP-19. Still open and not limited to it: Q-SUP-10, whether a failure keeps the whole message. Still open for Typed, with this model as a precedent: Q-T-CTX-3 and Q-T-SUP-1.
- Unchanged: Q-X-5, Q-X-8, Q-X-21, Q-SUP-6, Q-CELL-9, Q-CELL-10, Q-DW-4, Q-SYS-2, and Q-SCH-10 except its mapping to `Throwable`, which Q-SCH-16 removes.

## References
[Principles](../architecture/principles.md), [decisions](../../decisions.md), [testing policy](../../testing-policy.md), [upstream](../../upstream.md).
