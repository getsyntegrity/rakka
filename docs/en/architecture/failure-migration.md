# STR-003 — Migration to the native failure model
Status: implemented as one coordinated refactoring in six blocks, authorized by the Owner on 2026-12-18 (Q-X-69, Q-X-70, [ADR-0002](../adr/0002-native-failure-model.md)). Q-X-70 replaces the execution of Q-X-62 and the baseline of 35 slices of Q-X-67. It is part of the M1 critical path, not a separate initiative. Counted on `6c73965c924c7ccad78cafaa07d07d7a951739e4` with text searches.

## Goal
Remove the exception semantics of the JVM, not rename `Throwable` to `Failure`. `Failure` is only for the execution and the supervision of actors. Every other boundary returns an error of its own domain, and a panic is never a substitute for a returned error.

## Inventory
Every production line that names `Throwable` and every call to the other three mechanisms are in [the inventory](../../inventory/native-failure-inventory.tsv), grouped by slice, domain and target.

| Mechanism | Production | Unit tests | Integration tests | Examples |
|---|---|---|---|---|
| Lines with `Throwable`, imports included | 173 | 204 | 312 | 91 |
| `throw` | 13 | 36 | 88 | 28 |
| `catch_unwind` | 35 | 12 | 4 | 6 |
| `resume_unwind` or `panic_any` | 5 | 3 | 11 | 5 |

- Counting rule of the TSV: outside comments, test files and test modules, `reference` counts each line that names `Throwable` once, imports included (`WITH-FILE`), and the other three columns count the calls. Its totals are the column "Production".
- The TSV therefore omits the lines outside `actor/fault.rs` that decide by JVM class without naming the type. These are all of them, with the slice that replaces each one: NF-5 `actor/supervision.rs:39-53`; NF-8 `actor/cell.rs:219`, `:223`, `:238`, `:716`; NF-11 `actor/termination.rs:126`; NF-13 `actor/scheduler.rs:541`, `:545` and the list at `:595`; removal, `actor/cell.rs:714`, `:1133`. Criterion 3 of the acceptance covers them.
- `rakka-actor-typed` has none of them.
- `catch_unwind` is 35, as ADR-0002 says. A later count of 34 came from a filter that cut `dispatch/dispatcher.rs` at its first test-only item and lost line 217.
- None of the 35 exists only to catch a `throw` of the runtime: 24 contain code of the user or a task, 3 guard the drop of a value and 8 finish a cleanup. All stay; what goes is the search for a `Throwable` in the payload.
- Of the 5 `resume_unwind`, 4 continue the panic of a cleanup and stay. The fifth is `throw`.

## Domains
| Domain | Today | Target |
|---|---|---|
| Execution and supervision of actors | hooks, `Props`, deciders, `SupervisorHooks`, system messages, cell state | `Failure` |
| Logging | `LoggingAdapter`, `MarkerLoggingAdapter` | a cause to print, `&(dyn Error + 'static)`; a `Failure` enters through `as_error()` |
| Error events | a cause and a sentence that may contain a class name | the cause and what the runtime was doing, as data |
| Scheduler | `close()`, internal tasks, receive timeout | typed errors of refusal and of closing; the panic of a task is reported |
| Dispatcher and user queues | pool tasks, queue failures, corrupted dispatcher | a pool task is contained and dropped, a user queue is contained and reported; the broken invariant is reported and then an ordinary `panic!` |
| `ExecutionContext` | `Result<(), Throwable>` | typed refusal of the executor |
| Termination | `TerminationFuture`, late callbacks | typed termination error |
| Actor context and system creation | `watch`, `unbecome`, `actor_of`, guardians | typed errors, with `?` |
| `ByteStringBuilder` | `throw` in `temporary` and `result` | an ordinary panic, as an index or an assertion of Rust |

## Slices
One branch, `slice/str-003-native-failure`, and one integration with a merge commit, so that the blocks stay bisectable. The 400-line limit does not apply to this initiative (Q-X-69); it stays for every other one.

