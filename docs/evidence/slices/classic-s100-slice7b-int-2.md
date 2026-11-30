# EventBus and ScanningClassification (AC-EVT-001, AC-EVT-004), 1/2: the library

New public API in `rakka_actor::event`: `EventBus`, `ScanningClassification`, `ScanningBus`,
`compare_actor_subscribers`. Nothing existing changes. The rows stay `pending` until the next branch (spec port,
recorded cases, traceability).

RED, with `ScanningBus` returning `false` and doing nothing (`cargo test -p rakka-actor --lib event::bus`):

```text
test result: FAILED. 0 passed; 5 failed
thread 'event::bus::tests::deliveries_follow_the_order_of_classifier_then_subscriber' panicked at
crates/rakka-actor/src/event/bus/tests.rs:55:9      (assert!(bus.subscribe(subscriber, classifier)))
```

GREEN: the same command, 5 passed.

Two mutants registered, not run (Q-X-23).
