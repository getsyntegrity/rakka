# Events and logging (phase 200)

Pekko paths are under `actor/src/main/scala/org/apache/pekko/` of 2.0.0 unless another module is named; Rakka paths under
`crates/rakka-actor/`.

## Q-X-30: production behaviour and test infrastructure

| Line | Produced by | Owner row |
|---|---|---|
| Warning `unhandled message from <sender>: <msg>` | only `testkit/.../TestEventListener.scala:582-584` | AC-TK-005.3 A7 |
| Warning `received dead letter ..`, `dropped message from ..` | only `testkit/.../TestEventListener.scala:569-588` | AC-TK-005.3 |
| `UnhandledMessage` on the event stream | runtime, `actor/Actor.scala:652-664` | AC-CELL-004 |
| Debug `unhandled message from ..` (`debug.unhandled`) | runtime, `event/Logging.scala:164-173` | AC-EVT-010 |
| Info `Message [..] .. was unhandled` | runtime, `event/DeadLetterListener.scala:142-164` | AC-EVT-009 |

A search of every `src/main` for the three Warning texts finds only `TestEventListener` (and the runtime Debug above).

Other rows where the same separation applies (not closed here; each needs its own verification): AC-SYS-003.1 (A1-A3),
AC-SUP-014 (the guardian spec's Warning), AC-PATH-015 (its spec's Warning), AC-EVT-009 (A5/A6 `received dead letter`),
AC-EVT-010 (A3). Not equivalent: AC-SUP-003, whose Warning is published by the runtime's supervision logging.

### AC-CELL-004: done (independent review: PASS)

| Clause | Pekko | Rakka | Test / recorded case |
|---|---|---|---|
| Unhandled `Terminated(dead)` throws `DeathPactException(dead)`, text and `dead` | `actor/Actor.scala:276-284,660` | `actor/props.rs` `default_unhandled` | `classic_actor_ref_text.rs`, `classic_exception_payloads.rs`; `rt-death-pact-order`, `xp-death-pact-*` |
| It is a `NoStackTrace` (Q-CELL-11) | `:283` | `actor/fault.rs` | `classic_no_stack_trace.rs`; `nst-*` |
| Anything else is `UnhandledMessage(msg, sender, self)` on the stream | `:661` | `publish_unhandled` | `classic_tell.rs`; `unh-sender-none`, `unh-sender-explicit` |
| `UnhandledMessage` is one of `AllDeadLetters` | `:297-302` | `event/mod.rs` `publish_unhandled` | `a_subscriber_of_all_dead_letters_is_told_the_unhandled_messages` (RED: timeout); `uh-all-dead-letters` |
| `unhandled` can be overridden | `:658` | `Actor::unhandled` | `classic_around_hooks.rs`; `bh-hooks-become` |
| A1 guardians (`LocalActorRefProviderSpec.scala:69-106`) | same | same | `classic_actor_ref_text.rs`, `a_message_no_guardian_acts_upon_is_no_dead_letter` (characterisation); `rt-guardians-unhandled` |
| A1 Warning line | `TestEventListener.scala:582-584` | none | moved to AC-TK-005.3 A7 (Q-X-30) |
| A2 death pact reaches the supervisor (`DeathWatchSpec.scala:216-245`) | same | supervision | `rt-death-pact-order`, `d01`-`d05` |

Dependencies: AC-DW-007 `done`. AC-EVT-010 is needed only for the publication itself; `WrappedMessage` (AC-EVT-008) and the
Debug forwarder are not part of what `unhandled` does.

### AC-SYS-003.1: stays partial

Verified: the three guardians, and a message none acts upon is an `UnhandledMessage` and no `DeadLetter`. Missing:
`/user` built from `guardianProps` (AC-SYS-009); the root's `temp` container and `extraNames`
(`actor/ActorRefProvider.scala:553-558`); A4, `resolveActorRef` of a URL-encoded child name; a test that the root is its own
parent.

## AC-EVT-013.1: done (independent review: PASS)

`event/logging.rs`; Pekko `event/Logging.scala`. Unit tests `src/event/logging/tests.rs` (RED: 4 of 6 failed with the
template returned unformatted); recorded cases `la-0001`..`la-0019` (`LoggingAdapterOracle.java`).

| Clause | Pekko | Cases |
|---|---|---|
| `{}` takes the next argument; no rescan of what was put in | `:1543-1570` | LF-ONE, LF-FOUR, LF-NOT-RESCANNED, LF-BRACES |
| Arguments left over, or placeholders left over | `:1546-1560` | LF-LEFT*, LF-FEW, LF-NO-ARGS |
| A single array is the argument list (a slice here, Q-EVT-3) | `:1533-1537` | LF-*-ARRAY |
| Every overload, causes, warning with cause falling back to the message | `:1225-1226,1238-1475` | LF-CAUSE, LF-WARNING-CAUSE, LF-ENABLED |
| Nothing is formatted for a disabled level | `:1238-1475` | LF-DISABLED, LF-NOTIFY-DISABLED |
| `isEnabled`, `log(level, ..)`, `notifyLog` of an unsupported level | `:1477-1531` | LF-LEVELS, LF-NOTIFY-UNSUPPORTED |

