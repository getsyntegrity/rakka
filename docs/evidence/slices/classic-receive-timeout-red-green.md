# Receive timeout: RED and GREEN (AC-CELL-017, AC-CELL-007.3)

RED observed while developing, in order (the tests were later reorganised and compacted, and not re-run RED in their final form):

- no API: `E0432: unresolved import ...ReceiveTimeout` and `E0599: no method named set_receive_timeout`;
- `set_receive_timeout` a no-op: 4 passed, 8 failed. The 4 assert that no timeout arrives, so **no RED was observed for them**;
- a refused schedule published one "Task scheduled ... too far in future" per message and failed neither creation nor restart: 3 failed
  (the slow-handler test, a characterisation, passed);
- `message_class` of a `ReceiveTimeout`: `left: "?"`;
- a refused schedule after a message dropped: no "Uncaught error from thread" report (`left: 0, right: 3`) and the turn not cut
  (`["holder:block", "refused:big", "refused:one", "other:next"]`).

GREEN: all of them, with the lib and receive timeout integration tests. Pekko reports a refused schedule after a message as an uncaught
error (`ForkJoinExecutorConfigurator.scala:82-95`, `ActorSystem.scala:875-880`). An earlier claim that it reports nothing was wrong: the
oracle's `PUBLISH_LOG_ERRORS` lacked `pekko.use-slf4j = off`, which dropped every `log.error`.

## Recorded parity

20 cases (cases/scenario-receive-timeout.jsonl) recorded from Pekko 2.0.0 on JDK 17 by rust-anything app record; with the other rt-* cases,
30 runs each on the oracle and on Rust, byte-identical. With `use-slf4j = off` added to `PUBLISH_LOG_ERRORS` the 41 mb-* recordings still
match the oracle. No mutant was run (Q-X-23).
