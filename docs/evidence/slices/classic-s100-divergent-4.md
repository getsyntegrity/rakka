# `MessageBufferMap.drop` delivers `Dropped` to a reference (AC-UTIL-010)

Found by the audit of the `done` rows (2026-11-30): Rakka only handed a local struct to a closure. Pekko tells the given
reference `Dropped(msg, reason, sender, noSender)` for each buffered message, with no sender
(`util/MessageBuffer.scala:265-272`; `actor/ActorRef.scala:594`).

| Behaviour | Code | Recorded case |
|---|---|---|
| to an actor: one `Dropped` per message, FIFO, stored sender (or none), recipient `noSender`; the count; the id removed | `util/message_buffer.rs` `drop_to` over `drop` | uc-0579 |
| to `deadLetters`: published as `DeadLetter(Dropped(..), deadLetters, deadLetters)`, also to `AllDeadLetters` | the same, through the dead letters of the system | uc-0578 |

Measured through the jar: with `deadLetters` as the destination, subscribers of the `Dropped` channel receive nothing, only
the `DeadLetter` that carries it.

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_util_core`), before the code:
``error[E0432]: unresolved import `rakka_actor::event::Dropped` ``, ``error[E0599]: no method named `drop_to` found``.
GREEN: 1 passed. Both cases are integration cases (a real actor system).

New public API, additive: `event::Dropped { message, reason, sender: Option<ActorRef>, recipient: Option<ActorRef> }`,
`MessageBufferMap::<I, AnyMessage, Option<ActorRef>>::drop_to`. The closure form `drop` stays for other message types.

**Coordination with AC-EVT-008** (its own branch, not integrated): it adds the same `event::Dropped` with
`recipient: ActorRef`, plus `Channel::Dropped` and `EventStream::publish_dropped`. This slice adds only the type, because
this row needs no channel. When both meet, keep `recipient: Option<ActorRef>` (this row needs `noSender`) and the channel
and publisher of that branch.

Review finding (applied): the cases did not assert that `drop_to` sends without a sender. Both now print the sender each
listener sees (`from deadLetters`), recorded again from the JVM. Characterization: the replay passed without a code
change.

The other differences of the row are unchanged (`head()` is an `Option`; Q-UTIL-15 (b) for an absent id).
