# AC-UTIL-016.17: `ErrorMessages.RemoteDeploymentConfigErrorPrefix`

Pekko 2.0.0 (`9fbd2283…`). State: `done`, validation `oracle`. Independent review (2026-11-29): the row passes; its wording findings are applied.

## Source

- `actor/src/main/scala/org/apache/pekko/util/ErrorMessages.scala:19-21`: `private[pekko] object ErrorMessages` with one value,
  `RemoteDeploymentConfigErrorPrefix = "configuration requested remote deployment"`. The file has no other member.
- Consumers in the whole source tree: `remote/src/main/scala/org/apache/pekko/remote/RemoteActorRefProvider.scala:491` (writes it;
  remoting is not part of this port) and
  `actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorRefFactoryAdapter.scala:53,67` (matches it with
  `startsWith`; Typed, not yet ported). No Classic local code uses it.
- Only remoting specs assert it, outside this port: `remote/src/test/scala/org/apache/pekko/remote/RemoteDeployerSpec.scala:68` and
  `remote/artery/RemoteDeployerSpec.scala:65` expect the full message with this prefix, which corroborates the value.

The contract block said the constant is used by `LocalActorRefProvider`. That is not so in 2.0.0: the writer is the remoting
provider. The note added to the block records the correction.

## Traceability

| Clause | Pekko | Rust | Verification |
|---|---|---|---|
| The value is `configuration requested remote deployment` (A1) | ErrorMessages.scala:20 | `util::error_messages::REMOTE_DEPLOYMENT_CONFIG_ERROR_PREFIX` | recorded case `uc-0568` (`EM-01`, expected from the Pekko 2.0.0 oracle); unit test `the_prefix_of_a_remote_deployment_refusal_is_the_text_pekko_matches_on` |
| Visible to the other Pekko modules, not user API | `private[pekko]` | `pub` in a `#[doc(hidden)]` module, so that `rakka-actor-typed` can match it | `crates/rakka-actor/src/util/mod.rs` |
| The whole message is composed by the consumer (contract block, AC-SYS-016) | RemoteActorRefProvider.scala:491; ActorRefFactoryAdapter.scala:53,67 | not part of this row | The row requires no composed message. The contract block names AC-SYS-016 (`partial`) as a dependency and the row's `depends_on` is empty; composing the message is the consumer's job, so no pending clause of AC-SYS-016 is needed. |

## TDD

RED (`cargo test -p rakka-actor --lib error_messages`, before the constant existed):
`error[E0425]: cannot find value 'REMOTE_DEPLOYMENT_CONFIG_ERROR_PREFIX' in this scope`.
GREEN: `1 passed`.

## Oracle

`oracle/src/main/java/pilot/UtilCoreOracle.java` reads the value from the 2.0.0 jar (the object is public in the bytecode).
Recorded with `rust-anything app record` against `oracle/run.sh` (JDK 17):
`EM-01 ErrorMessages.RemoteDeploymentConfigErrorPrefix -> ok [configuration requested remote deployment]`.
The Rust harness prints the same bytes.

## API change

Additive: `rakka_actor::util::error_messages` (`#[doc(hidden)]`). No consumer in the repository yet.

## Pending

Mutant `remote-deployment-prefix-is-another-text` registered, not executed (Q-X-23).
