# Phase 200: system and actor life cycle

Closures under Q-X-25. Independent review: PASS (2026-11-30). Source paths are under
`actor/src/main/scala/org/apache/pekko/`. Expected values: Pekko 2.0.0 through `oracle/run.sh lifecycle` (JDK 17).

## Slice 1: AC-SYS-005, AC-SYS-006

| Clause | Pekko | Rakka | Tests (`tests/classic_termination_callbacks.rs`) | Cases |
|---|---|---|---|---|
| callbacks run in reverse order of registration, one at a time | `actor/ActorSystem.scala:1335-1368` | `actor/termination.rs` `TerminationCallbacks` | `callbacks_run_in_reverse_order_..` | `sl-callbacks-order` |
| `whenTerminated` completes after them; `terminate` returns it | `ActorSystem.scala:1031-1034,1364` | `ActorSystem::when_terminated` | same | `sl-callbacks-order` |
| on the default dispatcher | `ActorSystem.scala:1031` | `provider_terminated` | `callbacks_run_on_the_default_dispatcher` | `sl-callbacks-order` |
| rejected once terminated, also from a callback | `ActorSystem.scala:1353` | `add` | `registering_after_termination_..`, `a_callback_cannot_register_another_one` | `sl-callbacks-rejected` |
| during termination: runs once or is rejected | `ActorSystemSpec.scala:275-289` | `add` | `registering_while_terminating_..` | `sl-callbacks-during-terminate` |
| a failing callback is reported, the rest run | `andThen`; `dispatch/AbstractDispatcher.scala:220-224` | `report_failure` | unit `termination::tests::a_failing_callback_is_reported_..` (observes the `ErrorEvent`) | `sl-callbacks-failing` (the rest run; Pekko printed the same error, not part of the case) |
| scheduler and default dispatcher serve the callbacks; both stop after them (`stopScheduler` is the first registration) | `ActorSystem.scala:1093` | `finish`, `BubbleWalker::stop` | unit `termination::tests::a_message_scheduled_by_a_callback_is_delivered`; `a_termination_callback_can_run_tasks_on_the_dispatcher` | `sl-callbacks-dispatcher` (the task ran, the send fired; delivery is shown by the unit test) |

RED: `cargo test -p rakka-actor --test classic_termination_callbacks` before the production code:
`error[E0599]: no method named register_on_termination found for struct ActorSystem` (10 errors). GREEN: 7 passed. Review fix: the default dispatcher was already shut down while callbacks were pending;
RED `cargo test -p rakka-actor --lib actor::termination`: `never delivered, left: 0 right: 1`; GREEN: 2 passed. The report
test passed at once (characterization: the behaviour existed, unverified).

Public API, additive: `ActorSystem::register_on_termination`. Behaviour change: the scheduler now stops after the
termination callbacks (before: when the root guardian stopped), and so is the default dispatcher; `whenTerminated` still
completes after both.

Mutants registered, not run (Q-X-23): `termination-callbacks-run-in-registration-order`, `termination-callbacks-are-dropped`, `default-dispatcher-shut-before-the-callbacks`.

At integration (2026-11-30) the full replay gate rejected `sl-callbacks-failing`: the intended panic of the failing
callback was written to standard error by the Rust runtime, and the in-process replay compares standard output only.
The harness now keeps that one report off standard error; other panics are still reported.

## Slice 2: AC-CELL-001 (closes), AC-CELL-018 (stays partial)

| Clause | Pekko | Rakka | Tests (`tests/classic_actor_context.rs`) | Cases |
|---|---|---|---|---|
| `receive` is the initial behavior; `become` in the constructor replaces it (A1, A2) | `actor/Actor.scala:418` | `Actor::receive`, `BehaviorStack` | `classic_hot_swap.rs` | `bc-ctor-*` |
| `emptyBehavior` handles nothing; `ignoringBehavior` everything (A4) | `actor/Actor.scala:397-410` | `empty_behavior`, `ignoring_behavior` | `the_empty_behavior_..`, `the_ignoring_behavior_..` | `sl-behaviors-handled` |
| unhandled `Terminated` under them | `actor/Actor.scala:652-664` | `default_unhandled` | none | `sl-behaviors-death-pact` |
| empty behavior, failing `postStop`, `PoisonPill` (A3) | `ActorLifeCycleSpec.scala:132-140` | `finish_terminate` | none | `sl-behaviors-post-stop` |
| `self`, `parent`, `props`, `system`, `dispatcher`; children | `actor/ActorCell.scala:57-249` | `actor/execution_context.rs` | `the_context_exposes_..` | `sl-context-accessors` |
| a task that fails is `Error(e, "TaskInvocation", ..)` | `dispatch/AbstractDispatcher.scala:55-64` | `ExecutionContext::execute` | `a_task_..` | `sl-context-task-failure` |

RED: `cargo test -p rakka-actor --test classic_actor_context`: `unresolved imports empty_behavior, ignoring_behavior`,
`no method named parent / system / props / dispatcher`. GREEN: 4 passed, 1 unit test for a refusing executor.

Java getters `getSelf`/`getProps`/`getParent`/`getSystem`/`getDispatcher`/`getChildren`/`getChild`/`findChild` are
`self_ref`/`props`/`parent`/`system`/`dispatcher`/`children`/`child`. The restart of a shut down dispatcher and its
`inhabitants` are AC-DSP, not covered. Public API, additive: `actor::execution_context::ExecutionContext`,
`ActorContext::{parent, props, system, dispatcher}`, `ActorSystem::dispatcher`, `props::{empty_behavior, ignoring_behavior}`.

Mutants registered, not run: `empty-behavior-handles-every-message`, `context-parent-is-the-actor-itself`,
`a-failing-task-is-not-reported`.

## Slice 3: AC-CELL-024 (closes), AC-SYS-010 (stays partial)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| a terminated actor has `terminatedProps` and lets go of its own (A1) | `actor/ActorCell.scala:387,741-745`, `LocalActorRefProviderSpec.scala:109-129` | `cell.rs` `release_props`, `Props::terminated` | `terminated_props_tests`; `a_terminated_actor_does_not_retain_its_props` | `sl-props-released` |
| it happens after the watchers were told | `dungeon/FaultHandling.scala:260-276` | `finish_terminate` | none | none |
| instance, current message, behavior stack, deferred system messages cleared | `ActorCell.scala:735-745` | `remove_actor`, `finish_terminate` | `classic_hot_swap.rs`, `deferred_system_message_tests` | `bc-*` |
| `systemActorOf`: `/system/<name>`, names refused, deployment applied | `actor/ActorSystem.scala:942`, `ActorRefProvider.scala:666-712` | `ActorSystem::system_actor_of` | `tests/classic_system_actors.rs` | `sl-system-actor-of` |
| `/system` stops after `/user` (A5) | `ActorRefProvider.scala:338-381` | `SystemGuardian` | `system_actors_stop_after_the_user_actors` | `sl-system-actor-order` |

RED: `cargo test -p rakka-actor --test classic_system_actors`: first `no method named system_actor_of`; with it added,
`timed out waiting for the props are released`. GREEN: 3 passed. Public API, additive: `ActorSystem::system_actor_of`.

Mutants registered, not run: `system-actor-is-made-under-user`, `terminated-actor-keeps-its-props`; the pattern of
`class-name-is-asked-unguarded` moved with the code.
