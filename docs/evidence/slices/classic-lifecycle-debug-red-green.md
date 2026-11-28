# Lifecycle Debug events, part 1: "restarting" and "restarted" (AC-CELL-007.1, 007.3, 023)

## RED

The empty `DebugEvent`, `Channel::Debug`, `Settings::debug_lifecycle` and the harness were added first, so that the tests compile;
nothing published an event. The cases had been recorded from Pekko 2.0.0 (JDK 17) before.

`cargo test -p rakka-actor --test recorded_pekko recorded_scenario_cases_match_pekko`:

```
assertion `left == right` failed: case ld-pre-restart-throws
 left: ... [{"ev":"mark","at":"c:received"},{"ev":"mark","at":"c:pre-restart"},{"ev":"mark","at":"c:post-restart"},{"ev":"mark","at":"c:received"}]
right: ... [{"ev":"mark","at":"c:received"},{"ev":"debug",...,"message":"restarting",...},{"ev":"mark","at":"c:pre-restart"},
            {"ev":"mark","at":"c:post-restart"},{"ev":"debug",...,"message":"restarted",...},{"ev":"mark","at":"c:received"}]
test result: FAILED. 0 passed; 1 failed
```

`cargo test -p rakka-actor --test classic_lifecycle_debug`:

```
test a_restart_is_not_reported_by_default ... ok
test debug_lifecycle_on_reports_a_restart_with_the_class_of_the_actor ... FAILED
 left: []
right: [("classic_lifecycle_debug::Fragile", "restarting"), ("classic_lifecycle_debug::Fragile", "restarted")]
test result: FAILED. 1 passed; 1 failed
```

The replay stops at its first difference, so only `ld-pre-restart-throws` was observed failing. `ld-restart` and `ld-survivor`
expect events too, but their failure was not observed on its own.

The line that copies `debug.lifecycle` into the runtime settings was added together with the publication: the integration test
has no RED that separates the two.

## Cases that cannot be a RED

| Case or test | Why |
|---|---|
| `ld-restart-off`, `a_restart_is_not_reported_by_default` | expect no event: they pass with nothing implemented |
| `ld-resume` | no event is expected |
| `ld-recreate-into-create` | no event is expected |
| `ld-fatal-restart` | added after the review, when the publication already existed (characterisation). No production code was changed or removed to see it fail (Q-X-23) |

## GREEN

`recorded_pekko`: 23/23. `classic_lifecycle_debug`: 2/2. Each `ld-*` case gave one output in 40 Pekko runs and in 100 runs of the
Rust harness.

## Mutants (registered, none run: Q-X-23)

- `debug-lifecycle-config-is-ignored` is judged by `tests/classic_lifecycle_debug.rs` (`UNIT_MUTANTS`): the replay harness sets
  `Settings::debug_lifecycle` itself, so no recorded case can see it.
- `failed-restart-still-restarts-survivors` was re-anchored. Its former edit (dropping the `return` after a failed `postRestart`)
  would now also publish "restarted", so a Debug case could detect it without the survivors being observed. It now restarts the
  survivors inside the failure branch and returns, which keeps the former behaviour under test and nothing else. That the edited
  code compiles was checked by reading only.

Not closed: AC-CELL-007.1, 007.3 and 023 (reasons in their inventory notes).
