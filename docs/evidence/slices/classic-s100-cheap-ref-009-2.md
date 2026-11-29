# AC-REF-009.2: `actorOf`, uniqueness and atomic reservation of the name

Pekko 2.0.0 (`9fbd2283…`). State: `done`, validation `oracle+spec`. Independent review (2026-11-29): the row passes; its findings are applied.
Test names below are in `crates/rakka-actor/tests/classic_child_names.rs` unless another file is named.

## Traceability

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| The name is reserved before the child is made | Children.scala:316-317 | `ActorCell::attach_child_made_by` | `a_name_is_taken_while_its_actor_is_still_being_created`; case `cn-reserved-name` |
| A taken name, alive or reserved: `actor name [<n>] is not unique!` | ChildrenContainer.scala:142-145 | `Children::reserve` | `a_second_creation_in_one_message_fails_and_is_logged_once` (A2); cases `cn-duplicate-in-one-message`, `dup-same-name`, `dup-three-times`, `h03-sibling-collision`, `h05-collision-in-grandchild` |
| Of four concurrent creations one succeeds, 100 times (A1) | LocalActorRefProviderSpec.scala:133-153 | the reservation under the children lock | `only_one_of_four_concurrent_creations_with_a_name_succeeds`; cases `cnc-four-at-once-100-names`, `cnc-held-name-4-refused`, `cnc-held-name-16-refused` |
| A stopping child keeps its name until the parent processes its termination (A3) | ChildrenContainer.scala:205-211; SupervisorMiscSpec.scala:126-141 | `Children::reserve`, `Terminating` | `a_child_cannot_be_recreated_while_its_termination_is_not_processed`; cases `cn-stop-then-recreate-same-turn`, `cn-terminated-unprocessed-keeps-name` |
| After `Terminated` the name can be used again: another instance, same path (A4) | SupervisorMiscSpec.scala:101-124 | `Children::remove` | `a_child_can_be_recreated_once_the_old_one_is_terminated`; cases `h30-reuse-name-watch-barrier`, `h31-reuse-name-child-gone-barrier`, `h36-reuse-four-times` |
| A failed creation releases the reservation | Children.scala:331-339 | `unreserve` in `configuration_failure` | case `mb-0034`; the mailbox failure tests |
| `actorOf` of a terminating cell: `cannot create children while terminating or terminated` | Children.scala:313-314 | the `is_terminating` check | `tests/local_actor_ref_provider_spec.rs::an_invalid_name_is_refused_before_the_state_of_the_parent_is_looked_at` |
| Check and reservation are two accesses: a termination between them gives `cannot reserve actor name '<n>': terminating` or `… already terminated` | Children.scala:313-316; ChildrenContainer.scala:205-211 and `TerminatedChildrenContainer.reserve` (:106-108) | the same two accesses, `reserve(&name)?` | `src/actor/child_reservation_race_tests.rs` (2 tests, through `system.actorOf`); expected from `cases/oracle-only/child-reservation.golden` |

## The race test

It was the missing item of the row. A `#[cfg(test)]` call between the two accesses in `cell.rs` runs, on the creating thread,
what the test arranged: it terminates the system and waits until `/user` is `Terminating(Termination)` (a child held in
`post_stop`) or until it has terminated. No sleep. The golden was obtained by calling `reserveChild` in the same two states,
because in the JVM the gap cannot be held open from outside; that `actorOf` reaches `reserveChild` after the check is read from
Children.scala:313-316.

Behaviour already existed: both tests are characterization and passed on first run. No RED is claimed.

## Dependency

`depends_on` is AC-CELL-015.1 (`partial`). The clauses of it that this row needs (the reservation, its release and the refusals
per container state) are the rows above. Nothing pending in AC-CELL-015.1 is required (Q-X-25).

## Not part of this row

The `serialize-creators` check at Children.scala:287-309 (serialization), the inherited suspensions and `start()` (other rows).

## API change

None.

## Pending

Mutant `actor-of-ignores-a-refused-reservation` registered, not executed (Q-X-23).
