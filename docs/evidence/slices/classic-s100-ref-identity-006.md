# AC-PATH-006: the public surface of `ActorPathExtractor`

Pekko 2.0.0 (`9fbd2283…`). State: **stays `partial`**. The one open item is the registration of Q-PATH-8: the Owner's answer is
not in `docs/decisions/owner-decisions.tsv`. Independent review (2026-11-29): `partial` is correct.

## The Owner's instruction (2026-11-29, relayed to this slice, not yet registered)

"I authorize an idiomatic Rust public surface preserving the observable behaviour of Pekko's extractor. First verify whether
from_string fully satisfies that contract. If it does, reuse it and document the equivalence. If not, implement the missing public
capability by TDD. No redundant APIs; do not close AC-PATH-006 without sufficient evidence."

## Verification: `from_string` does not satisfy the contract

The extractor (`Address.scala:222-233`) returns `Option[(Address, elements)]` with the elements as written. `from_string`
(Pekko: `ActorPath.scala:73-76`, a consumer on top of it) loses them: it drops empty elements (`pekko://sys/` and `pekko://sys`
give the same root), reads `a#007` as name and integer uid, and rejects `a#x`, which the extractor accepts. `actorSelection`
builds its elements from the raw text, and `resolveActorRef(String)` will. So the capability was published.

## API change

- Added: `rakka_actor::actor::actor_path_extractor(&str) -> Result<Option<(Address, Vec<String>)>, NumberFormatError>`, the
  function that was crate-private. No new type, trait, error or second parser.
- `ActorPath::from_string` now calls it instead of repeating its rule. Same signature.
- Nothing removed or renamed. Consumers: none break; `actorSelection` already called it.

## Traceability

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| `(Address, elements)` without the leading empty element | Address.scala:226-227 | `actor_path_extractor` | `tests/actor_path_extractor_spec.rs` (ActorPathSpec.scala:26-49); pa-0440, pa-0444, pa-0445 |
| Elements kept as written: empty, `#uid` numeric or not, percent escapes; query dropped | Address.scala:149-162, 227 | `split` | `the_elements_are_kept_as_they_are_written`; pa-0450..pa-0453 |
| `#fragment` glued to the last piece; with an empty path it goes with the dropped piece | Address.scala:149-162 | `split` | same test; pa-0454, pa-0455 |
| `pekko://sys` has no element, `pekko://sys/` one empty one | Address.scala:149-162, 227 | same | same test; pa-0446, pa-0447 |
| `None`: syntax error, no raw path, no valid address, relative URI, octet out of range but an `int` | Address.scala:224-231 | `uri_unless_malformed`, `Address::from_uri` | `text_that_is_no_absolute_actor_path_extracts_nothing`; pa-0441, pa-0442, pa-0448, pa-0449, pa-0456 |
| The `NumberFormatException` escapes (Q-PATH-7) | Address.scala:223-233 | `Err(NumberFormatError)` | `an_embedded_ipv4_octet_that_overflows_is_a_number_format_error`; pa-0443 |

The ten cases `AP-01`..`AP-09`, `AP-NFE-01` are pa-0440..pa-0449: removed from `UNIT_TESTED`, recorded from the oracle, and their
recorded output is byte for byte the preserved fixture. The fixture and its unit test stay as they were. Seven cases are new
(`AP-10`..`AP-16`, added to `PathAddressOracle`).

## `from_string` behaves as before

The inputs of `tools/parity/fuzz_diff.py` for seeds 1, 2 and 3 (100000 each, 282168 after dropping lone surrogates; 45098 parse)
were run through `classic-parity path-from-string-lines` built before and after the change: the two outputs are byte identical
(`cmp`; SHA-256 `72f4e008a78ad3644ae35e6f2dc6aa759ffeb887e74ce4014489c1c6714a9e2c`). Also `tests/actor_path_spec.rs` (18) and the
recorded path cases pass. This compares Rust with Rust; parity with Pekko is what the recorded cases and the replay show.

## TDD

RED (`cargo test -p rakka-actor --test actor_path_extractor_spec`): `E0432 unresolved import
rakka_actor::actor::actor_path_extractor`. That RED is the visibility only. The behaviour already existed, so the assertions on it
are characterization and passed on their first run (4 passed).

## Pending

- Q-PATH-8: registration in `owner-decisions.tsv`. With it, and the gates and review, the row can be `done`.
- `resolveActorRef(String)`, another consumer of the extractor, is owed by AC-REF-017 and AC-SYS-024, not by this row.
- Mutants `extractor-drops-the-empty-elements`, `from-string-keeps-the-empty-elements`: registered, not executed (Q-X-23).
- Coverage and full replay: run by the coordinator.
