# S-C1t — `whenTerminated` fails when stopping the scheduler is interrupted (AC-SYS-005, SCH-RC-02)

Base `be0d39db` (tree `90ef13bb`, S-C1 merged as #730), Pekko 2.0.0 `9fbd2283`, branch
`slice/sch-009-s-c1t-termination-failure`, worktree `rakka-wt-sch009-c1t`. Budget: 400 lines. Closes no row and no
`SCH-RC-*` case. Deterministic runs are external. `AUTH-SC1-01..04` (`OWNER-SC1-20261212`, body of #730) are exclusive to
S-C1 and authorise nothing here.

## Upstream evidence

| Step | Source |
|---|---|
| `stopScheduler()` is the first callback registered, so the last to run | `ActorSystem.scala:1093`, order `:1351-1357` |
| It is `Closeable.close()` | `ActorSystem.scala:1193-1196` |
| `close()` rethrows the `InterruptedException` of a `TaskRunOnClose` | `LightArrayRevolverScheduler.scala:188-209` |
| Each callback is `p.future.andThen { case _ => r.run() }`; the last one completes `whenTerminated` | `ActorSystem.scala:1354,1363` |
| `andThen` reports a `NonFatal` and keeps the earlier result; anything else is rethrown | `Future.$anonfun$andThen$1`, 2.13.18 bytecode |
| The transformation completes with `Failure` for `InterruptedException` or `NonFatal`, else rethrows | `Promise$Transformation.handleFailure`, bytecode |
| `resolve` turns an `InterruptedException` into `ExecutionException("Boxed Exception", it)` | `Promise$.resolve`, bytecode |
| `reportFailure` only for `foreach`/`onComplete`, or if the promise was already completed: no `ErrorEvent` | `handleFailure` |

Consequences:

- The wrapper is Scala's, and is what `whenTerminated` holds, so it is observable and is reproduced (Q-SCH-10 (a):
  observable propagation). The original cause is its cause.
- The outer `ExecutionException[java.util.concurrent.ExecutionException: Boxed Exception]` of `SCH-RC-02` is added by
  `CompletableFuture.get` in the oracle and is not part of the contract.
- The failure replaces whatever the provider's future held, also an earlier failure.
- Evidence: `SCH-RC-02` backs the wrapper, the original cause and the replacement of a success. Replacing an earlier
  failure is backed only by the upstream source and the Rust unit test; the oracle does not exercise it.
- Normal stop: success. Non-fatal from `close()` (the shutdown timeout): reported, success. Fatal: rethrown, the
  promise is never completed and the thread's uncaught handler decides (AC-SYS-015, not in this slice).
- `handleFailure` also re-interrupts the dispatcher thread. Rust has no thread interruption; not ported.

## Current behaviour and difference

`termination.rs` `finish` reports any `Err` of `close()` as an `ErrorEvent` and completes `whenTerminated` with the
provider's outcome: success after an interruption. `TerminationFuture` already carries `Result<_, Throwable>`, so no
public API change is needed.

## Acceptance

- [ ] An interrupted stop fails `whenTerminated` with `ExecutionException[Boxed Exception] <- InterruptedException[stop]`.
- [ ] No `ErrorEvent` for that path.
- [ ] It replaces an earlier failure of the provider.
- [ ] Every observer gets the same failure.
- [ ] Success and the shutdown timeout are unchanged.

AC-SYS-005 A3 (to add with GREEN): an interrupted stop of the scheduler fails `whenTerminated`, keeping the cause.

Excluded: S-C2, S-C3, fatal failures, scheduler, dispatcher, public API, Q-SCH-13, Q-SCH-14 (HOLD). AC-SCH-009,
SCH-RC-01 and SCH-RC-03 stay open. SCH-RC-02 stays pending until independent review and external certification.

## Tests (`scheduler_tests.rs`) and expected RED

The oracle line is `SCH-RC-02` of `cases/oracle-only/scheduler.golden`, already recorded; no new oracle run.

| Test | Layer | Expected on `be0d39db` |
|---|---|---|
| `an_interrupted_scheduler_stop_fails_when_terminated_with_the_original_cause` | unit | FAIL: success |
| `an_interrupted_scheduler_stop_publishes_no_error_event` | unit | FAIL: one `ErrorEvent` |
| `an_interrupted_scheduler_stop_replaces_a_failure_the_provider_already_had` | unit | FAIL: no cause |
| `closing_a_real_system_stops_running_tasks_after_an_interruption_as_pekko_does` | integration | FAIL: success |
| `closing_a_real_system_publishes_each_non_fatal_failure_and_no_scheduler_exception` | control | PASS |
| `a_close_that_times_out_is_reported_and_the_system_still_terminates` | control | PASS |

The second observer (`when_terminated` after `terminate`) is asserted inside the integration helper.

## Mutation expectations

| Mutation of the GREEN | Killed by |
|---|---|
| Swallow the interruption, or report it and succeed | first unit test, integration |
| Wrapper without cause, another cause, or the bare interruption | first unit test (chain and cause) |
| Also publish an `ErrorEvent` | second unit test |
| Keep an earlier failure of the provider | third unit test |
| Fail `whenTerminated` for every `Err` of `close()` | the shutdown timeout control |
| Fail it for fatal failures too | **not killed**: Pekko leaves it pending, which Rakka does not (AC-SYS-015) |

## Pending

- External verification of the final candidate, independent review, certification, mutants (not authorised).
- `OWNER-SC1-20261212` (S-C1) is not in the decision register.
- Mutation gap (AC-SYS-015): no test takes a fatal failure of `close()` through termination. The fatal cases
  (`scheduler_tests.rs`, TJ) call `close()` itself, so a guard that also failed `whenTerminated` for them survives.

## Divergences found, not corrected here

- AC-SYS-015: after a fatal failure of `close()` Pekko leaves `whenTerminated` pending; Rakka completes it. Not
  authorised.
- AC-SYS-006 follow-up (needs explicit Owner authorisation; the row is not reopened): a **user** termination callback
  that throws `InterruptedException`. `andThen` does not catch it, so Pekko fails `whenTerminated`
  (`ActorSystem.scala:1354`); `termination.rs` `run` reports every panic and goes on to success. From source reading;
  no oracle case or test.

## Status

- [x] Base, pin and S-C1 merge verified; isolated worktree.
- [x] RED tests written; not compiled or run.
- [x] External run of `cc27ab91` (`evidence-red-20261212T141549Z`): not accepted. It compiled; the first two tests failed
  as planned; the third failed as planned too (`left: None`) but at `:1655`, the cause assertion. The script named `:1654`,
  the `expect_err` that passes there because the provider had already failed. Script error; no test changed.
- [x] External RED observed on `d549efb2` (`evidence-red-20261212T141913Z`, checksums verified): four tests fail at the
  planned assertions, both controls pass. The rejected `cc27ab91` run is kept.
- [x] GREEN `8e479b18`: external GREEN (`evidence-green-20261212T142344Z`) and `SCH-RC-02` differential, three runs
  (`evidence-differential-20261212T142541Z`). Valid for that SHA only.
- [x] Independent review of `c237a6b4`: changes required; test, rustdoc, decision record and inventory notes corrected.
- [ ] External GREEN and differential of the final candidate; independent review; certification.

Tools: `rust-anything map` lists no Rust port (it analyses no Rust), so sources were read directly. Knowledge kit:
release of `be0d39db` pending, not used.