| Block | Scope | Ends with |
|---|---|---|
| B1 | NF-1 | the native value |
| B2 | NF-4 to NF-9 | checkpoint C1: the runtime state, the deciders and the events hold `Failure` |
| B3 | NF-2 and the signatures of NF-18 to NF-31 | the only `Actor` trait returns `Result` |
| B4 | NF-3, NF-16, NF-17 and the callers of NF-18 to NF-31 | checkpoint C2 and an external full gate |
| B5 | NF-10 to NF-15 | checkpoint C3: every boundary has its own error |
| B6 | NF-32 to NF-35 | checkpoint C4, an external full gate and the acceptance below |

Common criteria: RED seen before GREEN, every commit compiles, no recording edited, replay without new differences at each checkpoint, coverage of at least 95 % per crate at C2 and C4, and an independent read-only review at each checkpoint. Integration needs its own authorization of the Owner, also at C2.

The rows below are now the index of the scope, which the inventory refers to, and not units of integration. "Existing" counts the lines of today that change, twice, plus the `Ok(())` that are added; it is measured and is a lower limit. "Size" is the diff planned before Q-X-70.

| Slice | Content | Needs | Existing | Size |
|---|---|---|---|---|
| NF-1 | `Failure`, `FailureKind`, iterative drop, runtime tests of 100 000 links on a 128 KiB stack | — | 0 | 595 |
| NF-2 | `Actor` returns `Result`, `Handled`; no second trait and no bridge | NF-1 | 14 | 380 |
| NF-3 | `Props::try_new`, fallible behaviors | NF-2 | 4 | 200 |
| NF-4 | System messages and cell state hold `Failure`; `is_same` up to the grandparent | NF-2 | 56 | 300 |
| NF-5 | Deciders | NF-4 | 10 | 250 |
| NF-6 | `SupervisorHooks` return `Result`; 14 implementations | NF-5 | 28 | 250 |
| NF-7 | What the runtime raises: kill, death pact, initialization, panic, broken invariant; default directives and default escalation | NF-6, Q-SUP-20 | 46 | 300 |
| NF-8 | Events carry the cause and what was being done as data | NF-7 | 22 | 320 |
| NF-9 | The oracle harness writes the Pekko names and texts from public values | NF-8 | 0 | 320 |
| NF-10 | Loggers and `notify_log` | NF-1 | 70 | 150 |
| NF-11 | Termination and its callbacks | NF-8, Q-SCH-15 | 14 | 220 |
| NF-12 | `ExecutionContext` and executor refusal | NF-8 | 79 | 200 |
| NF-13 | Scheduler: internal tasks, `close()`, receive timeout | NF-11, Q-SCH-15, Q-SCH-16 | 104 | 330 |
| NF-14 | Scheduler: failure of the timer thread | NF-13 | 92 | 200 |
| NF-15 | Dispatcher: pool tasks, user queues, broken invariant | NF-12, Q-MBX-17 | 4 | 200 |
| NF-16 | `watch` (73 calls), `unbecome`, `actor_of`, guardians | NF-12 | 156 | 330 |
| NF-17 | `ByteStringBuilder` | NF-8 | 28 | 80 |
| NF-18 to NF-31 | 14 slices, each with at most 270 measured lines: 9 of integration tests (2261), 2 of unit tests (535), 3 of examples (714) | NF-3, NF-9, Q-X-65 | 3510 | 3510 or more |
| NF-32 to NF-35 | Removal: `fault.rs` (909 lines), tests of `Throwable` alone (169) | all | 1260 | 1260 |

- 35 slices and about 9150 lines, against 20 and 5750. The difference is the boundaries the baseline left out and the removal: deletions count, so `fault.rs` alone needs three slices.
- The 387 `Actor` implementations have 323 `receive` and 303 hooks. Their signatures change in one mechanical commit, and what they throw in later ones.
- A commit is either mechanical or semantic, never both, and its message says which.
- The examples slice that migrates `scenario.rs` also takes `ie-create-restart` and `ie-create-resume` out of the replay (Q-X-65). Until then both replay as today. A row in `cases/not-applicable.tsv` is not enough; in the same commit:
  - the harness refuses both inputs with the explicit error that `tools/parity/replay_lib.py` already demands: exit 2, nothing on stdout, "outside the API domain" on stderr;
  - `recorded_pekko.rs` expects that refusal in its scenario test, and its path test stops requiring that every row is a `path-from-string` case.
