# AC-SCH-005: `Cancellable.alreadyCancelled`

## Oracle (Pekko 2.0.0)

`SchedulerOracle.java`, case SCH-CA-01, recorded as `rust/app-cases/sc-0014` with `rust-anything app record`:

```
SCH-CA-01 Cancellable.alreadyCancelled is cancelled, and cancelling it never succeeds -> isCancelled=true cancel=false isCancelled=true cancel=false isCancelled=true
```

## RED (before any production code)

`cargo test -p rakka-actor --lib already_cancelled` and `cargo test -p rakka-actor --test recorded_pekko recorded_scheduler`:

```
error[E0599]: no associated function or constant named `ALREADY_CANCELLED` found for struct `Cancellable` in the current scope
   --> crates/rakka-actor/src/actor/scheduler_tests.rs:378:29
error: could not compile `rakka-actor` (lib test) due to 1 previous error
error[E0599]: no associated function or constant named `ALREADY_CANCELLED` found for struct `Cancellable` in the current scope
   --> crates/rakka-actor/tests/../examples/classic-parity/scheduler_cases.rs:365:29
error: could not compile `rakka-actor` (test "recorded_pekko") due to 1 previous error
```
