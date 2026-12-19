# STR-003: independent reviews C3 and C4, and what was done with each finding

Read-only reviews by an agent that did not write the code, each over a frozen commit, with `Read`, `Grep` and `Glob` only. They ran nothing.
C3: `aac1b227` (end of B5), verdict CHANGES_REQUIRED, 0 blockers, 1 major. C4: `c018f046` (B6 and the closing), verdict CHANGES_REQUIRED,
0 blockers, 1 major. Reports: `rakka-pending-2026-12-18/str-003-native-failure/refactor/review-c3/report.md` and `review-c4/report.md`.

A verdict CHANGES_REQUIRED stays on the record. The correction commits are the answer to it; whether it is lifted is for a new review of the
corrected commit, and for the Owner where a finding is a decision.

## C3, over `aac1b227`

| Finding | Disposition |
|---|---|
| MAJOR 1: the corrupted dispatcher still throws a `Throwable` (NF-15) | Fixed by B6 (`279b6562`): `RuntimeError::DispatcherCorrupted`, reported, then a real panic. C4 confirms it for criterion 7. Its RED is the compile error of `str-003-retrospective-red.md` |
| MINOR 1: a user cannot recover the typed cause of a failed termination; the doc of `GuardianFailed` is misleading | The variant is removed (Q-SYS-12 (b)); the doc of `SchedulerStopped` is corrected. A `downcast_ref` on the cause would be new API: not done |
| MINOR 2: `Break` outside `close()` differs from Pekko | Written down in ADR-0002 and in the audit as latent, to be settled before S-B1. No producer exists |
| MINOR 3: assertions that no longer test the runtime | Listed in the oracle audit, with their authority (Q-SCH-17, Q-SCH-19 (a)) |
| MINOR 4: no RED log for any B5 commit | Recovered for NF-11, NF-13, NF-14 and B6 only (`str-003-retrospective-red.md`). `fc1b4ef8`, `c8d5f5c9` and `d9ec06e4` state a RED in their messages and have no log; not recreated, because it was not asked |
| MINOR 5: the harness prints `RejectedExecutionException: ` with a trailing colon for `ActorError::Rejected` | Not changed: no recording reaches it; a change needs its own RED |
| MINOR 6: stale text | Corrected where it was still true: `termination.rs`, `execution_context.rs`, ADR-0002, `owner-batch-02.md`. The `jvm_view.rs` lines named were already fixed |

## C4, over `c018f046`

| Finding | Disposition |
|---|---|
| MAJOR 1: `TerminationError::GuardianFailed` and `SchedulerStopped` have no production producer | A decision: Q-SYS-12 (b) accepted. `GuardianFailed` is removed, test-first (RED: `stop_called_directly_after_the_failure_leaves_the_public_future_pending` failed on `!walker.termination.is_completed()`); `SchedulerStopped` stays under the exception of Q-SCH-15 until S-B1. Criterion 10 is held with that one exception |
| MINOR 1: criterion 4 list incomplete; `RuntimeError::CellNotMade(Failure)` is outside it | The record lists what the search cannot see; the one item outside the criterion is accepted as an exception by Q-SUP-23 (a) |
| MINOR 2: category D says the first panic is raised; the code raises the last | The inventory and the test comment are corrected, and `when_two_steps_of_finish_terminate_panic_the_last_one_reaches_the_caller` pins the rule. The mutant that reverses the order fails it |
| MINOR 3: a pool-task panic is dropped, not reported | ADR-0002, the plan and the inventory now say contained and dropped |
| MINOR 4: three sites in the wrong category | Corrected in the inventory |
| MINOR 5: the audit misses the `callbacks-failing` replacement | Added; eleven comparisons are now counted in Q-SCH-19 |
| MINOR 6: the audit understates what `SCH-TR-09` loses | The sentence difference is in the audit and in Q-SCH-18 |
| MINOR 7: two compared fields are constants on both sides | Stated in the audit and in Q-SCH-19 |
| MINOR 8: a new test claims more than it checks | The cell of the test now holds a child, and the mutant that does not clear the children fails it |
| MINOR 9: a loop runs the same case twice | The comment says it: two panic texts of one failure. The cases are kept |
| MINOR 10: stale text | `termination.rs` and the context of ADR-0002 corrected |

Mutants the reviews proposed and that were run in a copy outside the tree: reverse the order of `and` in `finish_terminate` (killed by the new
test), do not clear the children of an emergency stop (killed by the strengthened test). `cell.rs:926` (`stopped.and(finished)`) had no killing test; the closure adds `when_both_steps_of_an_emergency_stop_panic_the_last_one_reaches_the_caller` (retrospective: it passes on unchanged code) and the mutant is in the closure plan. Not run: `scheduler.rs:208` (ignore the `Break` of a
due task), `system.rs:93`, `scheduler.rs:550`, `supervision.rs:40`, `cell.rs:1778`, `failure.rs:290`; they remain for a campaign that the reviewer chooses (Q-X-31).

## Review of the corrections (C4b), over `e713daa8`

Verdict APPROVED, 0 blockers, 0 majors, seven minors, all about documents and comments. They were corrected in the next commit, which changes
no production logic: the audit lists the weak assertions it had left out and no longer says that a proposed decision authorizes anything; the
context of ADR-0002 is in the past tense; the dispatcher rows of the plan and the inventory agree (a pool task is dropped, as before the
migration, which the text of Q-MBX-17 did not say; the owner batch now says it); category C says where the panic is only dropped; the two
proposals Q-SYS-12 and Q-SUP-23 state the case against their own recommendation, and the recommendation of Q-SYS-12 is now (b); the
documents of the decisions and of the comments are consistent. The mutant `cell.rs:926` is accounted for above. The final commit has not been
read by a reviewer: it changes documents and doc comments only (see its `git show --stat`).
