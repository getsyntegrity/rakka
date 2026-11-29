# AC-CFG-012.2: `Deployer.lookup` / `deploy` with wildcards

Pekko 2.0.0 (`9fbd2283…`). State: `done`, validation `oracle+spec`. Independent review (2026-11-29): the row passes; its findings are applied.
No production code changed; this slice ports the missing spec assertions and settles what the row owns.

## Traceability

Unit tests named `…` are in `crates/rakka-actor/src/actor/deployer.rs`; spec ports in `crates/rakka-actor/tests/classic_deployer_spec.rs`.
Recorded cases are the family `deployer` (`dr-0001..dr-0136`, expected from the 2.0.0 oracle).

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| `lookup(ActorPath)` drops the first element, the guardian ("path relative to /user") | Deployer.scala:252 | `Deployer::lookup_path` | `the_guardian_of_an_actor_path_is_dropped_by_lookup`; scripts `DL-24..DL-29` |
| `lookup(elements)` searches the index as given | Deployer.scala:254 | `Deployer::lookup` | `DL-26`, `DL-51`, `DL-58` |
| `deploy` splits `d.path.split("/")` and drops the first part | Deployer.scala:267 | `java_split_slash` | `split_*` unit tests; `DL-20..DL-23`, `DL-30`, `DL-34` |
| Empty element: `Actor name in deployment [<path>] must not be empty` (A4) | Deployer.scala:260 | `deploy` | `an_empty_element_is_rejected_with_the_whole_path_in_the_message`; `DL-31..DL-35`, `DL-44`, `DL-45` |
| Each element passes `validatePathElement(el, fullPath = d.path)`; the message has both (A3) | Deployer.scala:261; DeployerSpec.scala:163-182 | `validate_path_element` | `detect_invalid_deployment_path` (spec port through a real system); `DL-36..DL-43` |
| A rejected deployment adds nothing | Deployer.scala:258-264 | the index is built after validation | `DL-46`; `a_rejected_deployment_leaves_the_previous_ones_alone` |
| The index is swapped with `compareAndSet` and retried | Deployer.scala:264 | `deploy_between_read_and_swap` | `a_deployment_that_loses_the_swap_is_retried_on_the_newer_index_and_nothing_is_lost`; concurrency cases `DC-01`, `DC-02` |
| The `Deploy` found is the one inserted, its `path` the pattern | Deployer.scala:252-254 | `Deployer::lookup` | both spec ports assert `path()` |
| `*`, `*` in the middle or first (A1) | WildcardIndex.scala:19-114; DeployerSpec.scala:216-222 | `WildcardIndex` (AC-UTIL-009, `done`) | `be_able_to_use_wildcards`; `DL-01`, `DL-02`, `DL-15`, `DL-16` |
| Terminal `**`, the more specific one wins, `/double` does not match (A2) | DeployerSpec.scala:224-229 | same | `be_able_to_use_double_wildcards`; `DL-03`, `DL-04`, `DL-47..DL-50` |
| Overlapping `prefix*`: the order of Pekko's `HashMap` | WildcardIndex.scala:87-89 | `util::scala_hash_order` | cases `dr-0059..dr-0136` (Q-UTIL-21, accepted) |

## Dependencies and the phrases shared with the parent row

- `depends_on` is AC-UTIL-009 (`done`). A3 also needs AC-PATH-008 (`done`).
- The `contract` column repeats the text of AC-CFG-012: "detects invalid nr-of-instances and invalid paths; config overrides
  Props". Invalid paths are the rows above. `nr-of-instances` is read by `createRouterConfig` (Deployer.scala:229-250,278-321):
  the assertion that an invalid
  `nr-of-instances` fails (DeployerSpec.scala:144-161) is AC-CFG-012.1 A5, blocked by AC-CFG-012.3 (`pending`). The merge of the configured `Deploy` over the one in `Props` is made by the provider
  (ActorRefProvider.scala:666-764): AC-SYS-016. Neither is in this row's sources (Deployer.scala:252-268,
  WildcardIndex.scala:19-114) nor asserted by its spec lines (:216-229).
- AC-CFG-012.1 (`partial`) reads `pekko.actor.deployment` and calls `deploy` once per entry. Its open items (the order of keys
  that collide on one path, the router errors, the provider integration) decide **what** is deployed, not what `deploy` and
  `lookup` do with it. No clause of this row needs them (Q-X-25).
- Q-X-21 asked that every known difference of this row disappear or be blocked by a dependency: the matrix
  `p10-strict-parity-matrix.md` lists B1 and B2 for it (order of `prefix*`), both removed by Q-UTIL-21 (c).

## Not observable differences

A lone UTF-16 surrogate in a path is outside the `&str` domain (Q-X-17). `lookup` returns a clone of the `Deploy`.

## TDD and checks

The three spec ports are characterization: they passed on first run. `cargo test -p rakka-actor --test classic_deployer_spec`
(3 passed). Recorded cases are unchanged. No new mutant (no production code changed).
