# Phase 200: supervision, restart and DeathWatch

Independent review: pending (coordinator). Paths are under `actor/src/main/scala/org/apache/pekko/actor/`. Expected values:
Pekko 2.0.0 through `oracle/run.sh supervision` (JDK 17).

## Slice 1: AC-SUP-006.2 (closes), Q-SUP-2

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| a window of at least zero with no limit counts as a limit of 1 (A3, A4) | `FaultHandling.scala:61` | `RestartCount::request_at` | `a_window_without_a_limit_..` (unit, `classic_restart_window.rs`) | `sup-window-only`, `sup-restart-stats` |
| the first request opens the window, it does not slide, `<=` is inside (A1) | `FaultHandling.scala:66-81` | `request_in_window` | `the_window_opens_at_the_first_request_..`, `the_restart_beyond_the_limit_..` | `sup-window-limit` |
| the first request after it: count 1, new window, granted (A2) | `FaultHandling.scala:82-86` | `request_in_window` | `a_closed_window_starts_the_count_again` | `sup-window-reset`, `sup-window-zero-length` |
| `Duration.Inf` and a negative window are no window | `FaultHandling.scala:302-303` | `within_time_range: None`; a `Duration` cannot be negative | `without_a_window_the_count_is_never_reset` | `retries-window` (golden) |
| whole milliseconds, capped at `Int.MaxValue` | `FaultHandling.scala:550,662-663` | `window_millis` | `the_window_pekko_keeps_for_a_duration`, `the_window_is_whole_milliseconds_..` | `cases/oracle-only/restart-window.golden` |
| `maxNrOfRetries == 0` refuses before the window; the count is a JVM `Int` | `FaultHandling.scala:56,68` | `request_at` | `zero_retries_open_no_window`, `the_count_inside_a_window_wraps_..` | `sup-window-zero-retries`, `sup-restart-stats` |
| one for one and all for one apply it to their children | `FaultHandling.scala:554-565,667-679` | `cell.rs` `process_failure` | `all_for_one_applies_the_window_rule_..` | `sup-window-all-for-one` |

RED: `cargo test -p rakka-actor --test classic_restart_window`: `E0599 no method named with_within_time_range` (and
`with_max_nr_of_retries`); `--lib supervision::tests`: `E0425 cannot find type RestartCount`, `E0609 no field within_time_range`.
GREEN: lib 18 passed, `classic_restart_window` 5 passed.

Q-SUP-2 was approved by the Owner on 2026-11-30 (option a, "saturate as Pekko 2.0.0"): the cap is `Int.MaxValue`
milliseconds, as 2.0.0 does it, not the `u64` of the old card. The coordinator registers the decision and updates the card.

Public API: `OneForOneStrategy` and `AllForOneStrategy` gain the field `within_time_range: Option<Duration>` (**breaking** only
for a struct literal; there is none in the repository). Additive: `with_within_time_range`, `OneForOneStrategy::
with_max_nr_of_retries`, `SupervisorStrategy::within_time_range`, `supervision::ChildRestartStats`.

Mutants registered, not run: `closed-window-refuses-the-restart`, `closed-window-is-never-reopened`,
`window-without-a-limit-allows-none`, `window-is-not-capped`, `strategy-window-is-ignored`; the restart-limit patterns moved.
