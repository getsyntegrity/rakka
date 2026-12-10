# AC-MBX-001 A2 · slice 3: MBX-CC-01 concurrent mailbox replay (Owner GO + D5, 2026-12-10)

Base: `8591799a` (slice 2, PR #717). Upstream: Pekko 2.0.0 `9fbd2283`. Source of truth: `ActorModelSpec.scala:312-345` (isolation
`:76-84`, multi-thread default executor `:514-526`), `Mailbox.scala:216,230,255,262,277`, `Dispatcher.scala:80,146-171`.
D5 approved: MBX-CC-01b, the same scenario on `pekko.actor.default-dispatcher`, added to the oracle; its golden line comes only from the
JVM (`check_mailbox_oracle.py --record`). Limit: 400 changed lines. No production or public API change. D1 / Q-DSP-9 stay unresolved;
MBX-DS-04 stays out; inventory goes to slice 4. Agents run nothing deterministic: a step is checked off only with its observed output.

## Invariants
- Must hold: exactly 400 received, per-sender order, no overlapping turns, the actor ends idle (nothing stranded).
- May vary: interleaving of the 8 senders, number and length of turns, the thread of each turn.
- Forbidden: lost or duplicated message, out-of-order sender, overlapping turns (in Rakka `with_actor` takes the actor out of the cell,
  so an overlap shows as a lost message), a stranded message (the case times out).
- The harness does not serialize: producers released by a `Barrier(8)`, not joined before waiting, in-flight counted with atomics, the
  mutex only appends to the log, the actor started before sending.

## Steps
- [ ] 1. Evidence RED (not behavioral: the behavior exists): oracle case CC-01b, manifest row, oracle id, replay inputs `mb-0050`
  (CC-01) and `mb-0051` (CC-01b); no golden line, no recording, no Rust case. Expected: `check_mailbox_oracle.py` fails (manifest ids
  differ from the golden; CC-01b not in the golden); `recorded_mailbox_status_cases_match_pekko` fails (CC-01b neither recorded nor
  listed as not produced).
- [ ] 2. Golden: `check_mailbox_oracle.py --record` (+1 line, CC-01b, nothing else); `app record` of `mb-0050/0051` only. Expected RED:
  `app replay` diverges on the 2 new cases; `recorded_mailbox_status_cases_match_pekko` fails (`no Rust case for MBX-CC-01 …`).
- [ ] 3. GREEN: one harness function for both settings (`parallelism: 1` and `Settings::default()`); CC-01 leaves `PENDING`.
  Expected: replay 0 divergences, `recorded_pekko` passes, `check_mailbox_oracle.py --runs 3` passes, Rust stability loop (20 runs
  each, core count recorded). If CC-01b diverges here it is a behavioral RED: stop, the production fix is another slice.
- [ ] 4. Independent read-only review; the reviewer picks the mutants (`scripts/mutate`).
- [ ] 5. PR gate (external) on the exact SHA; gate + mutants <= 900 s.
- Debt, out of scope: OR-01/02/04, CL-01, CC-02, CC-04 keep the stale `PENDING` reason.
