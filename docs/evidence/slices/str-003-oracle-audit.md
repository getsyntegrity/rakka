# STR-003: audit of what changed in the comparison with the oracle

Range audited: `8f1d858e` (base) to the candidate. Method: `git diff` of every test, example and case file for `.replace(`, for the removal of
a comparison, and for new rows in `cases/`; then the CLI replay of the candidate.

## What did not change

- No recording was edited, deleted or regenerated: `git diff --name-only 8f1d858e..HEAD -- cases rust` lists only `cases/not-applicable.tsv`.
- `cases/approved-differences.tsv` is unchanged. Its 8 rows (`co-0051`, `-0053`, `-0054`, `-0064`, `-0065`, `sc-0022` to `-0024`) are
  from before this branch and have nothing to do with failures.
- The CLI replay (`python3.12 tools/parity/replay.py --build`, which compares stdout, stderr and the exit status of the binary with the
  recording) ran in the session on the production code of `cabee97d` (the tree also holds the tests and documents of this closing, which do
  not touch production code): `3828/3828 applicable + 0 NA:Q-CFG-30 + 3 not applicable + 8 approved difference (diverge 0)`, exit 0,
  96 s. Not applicable: the one of Q-X-17 and the two of Q-X-65 (`ie-create-restart`, `ie-create-resume`), each refused by the harness
  with exit 2. This run is feedback; the certification is the external one of the exact SHA.
- So there is no new difference in the replay. Everything below is in unit or integration tests that compare with the oracle-only goldens
  (`cases/oracle-only/*.golden`, which the replay does not read) or with the Pekko sentence of an event.

## Representation-only adaptations

The runtime does the same thing; the expected line is built from different data because Rust has no typed exception to throw. Authority:
ADR-0002, section Classification: a panic has no counterpart and is treated as a `RuntimeException` (lines 60 and 66 of the English text), and
section Access to the JVM view: tests that compare internal scenarios with the oracle write the expected names in the test.

| Where | What the oracle's scenario throws | What the Rust scenario can throw | Test-side change |
|---|---|---|---|
| `SCH-RC-03` (`scheduler_tests.rs`) | a task throws `IllegalStateException: boom`, cause `RuntimeException: root` | a task can only panic | `cause=java.lang.IllegalStateException: boom causeOfCause=java.lang.RuntimeException: root` becomes `cause=java.lang.RuntimeException: boom` |
| `SCH-TR-02`, `-05`, `-06`, `-07`, `-08`, `-10` (`recovery_golden`) | the task `K1` throws `IllegalStateException: killer-1`, cause `RuntimeException: root-1`, and the same object is the published cause | the hook that kills the timer thread can only panic | `cause=java.lang.IllegalStateException: killer-1 causeOfCause=java.lang.RuntimeException: root-1 sameInstance=true` becomes `cause=java.lang.RuntimeException: killer-1 causeOfCause=none sameInstance=false` |
| `MBX-RS-01` (`restart_send_tests.rs`) | the executor throws `IllegalStateException` | the executor is a closure that returns nothing; it can only panic | `java.lang.IllegalStateException` becomes `java.lang.RuntimeException` in the expected line |
| `MBX-SU-01`, `MBX-SU-02` (`suspension_oracle_tests.rs`) | `supervisorStrategy` throws `IllegalStateException` | `supervisor_strategy()` returns a value, not a `Result`; it can only panic | the same replacement |
| `callbacks-failing` (`termination.rs`, `a_failing_callback_is_reported_and_the_others_still_run`) | a termination callback throws `IllegalStateException: callback failed` | a callback can only panic | the expected class `java.lang.IllegalStateException` becomes `java.lang.RuntimeException`; the test comment says so (found by review C4) |
| `MBX-IF-*` (`init_failure_tests.rs`) | Pekko's sentence for a failed creation, "Recreate ... after ..." | the event holds the activity and the failure as data (ADR-0002, error events) | the test writes the sentence from the data, `Restart` to `Recreate` |
| `SCH-RC-02` (`chain`) | `whenTerminated` fails with a chain of causes, the first link added by `CompletableFuture.get` | `TerminationError` and its `source()` | the chain is rebuilt from the sources; the first link was already excluded before this branch |

All of them are in the code under test: the event is published, the actor or the timer thread fails, the order and the counts are the
same, and the line still has to be equal to the golden after the replacement. What changes is the class name of a thing the test throws, a
cause chain that a Rust panic payload cannot carry, and the identity of that payload.

Eleven comparisons carry such a replacement: `SCH-RC-03`; `SCH-TR-02`, `-05`, `-06`, `-07`, `-08`, `-10`; `MBX-RS-01`; `MBX-SU-01`, `-02`; `callbacks-failing`.

