# Publish after the chosen subscription was removed (AC-EVT-004, independent review)

Rakka looked up what follows a removed subscription in the set as it was afterwards, so it visited a subscription added
behind it. Pekko goes on with what followed it when it was removed. A removed entry now keeps that successor, and the
publish follows those links to the first entry that had not been removed.

Expected values: `eb-0018..eb-0027`, recorded from `EventBusOracle.java` (an `on` may now run several ops, `&`).

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_event_bus`):

```text
case eb-0018: expected "... [a<-k, e<-l, f<-l, b<-k, d<-k]", got "... [a<-k, e<-l, f<-l, b<-k, c<-k, d<-k]"
```

GREEN: the same command, all 27 cases.

Second RED, for the links: dropping a long chain of removed entries recursed once per link
(`a_long_chain_of_removed_subscriptions_is_dropped_without_recursion`: `thread has overflowed its stack`, SIGABRT).
GREEN with an iterative `Drop`.

Differential (throwaway, not committed): random scripts through the oracle and `ScanningBus`, up to eight subscribers,
three classifiers, up to five operations (subscribe, unsubscribe, unsubscribe all, nested publish) inside one delivery.
Seeds 1 to 4, 140 000 scripts, 0 differed. Single-threaded only.

Mutants: one registered and two re-anchored, none run (Q-X-23).
