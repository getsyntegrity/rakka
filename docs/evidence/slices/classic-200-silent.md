# Silent divergences (audit 2026-11-30, section 4)

Source paths are under `actor/src/main/scala/org/apache/pekko/`. Expected values: Pekko 2.0.0 through
`oracle/run.sh silent` (JDK 17). Independent review: pending. No row is closed by this work.

Branches, in integration order, `slice/classic-200-silent-` 7, 8, 9, 17, 10, 11, 12, 13, 14, 18, 15, 16 (`-17` and
`-18` and the later commits of `-9`, `-11` and `-14` answer the review). They replace `-1` to `-6` (merged forward onto
`slice/classic-200-lifecycle-7` at 6b01cccf and split under 400 lines). `-5` was an unfinished attempt that does not
compile. Section numbers below are the topics, not the branch numbers.

## 1: a watch on the recipient of a missed selection (AC-REF-015, `partial`)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| `Watch` of the empty ref is answered `DeathWatchNotification(false, false)`; also for `watchWith` | `actor/ActorRef.scala:651-670` | `actor/selection.rs` `send_system` | `classic_watch_missed_selection.rs` | `si-watch-missed` |

RED: `cargo test -p rakka-actor --test classic_watch_missed_selection`: `timed out waiting for the first Terminated`.
GREEN: 1 passed. No API change. Behaviour change: the watcher now receives `Terminated` (before: nothing, forever).
Missing for the row: `SuppressedDeadLetter` of a suppressed message (Q-REF-10, accepted by the Owner; its
registration comes in a separate PR).

Mutant registered, not run (Q-X-23): `watch-of-a-missed-selection-is-ignored`.

## 2: `ActorSystem::create(name)` loads the configuration (AC-CFG-001, AC-SYS-001.2, `partial`)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| `ConfigFactory.load`: application.conf over the reference, substitutions resolved | `actor/ActorSystem.scala:276-283` | `actor/system_from_config.rs` `create` | `classic_system_loads_application_config.rs` | `si-create-loads` |
| a configuration error precedes the name check | `ActorSystem.scala:279,282` | same | same | `si-create-loads` |
| a file that cannot be read is an error | Typesafe Config `load` | `config/mod.rs` `load` | same (characterization, Rust only) | none |

RED: `cargo test -p rakka-actor --test classic_system_loads_application_config` before the change: `left: None,
right: Some("hello")`. The unreadable-file assertion was added after the code: characterization, no RED observed.

Not covered: `application.json`/`.properties`; system properties (`-D`, `config.file/resource/url`) and
`CONFIG_FORCE_` (Q-CFG-16); class path lookup (the file is read from the working directory; no `reference.conf` of
the application or of other modules, no `reference-overrides`); `include`, which finds nothing (a plain include is
silently ignored, as when the resource does not exist: Q-CFG-14). Error messages carry the origin `String`, not the
file name.

API change (incompatible, Q-SYS-8 accepted by the Owner; its registration comes in a separate PR):
`ActorSystem::create` returns `Result<ActorSystem, CreateError>`
(before `ActorError`); `.class()` becomes `.simple_class_name()`, and `?` into an `ActorError` result no longer
compiles. Consumers in the repository: three tests, updated. Behaviour changes: every system made by name has
`config_settings()`; a file `application.conf` in the working directory now applies. `create_with_settings` still
reads no configuration.

Mutants registered, not run: `create-by-name-reads-no-configuration`, `unreadable-application-conf-is-empty`.

## 3: the default dispatcher comes from the configuration (AC-DSP-003, AC-DSP-005, AC-DSP-009, `partial`)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| fork-join size is `ceil(processors * factor)` within min and max | `dispatch/ThreadPoolBuilder.scala:51-52` | `dispatch/configured.rs` | `dispatch::configured::tests` | `si-default-dispatcher` |
| fixed and scaled thread-pool sizes | `dispatch/AbstractDispatcher.scala:572-583` | same | same | `si-default-dispatcher` |
| `throughput`, `throughput-deadline-time`, `mailbox-requirement` | `dispatch/AbstractDispatcher.scala:371-374` | `actor/system_from_config.rs` | same | `si-default-dispatcher` (throughput) |

RED: `cargo test -p rakka-actor --test recorded_pekko silent` before the change: `running=6` three times and
`a1 a2 a3 a4 b1 b2 b3 b4` where Pekko 2.0.0 has `running=2/3/4` and `a1 b1 a2 b2 ..`.

Explicit failures (temporary, `ConfigurationException`, closes nothing): `type` other than `Dispatcher`, executors
other than the two above, a positive `task-queue-size`, an unknown `mailbox-requirement`, a pool without threads.
Not read: `shutdown-timeout`, `attempt-teamwork`, keep-alive and the other executor tuning keys;
`pekko.actor.internal-dispatcher` (four fixed threads).

