# ADR-0002 — Native failure and supervision model
Status: accepted by the Owner on 2026-12-18 (Q-X-58 to Q-X-62, Q-MBX-24). It is the failure part of STR-003 (JVM/Rust adaptation) inside M0.1 and no implementation starts without a separate authorization. Source inspected at `6c73965c924c7ccad78cafaa07d07d7a951739e4`; Rust paths are relative to `crates/rakka-actor/src`, Pekko paths to `upstream/pekko/actor/src/main/scala/org/apache/pekko/actor` (v2.0.0).

## Context
Pekko First (Q-X-11) fixes the observable contract, not the JVM mechanism. Today an actor fails by unwinding with a `Throwable` (`actor/fault.rs:620`), hooks return nothing and `receive` returns `bool` (`actor/props.rs:54-142`), and deciders match JVM class names (`actor/supervision.rs:33-60`). In production there are 13 `throw` calls, 35 `catch_unwind` and 5 `resume_unwind`. There is no published release.

## Decision
| Topic | Decision | Id |
|---|---|---|
| Channel | A recoverable failure is a returned value in `receive`, behaviors, `unhandled`, lifecycle hooks, `SupervisorHooks` and fallible factories. `Handled` replaces `bool`. A panic is isolated at the cell boundary and is never a channel | Q-X-58 |
| Value | `Failure` with a non-exhaustive `FailureKind`; user errors enter with `?` | Q-X-59 |
| Panic | The default directive of `FailureKind::Panic` is Restart | Q-X-60 |
| JVM view | `Throwable` becomes crate-private; a private feature shows it to the oracle harness | Q-X-61 |
| Transition | The old trait lives beside the native one behind one bridge, removed before the first Typed supervision slice, the end of M1 or any release, whichever comes first | Q-X-62 |
| Stash | `StashError`, without a null envelope | Q-MBX-24 |

```rust
pub struct Failure(Arc<Inner>); // Clone, Send, Sync; does not implement Error
#[non_exhaustive]
pub enum FailureKind {
    Recoverable, Severe, Killed,
    Panic { message: Option<String> },
    DeathPact { dead: ActorRef },
    Initialization { actor: ActorRef, phase: InitializationPhase, cause: Failure },
}
#[non_exhaustive]
pub enum InitializationPhase { Creation, PreRestart { original: Failure }, PostRestart { original: Failure } }
impl<E: Error + Send + Sync + 'static> From<E> for Failure { /* Recoverable */ }
// Failure: kind(), downcast_ref::<E>(), as_error(), is_same(), severe(e), from_boxed(e)

#[must_use] pub enum Handled { Yes, No }
fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure>;
fn pre_restart(&mut self, ctx: &mut ActorContext, reason: &Failure, msg: Option<&AnyMessage>) -> Result<(), Failure>;
// pre_start, post_stop, post_restart and unhandled also return Result<(), Failure>
pub fn try_new<A: Actor>(f: impl Fn(&mut ActorContext) -> Result<A, Failure> + Send + Sync + 'static) -> Props;
pub type Decider = Arc<dyn Fn(&Failure) -> Directive + Send + Sync>; // SupervisorHooks::decide returns Result
```

## Representation
A compile-only prototype outside the repository (`rakka-pending-2026-12-18/str-003-native-failure/prototype`, rustc 1.100.0) accepted the proposed shape and refused ten negative controls. It was not run: there are no timings and no runtime evidence.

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
| `Initialization`, every phase | `ActorInitializationException` and its two subtypes | Stop | actor, cause, original failure |
| `Killed` | `ActorKilledException` | Stop | — |
| `DeathPact` | `DeathPactException` | Stop | dead actor |
| `Recoverable` | any other `Exception` | Restart | user error |
| `Severe` | a `Throwable` that is not an `Exception` | Escalate | user error |
| `Panic` | no counterpart; treated as a `RuntimeException` | Restart | message |

Custom deciders match `kind()` or `downcast_ref`, and matching `Initialization { .. }` covers its subtypes, as in Pekko. Deciders stay total: the directive Pekko applies where a decider is undefined (`FaultHandling.scala:371`) is written by the author. A decider that can fail is written as `SupervisorHooks::decide`; its failure is one of the supervisor, as today. The class-list helpers of AC-SUP-012 have no native form; that row decides its adaptation in its own slice.

