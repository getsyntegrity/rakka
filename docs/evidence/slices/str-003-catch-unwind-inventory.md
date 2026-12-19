# STR-003, criterion 6: inventory of `catch_unwind` in `crates/rakka-actor/src`

Taken at the commit that removes `Throwable` (B6). Production sites only; the ones in `#[cfg(test)]` code are not listed.
Every site continues, reports or contains a real panic: none turns a returned error into a panic (criterion 7), and each
`resume_unwind` continues a payload caught in the same function (criterion 2, checked by search).

The column "Panicking test" is for the independent reviewer of checkpoint C4 to fill from the test names; it is empty on
purpose. This file does not claim that a test panics at each site.

| Category | Meaning | Sites (file, function) | Panicking test |
|---|---|---|---|
| A. Code of the user becomes a `Failure` | A callback, factory, hook or task of the user panics; the panic is the failure of the actor, or is reported | `actor/cell.rs`: `created_for`, `install_actor` (`class_name`), `new_instance`, `with_actor`, `fail`, `current_strategy`, `run_hook`, `attach_child_made_by`, `process_all_system_messages` | |
| B. Code of the user outside an actor | A task, callback or subscriber panics on a thread of the system; it is reported and the next one runs | `actor/termination.rs`: `run`; `actor/execution_context.rs`: `execute`; `actor/scheduler.rs`: `execute` (task), `close` (pending task), `start` (timer thread and its report) | |
| C. Queue, executor or subscriber of the user in a send or a turn | What the user's queue or executor throws is contained and reported (Q-MBX-17 (a)); the turn goes on | `actor/cell.rs`: `system_dispatch`, `enqueue_user`, `run_mailbox` (turn, re-registration), `publish_unguarded`, `restart_survivor`, `detach_mailbox`; `dispatch/dispatcher.rs`: worker backstop `start_spawning` | |
| D. Ordered teardown | Each step of a termination runs even if the one before it panicked; the first panic is raised again at the end (`resume_unwind`) | `actor/cell.rs`: `emergency_stop`, `finish_terminate`, `resume_after_failure` | |
| E. Drop of a value of the user | A `Drop` that panics does not cut a transition short and does not abort the process | `actor/cell.rs`: `drop_guarded`; `actor/watching.rs`: `drop`; `actor/failure.rs`: `drop`; `event/mod.rs`: `drop`; `actor/scheduler.rs`: `execute` (send) | |
| F. Restore and raise again | The state is put back, then the panic goes on | `util/switch.rs`: `transcend` | |

Not an inventory of the old model: nothing here recognizes a value thrown by old code, and no site reads a class name.
