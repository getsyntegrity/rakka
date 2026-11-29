# AC-REF-001.2: `ActorRef.compareTo`

Pekko 2.0.0 (`9fbd2283…`). State: **stays `partial`**. Everything the contract lists is implemented and verified; the one open
item is Q-REF-6 (`proposed`), which names this row and says it blocks its validation. Independent review (2026-11-29): `partial` is correct.

## Traceability

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| Paths that differ give the sign of `ActorPath.compareTo` | ActorRef.scala:129-130,132 | `impl Ord for ActorRef`: `ActorPath::pekko_compare` first | unit `actor::actor_ref::tests::the_path_is_compared_before_the_uid`; recorded case `ref-order` (siblings, leaf name before parent, parent and child, root guardian against child, `deadLetters`) |
| One path, uid lower, equal or higher gives -1, 0, 1 (signed `Int`) | ActorRef.scala:131 | `.then_with(a.uid().cmp(&b.uid()))` | unit `refs_of_one_path_are_ordered_by_uid` (negative and extreme uids); recorded case `ref-order-incarnation`; integration `two_incarnations_of_a_name_differ_in_text_and_order_but_not_in_path` |
| Order 0 exactly when `equals` (the consistency `Comparable` asks for) | ActorRef.scala:129-132,181-184 | `Eq` compares path and uid | the `equal`/`refEqual` pair of every line of both recorded cases; unit `refs_of_one_path_are_ordered_by_uid` |
| `compareTo` is `final`: the same for every kind of reference | ActorRef.scala:128 | one `impl` on the only reference type | inspection |

`ActorPath` stays without `Ord` (two roots with different addresses can print alike). References are only made by local systems
with validated names, so for them `Equal` and `==` agree; the reason is written on the `impl`.

Difference kept in the contract: Pekko returns the integer of the path comparison, Rust an `Ordering`. `Comparable` specifies the
sign only.

## API change (additive)

`ActorRef` now implements `Display` (its `toString`; AC-REF-001.3), `Ord` and `PartialOrd`. Nothing was removed. Consumers: any code may now sort references or key a
`BTreeMap` by them. One side effect to know: `Ord::max`, `min` and `clamp` are now callable on `ActorRef`.

## TDD

RED, before the `impl` (`cargo test -p rakka-actor --lib actor::actor_ref`): the lib tests did not compile, 10 errors, among them
`E0277 the trait bound ActorRef: Ord is not satisfied` and `E0369 binary operation < cannot be applied to type ActorRef`.
GREEN after it: `test result: ok. 3 passed`.

## Checks

`cargo test -p rakka-actor --test classic_actor_ref_text` (4 passed); `--test recorded_pekko scenario` (passed);
`rust-anything app replay --case` for `ref-order` and `ref-order-incarnation` (1/1 each); `cargo clippy -p rakka-actor
--all-targets -- -D warnings`; `cargo fmt --all --check`.

## Pending

- Q-REF-6 (`proposed`): the row closes when the Owner answers it, or confirms that it does not reach `compareTo` (the question is
  about `isTerminated`, `underlying` and `children`, none of which this contract reads).
- Mutants `ref-order-ignores-the-uid`, `ref-order-takes-the-uid-first`: registered, not executed (Q-X-23).
- Coverage and full replay: run by the coordinator.
