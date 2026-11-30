# Silent divergences (audit 2026-11-30, section 4)

Source paths are under `actor/src/main/scala/org/apache/pekko/`. Expected values: Pekko 2.0.0 through
`oracle/run.sh silent` (JDK 17). Independent review: pending. No row is closed by this work.

## 1: a watch on the recipient of a missed selection (AC-REF-015, `partial`)

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| `Watch` of the empty ref is answered `DeathWatchNotification(false, false)`; also for `watchWith` | `actor/ActorRef.scala:651-670` | `actor/selection.rs` `send_system` | `classic_watch_missed_selection.rs` | `si-watch-missed` |

RED: `cargo test -p rakka-actor --test classic_watch_missed_selection`: `timed out waiting for the first Terminated`.
GREEN: 1 passed. No API change. Behaviour change: the watcher now receives `Terminated` (before: nothing, forever).
Missing for the row: `SuppressedDeadLetter` of a suppressed message (Q-REF-10, proposed).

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

API change (incompatible, Q-SYS-8 proposed): `ActorSystem::create` returns `Result<ActorSystem, CreateError>`
(before `ActorError`); `.class()` becomes `.simple_class_name()`, and `?` into an `ActorError` result no longer
compiles. Consumers in the repository: three tests, updated. Behaviour changes: every system made by name has
`config_settings()`; a file `application.conf` in the working directory now applies. `create_with_settings` still
reads no configuration.

Mutants registered, not run: `create-by-name-reads-no-configuration`, `unreadable-application-conf-is-empty`.
