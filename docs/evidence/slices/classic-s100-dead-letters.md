# SuppressedDeadLetter: AC-CELL-011, AC-CELL-013.3, AC-REF-016, AC-MBX-021

Under Q-X-25/Q-X-27, after independent review: AC-CELL-013.3 `done` (passed); AC-MBX-021, AC-CELL-011 and AC-REF-016
`partial` on open decisions. Pekko paths are under `actor/src/main/scala/org/apache/pekko/` of 2.0.0, Rakka paths under
`crates/rakka-actor/`.

## RED and GREEN

`cargo test -p rakka-actor --test classic_suppressed_dead_letters`, before any production change: compile error
`E0432: unresolved import rakka_actor::event::SuppressedDeadLetter`. With only the type and the two channel variants:
`FAILED. 1 passed; 4 failed` (each failure a timeout waiting for the events). After the publication: `5 passed`.

`cargo test -p rakka-actor --test classic_dead_letter_suppression_spec`, with `suppress_dead_letters_of` doing nothing:
`left: ["DeadLetter SuppressedMsg …", "DeadLetter NormalMsg …"] right: ["DeadLetter NormalMsg …"]`. After the registry: passes.

`tests/classic_watch_already_dead.rs` is characterisation (the behaviour existed): no RED is claimed.

Cases `sdl-*` (`cases/scenario-suppressed-dead-letters.jsonl`) were recorded from Pekko 2.0.0; Rakka printed the same bytes.
Repeated: 30 of 30 without differences for the first five, 20 of 20 for `sdl-user-marker` and two others.

## Traceability

### AC-CELL-011 (PoisonPill)

| Clause | Pekko | Rakka | Test / recorded case |
|---|---|---|---|
| Ordinary user message, handled in order, calls `self.stop()` | `actor/ActorCell.scala:595` | `actor/cell.rs` `process_message` | `stops_when_sent_a_poison_pill_after_answering_the_requests_sent_before_it`; `pp-replies-then-stop`, `turn-pill-in-queue`, `turn-pill-first` |
| Auto-received: `receive` never sees it | `ActorCell.scala:595` | same | same test |
| `PossiblyHarmful` | read only by remoting | none | no local behaviour |
| `DeadLetterSuppression`: undelivered, it is `SuppressedDeadLetter(msg, sender or deadLetters, deadLetters)` | `actor/Actor.scala:47`, `actor/ActorRef.scala:688-695,711` | `event/mod.rs` `suppresses`, `actor/system.rs` `DeadLetters` | `suppressible_messages_to_a_stopped_actor_..`, `..to_dead_letters_..`; `sdl-pill-to-stopped`, `sdl-to-dead-letters`, `sdl-pill-pending-close` |
| The same **through a selection with no destination** | `ActorRef.scala:675-686` | publishes nothing | **missing: Q-REF-10 (proposed)** |

### AC-CELL-013.3