A panic restarts the child, as today (`tests/classic_throwable_classification.rs:133`), and stops it under the stopping strategy, as today too. The bugs a Rust panic reports (index, arithmetic, absent value) are `RuntimeException` in Pekko and restart. Escalate was considered and rejected: one `unwrap` in a top-level actor would fail `/user` and end the whole system, as line 156 of that file shows for an `Error`, against the isolation behind Q-X-5. A strategy that wants to escalate matches `kind()`.

## What NonFatal does
- In Pekko it is behavior, not text: it decides whether a failure is supervised at all (`dungeon/FaultHandling.scala:353-359`). What it rejects leaves the actor and reaches the uncaught handler, which logs, exits the JVM or terminates the system (`ActorSystem.scala:875-900`).
- `InterruptedException` is a third route: supervised, but wrapped, and during creation it marks the actor as failed fatally (`ActorCell.scala:678`).
- It is independent of the decider: `AssertionError` is non-fatal and escalates; `InterruptedException` is fatal and is an `Exception`. `NoStackTrace` is another thing, and affects text and deciders that ask for it (Q-CELL-11).
- In rakka, `is_fatal` has no consumer in the runtime, but interruption is handled in `actor/cell.rs:956` and `:1133` and `actor/termination.rs:126`, and the scheduler stops closing on its own fatal list (`actor/scheduler.rs:541`, `:595`). These branches stay, reached only by a `Throwable`.
- There is no native kind for it: an abort, a stack overflow or exhausted memory ends the process and cannot be supervised (Q-SUP-6). `Severe` is not called fatal for that reason.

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
- JVM: the same event is rendered with Pekko class names and texts, only when the harness selects it through the private view. The choice changes text, never a decision.
- Both start from one renderer with two name tables, so a message is not written twice.

## Access to the JVM view
- The module is always compiled and private. The feature `__jvm-compat` only re-exports it, hidden from the documentation: exactly one `cfg` on it, so tests and applications run the same kernel and the feature changes no behavior.
- `rakka-actor` depends on itself as a dev-dependency with that feature. Integration tests and the parity example see the view with today's commands; an application does not (E0432). This changes `Cargo.toml`, which Q-X-61 authorizes for this purpose only.

## Stash
`stash()` returns `Result<(), StashError>` with `NoCurrentMessage` and `AlreadyStashed`; with `?` the second stash of a message reaches the supervisor and restarts by default, as in Pekko (`Stash.scala:181-186`). `unstash_all()` has no failure of its own over an unbounded deque. A context type that only exists inside `receive` was rejected: it changes 320 signatures and forbids stashing the failed message from `pre_restart`, which Pekko allows.

## Authorized divergences and recordings
Recordings are never edited: 491 recorded outputs name a JVM exception class and must replay unchanged. A divergence is a row of `cases/approved-differences.tsv` with its decision and the expected Rust output, beside the untouched recording. The only new one is the null envelope of Stash, approved by Q-MBX-24. An ordinary panic has no JVM recording.

## Consequences and rejected alternatives
- An ignored failure is a compiler lint, and errors are handled with `match` where Pekko uses `catch`.
- Rejected: keeping unwinding as the channel; a side channel `ctx.fail(e)`, which loses `?`; a direct breaking change, which does not fit the 400-line limit.
- Rejected: `try_*` methods in the same trait. Freeing the final names would touch 626 methods twice.
- Partly superseded: Q-SUP-7 (public form), Q-SUP-1 and Q-DW-5 (mechanism, not classification). Still open and limited to the JVM view: Q-SUP-4, Q-SUP-5, Q-SUP-19. Still open for Typed, with this model as a precedent: Q-T-CTX-3 and Q-T-SUP-1.
- Unchanged: Q-X-5, Q-X-8, Q-X-21, Q-SUP-6, Q-CELL-9, Q-CELL-10, Q-SCH-10, Q-DW-4, Q-SYS-2.

## References
[Principles](../architecture/principles.md), [decisions](../../decisions.md), [testing policy](../../testing-policy.md), [upstream](../../upstream.md).
