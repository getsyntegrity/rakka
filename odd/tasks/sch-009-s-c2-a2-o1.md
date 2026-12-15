# S-C2-A2-O-1 — differential evidence of A2 (AC-SCH-009)

Base `73c9713e` (tree `5d011b63`), Pekko `9fbd2283`, branch `slice/sch-009-s-c2-a2-o1-differential`. Contract
`S-C2-A2-O-CONTRACT-r2.md` (SHA256 `1e71b69d82c7790ec4045fa9d6264b996ea87f606f4ec4f4f99f6bd3417ae1df`), authorization
`OWNER-SC2-A2-O-20261215`. Cases `SCH-TR-05, 06, 07, 10`. At most 400 changed lines; no production changes.

- [ ] Oracle scripts in `SchedulerOracle.java`; the output of `SCH-TR-01..04` unchanged
- [ ] Ids and `PENDING` entries (replay exception OD-2, extended)
- [ ] Strict comparisons in `scheduler_tests.rs`; no existing assertion weakened
- [ ] External run: record from Pekko, golden, compare, controls, seal
- [ ] Independent review naming SHA and tree

The golden is written only by the external run. Until then the new comparisons, T3 and T4 fail.

Uncaught failures (D1): Pekko's are in the `evidence:` segment of each golden (`uncaught=`); Rakka has no handler,
so there is nothing to record. The difference stays open for AC-SCH-015 / AC-SYS-015. No inventory row changes.
