# AC-DW-011: the system `Watch`/`Unwatch` protocol (`addWatcher`/`remWatcher`)

Closure under Q-X-25. Independent review: pending (to be done by the coordinator).

Pekko paths are under `actor/src/main/scala/org/apache/pekko/actor/` of 2.0.0. Rust paths are under `crates/rakka-actor/`.

## Missing before this slice

The two logs and the warning: `add_watcher`/`rem_watcher` changed `watched_by` silently and ignored the illegal
combinations.

## RED (before the production code)

`cargo test -p rakka-actor --lib watch_protocol` (4 failed):

```
assertion `left == right` failed
  left: "[]"
 right: "[debug: now watched by Actor[pekko://mbx/user/o], debug: no longer watched by Actor[pekko://mbx/user/o]]"
...
a_watch_that_names_the_actor_as_watcher_makes_it_watch_and_unwatch: an event: Timeout
```

`cargo test -p rakka-actor --test classic_lifecycle_debug death_watch_events` and `--test recorded_pekko recorded_mailbox`:

```
death_watch_events_are_logged_by_the_watched_actor: a debug event: Timeout
case mb-0049 (MBX-WA-01 ...): expected "... -> [debug: now watched by Actor[pekko://mbx/user/o], debug: no longer watched by ...]\n", got "... -> []\n"
```

## GREEN

The same commands: 4 passed, 4 passed (the whole file), 1 passed.

## Traceability

`DW` is `dungeon/DeathWatch.scala`; code is `src/actor/cell.rs`; protocol tests are `src/actor/watch_protocol_tests.rs`
(integration, real actors; they send the internal system messages).

| Clause | Pekko | Code | Tests and recorded cases |
|---|---|---|---|
| `Watch`, watchee is self: the watcher is added | `DW:183-192` | `add_watcher` | the watch tests of the crate; `MBX-WA-02` |
| ... Debug `now watched by <watcher>`, only with `debug.lifecycle`, only when added | `DW:187-191` | `add_watcher` | `mb-0049`, `MBX-WA-02`, `MBX-WA-05` |
| `Watch`, watcher is self: `watch(watchee)` | `DW:193-194` | `add_watcher` | `MBX-WA-04` (the watchee logs it, the actor gets `Terminated`) |
| `Watch`, any other combination: `Warning` `BUG: illegal Watch(w,r) for <self>` | `DW:195-197` | `publish_illegal_watch` | `MBX-WA-03`, `MBX-WA-05` |
| `Unwatch`, watchee is self: removed, Debug `no longer watched by <watcher>`, only when it was there | `DW:201-210` | `rem_watcher` | `mb-0049`, `MBX-WA-02` |
| `Unwatch`, watcher is self: `unwatch(watchee)` | `DW:211-212` | `rem_watcher` | `MBX-WA-04` |
| `Unwatch`, any other combination: `Warning` `BUG: illegal Unwatch(...)` | `DW:213-215` | `publish_illegal_watch` | `MBX-WA-03` |
| These system messages are never deferred, in a suspended cell or one that waits for its children | `actor/ActorCell.scala` stash states; `dispatch/sysmsg/SystemMessage.scala:224-280` (no stash trait) | `dispatch/sysmsg.rs` `is_deferred_in` | `a_suspended_cell_defers_only_failed_and_a_waiting_one_also_recreate_suspend_and_resume` (its rows for `Watch` and `Unwatch`; existing, AC-CELL-013.2); `rc-watch-mid-restart` |
| Source of the events: the actor's path and `clazz(actor)` | `DW:189,197` | `publish_lifecycle`, `log_class` | `death_watch_events_are_logged_by_the_watched_actor`; the protocol tests mark any other class |
| A1 "log DeathWatch events if requested" | `actor-tests/.../event/LoggingReceiveSpec.scala:231-251` | | `tests/classic_lifecycle_debug.rs::death_watch_events_are_logged_by_the_watched_actor` |

`maintainAddressTerminatedSubscription`, which wraps both changes, is about non-local refs and belongs to AC-DW-012.

## Dependency AC-CELL-014 (`pending`)

The part needed is the `Watch`/`Unwatch` system messages reaching `addWatcher`/`remWatcher` (`dispatch/sysmsg.rs`,
`cell.rs` `system_invoke`), which exists. Its pending assertions are about the intrusive `SystemMessageList`; no clause
of this row asks for it.

## Commands

```
cargo test -p rakka-actor --lib watch_protocol                      # 4 passed
cargo test -p rakka-actor --test classic_lifecycle_debug            # 4 passed
cargo test -p rakka-actor --test recorded_pekko                     # all passed
```

Oracle (Pekko 2.0.0): `mb-0049` with `rust-anything app record`; `MBX-WA-02..05` printed by `oracle/run.sh mailbox-case`
into `cases/oracle-only/mailbox.golden`. No public API changed.
