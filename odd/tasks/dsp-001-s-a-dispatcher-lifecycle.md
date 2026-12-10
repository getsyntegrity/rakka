# S-A: dispatcher register/unregister and inhabitants (production part of AC-DSP-001; unblocks AC-MBX-001 A1) (Owner, 2026-12-10)

Base: `origin/feat/pekko-rust-pilot-migration` = db115132 (#718 merged); rebased onto b33600fa68a2d10d594e9d06c6a65d85ac4a06ab (#719)
(Owner, 2026-12-10, see "Rebase onto #719"). Branch `slice/dsp-001-dispatcher-lifecycle`, worktree
`rakka-wt-dsp1`. Limit: 400 cumulative changed lines. Out of scope: deferred shutdown (`ifSensibleToDoSoThenScheduleShutdown`,
`shutdownTimeout`, S-B), task inhabitants of `unbatchedExecute` (AC-DSP-016.1), Q-DSP-9, inventory closure. No public API.

Agents run nothing deterministic (Owner policy 2026-12-08): every RED/GREEN/gate result is observed externally and checked off only with
its output.

Source of truth (Pekko 2.0.0): `AbstractDispatcher.scala:158-172` (`addInhabitants`: getAndAdd, then a negative result is reported
through `reportFailure` and thrown as `IllegalStateException("ACTOR SYSTEM CORRUPTED!!! A dispatcher can't have less than 0
inhabitants!")`), `:196-206` (`attach` = `register` then `registerForExecution`; `detach` = `unregister` then the shutdown check),
`:269-284` (`register` = +1; `unregister` = -1, then swap to the dead-letter mailbox, `becomeClosed`, `cleanUp`), `Dispatch.scala:130-134`
(`start` → `attach`), `FaultHandling.scala:247-274` (`finishTerminate` → `detach`, inside the `finally` chain). Spec:
`ActorModelSpec.scala:154-161` (interceptor: register/unregister once each), `:283-309`, `:359-381` (A1), `:499-506` (double stop).

## Plan

- [x] R1a (behavioral RED, compiles at base): `dispatcher_suspension_tests.rs` asserts `register`/`unregister` calls through the actor
  (A1, double stop, failed creation, wait-for-child, guardians at system shutdown). Expected: compiles; these 5 tests fail on
  `registers`/`unregisters` = 0
- [x] R1b (API RED): inhabitants accounting and negative-inhabitants corruption on a dispatcher of their own. Expected: E0599 on
  `register`/`unregister`/`inhabitants` (no such methods; same RED form as slice 1, abfab117)
- RED certified externally by the Owner (2026-12-10): R1a 756ad765726ade10d6dafd5ca87eaf190a478c74 and R1b
  dd84cc2ad47b53b3d2656cbf8ca2b88f9783fdf9, RESULT PASS, exit 0: both compiled independently (one build directory each), the five
  behavioral failures and the E0599 failures as expected, fmt passed on both. Evidence:
  `rakka-evidence-archive/dsp1-s-a-dd84cc2ad47b53b3d2656cbf8ca2b88f9783fdf9/R1-20261210T115851Z`.
- [x] R1c (behavioral RED, rejected start): `an_attach_rejected_twice_fails_the_supervisor_and_the_new_actor_never_starts` also asserts
  that `a` was registered once (Pekko `attach` registers before `registerForExecution`, nothing undoes it). Expected on R1c: MBX-RJ-05
  still equal, then fails on `registers` = 0. Certified by the GREEN script before GREEN is accepted.
- emergency_stop (evaluated, no new test): it detaches only through `finish_terminate` (`cell.rs:977`), the same call that R1a covers
  through `terminate` and `handle_child_terminated`; GREEN adds no code of its own on that path. An in-crate trigger needs the
  pathological queue of `tests/classic_emergency_stop.rs` (~60 lines), and that test is public-API only (cannot see `calls`). Residual
  risk, reported to the Owner.
- [x] GREEN: `Dispatcher { inhabitants: AtomicI64 }`, `inhabitants()`, `add_inhabitants` (report + throw on < 0), `register`,
  `unregister` (-1, then `detach_mailbox`); `ActorCell::start` registers before `register_for_execution`; `finish_terminate` detaches
  through `unregister`. Candidate committed after R1c (`register`/`unregister`/`add_inhabitants` beside `suspend`/`resume` in `cell.rs`,
  the counter in `dispatcher.rs`); observed in R2 and R3: the GREEN script certifies R1c RED on its evidence commit (17ca50d5, parent
  756ad765) and then the GREEN SHA
- [x] External gates on the GREEN SHA (tests, clippy, fmt, deny, coverage >= 95 % per crate, check.py, replay)
  R2 on 3fdbb97a (`dsp1-s-a-3fdbb97a…/R2-20261210T121819Z`): R1c RED and GREEN focused PASS; PR gate FAIL on clippy (`inhabitants()`
  read only by tests: now `#[cfg(test)]`, counter and accounting stay), package-check (submodule not initialized in the temporary
  worktree) and replay (binary in `CARGO_TARGET_DIR`, gate reads `<worktree>/target`); the last two are fixed in the R3 script.
  R3 on GREEN' 489f11bfd66b1be28b4fd95ad3e945ba8d0c621d (tree 5e429def596438d1fa71806e2f69618e6704dfb5): RESULT PASS, PR gate
  (`gates.py pr --no-reuse`) exit 0 in 371.073 s, dispatcher tests 16/16, R1c test ok
  (`rakka-evidence-archive/dsp1-s-a-489f11bfd66b1be28b4fd95ad3e945ba8d0c621d/R3-20261210T143536Z`).
- [ ] Recertification of the rebased candidate (R4: full PR gate, no reuse), see below
- [ ] Independent read-only review; mutants only if the reviewer asks

## Rebase onto #719 (Owner, 2026-12-10)

Certified SHAs, on base db115132 (kept: backup branch `backup/dsp-001-s-a-489f11bf`, evidence branches untouched):
R1a e8456374b02db367c130d00385dd4292d4bd1c51 (corrected twin 756ad765726ade10d6dafd5ca87eaf190a478c74), R1b
085b5dd5ffac5f15d01d4b99c22780d0036d3b10 (corrected dd84cc2ad47b53b3d2656cbf8ca2b88f9783fdf9), R1c 6dfba7b8e9fb1f662e0f5866c357eb993e9036f8
(evidence twin 17ca50d5755af3f66084d64c1fbb184ade785fba), GREEN 3fdbb97ad415b08d36ecd05f7e537ca0bae60d86, GREEN'
489f11bfd66b1be28b4fd95ad3e945ba8d0c621d. RED and GREEN are not repeated.

#719 is documentary; in code it only rewords two comments. One conflict, in `cell.rs` `impl Dispatcher` (GREEN 3fdbb97a): kept the
`register`/`unregister`/`add_inhabitants` block and #719's `suspend` reference `AbstractDispatcher.scala:316-323`. `git range-diff`:
commits 1-4 and 6 identical, 5 differs only in that line; the changed lines of the slice under `crates/` equal those of 489f11bf. Gate
evidence is valid only for its SHA, so the rebased candidate needs its own R4 certification.

## Lifecycle paths (all verified from source)

- attach: `ActorCell::start` (`cell.rs:474`) ← `system.rs:688-690` (guardians), `repointable.rs:220` (`point`, async children and
  failed creations via `new_with_failure`), `cell.rs:1870` (synchronous `context.actor_of`). A rejected start keeps the registration
  (Pekko: `register` precedes `registerForExecution`; nothing undoes it).
- detach: `detach_mailbox` (`cell.rs:1659`) only from `finish_terminate` (`cell.rs:1631`) ← `terminate` (1603), `emergency_stop` (977),
  `handle_child_terminated` (1943). A second `Terminate` finds the mailbox closed (dead letters), so `finish_terminate` runs once.
