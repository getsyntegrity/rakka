# EventBus and ScanningClassification, 3/3: spec port and traceability (AC-EVT-001, AC-EVT-004)

Paths: `P` = `upstream/pekko/actor/src/main/scala/org/apache/pekko/event/EventBus.scala`,
`S` = `upstream/pekko/actor-tests/src/test/scala/org/apache/pekko/event/EventBusSpec.scala`,
`R` = `crates/rakka-actor/src/event/bus.rs`, `T` = `crates/rakka-actor/tests/classic_event_bus.rs`,
`U` = `crates/rakka-actor/src/event/bus/tests.rs`.

`T` is a port written after the code: **characterization**, both tests passed on the first run
(`cargo test -p rakka-actor --test classic_event_bus`, 2 passed). Both are integration tests (the spec runs in an actor
system). `testActor` is a channel; for actor subscribers a marker sent behind the events replaces `expectNoMessage`.

## AC-EVT-001: stays partial

| Clause | Source | Code | Test / recorded case |
|---|---|---|---|
| three associated types, four operations | P:32-60 | `R` `EventBus` | `T`, both tests |
| `subscribe`/`unsubscribe` answers (A1-A6) | S:61-97 | `ScanningBus` | `T` `event_bus_suite`; eb-0001 |
| publish without subscribers, once, repeatedly, to all (A7, A8) | S:99-136 | `publish` | `T`; eb-0002, eb-0003 |
| not to others nor to former subscribers (A9) | S:138-155 | `publish` | `T`; eb-0002, eb-0003 |
| `ActorEventBus`: `ActorRef` subscribers ordered by `compareTo` | P:67-70 | `compare_actor_subscribers` | `T`, actor test |
| `ActorClassifier`, `PredicateClassifier` | P:75-84 | an associated type each implementation sets | nothing to run |
| **the concrete implementations share these guarantees** | contract | only Scanning exists | **missing: Lookup (AC-EVT-002), Subchannel (AC-EVT-003), ManagedActor (AC-EVT-005)** |

If the reviewer reads the last clause as a requirement of those three rows and not of this one, nothing else is missing
here; until then the row is partial.

## AC-EVT-004: done (independent review passed 2026-11-29, after the fix of int-6)

| Clause | Source | Code | Test / recorded case |
|---|---|---|---|
| set of pairs in the total order of classifier, then subscriber | P:218-224 | `ScanningBus::order` | `U` `deliveries_follow_the_order_...`; eb-0003, eb-0004 |
| subscribe/unsubscribe of the pair; equal pairs are one | P:244-246 | `subscribe`, `unsubscribe` | `U` `subscriptions_that_compare_equal_...`; eb-0001, eb-0008 |
| `unsubscribe(subscriber)` removes every pair that compares equal | P:248-254 | `unsubscribe_all` | `U` `unsubscribing_from_everything_...`; eb-0006..eb-0008 |
| publish scans every pair through `matches`; two matching classifiers deliver twice (A2) | P:256-263 | `publish` | `U` `a_subscriber_with_two_...`; eb-0005 |
| the abstract suite with `matches(c, e) = e.toString == c` (A1) | S:299-329 | `ScanningBus` | `T` `scanning_event_bus_with_procedures_...` |
| concurrent set | P:218 | a `Mutex` over a sorted list, not held during a delivery; a removed entry keeps its successor | `U` `the_next_subscription_...`; eb-0009..eb-0027 (see int-6) |

One difference can be observed by a classification whose hooks have effects (low finding of the review): `publish` also
calls `compare_classifiers` and `compare_subscribers`, to find the subscription that follows the current one; Pekko's
`publish` only iterates the set (P:256-263) and calls neither.

Differences of representation, none observable through the four operations: the classification is a value the bus owns
instead of a trait mixed into it; the two comparisons run under the bus lock and must not call the bus; subscribers that
are procedures are ordered with `compare_identity_hash`. Thread safety rests on the mutex and the types
(`ScanningBus` is `Send + Sync` when its classification and pairs are); no concurrent stress test was written.

Dependency under Q-X-25: AC-EVT-004 depends on AC-EVT-001 only for the trait and A1-A9, all verified above.
