# AC-CELL-007.3 and AC-CELL-002.2: traceability. Both rows stay `partial`

AC-CELL-007.3 has one open `proposed` question that names it; AC-CELL-002.2 has an open question and a missing spec
assertion (A5). Every other clause is implemented and verified. No production change:
the new tests and recordings are characterisation (no RED is claimed). Source paths are under
`actor/src/main/scala/org/apache/pekko/actor/`, spec paths under `actor-tests/src/test/scala/org/apache/pekko/actor/`.

## New evidence

- `cases/scenario-creation-restart.jsonl` (`tools/parity/make_scenarios_creation_restart.py`), recorded from Pekko 2.0.0 on
  JDK 17 with `rust-anything app record . --inputs .. --no-traps -- oracle/run.sh`: `sv-restart-name-order`,
  `cf-prestart-retries`, `cf-prestart-restart-ok`. One output in 40 oracle runs and one in 40 runs of the Rust harness for each;
  `uv run tools/parity/replay_subset.py --build --family scenario-creation-restart`: 3/3 (a subset, not gate evidence).
- `crates/rakka-actor/tests/classic_creation_failure_specs.rs`: 3 spec ports, `3 passed`.

## AC-CELL-007.3 (restart 3/4)

| Clause | Pekko | Rakka (`cell.rs`) | Evidence |
|---|---|---|---|
| Survivors are the children taken before the new instance | `dungeon/FaultHandling.scala:278-280` | `finish_recreate` | `cc-restart-keeps` (the child made by the new constructor is not restarted) |
| Resume the mailbox, clear the failure | `:282-284` | `resume_after_failure(true)` | `ld-post-restart-throws`, `rc-create-then-escalate` |
| New instance by the constructor, `aroundPostRestart` (default `preStart`) | `:286-288` | `finish_recreate` | `r01-restart-lifecycle`, `r02-state-resets` |
| Receive timeout rescheduled after `postRestart` | `:289` | `check_receive_timeout(true)` | `rt-restart-sets`, `rt-restart-keeps` (A3, `ReceiveTimeoutSpec.scala:330-341`) |
| Debug "restarted", then the survivors | `:290-295` | `publish_lifecycle("restarted")` | `ld-restart`, `ld-survivor`, `sv-three-levels-order` (A1, `SupervisorTreeSpec.scala:27-45`) |
| Survivors are told in container order, by name | `:293-295`, `dungeon/ChildrenContainer.scala:79,120` (`immutable.TreeMap`) | `BTreeMap` of `children.rs` | `sv-restart-name-order` (made `c`, `a`, `b`; run `a`, `b`, `c`) |
| What a child's restart throws is published as `restarting <child>`; the others go on | `:293-297` | `restart_survivor` | `fp-restart-survivor-send-fails`, `tests/classic_fault_propagation.rs` |
| The reference and uid do not change | - | the cell is kept | `a08-restart-ref-alive` |
| Queued messages run after `postRestart` | docs `actors.md:487-491` | mailbox suspended | `r05-mailbox-kept-in-order`, `a06-restart-next-queued` |
| A2: the new generation answers | `ActorLifeCycleSpec.scala:49-82` | | `classic_lifecycle_specs.rs` |

Dependencies: AC-SUP-015 is `done`. AC-CELL-017 (`partial`: missing the user's `NotInfluenceReceiveTimeout`, `Duration.Inf`
distinct from `Undefined`, the `Timers` variant) contributes only the reschedule after restart, implemented and recorded.

**Missing: Q-DSP-8 (`proposed`)**, which names this row. In Pekko 2.0.0 a user executor can make the restart send of a survivor
throw (`RestartingChildProbe.java`, `MBX-RS-02`); Rakka's executor is internal, so that way of reaching `restarting <child>` has no
public counterpart and `MBX-RS-02` is pending. No exception was accepted. The row closes when the Owner answers it, or states that
it belongs to AC-DSP-010 only.

## AC-CELL-002.2 (creation failure)

| Clause | Pekko | Rakka (`cell.rs`) | Evidence |
|---|---|---|---|
| Constructor or `preStart` throws: failed, instance dropped | `ActorCell.scala:682-684` | `create` | `cc-fail-stops`, `cc-start-fails-stops`, `i01-prestart-failure-stops` |
| `ActorInitializationException` with the root cause message, or "No message available" | `ActorCell.scala:694-699`, `:704-710` | `creation_failure` | `tc-prestart*`, `tc-constructor`, `ctor-*`, `init-*` |
| Message prefixed by the path (A3) | `Actor.scala:198-211` | same | `the_message_of_the_exception_starts_with_the_path_of_the_actor`, `init-*` |
| Reported to the parent as `Failed` | `ActorCell.scala:542-544` (`systemInvoke`) | `handle_invoke_failure` | `i02-prestart-failure-watcher`, every case above |
| Interrupted creation: `setFailedFatally`, "interruption during creation" | `ActorCell.scala:677-681` | `creation_failure` | `ie-prestart-stop`, `ie-constructor-stop`, `ie-create-resume`, `ie-create-restart` |
| Suspended until the parent decides; Stop by default | | `create` | `cc-fail-suspends`, `i03-prestart-fail-dead-letters` |
| Restart: "changing Recreate into Create after .."; Resume: "changing Resume into Create after .." | `dungeon/FaultHandling.scala` `faultRecreate`, `faultResume` | `change_into_create` | `cf-prestart-retries`, `cf-prestart-restart-ok`, `cf-resume-into-create` |
| `InstantiationException` has its own text | `ActorCell.scala:685-693` | none | **open: Q-REF-2** |

| A | Spec | Evidence |
|---|---|---|
| A1 | `SupervisorSpec.scala:510-514` | `system_actor_of_returns_and_the_actor_that_cannot_be_made_is_stopped` (one report), `mb-0035` |
| A2 | `ActorLifeCycleSpec.scala:165-190` | `a_pre_start_that_always_throws_is_retried_three_times`, `cf-prestart-retries` |
| A3 | `ActorRefSpec.scala:277-286` | above |
| A4 | `SupervisorSpec.scala:546-569` | `a_custom_restart_of_a_failed_creation_gives_a_working_second_child`, `cf-prestart-restart-ok` |
| A5 | `SupervisorSpec.scala:516-525` | `a_mailbox_type_that_throws_fails_context_actor_of_and_frees_the_name` (`context.actorOf` returns `ConfigurationException` with the cause as its `toString`), `MBX-TT-01` |

**A5 is missing** (independent review, 2026-11-29): the spec asserts that the supervisor of the actor that called
`context.actorOf` receives the `ConfigurationException`, with the original failure as its cause, and one logged occurrence. The
test above only checks the `Err` text inside the caller; no supervisor takes part, and there is no conversion from `ActorError`
to `Throwable` that would carry it there.

Dependencies: AC-SUP-011 is `done`. AC-SUP-004 (`partial`: Q-SUP-5, which superclasses are known undeclared) contributes only
"the default decider stops an `ActorInitializationException`", implemented and recorded. AC-SUP-003 is not used.

**Missing: Q-REF-2 (`proposed`)**, which names this row for the text of `InstantiationException`. Rakka builds actors from closures,
so no reflective instantiation exists; whether that clause is not applicable is the Owner's decision. Also missing: spec
assertion A5 (above).

## Mutants

Registered, not run (Q-X-23): `survivors-are-restarted-in-reverse-name-order`. The `change_into_create` mutants of AC-SUP-011
already cover the two texts.
