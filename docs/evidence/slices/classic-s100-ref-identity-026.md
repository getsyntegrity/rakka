# AC-REF-026: `ActorSelection` equals, hashCode, toString, toSerializationFormat, anchorPath, pathString

Pekko 2.0.0 (`9fbd2283…`). State: `done`, validation `oracle+spec`. Independent review (2026-11-29): passes. Dependency AC-REF-011
stays `partial`; no clause below needs what it lacks (Q-X-25, matrix and last section).

Sources: `ActorSelection.scala` and `ActorSelectionSpec.scala`. Unit tests are in `actor/selection/identity_tests.rs` (they start
a real system, so by scope they are integration tests; they sit in the crate to build `ActorSelection(anchor, path)`). Recorded
cases are `st-*`.

## Traceability

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| Equal when anchor (path and uid) and elements are equal; the system is not compared | ActorSelection.scala:153-156 | `impl PartialEq/Eq for ActorSelection` | `selections_compare_equally_by_anchor_and_elements` (spec :337-344); `st-compare`, `st-incarnation` |
| An element is a name, a pattern or `..`; empty ones are dropped, so they do not count | ActorSelection.scala:188-196, 316-349 | `Element: PartialEq + Hash`; `from_elements` (already there) | same test (name against pattern, shorter, doubled slashes); `st-compare` |
| Hash agrees with equality and differs when anchor or elements change (spec :340, :342, :344) | ActorSelection.scala:158-163 | `impl Hash`: anchor, then elements | same test; `sameHash` of `st-compare`, `st-incarnation` |
| `toString`: `ActorSelection[Anchor(<path>#<uid>), Path(/a/b)]`, no `#uid` for uid 0, `Path(/)` without elements | ActorSelection.scala:112-120 | `impl Display`; `Debug` prints the same | `a_selection_prints_its_anchor_with_the_uid_and_its_elements` (spec :346-349); `st-context`, `st-system`, `st-incarnation` |
| `anchorPath` is the anchor's path | ActorSelection.scala:125 | `anchor_path()` | same unit test; `anchor` of every `st-*` line |
| `pathString`: `/` before each element, `/` alone for none; `..` and patterns as written | ActorSelection.scala:130, 319, 340, 348 | `path_string()` | same unit test; `pathString` of every `st-*` line (`..`, `*`, `a#5`, dropped query) |
| `toSerializationFormat`: anchor path without uid, then the elements | ActorSelection.scala:137-151 | `to_serialization_format()` | `a_selection_has_a_stringly_serializable_path` (spec :351-359); `format` of every `st-*` line |
| No doubled `/` after the root's text; without elements, the anchor only | ActorSelection.scala:145-150 | `if !text.ends_with('/')`, `if !elements.is_empty()` | same unit test; `st-system` (root anchor with and without elements), `st-context` |
| An anchor with a cell prints the provider's default address | ActorSelection.scala:139-142 | the anchor's own text | in a local system the two are the same address (`LocalActorRefProvider.getDefaultAddress` is the root's, ActorRefProvider.scala:768); `st-context` (anchor with cell), `st-system` (`deadLetters`, no cell) |

Not reachable through the public API of Rakka, so verified by the unit tests only: a non-root anchor with a cell and without elements (`deadLetters`, which has no cell, is recorded by `st-system`) or with an
absolute-looking path (`ActorSelection(c2, "/")`, `ActorSelection(c2, "/../*/hello")`).

The numeric value of `hashCode` (MurmurHash3) is not reproduced: `std::hash::Hash` exposes no value, and the contract asks for
agreement and difference only.

## Dependency AC-REF-011 (`partial`)

It lacks `actorSelection(ActorPath)`, `/temp` and delivery details. This row only reads the anchor and the elements a selection
already has. Found while doing this row and recorded in AC-REF-011: the public constructor `ActorSelection(anchorRef, path)`
(ActorSelection.scala:180) has no public equivalent in Rakka. It is a way to build a selection, not one of the six members above.

## API change (additive)

`ActorSelection` now implements `PartialEq`, `Eq`, `Hash`, `Display` and `Debug`, and has `anchor_path`, `path_string` and
`to_serialization_format`. Nothing was removed.

## TDD

RED, tests written first (`cargo test -p rakka-actor --lib actor::selection`): the lib tests did not compile, 21 errors, among
them `ActorSelection doesn't implement Debug`, `binary operation == cannot be applied`, `no method named anchor_path`,
`path_string`, `to_serialization_format`. A first GREEN attempt failed for a fixture reason (a child attached by the test helper
had not started); the fixture now has the parent create `c21`. Then `test result: ok. 5 passed`.

## Checks

`cargo test -p rakka-actor --lib actor::selection` (5 passed); `--test recorded_pekko scenario` (passed, all recorded scenarios);
`cargo clippy -p rakka-actor --all-targets -- -D warnings`; `cargo fmt --all --check`.

## Pending

Mutants `selection-*` of this row (five): registered, not executed (Q-X-23). Coverage and full replay: run by the coordinator.

The port of the spec assertion at lines 352-354 uses the string URI form in place of `actorSelection(ActorPath)`; the
output is the same.
