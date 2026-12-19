# STR-003: evidence for the ten acceptance criteria of the removal

Source of the criteria: [failure migration](../../en/architecture/failure-migration.md), section "Acceptance of the removal".
Taken on the tree of `cabee97d` with the tests, evidence and documents of the closing commit on top; none of them changes production code.
Searches run over `crates/*/src` of the default build. "Status" says who has to confirm: a search or a run is feedback of this session, the
verdict of criteria 4, 5, 6, 7 and 10 belongs to the independent review C4, and certification is the external gate of the exact SHA.

| # | Evidence | Status |
|---|---|---|
| 1 | `crates/rakka-actor/src/actor/fault.rs` is deleted. `grep -rnE '\bThrowable\b\|throwable_of\|\bfn throw\b\|\bthrow\(' crates/*/src` finds one line, `config/reference/actor.conf:828`, a sentence of the copy of Pekko's `reference.conf` (text, not code); before B6 it found 192. No wrapper, alias or re-export remains. See `str-003-retrospective-red.md` | search, held |
| 2 | `grep -rn panic_any crates/*/src`, test files excluded: 0. `resume_unwind` has four production sites, each re-raising a payload caught in the same function: `util/switch.rs:104`, `actor/cell.rs:927`, `:1389`, `:1527` (rows F and D of `str-003-catch-unwind-inventory.md`) | search, held; C4 to confirm |
| 3 | `grep -rnE '\bis_a\(\|with_superclasses\|NoStackTrace\|\bFATAL\b' crates/*/src`: 0; before B6, 42. The default decider decides by `FailureKind` (`actor/supervision.rs:41`) and Q-SUP-22 restarts a user error whatever it declares | search, held |
| 4 | Public items that name `Failure`, found with `grep -rn 'pub .*Failure' crates/rakka-actor/src`, tests and `pub(crate)` excluded: `Failure` and `FailureKind` (`actor/failure.rs`), `default_unhandled` (a hook), `Decider` and `default_decider` (`actor/supervision.rs:33`, `:41`), `resume_child` and `restart_child` (`actor/supervision/hooks.rs:123`, `:131`), the `Failed` message (`dispatch/sysmsg.rs:78`), the cause of `ErrorEvent` and `WarningEvent` (`event/mod.rs:116`, `:137`); the hooks of `Actor` and `SupervisorHooks` and the behaviors return it in their `Result`. `TerminationCause(Failure)` has a private field and shows only `Error::source`. The search cannot see enum fields or signatures over several lines; the review C4 added: the `Activity` fields (`event/mod.rs:101-109`), `default_handle_failure` and `default_log_failure` (`actor/supervision/hooks.rs:83`, `:108`), `Props::try_new`, `CurrentReceive::apply` and the strategy constructors, all inside the families of the criterion, and **`RuntimeError::CellNotMade(Failure)` (`actor/failure.rs:217`), which is not in the list of the criterion**: it carries the failure that stopped the cell of a child from being made, as the cause of an `Initialization` failure. Proposed to the Owner as Q-SUP-23 | search; one item outside the criterion, Q-SUP-23 |
| 5 | Every other fallible public function returns an error of its domain: `TerminationError`, `AlreadyTerminated` (`actor/system.rs`), `RejectedExecution` and `ActorError::Rejected` (`actor/errors.rs`), `UnsupportedLogLevel` (`event/logging.rs`), `WatchError`, `UnbecomeError`, `WrongActorType`. The names of JVM classes kept by the types of Q-X-66 and Q-X-68 are the 25 of the failure-migration table and none was added | C4 over the public documentation |
| 6 | Every `catch_unwind` of production is in `str-003-catch-unwind-inventory.md` with its category and the test that makes it panic, taken from an instrumented run. Seven sites had none; seven tests of `actor/death_notification_tests.rs` were added (retrospective: they pass on unchanged code) and the same run recorded each. C4 traced 13 named tests and found that each reaches its site; it corrected three categories and the rule of category D (the panic of the step that ran last is the one raised), now fixed, with a test of two panicking steps | inventory complete; C4 confirmed what it traced |
| 7 | The one case that reports an error and then panics is the dispatcher invariant, `RuntimeError::DispatcherCorrupted` (Q-MBX-17 (a)); `FailureKind::Panic` is produced only from a caught panic (`Failure::panicked`; the production sites are listed by `grep -rn 'Failure::panicked(' crates/rakka-actor/src`, test files excluded). `ByteStringBuilder` panics as an index does, not as a converted error | C4 to confirm |
| 8 | `grep -rnE 'jvm_view\|__jvm-compat' crates/*/src crates/*/Cargo.toml`: 0. The renderer lives in `examples/classic-parity/jvm_view.rs`; no feature exists | search, held |
| 9 | CLI replay of the candidate: `3828/3828 applicable + 0 NA:Q-CFG-30 + 3 not applicable + 8 approved difference (diverge 0)`, exit 0 (stdout, stderr and status are compared). The only changes under `cases/` or `rust/` are the two rows of Q-X-65 in `cases/not-applicable.tsv`; the 8 approved differences are older. The audit of every normalization in the tests is `str-003-oracle-audit.md`; two items (Q-SCH-18, Q-SCH-19) are proposed to the Owner | session run held; external gate pending; two proposed decisions |
| 10 | Table below. **Two variants have no producer in production and no decision names them as exceptions**: `TerminationError::GuardianFailed` and `SchedulerStopped` (C4, MAJOR 1). Proposed to the Owner as Q-SYS-12: extend the exception of Q-SCH-15, or remove them | **not held until Q-SYS-12 is answered** |

