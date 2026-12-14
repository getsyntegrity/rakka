# AC-JAPI-005.3: `japi.Throwables` isFatal / isNonFatal (Java-first rust-anything pilot, Owner 2026-12-14)

Base: `origin/feat/pekko-rust-pilot-migration` = 20d8b3b6. Branch `slice/japi-005-3-throwables`, worktree
`rakka-wt-japi-005-3`. Limit: 400 changed lines. Decision: Q-X-5 (accepted). Out of scope: `sneakyThrow` (noted in the
row, not implemented), the decider's classification, the scheduler's own fatal list.

Source (Pekko 2.0.0): `japi/Throwables.scala:36-42` (`isNonFatal` = `NonFatal(t)`, `isFatal` its negation),
`japi/ThrowablesTest.java:21-42`. Reference behaviour: `tests/oracle/japi-throwables.jsonl`, recorded on the JVM through a
Java adapter that only builds the throwable and calls Pekko.

Agents run no cargo (Owner policy 2026-12-08): RED and GREEN are observed externally.

Owner authorization RAKKA-PILOT-JAVA1 (2026-12-14): development runs of cargo and rust-anything inside the session, for
this row and worktree only. They are development evidence; certification stays external. Earlier `record`, `build`,
`diff` and `rustfmt` ran before that authorization, against the policy of 2026-12-08.

- [x] Provisional development loop (in session, not evidence): RED E0599, GREEN, fmt, check, clippy,
      1520 rakka-actor tests passed / 2 ignored, `generate.py`, `unit_plan.py`, `check.py` failures=0
- [x] Provisional rust-anything on a crate calling the production methods: re-record reproduces the 78, `diff` 500/500,
      `fuzz` 1586/1586 (seed 643058557; generated strings, no added JVM type coverage)
- [ ] Official, external: RED, GREEN, rust-anything `gate`
- [ ] Independent review (separate read-only session)
- [ ] External certification of the published SHA, then the reviewer's mutants
- [x] Review remediation R1, R5, R6 (in session, not evidence): 14 JVM shapes pinned, no `is_fatal` change needed,
      attribution header, scheduler follow-up and `sneakyThrow` recorded
- [ ] R2-R4 are in the external `official.sh`; not run
