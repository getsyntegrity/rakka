# Phase 200: system and actor life cycle

Closures under Q-X-25. Independent review: pending (coordinator). Source paths are under
`actor/src/main/scala/org/apache/pekko/`. Expected values: Pekko 2.0.0 through `oracle/run.sh lifecycle` (JDK 17).

## Slice 1: AC-SYS-005, AC-SYS-006

| Clause | Pekko | Rakka | Tests (`tests/classic_termination_callbacks.rs`) | Cases |
|---|---|---|---|---|
| callbacks run in reverse order of registration, one at a time | `actor/ActorSystem.scala:1335-1368` | `actor/termination.rs` `TerminationCallbacks` | `callbacks_run_in_reverse_order_..` | `sl-callbacks-order` |
| `whenTerminated` completes after them; `terminate` returns it | `ActorSystem.scala:1031-1034,1364` | `ActorSystem::when_terminated` | same | `sl-callbacks-order` |
| on the default dispatcher | `ActorSystem.scala:1031` | `provider_terminated` | `callbacks_run_on_the_default_dispatcher` | `sl-callbacks-order` |
| rejected once terminated, also from a callback | `ActorSystem.scala:1353` | `add` | `registering_after_termination_..`, `a_callback_cannot_register_another_one` | `sl-callbacks-rejected` |
| during termination: runs once or is rejected | `ActorSystemSpec.scala:275-289` | `add` | `registering_while_terminating_..` | `sl-callbacks-during-terminate` |
| a failing callback is reported, the rest run | `andThen`; `dispatch/AbstractDispatcher.scala:220-224` | `report_failure` | `a_callback_that_fails_..` | `sl-callbacks-failing` |
| `stopScheduler` is the first registration, so the last to run | `ActorSystem.scala:1093` | `finish` | `the_scheduler_is_stopped_only_after_the_callbacks` | none |

RED: `cargo test -p rakka-actor --test classic_termination_callbacks` before the production code:
`error[E0599]: no method named register_on_termination found for struct ActorSystem` (10 errors). GREEN: 7 passed.

Public API, additive: `ActorSystem::register_on_termination`. Behaviour change: the scheduler now stops after the
termination callbacks (before: when the root guardian stopped); `whenTerminated` still completes after it.

Mutants registered, not run (Q-X-23): `termination-callbacks-run-in-registration-order`, `termination-callbacks-are-dropped`.
