# AC-CELL-022: the `around*` hooks

Closure under Q-X-25 and Q-X-27. Independent review: pending (coordinator). Source paths are under
`actor/src/main/scala/org/apache/pekko/actor/`.

## Traceability

| Clause | Pekko | Rakka | Tests (`tests/classic_around_hooks.rs`) | Recorded cases |
|---|---|---|---|---|
| `aroundReceive` runs the current behavior and calls `unhandled` if it does not handle the message (A1) | `Actor.scala:545-551`, `ActorCell.scala:609` | `default_around_receive`, `CurrentReceive::apply`; `cell.rs` `process_message` | `what_a_behavior_does_not_handle_goes_to_the_overridable_unhandled`, `around_receive_gets_the_current_behavior_and_decides_whether_it_runs` | `bh-hooks-become` |
| `aroundPreStart` calls `preStart` | `Actor.scala:553-558`, `ActorCell.scala:672` | `around_pre_start`; `create` | `the_cell_calls_each_hook_through_its_around_method` (A2) | `bh-hooks-lifecycle` |
| `aroundPostStop` calls `postStop` | `Actor.scala:560-565`, `dungeon/FaultHandling.scala:254` | `around_post_stop`; `finish_terminate` | same | `bh-hooks-lifecycle`, `bh-hooks-become` |
| `aroundPreRestart` calls `preRestart` with the cause and the message | `Actor.scala:567-572`, `dungeon/FaultHandling.scala:104` | `around_pre_restart`; `fault_recreate` | same | `bh-hooks-lifecycle` |
| `aroundPostRestart` calls `postRestart` | `Actor.scala:574-579`, `dungeon/FaultHandling.scala:288` | `around_post_restart`; `finish_recreate` | same | `bh-hooks-lifecycle` |
| The cell calls the `around*` method, never the hook | `ActorCell.scala:609,672`, `FaultHandling.scala:104,254,288` | the four call sites and `process_message` | an override that skips the behavior (`silent`) is honoured | `bh-hooks-lifecycle` |
| They can be overridden (`protected[pekko]`) | `Actor.scala:545-579` | `#[doc(hidden)]` trait methods with defaults | all of the above override them | `bh-*` |
| `unhandled`, which `aroundReceive` calls, is the user's overridable method | `Actor.scala:652-664` | `Actor::unhandled`, `default_unhandled` | `an_unhandled_override_that_does_nothing_publishes_nothing` | `bh-hooks-become` |

## TDD

RED, `cargo test -p rakka-actor --test classic_around_hooks` before the production code:

```
error[E0407]: method `around_post_restart` is not a member of trait `Actor`
error[E0407]: method `around_post_stop` is not a member of trait `Actor`
error[E0407]: method `around_pre_restart` is not a member of trait `Actor`
error[E0407]: method `around_pre_start` is not a member of trait `Actor`
error[E0407]: method `around_receive` is not a member of trait `Actor`
error[E0407]: method `unhandled` is not a member of trait `Actor`
error[E0432]: unresolved imports `...::CurrentReceive`, `...::default_around_receive`, `...::default_unhandled`
```

GREEN: 4 passed. `oracle/run.sh become` with the `hooks` field (JDK 17), cases `bh-hooks-*` recorded with
`rust-anything app record`; Rust printed the recorded outputs.

## Behaviour change

`unhandled` (publishing the `UnhandledMessage`, or the `DeathPactException`) now runs inside the actor's callback, as in Pekko,
where `aroundReceive` calls it: what a publication throws is the actor's failure.

## Public API

- Additive: `Actor::unhandled`, `default_unhandled`, the type `CurrentReceive`; hidden from the docs: the five `around_*`
  methods, `default_around_receive`.
- `Actor`'s supertrait `Any` is replaced by the hidden `ActorAsAny` (implemented for every `Any` type), so that a default
  method can hand `self` to a behavior. The set of types that can be actors does not change; no consumer has to change.

## Dependencies and open points

- AC-CELL-006 is `done`.
- `DiagnosticActorLogging` and `Timers`, which override these methods in Pekko, are other rows.
- Mutants registered, not run (Q-X-23): `the-cell-calls-pre-start-past-its-around-method`, `an-unhandled-override-is-ignored`.
  The patterns of `post-restart-not-called`, `pre-restart-without-message` and `death-pact-names-the-watcher` moved with the code.