Behaviour change: a system made by `create` or `create_from_config` has `ceil(processors)` threads between 8 and 64
(before: always 8). No API change.

Mutants registered, not run: `configured-parallelism-is-ignored`, `configured-throughput-is-ignored`.

The parity harness and the recorded case `si-default-dispatcher` follow in the next branch.

## 4: mailboxes come from the configuration (AC-MBX-004, AC-MBX-013, AC-MBX-014, `partial`)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| an id is a section with `mailbox-type`, over the default mailbox | `dispatch/Mailboxes.scala` `lookupConfigurator` | `dispatch/mailboxes.rs`, `dispatch/configured.rs` | `dispatch::configured::tests` | `si-config-mailboxes` |
| selected by deployment, `Props` and `default-mailbox` | `Mailboxes.scala` `getMailboxType` | `actor/props.rs` | `recorded_pekko.rs` | `si-config-mailboxes` |
| empty, unknown and unconfigured ids fail with Pekko's class and text; a default mailbox that cannot be made stops creation | same | same | same | `si-config-mailboxes` |
| the `requirements` table | `Mailboxes.scala` `lookupByQueueType` | `select_by_queue_type` | `dispatch::configured::tests` | none |

RED: none observed. The production code was written before the harness scenario ran, so these are recorded-parity and
characterization tests, not TDD evidence.

Explicit failures (temporary): `bounded`, `bounded-capacity:N`, and the mailbox types of Pekko other than
`UnboundedMailbox`, `SingleConsumerOnlyUnboundedMailbox`, `UnboundedDequeBasedMailbox`, `NonBlockingBoundedMailbox`
(`ConfigurationException`, where Pekko makes them). So the reference's `Bounded*` and `ControlAware*` requirements
now fail with that text (before: `Mailbox Mapping .. not configured`). Not read: `mailbox-push-timeout-time`,
`stash-capacity`.

Behaviour change: in a system made from a configuration, `Mailboxes::lookup` reads unregistered ids and requirements
from it, and the lookup of a deque requirement resolves (an actor that requires a deque semantics is still rejected:
the deque mailbox leaves those semantics out until Q-MBX-2 is decided). No API signature change.

Mutants registered, not run: `configured-mailbox-id-is-not-read`, `configured-requirement-table-is-not-read`.
The parity harness and the recorded case `si-config-mailboxes` follow in the next branch.

## Review fixes

| Finding | Pekko | Rakka | Tests |
|---|---|---|---|
| threads that cannot be created, at system creation | JVM `OutOfMemoryError` (not observable by the oracle) | `ConfigurationException: cannot create the threads of dispatcher [id]: ..` (`system.rs`) | `system_from_config::tests`, injected spawn failure |
| the same for a deployed dispatcher, or a NUL in its id | as above; a JVM thread name may hold a NUL | the configuration problem of the actor; the name is free again | `actor::deployment::tests` |
| a class of the requirements table that does not exist | `dispatch/Mailboxes.scala:76-98` | `configured.rs` `check_requirement_table` | `classic_system_from_config.rs`, `si-required-queue` |
| a pool of a deployment is shut down; an alias shares it | `Dispatchers.scala:150-200` | `deployment.rs`, `dispatchers.rs` | `actor::deployment::tests` (characterization) |

RED: the spawn failure panicked (`spawn dispatcher thread: .. no more threads`) at system creation and for a deployed
dispatcher; the NUL panicked (`thread name may not contain interior null bytes`); the unknown requirement class created
the system. Characterization, no RED: the dispatcher deadline and requirement in `system::Settings`,
`SingleConsumerOnlyUnboundedMailbox` by class name, the inherited `mailbox-capacity`, pool shutdown and alias.

Known differences, not fixed:
- A requirement class of the application cannot be checked (Q-MBX-20, proposed): a mistyped one is accepted. A Pekko
  class other than the queue semantics under `org.apache.pekko.` is refused, where Pekko would load it.
- `create_with_settings` has no configuration: a deployment added to its deployer finds only the dispatchers of the
  reference configuration.
- A deployment on `pekko.actor.internal-dispatcher` makes a second pool from that section; the guardians keep their
  own four threads, where Pekko runs both on one dispatcher.
- A dispatcher id that is not a path (`a..b`): Pekko lets `ConfigException$BadPath` out of `hasDispatcher`
  (`dispatch/CachingConfig.scala:104-109`); rakka says `Dispatcher [a..b] not configured for path ..`.
- rakka starts the threads of a pool at once, so an enormous pool size fails at creation where Pekko's
  thread-pool executor would start them one by one.