Some assertions of `scheduler_tests.rs` became weaker with the replacements. Q-SCH-17 (accepted) authorizes the one about `SchedulerException`, and Q-SCH-15 (accepted) that the test writes the name of the wrapper; the constant fields below follow from Q-SCH-19, which is only proposed and is what the Owner is asked; the `to_string()` comparison is covered by no decision and is listed here only for the record. `errors_line` always writes `causeOfCause=none sameInstance=false` and `recovery_golden` puts the same text in the golden, and the dispatch part of the `SCH-TR-08` comparison writes `causeOfCause=none` on its own, so those fields can no longer fail; `forSchedulerException=0` cannot fail, because no task raises that exception now; `terminate_with_pending` compares the outcome of `terminate()` with that of `when_terminated()` by `to_string()`, which is fixed per variant, so a different cause would pass; and the lines that compare a literal with the golden (the wrapper of `whenTerminated`, in `recorded_termination_failure` and `stop_after_provider`) prove nothing about the runtime. They are kept because they are what the oracle recorded, not as evidence of behavior. Other tests changed the class or the text of a panic without comparing with a golden, among them the tracing test of `close()`, `a_due_internal_task_runs_on_the_timer_thread_and_reports_its_own_failure` (`java.lang.Error` became `RuntimeException: late`), `a_panic_on_close_is_reported_whatever_it_is_called_and_the_next_tasks_run` (`Error` and `VirtualMachineError` became `RuntimeException`, which Q-SCH-16 allows) and the one that expects `RuntimeException: first` and `: second`. The list is not exhaustive, and none of them is a comparison with the oracle, so they are outside the scope of this audit.

Two points for the Owner to see even though ADR-0002 covers the class: the cause chain and the identity of the object (`causeOfCause`,
`sameInstance`) are not named by the ADR, which speaks of the class and the message of a panic. They are asked in Q-SCH-19 below, so that
the replacement does not rest on an inference.

## Behavioral changes, each with its decision

| Change | Decision |
|---|---|
| The default decider restarts a user error whatever it declares to extend; `java.lang.Error` as a user error no longer escalates | Q-SUP-22, accepted; `cl-init-subtype-*` replay with the decider of their scenario (replay: 0 differences) |
| A pending task that returns `Break(cause)` ends `close()` with `CloseError::Stopped(cause)` and releases the rest unrun; a panic is reported and the next task runs | Q-SCH-15, accepted. `Stopped` has no producer in production until S-B1: the exception to criterion 10 of the plan, kept |
| The list of fatal classes and the `SchedulerException` rule of `close()` are gone | Q-SCH-16, Q-SCH-17, accepted |
| `execute` and `actor_of` return `RejectedExecution` | Q-DSP-13, accepted |
| `TerminationError`, `AlreadyTerminated` | Q-SYS-11, accepted |
| Loggers take `&dyn Error`; an invalid level is an error | Q-EVT-13, accepted |
| A broken dispatcher invariant is reported and then a real `panic!` | Q-MBX-17 (a), accepted; no new class of failure |
| `ie-create-restart`, `ie-create-resume` leave the replay | Q-X-65, accepted; recordings untouched, rows in `cases/not-applicable.tsv`, refused by the harness (replay: 3 not applicable) |
| AC-JAPI-005.3 is not applicable to the native model | Q-SUP-21, accepted; its 78 recorded verdicts stay |

## Not covered by a decision

`SCH-TR-09`, the oracle-only case "a subscriber whose queue is interrupted taking the timer failure does not change the hand-over", had a native
comparison at the base (`compare_with_a_failing_queue("SCH-TR-09", interruption())`). It has none now: nothing is interrupted natively. Its
golden is the line of `SCH-TR-08` with the other exception type, and the sentence of the event differs too (`interrupted during message send`
against `swallowing exception during message send`, `cases/oracle-only/scheduler.golden`, lines 16 and 17); what it shows, that the hand-over does not change when a queue fails while
taking the timer failure, is what `SCH-TR-08` compares. Q-X-65 removed exactly two replay cases and kept the other 16 interruption cases
applicable; it does not name oracle-only ids. The omission is therefore not authorized by the text, and it is asked in Q-SCH-18.

## Latent, with no producer

A `Break` of a due task outside `close()` is reported as the failure of that task (`actor/scheduler.rs:208`), where Pekko only sets the interrupt
flag of the thread (`LightArrayRevolverScheduler.scala:410`). Q-SCH-15 covers the closing only, and no task of production returns `Break`; the
ADR says it is settled before S-B1 (review C3, MINOR 2).

## Decision batch submitted

Four proposed decisions, in `docs/owner-batch-02.md` and in the `decisions.tsv` of `classic-dispatch` (Q-SCH-18, Q-SCH-19), `classic-system` (Q-SYS-12) and `classic-cell` (Q-SUP-23), none answered here (Q-SCH-18 and Q-SCH-19 are about the oracle; Q-SUP-23 and Q-SYS-12 come from review C4 and are described in `str-003-acceptance.md`):

- Q-SCH-18: what to do with the comparison of `SCH-TR-09`. Recommended (a): it has no native counterpart, as Q-X-65 decided for the two creation
  cases; the id stays in `cases/oracle-ids/scheduler.txt` and in the golden, and the test names the omission.
- Q-SCH-19: whether the replacements of the table above, in particular the loss of the cause chain and of the identity, which also turns two
  compared fields into constants, are accepted as representation. Recommended (a).
