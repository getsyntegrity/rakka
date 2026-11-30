# Very long cause chains of `PekkoException` and `ConfigurationException` (AC-UTIL-004.1, AC-UTIL-004.2)

Found by the audit of the `done` rows (2026-11-30): dropping a chain of 1 000 000 causes aborted the process (stack
overflow). The JVM builds, walks and discards it.

| Behaviour | Code (`src/pekko_exception.rs`) | Test / recorded case |
|---|---|---|
| a chain of 200 000 causes is built, walked and discarded | `Drop` -> `drop_chain`, a loop over the links only this chain holds | uc-0573, uc-0574; `a_very_long_cause_chain_is_dropped_one_link_at_a_time` |
| a cause another holder shares stays whole | `Arc::get_mut` | `a_cause_shared_with_another_holder_keeps_its_whole_chain` |
| `{:?}` of such a chain returns | `write_chain`, a loop | `a_very_long_cause_chain_is_formatted_without_recursion` |
| the one-line `{:?}` text is the derived one | the same | `debug_names_each_exception_with_its_message_and_cause` (characterization: passed before the change) |

RED (`cargo test -p rakka-actor --lib pekko_exception`, then `--test recorded_pekko recorded_util_core`), before the
change: `fatal runtime error: stack overflow, aborting`. GREEN: 4 passed and 1 passed.

Limits: only a cause that is itself a `PekkoException` or a `ConfigurationException` is taken apart. A chain linked
through any other type still drops (and formats) one stack frame per link and still overflows at 1 000 000 links: for
example when each cause is an `Arc<PekkoException>`, a `Box<PekkoException>` or a `SettingsError` that wraps the next
exception, or a wrapper type of the user.

**State: `partial`** (both rows). Their clauses are the constructors with a `cause: Throwable`, of any type, so no clause leaves these chains out. Q-UTIL-32 (`proposed`) asks what to do.

`{:#?}` now writes the same single line as `{:?}` (a change of text, not of signature); the types now implement `Drop`. No consumer in the repository depends on either.
