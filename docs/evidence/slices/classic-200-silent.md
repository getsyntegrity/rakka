# Silent divergences (audit 2026-11-30, section 4)

Source paths are under `actor/src/main/scala/org/apache/pekko/`. Expected values: Pekko 2.0.0 through
`oracle/run.sh silent` (JDK 17). Independent review: pending. No row is closed by this work.

## 1: a watch on the recipient of a missed selection (AC-REF-015, `partial`)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| `Watch` of the empty ref is answered `DeathWatchNotification(false, false)`; also for `watchWith` | `actor/ActorRef.scala:651-670` | `actor/selection.rs` `send_system` | `classic_watch_missed_selection.rs` | `si-watch-missed` |

RED: `cargo test -p rakka-actor --test classic_watch_missed_selection`: `timed out waiting for the first Terminated`.
GREEN: 1 passed. No API change. Behaviour change: the watcher now receives `Terminated` (before: nothing, forever).
Missing for the row: `SuppressedDeadLetter` of a suppressed message (Q-REF-10, proposed).

Mutant registered, not run (Q-X-23): `watch-of-a-missed-selection-is-ignored`.
