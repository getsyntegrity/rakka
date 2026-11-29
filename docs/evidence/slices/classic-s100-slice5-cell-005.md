# AC-CELL-005: `become` / `unbecome` (the behavior stack)

Closure under Q-X-25 and Q-X-27, shaped by Q-CELL-1 (accepted with changes). Independent review: pending (coordinator).
Source paths are under `actor/src/main/scala/org/apache/pekko/actor/`; spec paths under `actor-tests/.../actor/`.

## Traceability

| Clause | Pekko | Rakka | Tests (`tests/classic_hot_swap.rs`) | Recorded cases |
|---|---|---|---|---|
| `become(b)` replaces the current behavior; `discardOld = false` stacks it | `ActorCell.scala:621-622` | `behavior.rs` `push`; `ActorContext::become_behavior`, `become_stacked` | `a_stacked_behavior_keeps_the_one_below_and_a_replacement_does_not` | `bc-stack-and-discard`, `bc-swap-and-revert` |
| `unbecome` pops; with 0 or 1 elements `actor.receive` is the only one | `:628-634` | `behavior.rs` `pop` | `a_single_behavior_stacked_in_the_constructor_reverts_to_receive`, `behaviors_stacked_in_the_constructor_are_popped_one_by_one` | `bc-ctor-stack-popped` |
| The current behavior processes the message; what it leaves unhandled is `unhandled`, not `receive` | `:609` | `cell.rs` `process_message` | `what_the_current_behavior_does_not_handle_is_unhandled_and_does_not_reach_receive` | `bc-resume-keeps` |
| A constructor that became does not add `receive`; one that did not, runs `receive` | `:641-651` | `finish_construction` | `a_constructor_that_becomes_replaces_receive` | `bc-ctor-replaces`, `bc-ctor-pop-keeps-one`, `bc-restart-ctor-again` |
| `unbecome` in a first constructor with nothing below: `actor` is null, the creation fails | `:628-634` | `pop` (`NoActorYet`), `NullPointerException` | none of its own (see below) | `bc-ctor-unbecome`, `bc-ctor-push-unbecome` |
| The same in a restarting constructor reads the replaced instance's `receive` | `:628-634`, `dungeon/FaultHandling.scala:276-290` | `Entry::ReplacedReceive`, `Behavior::receive_of` | none of its own (see below) | `bc-restart-unbecome`, `bc-restart-push-pop` |
| The stack is cleared on restart and with the instance | `:664,737-739`, `dungeon/FaultHandling.scala:110,273` | `clear_behaviors`, `start_construction` | `a_restart_returns_to_the_initial_behavior` | `bc-restart-clears` |
| A `Resume` keeps it | (nothing clears it) | same | `a_resume_keeps_the_behavior_that_failed` | `bc-resume-keeps` |
| Only the actor's thread touches the stack | contract | methods of `ActorContext`, which exists only inside the factory and callbacks | by construction | - |

## Spec assertions

| A | Spec | Test |
|---|---|---|
| A1 | `HotSwapSpec.scala:70-83` | `become_replaces_the_behavior_and_unbecome_reverts_it` |
| A2 | `HotSwapSpec.scala:85-107` | same |
| A3 | `HotSwapSpec.scala:55-68` | `behaviors_stacked_in_the_constructor_are_popped_one_by_one` |
| A4 | `HotSwapSpec.scala:44-53` | `a_single_behavior_stacked_in_the_constructor_reverts_to_receive` |
| A5 | `HotSwapSpec.scala:109-132` | `a_restart_returns_to_the_initial_behavior` |
| A6 | `ActorLifeCycleSpec.scala:142-163` | same (`push a` instead of the spec's `Become` message) |
| - | `HotSwapSpec.scala:20-42` (constructor, once and several times) | `a_constructor_that_becomes_replaces_receive` |

## TDD

RED, `cargo test -p rakka-actor --test classic_hot_swap` before the production code:

```
error[E0599]: no method named `become_behavior` found for mutable reference `&mut ActorContext<'_>` in the current scope
error[E0599]: no method named `become_stacked` found for mutable reference `&mut ActorContext<'_>` in the current scope
error[E0599]: no method named `unbecome` found for mutable reference `&mut ActorContext<'_>` in the current scope
error: could not compile `rakka-actor` (test "classic_hot_swap") due to 5 previous errors
```

GREEN: 10 passed.

**Not test-first, and no test of its own:** the two constructor `unbecome` edges (`NoActorYet`, `ReplacedReceive`) were written
with the main implementation, from the oracle's output, before any Rust test of them. No RED is claimed. Two integration tests
for them were planned for `classic_hot_swap.rs`; the worktree guard refused the shell command that appended them and refused
the one retry, so under the tool-block rule they were not added. Their only verification is the four recorded cases above,
replayed in process by `recorded_pekko.rs::recorded_become_cases_match_pekko`. The coordinator decides whether to add the tests.

## Oracle

`oracle/run.sh become` (`BecomeOracle.java`, Pekko 2.0.0, JDK 17), 12 cases `bc-*` recorded with `rust-anything app record`
from `cases/scenario-become.jsonl`. Rust printed the 12 recorded outputs; the in-process test passed 8 times in a row.

## Public API (additive)

- `ActorContext::become_behavior`, `become_stacked`, `unbecome`. `become` is a reserved word in Rust, hence the names.
- `Actor: Any + Send` (was `Send + 'static`): the same set of types; it lets the cell hand a behavior the concrete actor.
- A behavior is `FnMut(&mut A, &mut ActorContext, &AnyMessage) -> bool`; `A` cannot be checked at compile time because
  `ActorContext` is not generic: a mismatch fails the actor with `java.lang.ClassCastException`.

No consumer has to change.

## Dependencies and open points

- AC-CELL-001 (`pending`): the forms of `receive` (`emptyBehavior`, `isDefinedAt`). This row only needs "the receive of the
  instance", which is `Actor::receive` returning whether it handled the message (Q-CELL-1).
- Q-EVT-7 (`proposed`): `LoggingReceive`, not a clause of this row.
- Rust only: captures of a removed behavior are dropped outside the cell's locks with the cell's usual guard against a
  panicking `Drop`; no test of that guard for behaviors.
- Mutants registered, not run (Q-X-23): `unbecome-keeps-the-current-behavior`, `become-never-discards-the-old-behavior`.