- A NUL in a dispatcher id is refused, where Pekko can name a thread with it.

Mutants registered, not run: `dispatcher-without-threads-panics-the-creation`, `requirement-table-is-not-checked`,
`dispatcher-id-with-a-nul-names-threads`, `deployed-pool-outlives-the-system`.

## 6: `pekko.actor.provider` (AC-CFG-008, `partial`)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| `local` and its class name make the local system | `actor/ActorSystem.scala:137-144` | `actor/system_from_config.rs` `check_provider` | `recorded_pekko.rs` | `si-provider` |
| any other value without its class: `ClassNotFoundException` with the FQCN, after the name check and before the deployer | `ActorSystem.scala:996-1011` | same | same | `si-provider` |

RED: `cargo test -p rakka-actor --test recorded_pekko silent` before the change: `remote: created
LocalActorRefProvider` where Pekko 2.0.0 (`pekko-actor` only) has `remote: ClassNotFoundException:
org.apache.pekko.remote.RemoteActorRefProvider`.

Temporary explicit refusal (Q-CFG-31, proposed, not answered): with `pekko-remote` or `pekko-cluster` present Pekko
would start those providers, and a custom provider class of the application would be loaded. rakka has neither.

API change (incompatible): `actor::CreateError` gains the variant `ClassNotFound(ClassNotFoundError)`; exhaustive
matches must add it.

Mutant registered, not run: `any-provider-yields-a-local-system`.

## 14 and 15: a deployed dispatcher (AC-DSP-004, AC-DSP-007, AC-SYS-016, `partial`)

| Clause | Pekko | Rakka | Tests (`tests/classic_deployed_dispatcher.rs`) |
|---|---|---|---|
| the deployment's dispatcher wins; the actor runs on its pool | `actor/ActorRefProvider.scala:691-708` | `actor/deployment.rs`, `actor/cell.rs` | `a_deployed_actor_runs_on_..` |
| `..` is the parent's dispatcher, the default one under a guardian | `ActorRefProvider.scala:686-700`, `Deployer.scala:36` | `deployment.rs` `dispatcher_id` | `two_dots_..` |
| an unconfigured id: `Dispatcher [x] not configured for path y`, before any lookup; the name is free again | `ActorRefProvider.scala:710-711` | `cell.rs` | `a_dispatcher_that_is_not_configured_..` |
| aliases (depth 20); a lookup failure is the cause of the configuration problem | `dispatch/Dispatchers.scala:158-189`, `ActorRefProvider.scala:713-720` | `dispatch/dispatchers.rs` | `a_lookup_or_mailbox_failure_..` |
| the section's `mailbox-type` serves an actor that selects no mailbox; requirement failures name the section, not the alias | `dispatch/Mailboxes.scala` `getMailboxType` | `cell.rs`, `actor/props.rs` | same |
| a replacement for a cell that could not be made runs on the default dispatcher | `actor/RepointableActorRef.scala:118-120` | `cell.rs` `new_with_failure` | unchanged |

RED 14: `cargo test -p rakka-actor --test classic_deployed_dispatcher` before the production code: 3 failed (every
actor on the default pool; unconfigured ids created an actor). RED 15: `two_dots_..` failed with `Dispatcher [..] not
configured`, and `a_lookup_or_mailbox_failure_..` created the actor whose section names an unknown mailbox type.
GREEN: 4 passed. Expected texts: Pekko 2.0.0 through `oracle/run.sh silent`, recorded in the next branch.

Cost: the parent's props are read only for a child deployed on `..`; the configuration is borrowed, and a dispatcher
already made is found by its id.

Explicit failures (temporary): a dispatcher that rakka cannot build (section 3) is the cause of the configuration
problem. Behaviour change: such deployments were ignored before. No public API change. A pool made for a deployment is
shut down by a termination callback.

Mutants registered, not run: `deployed-dispatcher-is-ignored`, `same-as-parent-is-the-default-dispatcher`,
`dispatcher-mailbox-type-is-ignored`.

## 16: a deployed router, and the recorded deployment case

Case `si-deploy-dispatcher` records every row above. A `router` in a deployment does nothing to an actor whose props
declare no router: Pekko 2.0.0 makes a plain actor too (`actor/ActorRefProvider.scala:672-680`), so the audit's
reading of this as a divergence does not hold, and rakka's props cannot declare a router. What differed was the
warning of `pekko.actor.debug.router-misconfiguration`, now published.

RED: `cargo test -p rakka-actor --test recorded_pekko silent` with the harness and case before the warning: timed
out waiting for it, every earlier line equal to Pekko's. GREEN: 1 passed.

Mutant registered, not run: `ignored-router-is-not-warned-about`.