| Clause | Pekko | Rakka | Test / recorded case |
|---|---|---|---|
| After detach a user message is `DeadLetter(msg, sender, receiver)` | `dispatch/Mailboxes.scala:68-72`, `AbstractDispatcher.scala:279-285` | `cell.rs` `enqueue_user`, `dispatch/dead_letter_mailbox.rs` | `a_user_message_is_forwarded_..`; `dl-after-stop-several`, `dl-after-stop-explicit-sender` |
| A `DeadLetter` is not published again | `Mailboxes.scala:69` | `DeadLetterMailbox::enqueue` | `a_message_that_already_is_a_dead_letter_is_dropped`; `dl-sysmsg-after-close` |
| A system message is `DeadLetter(msg, receiver, receiver)` | `Mailboxes.scala:62-63` | `DeadLetterMailbox::system_enqueue` | `a_system_message_is_forwarded_..`; `dl-sysmsg-after-close` |
| `Terminate` and `DeathWatchNotification` then are `SuppressedDeadLetter(msg, receiver, deadLetters)` | `dispatch/sysmsg/SystemMessage.scala:247,280-285`, `ActorRef.scala:688-695` | `DeadLetters::special_handle` | `stopping_a_stopped_actor_..`, `a_death_notification_for_a_stopped_watcher_..`; `sdl-terminate-of-stopped`, `sdl-notice-dead-watcher` |
| `cleanUp` moves pending system, then user messages | `dispatch/Mailbox.scala:354-368` | `cell.rs` (the turn that closes the mailbox) | `dl-sysmsg-pending-close`, `turn-stop-on-in-queue-dl`, `sdl-pill-pending-close` |
| What `cleanUp` moves keeps its sender, its recipient and its order | `Mailbox.scala:354-368`, `Mailboxes.scala:68-72` | same | `messages_still_queued_when_the_mailbox_closes_keep_sender_recipient_and_order` (characterisation); `sdl-cleanup-keeps-sender` |
| Closing while a drained batch remains sends the rest to dead letters | `Mailbox.scala:303-334` | `process_all_system_messages` | `dl-sysmsg-after-close`, `MBX-OR-05` |
| A1: a watch of a dead actor gets `Terminated` | `DeathWatchSpec.scala:144-151` | `DeadLetters::special_handle` (`Watch`) | `notify_with_one_terminated_message_when_an_actor_is_already_dead`; `w04-watch-already-terminated`, `i08-old-ref-watch-existence-not-confirmed` |

