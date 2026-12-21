# STR-004.A — Storage-independent persistence architecture
Status: proposed (Q-X-57); accepted on 2026-12-21 exclusively for the principle of storage independence, with provider-specific declarations still separate and pending; documentation only. It covers the storage-interface part of STR-004 and opens no other STR-004 topic (Q-X-42). No implementation, crate or runtime change is authorized.

## Principle
Rakka and Syntegrity Platform can change persistence provider without changing the kernel or domain behavior, provided the new provider keeps the same contractual guarantees. Pekko First (Q-X-11): the contracts are those of Apache Pekko 2.0.0; Rakka adds no abstraction of its own. Persistence is outside the current inventory (Q-X-10) and inside the M3 evaluation scope (Q-X-38).

- The kernel and the persistence runtime depend only on the contracts below, never on a database engine.
- Contracts, semantic guarantees and provider implementations are separate: a contract names operations, the guarantees say what they promise, a provider adapter keeps those promises for one engine.
- Journal, Snapshot Store, Persistence Query and Durable State stay separate contracts, as upstream.
- Provider types, errors, offsets beyond the contract and extra capabilities do not appear in common contracts.
- PostgreSQL, Oracle, RocksDB and a future actor-oriented database are illustrations, not commitments; no provider is selected (ARC-001 keeps durable storage undecided).
- Transparent replacement is promised only between providers with equal declared guarantees.

## Upstream contracts
Paths are relative to `upstream/pekko` (v2.0.0); `P/` stands for `persistence/src/main/scala/org/apache/pekko/persistence/` and `Q/` for `persistence-query/src/main/scala/org/apache/pekko/persistence/query/`.

| Contract | Plugin API | Guarantees a provider must keep | Source |
|---|---|---|---|
| Journal | `asyncWriteMessages`, `asyncDeleteMessagesTo`, `asyncReplayMessages`, `asyncReadHighestSequenceNr` | Each `AtomicWrite` is stored all or none, or rejected with `UnsupportedOperationException`; success only when the events are visible to replay; uncertainty is a failure; a rejection is never a connection problem; order per `persistenceId`; the highest sequence number never decreases; deleted events replay marked as deleted | `P/journal/AsyncWriteJournal.scala:443-520`, `P/journal/AsyncRecovery.scala:24-81` |
| Snapshot Store | `loadAsync`, `saveAsync`, `deleteAsync` | A snapshot that cannot be loaded fails the load instead of returning none, because older events may be deleted | `P/snapshot/SnapshotStore.scala:137-181` |
| Durable State | `getObject`, `upsertObject`, `deleteObject` | Each value carries a revision; a delete with an unexpected revision fails | `P/state/scaladsl/DurableStateStore.scala:31`, `P/state/scaladsl/DurableStateUpdateStore.scala:29-63` |
| Persistence Query | `ReadJournalProvider` and optional query traits | Queries are optional per plugin; the meaning and order of `Offset` are the plugin's and must be documented; a restart may repeat events but must not miss them | `Q/ReadJournalProvider.scala:17-40`, `Q/scaladsl/EventsByTagQuery.scala:24-56` |
| Plugin selection | Plugin id with `class` and `plugin-dispatcher` keys | The provider is chosen by configuration, not by code | `P/Persistence.scala:362-409`, `P/state/DurableStateStoreRegistry.scala:80-105`, `Q/PersistenceQuery.scala:61-68` |

## Boundaries and dependency direction
- Domain behavior (persistent actors) calls the persistence runtime: persist, recover, snapshot.
- The persistence runtime orchestrates writes and recovery on the actor kernel and calls only the contracts.
- Provider adapters implement contracts and depend on them; nothing in the kernel or runtime depends on an adapter.
- A provider may implement a subset (for example Journal and Snapshot Store only) and declares it.

## Write and recovery flows
- Write: `persist` builds an `AtomicWrite`; the runtime sends `WriteMessages` (`P/Eventsourced.scala:371`); the journal calls `asyncWriteMessages` (`P/journal/AsyncWriteJournal.scala:258`). Success runs the handler; a rejection logs and the actor continues; a failure stops the actor (`P/Eventsourced.scala:180-214`, `:881-901`).
- Recovery: load the latest snapshot (`P/Eventsourced.scala:250`), read the highest sequence number (`P/journal/AsyncWriteJournal.scala:219`), replay from the snapshot onwards (`P/Eventsourced.scala:693`, `P/journal/AsyncWriteJournal.scala:182`).
- The flows are identical for every provider; only the adapter behind each contract changes.

## Future actor-oriented database
It would enter as one more provider: an adapter implementing the contracts it declares, with no kernel or domain change. Capabilities the contracts do not have, such as running logic next to the data, stay engine-specific; exposing them needs a Pekko First analysis and a new Owner decision. Nothing about such a database is designed or authorized here.

## Provider conformance
A provider is conformant when it passes the Rust port of the Pekko TCK spec for each contract it declares: `JournalSpec` (`persistence-tck/src/main/scala/org/apache/pekko/persistence/journal/JournalSpec.scala:54`), `SnapshotStoreSpec` (`.../snapshot/SnapshotStoreSpec.scala:51`) and `DurableStateStoreSpec` (`.../state/DurableStateStoreSpec.scala:55`), plus the differential oracle where it applies (Q-X-12). It also documents: support for multi-event atomic writes, the meaning and order of its offsets, the optional queries it supports and its deletion behavior. These ports do not exist yet.

## Interchangeability, migration and transactions
| Concern | Meaning | What the contracts give |
|---|---|---|
| Interchangeability | Selecting another conformant provider by configuration | Same kernel and domain behavior when declared guarantees are equal; existing data does not move |
| Data migration | Copying events, snapshots and state between providers | Not covered: a separate, explicit operation that must keep ids, sequence numbers, deletion marks, revisions, tags and serialized bytes; offsets do not transfer, so projections restart or need an explicit mapping |
| Transactions | Atomicity across several writes | Only one `AtomicWrite` of one `persistenceId` and one upsert; nothing across ids, between Journal and Snapshot Store, or with external systems |

When guarantees differ (no multi-event atomic writes, timestamp offsets instead of sequential ones, fewer queries), replacement is not transparent and needs its own analysis. Code that relies on a provider transaction is not portable. External effects need idempotency or reconciliation; no blanket exactly-once guarantee is claimed.

## Diagrams
Archify models in `docs/shared/architecture/models`: ARC-003 system context; ARC-004 kernel and contract boundaries; ARC-005 provider adapters and dependency direction. The diagrams of the write and recovery flows, the future actor-oriented database and the conformance and migration boundaries follow in a separate slice, because of the 400-line limit.

## Non-goals
Rust trait signatures, async runtime choice (ADX-001), new crates, a provider implementation, an actor database, and persisted byte compatibility.

## References
[Principles](principles.md), [execution](execution.md), [decisions](../../decisions.md), [upstream](../../upstream.md).