New public API (additive): `event::{LogLevel, LoggingAdapter, format_log_template}`, macros `log_error!`, `log_warning!`,
`log_info!`, `log_debug!` (and the hidden `log_with!`). Not part of the row: `mdc` (AC-EVT-014), publication to the bus
(AC-EVT-013.2), `levelFor`/`classFor` (AC-EVT-012).

## AC-EVT-008: partial

`event::Dropped { message, reason, sender: Option<ActorRef>, recipient: Option<ActorRef> }` was already integrated
(AC-UTIL-010, `classic-s100-divergent-4.md`) and is kept as is; new: `Channel::Dropped`, `EventStream::publish_dropped` (`actor/ActorRef.scala:594-603`; `tests/classic_dropped.rs`, RED: unresolved import). Whoever
discards a message (AC-UTIL-010) publishes it with `publish_dropped`; `Dropped::apply` without a sender is `sender: None`.
Missing: `WrappedMessage.unwrap`, the user's `DeadLetterSuppression` (Q-EVT-9), selections (Q-REF-10), a recorded `Dropped`.

## AC-EVT-010: partial

| Clause | Pekko | Rakka | Test / recorded case |
|---|---|---|---|
| `UnhandledMessage` published on the stream, one of `AllDeadLetters` | `actor/Actor.scala:297-302,661` | `publish_unhandled` | `uh-all-dead-letters`, `unh-*` |
| `debug.unhandled` starts `/system/UnhandledMessageForwarder`, otherwise nothing | `event/Logging.scala:164-176` | `forward_unhandled_as_debug` | `uf-0005`..`uf-0007` |
| `Debug(recipient path, recipient.getClass, "unhandled message from <sender>: <msg>")` | `:168-170` | `UnhandledForwarder`, `java_class` | `uf-0001`..`uf-0004`; `classic_unhandled_debug.rs` (RED: timeout) |
| A3 Warning | `testkit/.../TestEventListener.scala:582-584` | none | AC-TK-005.3 A7 (Q-X-30) |

Missing: `<msg>` of a message of any other type (Q-EVT-10, proposed); `WrappedMessage` (AC-EVT-008).
API: `Settings` gained the public field `debug_unhandled` (**incompatible** for a struct literal naming every field);
`EventStream::publish_unhandled` is now public.

## AC-EVT-012: stays pending

A1-A3 need loggers (AC-EVT-011) and per-actor MDC (AC-EVT-014); A4 needs serialization with `serialize-messages`.

## Review fixes

Independent review: AC-CELL-004 and AC-EVT-013.1 pass. Behaviour change: subscribers of `AllDeadLetters` now also receive
`UnhandledMessage` (and `Dropped`). The root guardian's `logClass` is `LocalActorRefProvider$$anon$2` (`uf-0008`; RED: the
test printed `LocalActorRef`). `classic_dropped.rs` is registered in `UNIT_MUTANTS`.

## Q-REF-10 (b): suppressed messages a selection cannot deliver

| Pekko `actor/ActorRef.scala` | Rakka `actor/selection.rs` | Test / recorded case |
|---|---|---|
| A selection that ends at an `EmptyLocalActorRef` or below `deadLetters`: `SuppressedDeadLetter`, no `DeadLetter` (`:675-686`) | `answer_not_found` | `sdl-selection-missing`, `sdl-selection-dead-letters` (RED: 3 of 3 diverged) |
| Silent after a fan-out; a pattern that matches nothing is no fan-out (`ActorSelection.scala:243-262`) | the walk | `sdl-selection-wildcard` |
| A `DeadLetter` told to that ref: only what `specialHandle` takes of its message (`:686-687`) | `EmptyLocalActorRef::tell` | `a_dead_letter_told_to_the_recipient_of_a_miss_..` (RED: a plain dead letter) |

Not touched: system messages sent to an empty ref (`watch` of a missed selection), which another slice owns.

AC-CELL-011: done (independent review: PASS); its other clauses are in `classic-s100-dead-letters.md`.
AC-REF-016: partial (Q-EVT-9, Q-REF-7). AC-REF-014: partial (Q-REF-8, Q-REF-9, Q-REF-11; A11).

### AC-EVT-015: partial (markers)

| Clause | Pekko | Rakka | Test / recorded case |
|---|---|---|---|
| `LogMarker(name, properties)` text, `Security` = `SECURITY` | `Logging.scala:1700-1735` | `event/marker.rs` `LogMarker` | `event::marker::tests`; `ml-0011`, `ml-0012`, `ml-0001` |
| `ActorLogMarker.deadLetter` | `ActorLogMarker.scala:24-34` | `actor_log_marker_dead_letter` | `ml-0013` |
| Marker methods per level, error with cause, `{}` formatting, level per marker | `Logging.scala:1751-1766` | `MarkerLoggingAdapter` | `ml-0001`-`ml-0010`; RED: `cargo test -p rakka-actor --lib event::marker` (E0433 `LogMarker` not found), recorded test RED `no recorded marker-logging-case cases` |

Missing: publication of `Info3`/`Error` events (needs AC-EVT-012 `LogEvent` and AC-EVT-013.2 `BusLogging`), and the use by
the `DeadLetterListener` (AC-EVT-009). Difference without a decision: properties are text; a Scala `Map` of more than four
entries prints in hash order, a `LogMarker` here in insertion order.