- The open API questions of B5, which ADR-0002 deferred, go to the Owner in one batch while B2 to B4 are built. None of them is assumed.

## Transition
- There is one `Actor` trait. It changes in place, without a second trait, a blanket implementation or `try_*` hooks.
- Until B6 a value that old code still throws is caught by one private function of the cell, which keeps it as the user error of a `Failure`. It is not public, and it is never integrated after C4.
- While that function exists, the runtime still answers the default directive of an old value by its class, and the interruption branches of the cell stay. Both go in B6.
- From B4 on, no actor throws a `Throwable`.

## Acceptance of the removal
All of these hold on one commit, in the default build:
1. `Throwable`, `throw`, `throwable_of` and the private wrapper do not exist, under any name or re-export.
2. `panic_any` is absent from production, and each `resume_unwind` continues a payload caught in the same function.
3. No decision reads a class name or a list of names: nothing is equivalent to `is_a`, `with_superclasses`, `NoStackTrace` or the fatal lists.
4. `Failure` is public only in hooks, behaviors, `Props`, deciders, `SupervisorHooks`, `resume_child`, `restart_child`, the `Failed` message and the cause of an event.
5. Every other fallible public function returns an error of its domain. The names kept by the types of Q-X-66 and Q-X-68 are listed below and do not grow.
6. Each `catch_unwind` is in the inventory with its category, and a test panics there.
7. No returned error becomes a panic to cross a boundary. Only a real panic gives `FailureKind::Panic`, and by default it restarts (Q-X-60).
8. Native modules do not refer to the oracle harness, where the Pekko names and texts live. No feature `__jvm-compat` exists (Q-X-64).
9. The replay of the Rust runtime over every recording has no difference without a row and a decision, and no recording was edited. Compatibility is declared complete only with this result; a model of the recordings does not replace it.
10. For each variant of each native failure type, the reviewer names a producer in production and its domain condition. A variant without a producer is removed, unless a decision names it as an exception (Q-SCH-15 names one: `CloseError::Stopped`, until S-B1).

Criteria 1, 2, 3 and 8 are checked with searches over `crates/*/src`; 4 and 5, over the public documentation; 6 and 10, by the reviewer against the inventory.

Deadline, unchanged: the removal closes before the first Typed supervision slice (AT-SUP rows), M1 completion or any release, whichever comes first.

## Status at the end of B6
B1 to B6 are built on `slice/str-003-native-failure`. C1 and C2 were approved by their independent reviews; C3 and C4 are the reviews of the closing. Nothing is integrated: the merge, and any certification after it, need their own authorization of the Owner (Q-X-55, Q-X-70).

| Boundary | Where it ended | Block |
|---|---|---|
| Actor callbacks, deciders, events, system messages | `Failure`, `FailureKind`, `Result` in the only `Actor` trait | B1 to B4 |
| Logging | the cause is `&(dyn Error + 'static)`; `UnsupportedLogLevel` | B5, NF-10 |
| `ExecutionContext` and executor refusal | `RejectedExecution`, `ActorError::Rejected` | B5, NF-12 |
| Termination | `TerminationError`, `AlreadyTerminated` | B5, NF-11 |
| Scheduler: tasks, `close()`, timer thread | `ControlFlow<Failure>`, `CloseError` | B5, NF-13, NF-14 |
| Dispatcher | a pool task is contained and dropped, a user queue is contained and reported; `RuntimeError::DispatcherCorrupted` | B5, NF-15 (pool and queue unchanged); B6 for the corrupted invariant |
| `Throwable`, `throw`, `fault.rs`, the catching of old values | removed | B6 |

