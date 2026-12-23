# KCR-01-S2 — release subscribers outside the lock

Base `712f181e` (tree `c8c68a9e`), Pekko `9fbd2283`, branch `slice/kcr-01-s2`, worktree `rakka-wt-kcr-01-s2`.
Contract: AC-EVT-006 (stays open). Source: `AUD-03C-CLOSE/kernel-backlog.tsv` row 2 (AFX-03, CR-02, CR-14), rule T-03.
Budget: 400 manual lines. Every deterministic run is external.

Defect: `EventStream::deliver` and `EventStream::unsubscribe` run `Vec::retain` with `subscribers` locked. A removed entry may
be the last reference to a cell, so the `Drop` of the user's queue runs under the lock: a publication from it deadlocks, and a
panic in it poisons the lock.

Rule: no value of the user is dropped while `subscribers` is held; both variants leave the stream usable. S1 and S1b
(Q-EVT-14) are unchanged. No recorded case: Pekko has no destructor to compare with.

Out: `Install::drop` dropping under `underlying`, AC-EVT-007, `LookupBus`/`ScanningBus`, public API, `Cargo.*`.

Known risk, out of scope and not fixed: `deliver` clones its targets before delivering. If a target is removed concurrently,
that clone can be the last reference; its destructor then runs unguarded (unlocked), and a panic in it reaches the caller and
interrupts delivery to the remaining targets.

- [x] RED observed externally: 6 expected failures, 1 kept, S1/S1b kept
- [x] GREEN observed externally: 7/7, crate tests, fmt and clippy clean
- [ ] External PR gate
- [ ] Independent review

Evidence: `rakka-pending-2026-12-19/KCR-01-S2/`.
