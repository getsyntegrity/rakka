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

### AC-CELL-004: done (independent review pending)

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
