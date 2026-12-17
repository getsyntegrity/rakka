# STR-002 — Pluggable execution architecture
Status: boundary ratified by the Owner on 2026-12-17 (Q-X-47, issue #753). Source inspected at `8ef338a0dc80364af362af92df4146f42c7db6c9`.

## Decision
Rakka owns actor execution semantics; executors supply execution mechanisms and are interchangeable. The native thread pool stays as the initial implementation. Different workloads may use different configured executors. An executor is selected by configuration or injection at construction; live replacement is out of scope. Pekko First (Q-X-11) and Q-X-8 hold. M1 does not depend on a second executor.

## Responsibilities
Paths are relative to `crates/rakka-actor/src`.

| Part | Owns | Source |
|---|---|---|
| Actor kernel | One scheduled turn per mailbox, system messages, suspension, supervision, resubmission after a turn | `actor/cell.rs:565` `register_for_execution`, `:777` `run_mailbox`, `:869` `process_mailbox` |
| Dispatcher | Executor generations and their shutdown, `TurnPolicy`, clock, inhabitants | `dispatch/dispatcher.rs:282`, `dispatch/turn.rs` |
| Executor | Running or refusing a mailbox turn or a task; its own shutdown | `dispatch/dispatcher.rs:20`; native `ThreadPool` at `:183` and `:250` |
| Scheduler | Timers on its own thread; hands sends to the default dispatcher | `actor/scheduler.rs:199`, `:319` |
| Async I/O runtime | Nothing today: `rakka-actor` has no async runtime dependency | `crates/rakka-actor/Cargo.toml` |

## Current construction
- Default and internal dispatchers: `Dispatcher::start_with` (`actor/system.rs:585`, `:590`). Configured dispatchers: a `ThreadPool` factory passed to `with_factory` (`dispatch/dispatchers.rs:167-176`).
- `with_executor` injects one executor with no later generation (`dispatch/dispatcher.rs:328`). Only tests reach it, through `create_with_executor` (`actor/system.rs:548`).
- `default-executor` (through its fallback), `fork-join-executor` and `thread-pool-executor` all size the native pool; any other name is a `ConfigurationException` (`dispatch/configured.rs:47-77`).
- The native pool also rejects, with a `ConfigurationException`, a positive `thread-pool-executor.task-queue-size` (`dispatch/configured.rs:66-69`) and a pool size of zero or less (`:79-83`).
- Consumers see `ExecutionContext::execute` (`actor/execution_context.rs:31`) and dispatcher ids, never the executor.

## Pekko extension mechanisms
Paths are relative to `upstream/pekko/actor/src/main/scala/org/apache/pekko/dispatch` (v2.0.0).

- `ExecutorServiceConfigurator`: the `executor` key may name a class (`AbstractDispatcher.scala:392`, `:410-442`).
- `MessageDispatcherConfigurator`: the `type` key may name a class (`AbstractDispatcher.scala:399`, `Dispatchers.scala:263-284`).
- Executor generations are replaced after shutdown (`Dispatcher.scala:53-65`, `:135-139`).

rakka has neither class-name extension point.

## Finding
The internal seam appears sufficient: an executor inside `rakka-actor`, a Tokio-backed one included, could in principle implement `Executor` and reach `with_factory` without changing consumer actor contracts. This is a source-level architectural assessment, not a validated implementation: no prototype or benchmark exists. The seam is not a public extension contract. No runtime change is made now.

| Gap | Kind | Consequence |
|---|---|---|
| `Executor`, `Dispatcher`, `Task` and `Rejected` are crate-private and `execute` takes the crate-private `ActorCell` | Required only for an executor outside the crate | No external implementation is possible |
| Nothing selects an executor: two construction sites build `ThreadPool` and configuration accepts only native names | Required before a second executor is adopted | Selection needs a separately authorized change |
| The contract below is not stated on the trait | Improvement | An implementer must read this document and the tests |

Neither is a correctness gap of the native executor.

## Future executor acceptance contract
The kernel already gives serialized turns (`set_as_scheduled`), mailbox order, system message handling, throughput and turn deadline, suspension and supervision. An executor must not break them:

- Run each accepted job at most once, and do not discard it while a worker survives: a lost mailbox turn leaves that mailbox scheduled for ever. Eventual execution is not guaranteed: it needs a worker to become free, so jobs that block for ever can stall those queued behind them. This is not a durability guarantee either: the native pool discards its queued jobs if its last worker dies by panic (`dispatch/dispatcher.rs:96-104`). Serialized turns, acceptance of a job and its execution are separate properties.
- Refuse synchronously with `Rejected` without running the job. What follows depends on who submitted it (next list).
- Keep the ratified rejection contract that applies to it.
- Inline execution: the native pool never runs a job on the submitting thread. Pekko's default rejection policy for thread pools does, when the pool cannot take a task and is not shut down, as with a full bounded queue; once shut down it throws (`ThreadPoolBuilder.scala:316-321`). Whether rakka adopts this is open (Q-DSP-1); this document neither requires nor forbids it.
- Tolerate turns that block, such as a send to a full `BoundedMailbox` (Q-X-4).
- Implement `run` for tasks (the trait default refuses) and contain their panics; with no worker left, refuse.
- On `shutdown`, finish accepted work and refuse later submissions; a factory makes the next generation and may fail.

What rakka does today with a refusal:

| Submitted | On refusal | Source |
|---|---|---|
| Mailbox turn | Retries once, then reports an `Error` and returns the rejection | `actor/cell.rs:579-596` |
| `ExecutionContext` task | Returns `RejectedExecutionException`; no retry | `actor/execution_context.rs:39-41` |
| Termination callbacks | Run on the calling thread | `actor/termination.rs:93-103` |
| Scheduled send | Dropped silently | `actor/scheduler.rs:222-223` |

Adoption requires evidence of semantic equivalence: the dispatch tests, the differential oracle (Q-X-12) and the gates, unchanged, plus termination and shutdown scenarios. Differences in thread names or order that become observable need an Owner decision. The termination shutdown is still temporary (Q-DSP-10), so shutdown equivalence is judged against its final form.

## Unresolved and non-goals
Unresolved, waiting for ADX-001: Tokio adoption, who creates and owns an async runtime, how blocking turns share it, and performance. Benchmarks start when a concrete alternative is proposed; none is claimed here.

Non-goals: a Tokio dependency, a runtime rewrite, new crates, a public executor API and live switching.

## References
[Principles](principles.md), [decisions](../../decisions.md), [upstream](../../upstream.md), [STR-002](https://github.com/getsyntegrity/rakka/issues/753).
