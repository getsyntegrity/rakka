# AC-DSP-001 S-B0 — executor recreation (ODD record)

- Base: `74050b315c3c02c2eddebbfc7701356802ea757e` (#720). Pekko pin: `9fbd2283b1cf701c90a1223bf621942c191db61f`.
- Worktree `rakka-wt-dsp1-b0`, branch `slice/dsp-001-executor-recreation-b0` (local only).
- Limit: 680 cumulative changed lines, generated artifacts included (one-time Owner exception for S-B0). No public API.
- Owner order (2026-12-10): S-B0 recreation, then S-B0' scheduler run-on-close task, then S-B1 deferred shutdown, then S-B2
  AC-DSP-016.1, then closure.
- The S-B1 discovery record stays uncommitted in this worktree. Archived copy, sha256 `34dc347e…`:
  `rakka-evidence-archive/dsp1-s-b1-discovery-74050b31/`.

## Upstream contract (2.0.0)

- **Lazy creation.** `Dispatcher.executorServiceDelegate` is a volatile `LazyExecutorServiceDelegate`.
  - The factory (`createExecutorServiceFactory(id, threadFactory)`) is created eagerly, with the dispatcher (`Dispatcher.scala:62-63`).
  - The executor is a `lazy val`, created on first access (`:52-54`). The `lazy val` initialisation is synchronized, so concurrent
    first uses create one executor.
  - An initialiser that throws leaves it unset, and the next access retries.
- **Replacement.** `shutdown()` (`:135-139`) does three things in order:
  1. Builds `copy()`, a new delegate on the same factory, not yet created.
  2. Swaps it in with `getAndSet`.
  3. Calls `es.shutdown()` on the old one. That is `executor.shutdown()` (`ThreadPoolBuilder.scala:281`), so a generation that was
     never used is created only to be shut down.
- **Concurrency.**
  - Every submission reads the current delegate: `executorService` (`:65`).
  - A submission that read the old delegate before the swap is refused (`RejectedExecutionException`). Its retry reads the new one:
    `registerForExecution` (`:146-156`) and `executeTask` (`:100-118`) retry once.
  - Concurrent `shutdown`s each swap and each shut the generation they replaced.
- **Threads.** The same `threadFactory` serves every generation. Thread names keep counting: characterization only, no spec.
- **Termination.** Pekko never calls `dispatcher.shutdown()` at termination.
  - `terminate()` ends in `stopScheduler()` (`ActorSystem.scala:1093,1193`).
  - Dispatchers stop only through the deferred `shutdownAction`, a `TaskRunOnClose` that runs when the scheduler closes.
  - So a dispatcher used after `close()` is recreated, then shut down by that mechanism. That is A4 of `DispatcherShutdownSpec.scala:32-51`.
- **Creation failure.**
  - Factory and configuration errors are eager (configurator).
  - Thread-creation failure is a JVM `OutOfMemoryError` inside `execute`. It is not a `RejectedExecutionException` and has no spec.

## Rust at base and the owner directions

- `Dispatcher { executor: Arc<dyn Executor> }`. `ThreadPool` spawns every thread eagerly, and its `shutdown` is final
  (`dispatch/dispatcher.rs`). The thread pool itself is Q-MBX-6 (b) and Q-X-4 (A), both accepted. They are not reopened here.
- Thread-creation failure today is a tested `ConfigurationException` at system creation or deployment lookup
  (`system_from_config.rs:208-236`, `deployment.rs:162-171`).
- **D1.** Add an internal factory (`Dispatcher::with_factory`), used by `start_with` and configured dispatchers.
  - `with_executor` keeps its meaning. One injected instance has no next generation: after `shutdown`, it receives what follows
    and refuses it, exactly as today.
  - No fake recreation and no public API. The recreation tests use factories, so they run the production lifecycle.
- **D2.** The replacement generation is lazy, and a failed creation is retried on the next use.
  - Q-DSP-11 decides when the first generation is created.
  - Pekko-lazy would move the tested `ConfigurationException` to first use, so the RED tests do not pin it.
- **D3 (blocks GREEN for termination).** `termination.rs:122`, `system.rs:421-427` and `deployment.rs:110-112` shut dispatchers down
  explicitly, which Pekko does not do.
  - With recreation, a task after termination (`ExecutionContext::execute`) would create a pool. Without S-B1 and S-B2 nothing
    would shut that pool down again: a thread leak until the system is dropped.
  - Removing the calls needs S-B0' (run-on-close) as well.
  - Alternatives are in Q-DSP-10. The RED tests do not depend on that choice.

## Scope S-B0

- **In:**
  - Executor generations, swapped by `Dispatcher::shutdown`, with lazy recreation.
  - Acquisition on every submission, with the lock never held while submitting.
  - The production pool on the factory.
- **Out:**
  - Deferred shutdown (S-B1).
  - Scheduler tasks (S-B0').
  - Task inhabitants and the `executeTask` retry (AC-DSP-016.1).
  - Removing the termination shutdowns (Q-DSP-10).

**Independence.** Termination now calls `shutdown_for_good`, so the reusable `shutdown` has no production caller: its
`expect(dead_code)` enforces that, and S-B1 must remove it when its `shutdownAction` calls `shutdown`.

## RED

- **R1a** (compiles at base, behavioral): `a_shut_down_pool_dispatcher_runs_its_next_task_on_a_new_pool`.
  - Expected failure: `assertion left == right failed: the next generation accepts the task`, with `left: Err(Rejected)` and
    `right: Ok(())`.
- **R1b** (tests on `Dispatcher::with_factory`): expected `error[E0599]: no function or associated item named with_factory found`.
  - Lazy replacement.
  - Shutdown of a generation never used.
  - One executor under concurrent first use.
  - A refusal by a replaced generation is followed by acceptance on the next one.

## Contract closure

- **AC-DSP-001.**
  - Already from S-A (#720), to be recorded in the inventory with the GREEN: register/unregister/inhabitants, corruption, A3.
  - S-B0 adds the condition "se recrea si se reutiliza".
  - Still missing: deferred shutdown (S-B1); A1 and A2, which need 016.1 Futures; A4, which needs S-B0', S-B1 and S-B2 plus
    Q-DSP-10; A5.
- **AC-DSP-016.1.** S-B0 unblocks A1 "lo reviven tras su apagado". It does not close it.
- **AC-DSP-002.** The rejection retry now has a reason to succeed. The row's status does not change.

## Checklist

- [x] Base and pin verified; worktree and branch renamed; S-B1 record preserved.
- [x] R1a and R1b' committed; external RED certified PASS by the Owner (R1a behavioral exit 101; R1b' only E0599 `with_factory`).
- [x] Q-DSP-10 (a) and Q-DSP-11 (a) accepted by the Owner, 2026-12-10, as temporary integration decisions; recorded in
  `owner-decisions.tsv`. `register.tsv` regeneration is external.
- [x] Owner exception: up to 680 cumulative lines (raised from 650 at stabilization) for S-B0 only, generated artifacts included; no split.
- [ ] GREEN (external), independent review, reviewer mutants, external PR gate.

## GREEN

- `Dispatcher` holds a factory and a `Generation` under a mutex. The lock covers creating a generation and swapping it out, never a
  submission. `shutdown_for_good` (termination, Q-DSP-10 (a)) marks the generation as the last; none is created after it.
- Thread names: one counter for every generation, as Pekko's `MonitorableThreadFactory` (`ThreadPoolBuilder.scala:240-251`).
  Pre-existing, not changed here: the default dispatcher counts from 0 and Pekko from 1; the internal dispatcher is named
  `<system>-internal-pekko.actor.default-dispatcher-N`, Pekko `<system>-pekko.actor.internal-dispatcher-N`.
- Tests added with the GREEN, without a historical RED (the code was written with them): retry after a failed creation, the race
  with `shutdown_for_good` (stress and forced order), shutdown failure propagation, thread-name continuity. Their sensitivity is shown by reviewer-selectable mutants.
- **Shutdown failure.** Pekko's `shutdown` swaps first, then `es.shutdown()` forces the old `lazy val`, so a failed creation of
  an unused generation is thrown after the replacement. `Dispatcher::shutdown` returns that `io::Error` the same way. No production
  caller yet: S-B1's `shutdownAction` must report it (`reportFailure`), as Pekko's scheduler does.
- **Concurrency evidence.** Deterministic: `a_reusable_shutdown_after_the_definitive_one_creates_no_generation` forces reusable →
  definitive → reusable inside a submission through the existing `before_run` hook (kills "reusable ignores `last`" and "definitive
  does not set `last`"). Not forceable without a timed wait: creating the unused generation under the lock; only the stress test
  covers it. The reviewer judges mutation sensitivity and residual race risk.
- Thread-name differences listed above predate this slice: recorded as limitations, not approved.
