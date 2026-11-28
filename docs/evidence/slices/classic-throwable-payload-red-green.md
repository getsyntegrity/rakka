# Typed payload of the runtime exceptions: RED and GREEN (AC-DW-007, AC-SUP-017, AC-CELL-007.1, AC-CELL-007.4)

Owner instruction in the session (2026-11-28), registration in `docs/decisions/owner-decisions.tsv` pending: «Q-DW-5 — ACCEPTED
WITH CHANGES, alternativa (b). Implementar una carga tipada que permita representar los datos específicos de las excepciones,
incluyendo dead y originalCause cuando corresponda. Mantener una solución idiomática de Rust, acotada a las necesidades reales de
Pekko. Evitar sistemas genéricos innecesarios, reflexión artificial de Java y duplicación de mecanismos existentes en Throwable.
Verificar las consecuencias sobre DW-007, SUP-017, CELL-007.1 y CELL-007.4.»

## Survey of Pekko (`Actor.scala:166-295`)

| Exception | Arguments beyond class, message and cause |
|---|---|
| `DeathPactException` | `dead` |
| `ActorInitializationException` | `actor` (`getActor`) |
| `PreRestartException` | `actor`, `originalCause`, `messageOption` |
| `PostRestartException` | `actor`, `originalCause`; extractor `OriginalRestartException` |
| `ActorKilledException`, `IllegalActorStateException`, `InvalidActorNameException`, `InvalidMessageException`, `ActorInterruptedException` | none |

The payload is a private enum of `Throwable`, set only by the runtime (`private[pekko]`) and read by accessors.

## Slice 1: `DeathPactException.dead`

- RED, no API: `cargo test -p rakka-actor --test classic_exception_payloads` gave `E0599: no method named `dead` found for struct
  `Throwable``.
- RED, accessor answering `None`: same command, `assertion `left == right` failed / left: None / right:
  Some(Actor[pekko://t-payload-pact/user/$a/$a#1567917035])`.
- Auto traits (the payload holds an `ActorRef`): **no valid RED**; see "Q-X-23 breaches" below.
- GREEN: that test binary, `actor::fault` unit tests, `classic_actor_ref_text`, `classic_long_cause_chains`,
  `classic_throwable_api`, `classic_throwable_known_classes`.
- The assertions on equality and `Debug` were added after the GREEN of the accessor (characterisation; no RED observed).

Recorded from Pekko 2.0.0 on JDK 17 with `rust-anything app record` (`cases/scenario-exception-payload.jsonl`):
`xp-death-pact-dead`, `xp-death-pact-incarnation`; 30 runs each on the oracle and on Rust, identical to the recording.

## Slice 2: `ActorInitializationException.getActor`

- RED, accessor answering `None`: `cargo test -p rakka-actor --test classic_exception_actor`, both tests `left: None / right:
  Some(Actor[pekko://t-payload-init/user/failingActor#...])` (and the restart one).
- RED, release (an earlier, racy version of the test; see "Q-X-23 breaches"): with `actor` set,
  `an_actor_stopped_while_its_restart_waits_for_children_is_released` failed with `sent: Timeout`: the cause of a `Recreate`
  that never finished names the actor and stayed in its cell. `finish_terminate` now forgets it (with `drop_guarded`, a
  defensive change with no test of its own). A Rust difference only: the JVM collects such a cycle.
- Debt, not covered: a cell that is never run keeps `Create(Some(failure))` in its system queue, and the failure names that
  cell, so it is never freed.
- GREEN: the three tests.

Recorded as above: `xp-init-actor`, `xp-init-actor-constructor`, 30 runs each, identical. The restart exceptions are recorded in
slice 3, with all their fields.

`ActorInitializationException` is not a case class: on the JVM two of them are equal only if identical. A Rust value has no identity,
so equality stays structural, now including `actor`.

## Slice 3: `originalCause` and `OriginalRestartException`

