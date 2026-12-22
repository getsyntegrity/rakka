# KCR-01-S1 — publishing never waits for a hand-over

Base `bb21e040` (tree `6b184315`), Pekko `9fbd2283`, branch `slice/kcr-01-s1`, worktree `rakka-wt-kcr-01-s1`.
Contracts: AC-EVT-006, AC-REF-020, AC-MBX-007 (all stay open). Source: `AUD-03C-CLOSE/kernel-backlog.tsv` row 1, rule T-03.
Budget: 400 manual lines. Every deterministic run is external.

Defect: `EventStream::deliver` asks `is_terminated()` with `subscribers` locked, and on a `RepointableActorRef` that waits for
the hand-over; a publication made by the hand-over waits for `subscribers`.

Rule (T-03): the stream never waits for a hand-over to decide who its subscribers are, and holds no lock while it delivers.
Delivery follows Pekko 2.0.0 (a user message still waits at most `unstarted-push-timeout`).

The crossed case uses the `Error` channel (DR-01). `DeadLetter`, `AllDeadLetters` and `Warning` wait for OQ-R-04 (KCR-01-C1).
Out: releasing subscribers outside the lock (S2), user values' `Drop`, AC-EVT-007, the dead-letter chain.

- [x] RED observed externally: simple case, crossed case, `actor_of_named` integration
- [x] GREEN observed externally: 3 targeted tests, workspace (1567 passed, 2 ignored), clippy, fmt, all exit=0
- [ ] External PR gate (tests, replay, clippy, fmt, deny, coverage >= 95 % per crate)
- [ ] Independent review

Evidence: `rakka-pending-2026-12-19/KCR-01-S1/` (`red.log`, `green.log`, `GREEN.md`, `candidate.md`).

Lock order: `subscribers` -> `underlying` (brief, never a wait on `handed_over`); both released before delivery.
`is_terminated_without_waiting` is crate-private and runs no user code.

Known limits:
- Panic path (preexisting): `Install::drop` drops what was not handed over while holding `underlying`. A user `Drop` that
  publishes there takes the locks in reverse order and can still deadlock.
- References are still released under `subscribers` (S2).
- OQ-R-04 risk, open and not certified: a hand-over longer than `unstarted-push-timeout` with a `DeadLetter`,
  `AllDeadLetters` or `Warning` subscriber can now reach the chain of dead letters. Not cut, not decided.
