# AC-REF-001.3: `ActorRef.toString`

Pekko 2.0.0 (`9fbd2283…`). State: `done`, validation `oracle+spec`. Independent review (2026-11-29): passes. Q-REF-6 reads
"AC-REF-001.x" but its affected rows are 001.1 and 001.2 and it asks about members `toString` does not read; the reading is
reported to the Owner. Dependency AC-PATH-014 is
`done`.

## Traceability

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| `Actor[<path>#<uid>]` for a ref with a uid; the uid is a signed `Int` | ActorRef.scala:186-188 | `impl Display for ActorRef` | unit `actor::actor_ref::tests::the_text_carries_the_uid_only_when_it_is_defined` (negative and extreme uids); recorded case `ref-text` |
| `Actor[<path>]` for uid 0 | ActorRef.scala:187 | same | same unit; `ref-text` (`deadLetters`) |
| A1: the uid shows in the text of a selection | ActorSelectionSpec.scala:346-349; ActorSelection.scala:114-116 | `impl Display for ActorSelection` (AC-REF-026) | `a_selection_prints_its_anchor_with_the_uid_and_its_elements`; recorded case `st-context` |
| A2: `deadLetters` prints without uid in the guardians' unhandled warning | LocalActorRefProviderSpec.scala:76, :89, :102 | same `Display` | `a_message_no_guardian_acts_upon_is_published_as_unhandled` (`classic_actor_ref_text.rs`) |
| A3: two incarnations of a path differ in text | ActorSelectionSpec.scala:139-143 | uid in the text | `two_incarnations_of_a_name_differ_in_text_and_order_but_not_in_path`; `ref-text` |
| No kind of reference this row covers overrides it | no `toString` in the other ref classes of ActorRef.scala, RepointableActorRef.scala | one `impl` on the only public reference type | inspection |

One reference of Pekko does override it: `StandardOutLogger` (`"StandardOutLogger"`, Logging.scala:1129). It is a logging
facility Rakka does not have; it belongs to the logging rows, not to this contract.

Q-REF-6 (`proposed`) writes "AC-REF-001.x" in its text; its list of affected rows names 001.1 and 001.2, not this one, and this
contract declares no decision. The row reads none of the accessors the question is about.

## API change (additive)

`ActorRef` implements `Display`; `Debug` still prints the same text.

## TDD

RED before the `impl` (`cargo test -p rakka-actor --lib actor::actor_ref`): `E0599 ActorRef doesn't implement std::fmt::Display`.
GREEN: 3 passed. The text itself already existed through `Debug`, so the tests with real actors are characterization.

## Pending

Mutant `ref-text-prints-an-undefined-uid` (new) and `ref-text-omits-the-uid`: registered, not executed (Q-X-23). Coverage and full
replay: run by the coordinator.
