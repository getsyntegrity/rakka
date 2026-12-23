# Rakka

**Native Distributed Stateful Runtime.** *Distributed by nature. Resilient by design.*

Rakka is a native Rust runtime for resilient, stateful and distributed systems, built on the proven actor model and semantics of [Apache Pekko](https://pekko.apache.org/). It is an independent distributed execution platform: Pekko 2.0.0 is the behavioral reference it is measured against, not the limit of what it aims to become.

## Status

Rakka is **early-stage and not production-ready**. It does not claim complete parity with Pekko and makes no performance claims: none has been measured or verified. Progress is reported per inventory row in [`docs/progress.md`](docs/progress.md), and a row counts as done only when recorded Pekko 2.0.0 cases back it. Documentation, a passing demo or green tests are not parity.

What exists today:

- **Implemented:** `AC-PATH`; the core of `AC-UTIL`; HOCON, settings, `Deploy`/`Deployer`, provider selection and `ActorSystemSetup` (`AC-CFG`, partial); and a pilot Classic runtime: a local `ActorSystem` with guardians, cells, children, `tell`/sender/dead letters, supervision (`OneForOne`/`AllForOne`; Resume, Restart, Stop, Escalate), DeathWatch, `Identify`/`ActorIdentity` (no `ActorSelection`) and a single-thread-pool dispatcher. That runtime is not yet integrated with `Config` (it uses its own `Settings`) and lacks special mailboxes, `become`, `ActorSelection`, a complete scheduler and a complete `Props`. Which rows are validated against Pekko and which are not: [`docs/evidence/slices/p01-reconciliacion-piloto-classic.md`](docs/evidence/slices/p01-reconciliacion-piloto-classic.md).
- **Documented, not implemented:** the migration inventory of 785 rows (525 Classic, 260 Typed), of which 785 `extracted` and 0 `listed`, its contracts and the decision register. `extracted` means the contract was read and its assertions cited, nothing more. Rows were reviewed against Pekko 1.7.1 and re-anchored to 2.0.0 (547 rows are marked "review against 2.0.0", see [`docs/inventory/pekko-2.0.0-reanchor.md`](docs/inventory/pekko-2.0.0-reanchor.md)).
- **Decisions:** [`docs/decisions.md`](docs/decisions.md) (438 decisions: 0 blocking, 207 proposed, 162 accepted, 65 accepted with changes, 4 rejected).

Everything under "Target capabilities" below is **planned** unless the list above says otherwise.

## Why Rakka

Stateful, distributed systems keep rebuilding the same hard parts: isolating state, recovering from failure, replaying history, moving work between nodes and surviving restarts. The actor model solves these well, and Apache Pekko is its most thoroughly specified open-source implementation. Rakka's value proposition is to offer those proven semantics:

- **Native.** Rust, with no JVM and no garbage collector, and ownership and types doing the work that conventions do elsewhere.
- **Behaviorally faithful.** Observable behavior follows Pekko 2.0.0, checked against recorded cases rather than assumed.
- **A platform, not only a library.** The goal is for actors, persistence, streams, clustering and durable execution to share one runtime and one set of semantics.

## Target capabilities

All planned unless stated in "Status".

- Classic and Typed actors (`rakka-actor`, `rakka-actor-typed`), with Typed as the primary API over the Classic kernel
- Supervision and DeathWatch
- Persistence, event sourcing, CQRS and projections
- Streams
- Remoting, clustering and sharding
- Durable execution, workflows and agents

## Architecture

- **Kernel.** `rakka-actor` implements Classic: paths and addresses, the actor system, cells, children, supervision, dispatchers, events and utilities.
- **Typed.** `rakka-actor-typed` (empty until its slice) layers the Typed API on that kernel.
- **Layers above the kernel** (persistence, streams, distribution, execution) are planned, each inventoried before it is built. Their scope and order are Owner decisions in the register above.
- **Oracle.** [`oracle/`](oracle/) is a CLI that runs real Pekko 2.0.0 on a JDK 17. Its output is recorded and replayed against the Rust implementation, so the expected result of a case never comes from Rust.

## Target use cases

- Stateful services whose state must survive failures and restarts
- Event-sourced systems with separate read and write sides
- Long-running, recoverable processes: workflows, durable execution and agent runtimes
- Services that move from a single instance to a distributed deployment without changing their programming model

These describe intent, not shipped features.

## Engineering principles

- **Pekko First.** Pekko 2.0.0 is the authoritative behavioral reference (decision Q-X-11). No semantic difference is accepted without an explicit Owner decision, noted as `Q:` in the inventory; an open question keeps its row `partial`.
- **Rust native.** Idiomatic Rust, not a transliteration of the JVM code.
- **Evidence driven.** Claims need recorded oracle cases, Pekko specs ported one to one, strict TDD, per-crate coverage of at least 95 % and independent review.
- **Provenance.** No OpenJDK or other GPL/LGPL code is read or ported. Files that derive from Pekko carry an attribution header.
- **Bilingual documentation.** English and Spanish; most project documents are currently in Spanish.

## Roadmap

Approved milestones, from [`docs/platform-ready.md`](docs/platform-ready.md). A milestone closes only when its rows are `done` with no open `Q:`, recorded oracle cases show no unapproved divergence, coverage meets the threshold, the external PR gate approves the integration SHA and an independent review is recorded.

- **M0 Certified Baseline.** An Owner-chosen SHA of the integration branch, certified with the external PR gate. Designated: `cf7c621e` (Q-X-72).
- **M0.1 Strategic Architecture & Planning.** STR-001 to STR-006, each opened with Owner authorization.
- **M1 Syntegrity Platform Ready.** A distributed application runtime that can sustain Syntegrity Platform, with Typed mandatory as the main API over the Classic kernel (Q-X-71). Scope and acceptance criteria are not yet ratified.
- **M2 Syntegrity Production Ready.** The production closure for Syntegrity; distribution only if that requirement demands it.
- **M3 Pekko Migration Complete.** Every Apache Pekko 2.0.0 module inventoried; adaptations, substitutions and exclusions need evidence and Owner authorization.
- **M4 Rakka Distributed Execution Platform.** Durable execution, workflows, agents, workers, a server and operational tooling. M3 and M4 are not necessarily sequential.

None of these milestones is complete.

## Documentation

- Scope and status per feature: [`docs/inventory/`](docs/inventory/)
- Work order and preliminary specs (not executable until their atomicity and dependencies are reviewed): [`docs/implementation-order.md`](docs/implementation-order.md), [`docs/superpowers/plans/units/`](docs/superpowers/plans/units/)
- Unit plan (77 units, assignment in [`docs/unit-rows.tsv`](docs/unit-rows.tsv)), cycles and seams: [`docs/unit-plan.md`](docs/unit-plan.md), [`docs/cycles.md`](docs/cycles.md)
- Historical Owner decision package: [`docsold/owner-decision-package.md`](docsold/owner-decision-package.md)
- Pending Owner decisions: [`docs/decisions.md`](docs/decisions.md)
- Upstream reference and licensing: [`docs/upstream.md`](docs/upstream.md), `LICENSE`, `NOTICE`
- How to work in this repository: [`AGENTS.md`](AGENTS.md)

## License

Apache-2.0. Derived from Apache Pekko; see `NOTICE`.

## Compatibility

- **`double` rendering (Q-CFG-30).** Rendering a `double` follows JDK 19+ semantics (the shortest string; among the shortest, the one closest to the value; on an exact tie, the even digit). It differs from JDK ≤ 18 in about 0.1 % of values, only in the last digit. See Q-CFG-30 in `docs/decisions.md`. The oracle runs on JDK 17, so replay classifies those differences as `NA:Q-CFG-30` by signature, never by case number.
