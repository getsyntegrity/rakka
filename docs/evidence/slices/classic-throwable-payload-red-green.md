# Typed payload of the runtime exceptions: RED and GREEN (AC-DW-007, AC-SUP-017, AC-CELL-007.1, AC-CELL-007.4)

Owner instruction in the session (2026-11-28), registration in `docs/decisions/owner-decisions.tsv` pending: «Q-DW-5 — ACCEPTED
WITH CHANGES, alternativa (b). Implementar una carga tipada que permita representar los datos específicos de las excepciones,
incluyendo dead y originalCause cuando corresponda. Mantener una solución idiomática de Rust, acotada a las necesidades reales de
Pekko. Evitar sistemas genéricos innecesarios, reflexión artificial de Java y duplicación de mecanismos existentes en Throwable.
Verificar las consecuencias sobre DW-007, SUP-017, CELL-007.1 y CELL-007.4.»

## Survey of Pekko (`Actor.scala:166-295`)

| Exception | Arguments beyond class, message and cause |
|---|---|
| `DeathPactException` | `dead` |
| `ActorInitializationException` | `actor` (`getActor`) |
| `PreRestartException` | `actor`, `originalCause`, `messageOption` |
| `PostRestartException` | `actor`, `originalCause`; extractor `OriginalRestartException` |
| `ActorKilledException`, `IllegalActorStateException`, `InvalidActorNameException`, `InvalidMessageException`, `ActorInterruptedException` | none |

The payload is a private enum of `Throwable`, set only by the runtime (`private[pekko]`) and read by accessors.

## Slice 1: `DeathPactException.dead`

- RED, no API: `cargo test -p rakka-actor --test classic_exception_payloads` gave `E0599: no method named `dead` found for struct
  `Throwable``.
- RED, accessor answering `None`: same command, `assertion `left == right` failed / left: None / right:
  Some(Actor[pekko://t-payload-pact/user/$a/$a#1567917035])`.
- RED of the auto traits (the payload holds an `ActorRef`), with the two `impl`s taken out: `E0277 ... may contain interior
  mutability and a reference may not be safely transferable across a catch_unwind boundary` (`keeps::<Throwable>()`).
- GREEN: that test binary, `actor::fault` unit tests, `classic_actor_ref_text`, `classic_long_cause_chains`,
  `classic_throwable_api`, `classic_throwable_known_classes`.
- The assertions on equality and `Debug` were added after the GREEN of the accessor (characterisation; no RED observed).

Recorded from Pekko 2.0.0 on JDK 17 with `rust-anything app record` (`cases/scenario-exception-payload.jsonl`):
`xp-death-pact-dead`, `xp-death-pact-incarnation`; 30 runs each on the oracle and on Rust, identical to the recording.

## Equality

`DeathPactException`, `PreRestartException` and `PostRestartException` are case classes: their arguments are their identity. The
payload takes part in `PartialEq`. A `Throwable` built by hand with the class and message of a runtime one is not equal to it.

No mutant was run (Q-X-23).
