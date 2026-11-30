# EventBus and ScanningClassification, 2/3: recorded cases

Expected values: `eb-0001..eb-0017`, recorded with `rust-anything app record` from `EventBusOracle.java` (the
`ScanningEventBus` of Pekko 2.0.0 through its Java facade, JDK 17). New oracle family `event-bus`.

**Characterization**: the library is the previous branch's, so no RED was observed for these cases; all 17 matched on
the first run (`cargo test -p rakka-actor --test recorded_pekko recorded_event_bus`).

`eb-0009..eb-0017` record what a delivery that subscribes or unsubscribes changes in the publish that is running. Java
documents the iterator of the set only as weakly consistent; the values are measured, and `ScanningBus` reproduces them.

New API: `ScanningBus::classification`. One mutant registered, not run (Q-X-23).
