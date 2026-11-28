# Children made in the constructor: RED and GREEN (Q-CELL-8; AC-CELL-002.1, AC-CELL-007.2, AC-CELL-013.2, AC-SUP-011)

`Props::new_with_context(Fn(&mut ActorContext) -> A)`: the factory gets the context of the cell being created or restarted.
`Props::new` keeps its signature and delegates to it. No global or thread-local context, no `unsafe`, no new shared state.

## RED

`cargo test -p rakka-actor --test classic_constructor_children`, tests written before any production change:

```
error[E0599]: no associated function or constant named `new_with_context` found for struct `Props` in the current scope
error: could not compile `rakka-actor` (test "classic_constructor_children") due to 2 previous errors; 1 warning emitted
```

This is the only RED of the slice: a missing API, not a wrong behaviour.

## GREEN

The change is the factory's argument and the two calls in `cell.rs` (`create`, `finish_recreate`). The first run gave 4 passed and 1
failed; the failure was a wrong line count in the test (it read 5 lines where 4 are written), corrected in the test. Then 5 passed.
Registration, hierarchy, supervision, the wait for the old children and the survivor snapshot taken before the factory already existed
for children made by `pre_start`, so those tests are characterisations of that code reached through the new API.