## Criterion 10: variants and their producers

A producer is a place in production code that builds the variant; the condition is the situation of the domain that makes it.

| Type | Variant | Producer | Condition |
|---|---|---|---|
| `FailureKind` | `Recoverable` | `actor/failure.rs:85`, `:145` | an `Err` of a user hook, behavior or factory |
| | `Unrecoverable` | `actor/cell.rs:1278`, `:1358` | a restart that was not suspended, or a re-creation for another failure: a broken invariant of the runtime |
| | `Killed` | `actor/cell.rs:962` | the actor receives `Kill` |
| | `Panic` | `Failure::panicked`, e.g. `actor/cell.rs:569`, `:832`, `actor/scheduler.rs:209` | a real panic of user code or of a task |
| | `DeathPact` | `actor/props.rs:181` | a watched actor ends and the watcher does not handle `Terminated` |
| | `Initialization` | `actor/cell.rs:340`, `:391`, `:1055` | an actor cannot be created, restarted or started |
| `InitializationPhase` | `Creation` | `actor/cell.rs:340`, `:390`, `:1055` | the first instance fails |
| | `PreRestart` | `actor/cell.rs:1263` | `pre_restart` fails while the actor restarts |
| | `PostRestart` | `actor/cell.rs:1450` | `post_restart` fails |
| `RuntimeError` | `MailboxRequirement` | `actor/cell.rs:389` | the mailbox does not satisfy what the actor requires |
| | `CellNotMade` | `actor/cell.rs:338` | the cell of a child could not be made |
| | `Terminated` | `actor/props.rs:299` | the props of a terminated actor (`terminatedProps`) are used to make an actor |
| | `MissingBehavior` | `actor/cell.rs:997` | a message arrives while the behavior stack of a live actor is empty |
| | `RestartNotSuspended` | `actor/cell.rs:1277` | a restart is requested for an actor whose mailbox was not suspended first (`restartChild` without `suspendNonRecursive`) |
| | `CreationForAnotherFailure` | `actor/cell.rs:1358` | an actor is created again for a failure that is not its own |
| | `DispatcherCorrupted` | `actor/cell.rs:2051` | the inhabitant count of a dispatcher goes below zero: an actor was unregistered that was never registered |
| `TerminationError` | `GuardianFailed` | `BubbleWalker::stop` in `actor/system.rs`, reached only if the system's own walker is stopped by hand: a failed root guardian leaves `when_terminated` pending, as Pekko does (`ActorRefProvider.scala:462-490`; test `a_failed_root_guardian_leaves_when_terminated_pending`) | **no live producer** (Q-SYS-12) |
| | `SchedulerStopped` | `actor/termination.rs:123` | the one consequence of `CloseError::Stopped`, so it has no live producer until S-B1 either (Q-SYS-12) |
| `CloseError` | `TimedOut` | `actor/scheduler.rs:528` | `close()` does not finish within `shutdown-timeout` |
| | `Stopped` | `actor/scheduler.rs:551` | a pending task returned `Break(cause)`. **Exception named by Q-SCH-15 (b)**: no task of production returns `Break` yet (`grep -rn 'ControlFlow::Break' crates/rakka-actor/src` finds only the three places that consume it), until S-B1 |
| `RejectedExecution` | (one shape) | `actor/execution_context.rs:41`, `actor/cell.rs:1744` | the executor of a dispatcher did not accept a task, e.g. the start of a child |
| `AlreadyTerminated` | (one shape) | `actor/termination.rs:69` | a callback is registered after the termination |
| `UnsupportedLogLevel` | (one shape) | `event/logging.rs:175` | a level that the logger does not have |
| `WatchError` | (one shape) | `actor/watching.rs:150` | a subject that is already watched is watched again with another termination message |
| `UnbecomeError` | (one shape) | `actor/behavior.rs:194` | `unbecome` with nothing to go back to |
| `WrongActorType` | (one shape) | `actor/behavior.rs:119` | the handler of a behavior was written for another actor type than the one that is running |

Producer lines are those of the tree at the time of writing. The conditions are read from the code and its comments, not from a test; C4
confirms each one.
