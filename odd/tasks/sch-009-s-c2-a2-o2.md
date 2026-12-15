# S-C2-A2-O-2 — differential evidence: a subscriber whose queue fails (AC-SCH-009)

Base `73c9713e` (tree `5d011b63`), Pekko `9fbd2283`, branch `slice/sch-009-s-c2-a2-o2-differential`. Contract
`S-C2-A2-O-CONTRACT-r2.md` (SHA256 `1e71b69d82c7790ec4045fa9d6264b996ea87f606f4ec4f4f99f6bd3417ae1df`), decisions
`OWNER-SC2-A2-O-20261215`. Budget: 400 changed lines, golden included. No production change.

Replay exception (OD-2, extended): `SCH-TR-08` and `SCH-TR-09`. Recording from Pekko stays mandatory.

## Construction

- [x] `thrower` with its own mailbox type and cases `SCH-TR-08`, `SCH-TR-09` in `SchedulerOracle.java`, after the existing ones
- [x] Two ids in `cases/oracle-ids/scheduler.txt` and two `PENDING` entries
- [x] `closing_line` extracted from T1 with its assertion unchanged; T2 untouched; one new test for both cases
- [ ] Independent review
- [ ] External run: record three times, write the golden, compare, both controls, seal

## Declared substitution and its limits (O-2 only)

In Pekko one event stream carries `L1` and the report of the failed send. In Rakka `L1` is published on the stream of
the manual scheduler and the cell reports on the stream of the subscriber's `ActorSystem`. So the Rust comparison does not
show: `thrower` receiving the report of its own failed send (Pekko enqueues it in the failing queue, which lets it in),
the recursion guard of that report, or the order between `L1` and the report as one subscriber sees them.

`dispatch source` is `self.path.toString` (`dungeon/Dispatch.scala`) and `ActorPath` `Display`: neither prints a uid. The
only normalizations are `pekko://recovery/` to `pekko://subscriber/` and `(recovery)` to `(manual)`.

`InterruptedException`: Pekko also sets the interrupt flag of the timer thread; Rakka has no such flag. Nothing in the
compared line observes it. This is the thread re-interruption adaptation of Q-CELL-2 (extended to the scheduler
termination path by the Owner, 2026-12-12); it changes no observable failure semantics. Q-CELL-14 stays proposed.

Uncaught failures: Rakka has no handler, so there is nothing to record. The difference stays open (AC-SCH-015 /
AC-SYS-015).

## Not verified

Nothing was compiled, formatted, tested or run. The new test and the Java cases have never executed; no golden line
exists yet and none is written by hand. No RED is claimed: the comparisons are characterisation of code already in A2,
and the control with the production of `3d0be04a` is external. No inventory row changes.

## Integration with O-1

Both slices touch `SchedulerOracle.java`, `scheduler_tests.rs`, `scheduler_cases.rs`, `oracle-ids/scheduler.txt` and the golden.
Conflicts are resolved by union only, in the id order `05, 06, 07, 10, 08, 09`; no line of either side is dropped or edited.
After the union `SCH-TR-01..10` are recorded again three times and both controls run again (contract section 7).