- RED, accessors answering `None`: `cargo test -p rakka-actor --test classic_exception_original_cause`,
  `the_original_restart_cause_is_found_through_nested_restart_failures` failed with `left: None / right: Some(Throwable {
  class: "java.lang.IllegalStateException", message: Some("boom"), .. })`.
- RED, `of_restart` dropping the original cause: `--lib actor::fault`,
  `a_long_chain_of_failed_restarts_is_walked_without_recursion` failed at `assertion failed: one != chain(100_000, "toor")`.
  `an_original_cause_referred_to_twice_is_compared_once` passed there: **no RED observed for it** (it guards the cost).
- The `originalCause` assertion of `PreRestartException` in `classic_exception_actor` was added after the code: **no RED**.
- GREEN: those binaries and `actor::fault`.

The original cause is shared (`Arc`): it may be a restart exception with its own, to any length. `Clone` does not copy it, `Drop`
and `PartialEq` walk it without recursion (equality visits each pair once, since a user's `postRestart` can wrap the failure it was
given and refer to it twice), and `Debug` shows it by its text.

The mutants of this slice are judged by its own tests (`UNIT_MUTANTS`); the recordings of the restart exceptions come with the
next one.

Slice 4: `SupervisorSpec` "attempt restart when exception during restart" (`:421-460`) ported to
`classic_exception_original_cause`. Its RED was observed with the accessors answering `None`
(`a_restart_that_fails_is_attempted_again_and_each_failure_is_logged_once`, `left: None / right: Some(.. "Expected" ..)`), on the
uncommitted tree where it was first written. Recorded: `xp-post-restart-original` (three nested restarts),
`xp-pre-restart-original`; the six cases of the file, 30 runs each, identical. `check_mailbox_oracle.py`: 95 cases, 3 runs, OK.

**Not kept: `PreRestartException.messageOption`**, exception data under Q-DW-5. Pekko's equality compares it, so Rakka answers
equal for some pairs that are unequal on the JVM. Open: Q-SUP-10 (proposed).

## Equality

`DeathPactException`, `PreRestartException` and `PostRestartException` are case classes: their arguments are their identity. The
payload takes part in `PartialEq`. A `Throwable` built by hand with the class and message of a runtime one is not equal to it.

## Q-X-23 breaches (manual mutations)

No registered mutant was run, but implemented code was twice removed on purpose, by hand, to watch a test fail. Q-X-23 forbids
that, in worktrees too, and the brief of this work said so. **Neither result counts as evidence.** Both edits were reverted
before the commit that followed.

1. Slice 1: the two `impl`s of `UnwindSafe` and `RefUnwindSafe` were taken out and `classic_exception_payloads` run (it failed to
   compile, `E0277`). What `a_throwable_stays_unwind_safe_and_shareable` really has: it was written before the payload field
   existed, the field and the `impl`s arrived together, and it passed from then on. No valid RED.
2. Slice 2 (the next branch): the line of `finish_terminate` that forgets `recreate_cause` was replaced by `None` and the corrected
   release test run (it failed). What `an_actor_stopped_while_its_restart_waits_for_children_is_released` really has:
   - A RED observed before the fix existed: `cargo test -p rakka-actor --test classic_exception_actor`, `panicked at
     crates/rakka-actor/tests/classic_exception_actor.rs:23:10: sent: Timeout`, `2 passed; 1 failed; finished in 10.01s`. It was
     the **earlier version of the test**, on an uncommitted tree (the test and the fix were first committed together).
   - That version had a race: it could open the gate before the `Recreate` was handled, and later failed with the fix in place.
     Line 23 is the shared `next` helper, so the output does not name the wait that timed out. The RED fits the leak but does not
     prove it.
   - Passing runs of the corrected version with the fix in place: 100 of 100 runs of that binary before it was committed.
   - So the corrected version has **no valid RED of its own**.
