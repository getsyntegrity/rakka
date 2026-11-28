# Children made in the constructor: RED and GREEN (Q-CELL-8; AC-CELL-002.1, AC-CELL-007.2, AC-CELL-013.2, AC-SUP-011)

`Props::new_with_context(Fn(&mut ActorContext) -> A)`: the factory gets the context of the cell being created or restarted.
`Props::new` keeps its signature and delegates to it. No global or thread-local context, no `unsafe`, no new shared state.

## RED

`cargo test -p rakka-actor --test classic_constructor_children`, tests written before any production change:

```
error[E0599]: no associated function or constant named `new_with_context` found for struct `Props` in the current scope
error: could not compile `rakka-actor` (test "classic_constructor_children") due to 2 previous errors; 1 warning emitted
```

This is the only RED of the slice: a missing API, not a wrong behaviour.

## GREEN

The change is the factory's argument and the two calls in `cell.rs` (`create`, `finish_recreate`). The first run gave 4 passed and 1
failed; the failure was a wrong line count in the test (it read 5 lines where 4 are written), corrected in the test. Then 5 passed.
Registration, hierarchy, supervision, the wait for the old children and the survivor snapshot taken before the factory already existed
for children made by `pre_start`, so those tests are characterisations of that code reached through the new API.

## Recorded parity: success paths (branch 2)

7 cases (`cases/scenario-constructor.jsonl`, `tools/parity/make_scenarios_constructor.py`) recorded from Pekko 2.0.0 on JDK 17 by
`rust-anything app record`. New behaviour options in `Scenario.java` and `scenario.rs`: `spawn-in-constructor`, `log-constructor`,
`constructor-fails` and the `receive-timeout` moment `constructor`. Each case gave one output in 40 oracle runs, and 40 runs of the
Rust harness matched it byte for byte, with no further production change (no RED).

## Recorded parity: failure and cleanup (branch 3)

10 more cases of the same file, measured on Pekko before the Rust side ran them, with the same 40 + 40 runs and no difference. What
Pekko does with a child made by a constructor, and what the port already did:

- a constructor or `preStart` that fails does not stop the child: it is suspended until the decision (`cc-fail-suspends`). `Stop` stops
  it with the actor (`cc-fail-stops`, `cc-start-fails-stops`); `Restart` and `Resume` stop it, wait, and only then create again
  (`cc-fail-restart`, `cc-fail-resume`, `cc-start-fails-again`);
- a `watch` made by the failed constructor stays, so the new instance receives that child's `Terminated` (`cc-fail-watched`);
- a constructor that fails during a restart leaves its child behind: no later restart runs `preRestart`, so a named child makes the
  next attempt fail with `InvalidActorNameException` (`cc-ctor-name-taken`), and an anonymous one is restarted with the new instance
  (`cc-ctor-kept-child`).

One Rust-only test (an ordinary panic in the factory after it made a child) passed when written: characterisation, no RED.

## Specs ported 1:1 (branch 4)

`SupervisorMiscSpec.scala:86-99` and `SupervisorHierarchySpec.scala:863-914` in `tests/classic_supervision_specs.rs`; the second
replaces the partial port that made `failChild` in `pre_start` and had no `workingChild`. Both passed when written: no RED. No row is
closed; what each one still lacks is in its notes. No mutant was run (Q-X-23).
