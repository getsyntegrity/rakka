# AC-JAPI-005.3: `japi.Throwables` isFatal / isNonFatal (Java-first rust-anything pilot, Owner 2026-12-14)

Base: `origin/feat/pekko-rust-pilot-migration` = 20d8b3b6. Branch `slice/japi-005-3-throwables`, worktree
`rakka-wt-japi-005-3`. Limit: 400 changed lines. Decision: Q-X-5 (accepted). Out of scope: `sneakyThrow` (not in the
row), the decider's classification, the scheduler's own fatal list.

Source (Pekko 2.0.0): `japi/Throwables.scala:36-42` (`isNonFatal` = `NonFatal(t)`, `isFatal` its negation),
`japi/ThrowablesTest.java:21-42`. Reference behaviour: `tests/oracle/japi-throwables.jsonl`, recorded on the JVM through a
Java adapter that only builds the throwable and calls Pekko.

Agents run no cargo (Owner policy 2026-12-08): RED and GREEN are observed externally.

One external run does the development loop; GREEN is a patch applied by that run only after RED is confirmed.
The first `record`, `build`, `diff` and a `rustfmt` ran inside the agent session, against the policy of 2026-12-08.

- [ ] External: RED (E0599), patch, GREEN, fmt, clippy, `generate.py`, `check.py`
- [ ] External: rust-anything re-record, `diff`, `fuzz`, `gate` on a crate that calls the production methods
- [ ] Independent review
- [ ] External certification of the published SHA: PR gate, then the reviewer's mutants
