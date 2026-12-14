# AC-JAPI-005.3: `japi.Throwables` isFatal / isNonFatal (Java-first rust-anything pilot, Owner 2026-12-14)

Base: `origin/feat/pekko-rust-pilot-migration` = 20d8b3b6. Branch `slice/japi-005-3-throwables`, worktree
`rakka-wt-japi-005-3`. Limit: 400 changed lines. Decision: Q-X-5 (accepted). Out of scope: `sneakyThrow` (not in the
row), the decider's classification, the scheduler's own fatal list.

Source (Pekko 2.0.0): `japi/Throwables.scala:36-42` (`isNonFatal` = `NonFatal(t)`, `isFatal` its negation),
`japi/ThrowablesTest.java:21-42`. Reference behaviour: `tests/oracle/japi-throwables.jsonl`, recorded on the JVM through a
Java adapter that only builds the throwable and calls Pekko.

Agents run no cargo (Owner policy 2026-12-08): RED and GREEN are observed externally.

- [ ] RED (external): `cargo test -p rakka-actor --test japi_throwables` fails with E0599 (`is_fatal`, `is_non_fatal`)
- [ ] GREEN: `Throwable::is_fatal` / `is_non_fatal` in `actor/fault.rs`
- [ ] rust-anything `diff`, `fuzz`, `gate` of the pilot crate delegating to the production method
- [ ] Independent review
- [ ] Gate and certification (external); inventory row to `done`
