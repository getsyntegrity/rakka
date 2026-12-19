# STR-003: retrospective RED for NF-11, NF-13, NF-14 and B6

**This is retrospective evidence, taken after the code existed. It is not a RED observed before the change.** The commit messages of
`aac1b227` (NF-11, NF-13, NF-14) and `279b6562` (B6) say that no separate RED log was kept. Nothing here replaces that; it shows, with
counterfactual runs, that the tests of those commits do fail against the production code that came before them, and why.

Method: a detached worktree at the parent of the commit, outside the repository tree; the test files that the commit changed are taken from
the commit and put over it; the compiler is the oracle. No production file of the parent was touched. Toolchain: the repository's,
`cargo test -p rakka-actor --lib --no-run` (and the two other targets named below). Environment: the workstation of the session.

## NF-11, NF-13, NF-14: `aac1b227` over its parent `d9ec06e4`

Files taken from `aac1b227`: `actor/guardian_termination_tests.rs`, `actor/pekko_names_tests.rs`, `actor/scheduler_tests.rs`,
`tests/classic_termination_callbacks.rs`, `examples/classic-parity/lifecycle_cases.rs`.

| Target | Result at `d9ec06e4` + those files | Meaning |
|---|---|---|
| lib tests | `could not compile`, 15 errors: 2 `E0432` `TerminationError` (NF-11), 2 `E0432` `CloseError` (NF-13), 11 `E0308` | the typed errors of termination and of closing do not exist |
| `classic_termination_callbacks` | 1 error, `E0432` `rakka_actor::actor::system::AlreadyTerminated` (NF-11) | the termination refusal has no type of its own |
| example `classic-parity` | builds | the harness change of that commit is mechanical, so it has no RED of its own |

The 11 `E0308` are the behavior of NF-13 and NF-14 seen by the type checker, for example at `scheduler_tests.rs:636`, `expected (), found
ControlFlow<_>` (an internal task answers `ControlFlow` natively) and at `:638`, `expected Failure, found Throwable` (the task reports a
`Failure`). A compile error is a valid RED for an API that does not exist, but it is weaker than a failing assertion: it does not show the
behavior of Q-SCH-15 by itself. That behavior is held by the assertions of the same tests, which pass at `aac1b227` and at the final
commit, and by the golden comparisons of `SCH-RC-01` to `-03` and `SCH-TR-*` (see `str-003-oracle-audit.md`).

## B6: `279b6562` over its parent `aac1b227`

1. The removal itself: the searches of acceptance criteria 1, 3 and 8, over `crates/*/src`, comments excluded for 1 and 3.

| Criterion and search | at `aac1b227` | at `cabee97d` |
|---|---|---|
| 1: `grep -rnE '\bThrowable\b\|throwable_of\|\bfn throw\b\|\bthrow\(' crates/*/src` | 192 lines | 1: a sentence of the Pekko `reference.conf` copy, `config/reference/actor.conf:828`, text and not code |
| 2: `grep -rn panic_any crates/*/src`, files of tests excluded | 0 | 0 (it was already true; the one use is in `dispatch/thread_pool_tests.rs`) |
| 3: `grep -rnE '\bis_a\(\|with_superclasses\|NoStackTrace\|\bFATAL\b' crates/*/src` | 42 lines | 0 |
| 8: `grep -rnE 'jvm_view\|__jvm-compat' crates/*/src crates/*/Cargo.toml` | 0 | 0 (it was already true) |

A search that fails before and passes after is the RED and GREEN of a removal; criteria 2 and 8 were already satisfied and are only kept
as regression searches.

2. The one new behavior of B6, `RuntimeError::DispatcherCorrupted`, with the text `ACTOR SYSTEM CORRUPTED!!! A dispatcher can't have less
than 0 inhabitants!` and the class `java.lang.IllegalStateException` in the oracle view. The 16 test files that `279b6562` changed were put
over `aac1b227`: `cargo test -p rakka-actor --lib --no-run` gives 4 errors, all `E0599`, `no variant ... named DispatcherCorrupted found for
enum failure::RuntimeError` (`dispatcher_suspension_tests.rs:224`, `:236`, `pekko_names_tests.rs:34`, `:96`). Nothing else failed to
compile, which agrees with the commit: the rest of B6 deletes the old type and rewrites tests to the native one.

## What is not recovered

- No assertion-level RED for NF-11, NF-13, NF-14 or B6 exists. Reproducing one would need the old tests rewritten against the old API,
  which is a new test and not the evidence of the one that was written.
- The B6 tests of the removed old behavior (`classic_throwable_api.rs`, `classic_throwable_known_classes.rs`, `japi_throwables.rs`, `classic_long_cause_chains.rs`, and the supervision unit test that asked for `Escalate` of a user error named `java.lang.Error`) were deleted,
  not rewritten. Their recordings stay (Q-SUP-21), and the loss of the default `Escalate` for a user error named `java.lang.Error` is
  the subject of Q-SUP-22, recorded by the Owner.