Not reproduced, and not part of the contract text: `Mailbox.scala:325-337` publishes an `Error` if `deadLetterMailbox.systemEnqueue`
throws. No public path was found that makes it throw (a subscriber's failing `tell` is caught inside the send). The interrupted
branches of the same lines are excluded by Q-CELL-2.

### AC-MBX-021

| Clause | Pekko | Rakka | Test / recorded case |
|---|---|---|---|
| One closed mailbox per system | `Mailboxes.scala:54-67` | `SystemInner::dead_letter_mailbox`, which holds no queue | structural |
| User enqueue: `DeadLetter(msg, sender, receiver)`, sender defaulting to `deadLetters` | `Mailboxes.scala:68-72` | `DeadLetterMailbox::enqueue` | the two user-message unit tests; `dl-after-stop-*` |
| A `DeadLetter` is dropped | `:69` | same | `a_message_that_already_is_a_dead_letter_is_dropped` |
| System enqueue: `deadLetters ! DeadLetter(handle, receiver, receiver)` | `:62-63` | `system_enqueue` | `a_system_message_is_forwarded_..`, `the_other_system_messages_are_dead_letters_too_..`; `sdl-terminate-of-stopped` |
| `systemDrain` empty; nothing is stored | `:54-67` | closed queues | `after_clean_up_enqueue_hands_the_message_back_and_drain_stays_empty`, `a_closed_mailbox_hands_the_message_back_for_dead_letters_and_queues_nothing` |
| `deadLetters` on the wrapped message: `Watch` answered, `Unwatch` ignored, suppressed published as such, rest published | `ActorRef.scala:665-692,708-724` | `DeadLetters::special_handle` | `MBX-OR-05`, `mb-0014`, `sdl-*` |

`dequeue`/`hasMessages`/`numberOfMessages` of the closed mailbox have no Rakka accessor: there is no object to ask.

**Missing: Q-EVT-9 (proposed).** The row's contract says that for user messages the `DeadLetter` is published unless it is
`DeadLetterSuppression`; how a user's type declares that is not decided. The "(AC-REF/EVT)" parenthesis of the contract's
"Comportamiento" paragraph closes its sentence about system messages and does not move the user-message sentence elsewhere.

**Noted for the reviewer.** A1 of the contract cites `ActorWithBoundedStashSpec.scala:119-146`, which needs `Stash` (not ported;
AC-MBX-003 keeps it).

### AC-REF-016 (deadLetters)

| Clause | Pekko | Rakka | Test / recorded case |
|---|---|---|---|
| `/deadLetters` of the root | `actor/ActorRefProvider.scala:421-424` | `actor/system.rs` | `sdl-to-dead-letters` |
| A message is `DeadLetter(msg, sender or deadLetters, deadLetters)` | `ActorRef.scala:708-715` | `DeadLetters::tell` | `dl-to-deadletters-no-sender`, `dl-to-deadletters-explicit-sender` |
| A `DeadLetter` received is published as it is, unless handled | `:711` | same | `MBX-OR-05`, `dl-sysmsg-after-close` |
| Suppressible: `SuppressedDeadLetter`, also on `AllDeadLetters`, no `DeadLetter` | `:688-695` | `DeadLetters` | `must_suppress_message_from_default_dead_letters_logging_sent_to_dead_letters` (`DeadLetterSupressionSpec.scala:74-106`, A1-A3); `sdl-to-dead-letters`, `sdl-user-marker` |
| `Identify` answers `None` (with a sender) | `:710` | `tell_no_such_actor` | `identify-deadletters` |
| `Identify` with no sender | `:710` (`NullPointerException` from `tell(.., noSender)`) | published | **missing: Q-REF-7 (proposed)** |
| Suppressible message selected **below** `/deadLetters` | `:675-686` | nothing | **missing: Q-REF-10 (proposed)** |
| How a user's type is marked | `:573` | `EventStream::suppress_dead_letters_of` | **provisional: Q-EVT-9 (proposed)** |

Also relevant: Q-REF-12 (proposed). The filter is by event type, so it covers `AllDeadLetters` too: the system's own `deadLetters`
is never handed a `DeadLetter` (`dead_letters_subscribed_to_all_dead_letters_does_not_publish_without_end`, characterisation).

## Dependencies (specific-dependency rule)

| Dependency | State | What these rows need from it |
|---|---|---|
| AC-EVT-008 | pending | `DeadLetter`, `SuppressedDeadLetter` and their publication: here. `Dropped`, `WrappedMessage`: not needed |
| AC-REF-015 | pending | the inherited `specialHandle`, as `deadLetters` runs it: here. `EmptyLocalActorRef` of a missing path: not needed |
| AC-REF-016 | partial | for 013.3 and MBX-021 only the wrapped-message handling; none of Q-EVT-9, Q-REF-7, Q-REF-10 applies to what AC-CELL-013.3 asks of a closed mailbox |
| AC-DW-002 | partial (Q-DW-1) | `Watch` of a closed mailbox answered with `existenceConfirmed = false` (w04, i08) |
| AC-MBX-003 | partial | pending messages reach the dead-letter mailbox; stash and `NoMessage` not needed |
| AC-CELL-008.1 | partial | for AC-CELL-011, that `stop()` stops: nothing about remote children is needed |

## Public API

- New: `event::SuppressedDeadLetter`, `Channel::SuppressedDeadLetter`, `Channel::AllDeadLetters`,
  `EventStream::suppress_dead_letters_of::<M>()` (provisional, Q-EVT-9).
- **Incompatible:** `Channel` gained two variants, so an exhaustive `match` on it outside the crate no longer compiles. Consumers
  found in this repository: none match on it (the parity harness only builds it). `Channel` is now `#[non_exhaustive]`, in
  the same change, so that later channels break nobody: outside the crate a `match` needs a wildcard arm.
- `suppress_dead_letters_of::<SuppressedDeadLetter>()` is accepted and documented as not to be done (Q-EVT-9): with the
  system's `deadLetters` subscribed to that channel it would publish without end.
- Behaviour: subscribers of one event on several channels receive it once.

## Not verified

`tools/package/check.py` stops here at "upstream/pekko is not initialized" in this worktree (its other checks reported no
failure). Coverage, the full replay and the gates were not run. Mutants are registered in `check_divergence.py` and listed in
`docs/evidence/mutation-pending.tsv`; none was run (Q-X-23).