The evidence of the ten acceptance criteria is in [the acceptance record](../../evidence/slices/str-003-acceptance.md); the inventory of `catch_unwind`, with the test that panics at each site, in [its own file](../../evidence/slices/str-003-catch-unwind-inventory.md); what changed in the comparison with the oracle, with the two questions that no decision covers (Q-SCH-18, Q-SCH-19), in [the audit](../../evidence/slices/str-003-oracle-audit.md); and the retrospective RED of NF-11, NF-13, NF-14 and B6, labelled as such, in [its record](../../evidence/slices/str-003-retrospective-red.md). The criterion 10 exception is `CloseError::Stopped`, until S-B1. Criteria 4 and 10 each have one open question for the Owner, `RuntimeError::CellNotMade(Failure)` (Q-SUP-23) and the two variants of `TerminationError` that production does not build (Q-SYS-12); the removal is not closed until they are answered.

AC-JAPI-005.3 (`japi.Throwables`) is not applicable to the native model (Q-SUP-21): the row stays in the denominator with that reason and keeps its 78 recorded verdicts; the tests of the removed type are deleted and the recordings are not.

## Critical path of M1
- Stash and the Typed adapter come after the integration of this branch (Q-X-70).
- `crates/rakka-actor` takes no other change until then.
- An earlier integration at C2 needs a separate authorization of the Owner.

## Stash
AC-MBX-016 resumes immediately after this branch is integrated (Q-MBX-24, with the moment of Q-X-70). Nothing else blocks its core over an unbounded deque.

| In the paused worktree | Treatment |
|---|---|
| Storage per instance, reverse unstash, clearing at the end of the instance, text of the envelope, recordings `mb-0052` and `mb-0053` | Kept |
| `throw` in `stash`, its tests on the old trait | Replaced by `StashError` and native actors |
| `Option<Envelope>`, `NULL_ENVELOPE_TEXT` | Removed |
| Case `mb-0054` | To be recorded on the JVM, then an authorized difference (Q-MBX-24) |

It is preserved in the local commit `8f5b9051` of `slice/mbx-016-stash-core`, never compiled, pushed or merged. The new slice starts from the integration branch, where Q-MBX-23 is already registered: part (a) superseded, part (b), the text of the envelope, in force.

## Deferred initiative: Java names of domain errors
Q-X-66 separates it from this migration, and it does not block M1. Q-X-68 extends it from eleven types to every verified one: the 25 public error types of `rakka-actor` whose API returns or prints the name of a JVM class.

| Where the name appears | Types |
|---|---|
| `java_class()` or `java_name()`: 20 | the eleven of Q-X-66: `ByteStringError`, `SerializationError`, `ClassNotFoundError`, `ErrorClass`, `ConfigErrorKind`, `SettingsError`, `VersionError`, `UnsupportedPekkoVersion`, `IteratorRemoveError`, `PekkoException`, `ConfigurationException`; and nine of `actor/errors.rs`: `MalformedUrlError`, `NumberFormatError`, `IllegalArgumentError`, `UnsupportedOperationError`, `IllegalStateError`, `InvalidActorNameError`, `AddressParseError`, `FromStringError`, `ChildError` |
| `simple_class_name()`: 2 | `DeployerError`, `actor::CreateError` |
| Only in a text: 3 | `ActorError` and `ConfigError`, in `Display`; `ConfigurationError`, in `cause()` |

- They are already returned as `Result` and nothing unwinds with them. The internal `MailboxSelectionError` and `DispatcherError`, which write the text of some causes, go with them.
- Not in scope: names that are configuration values or the source of an event, such as the class of a mailbox.
- Dependencies: NF-9, which decides where the names live, and an Owner decision on Q-UTIL-17 for `PekkoException` and `ConfigurationException`.
- Acceptance: none of the 25 returns or prints the name of a JVM class in the default build, `SerializationError` has typed variants instead of a class given as a string, and the replay is unchanged.
- Milestone, accepted by the Owner: before the first release. It starts after the removal.

## Risks
- The branch lives for days and its final diff is large: reviews happen at C1 to C4 over frozen commits, and the last one covers the delta and the acceptance.
- "Existing" does not see reformatted lines or new test types: the real size is measured at each checkpoint.
- A renderer in the harness could hide a defect: it may only read public values, and directives, order and states are still compared without it.

## References
[ADR-0002](../adr/0002-native-failure-model.md), [principles](principles.md), [decisions](../../decisions.md), [Platform Ready](../../platform-ready.md).
