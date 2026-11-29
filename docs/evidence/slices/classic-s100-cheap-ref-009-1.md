# AC-REF-009.1: `actorOf`, validation of the name

Pekko 2.0.0 (`9fbd2283…`). State: `done`, validation `oracle+spec`. Independent review (2026-11-29): the row passes; its findings are applied.

## Traceability

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| `null` name is refused with `actor name must not be null` (A1, first half) | dungeon/Children.scala:269-272; LocalActorRefProviderSpec.scala:169 | not representable: both public entry points take `&str` | not applicable under Q-REF-14, three conditions below |
| Empty name: `InvalidActorNameException("actor name must not be empty")` (A1, second half) | Children.scala:273; spec :170 | `ActorCell::attach_child_made_by`, `Some("")` | recorded case `name-empty` (exact text); `throw_suitable_exceptions_for_malformed_actor_names`; `an_invalid_name_is_refused_before_the_state_of_the_parent_is_looked_at` (exact text) |
| Any other name goes through `ActorPath.validatePathElement` (A2: `$`, `%`, non ASCII, position of the character) | Children.scala:274-276; spec :171-197 | `validate_path_element(name, None)` | spec ported 1:1 through `system.actorOf` on a real system; recorded cases `name-bad-0`, `-5`, `-18`, `-24`, `-32`; the message texts belong to AC-PATH-008 (`done`) |
| The name is checked on the caller's thread, before `makeChild` (so before the terminating check and the reservation) | Children.scala:61-62 (`makeChild(.., checkName(name), ..)`) | the `match name` runs first in `attach_child_made_by` | `an_invalid_name_is_refused_before_the_state_of_the_parent_is_looked_at` (a stopping actor gets the name error, and only a good name gets `cannot create children while terminating or terminated`); recorded case `dup-after-failed-bad-name` (a refused name reserves nothing) |
| Same check for `context.actorOf`, `system.actorOf` and `attachChild(name)` | Children.scala:61-66 | one function, `attach_child_made_by`, serves the three | inspection; the tests above use `system` and `context` |
| `actorOf` signature and documented failure | ActorRefProvider.scala:237,253 | `actor_of_named(props, &str) -> Result<ActorRef, ActorError>` | compile |

## Q-REF-14: the `null` name

Q-REF-14 (accepted with changes, 2026-11-29) allows "not applicable" only if three conditions are shown.

1. **The type system prevents the state.** The only public functions that take a name are `ActorSystem::actor_of_named` and
   `ActorContext::actor_of_named`; both take `name: &str`. Each has a `compile_fail,E0308` example passing `None::<&str>`, next to
   the same call with a name, which compiles (`cargo test -p rakka-actor --doc`), so the failure comes from the argument.
2. **No equivalent situation is reachable.** The `Option<&str>` of `attach_child` is crate private: it chooses between Pekko's two
   overloads (`actorOf(props)`, generated name; `actorOf(props, name)`), and `None` is only passed by `actor_of`, which is the
   anonymous overload, not a named creation with a missing name. A caller holding an `Option<String>` must choose what to do with
   `None` before it can call; the empty string it might pass is refused (row 2).
3. **No observable behaviour needed is lost.** In 2.0.0 the whole behaviour of a `null` name is that this call throws before
   `makeChild`: nothing is reserved, created or logged. The text `actor name must not be null` appears only at Children.scala:271 and
   is matched by no production code; the only assertion is spec :169, which tests the refusal of an argument that cannot be written
   here.

## TDD

Behaviour already existed. The two examples with `compile_fail` and the ordering test are characterization: they passed on first
run and no RED is claimed.

## Checks

`cargo test -p rakka-actor --test local_actor_ref_provider_spec` (2 passed); `cargo test -p rakka-actor --doc` (3 + 8 passed).

## Pending

No new mutant: no production code changed. The existing mutants of the name check stay as they were.
