# Numeric format errors of `java.net.URI` (AC-PATH-004, 005, 006; Q-PATH-7)

Pekko 2.0.0 catches only `URISyntaxException` around `new URI(...)` (`Address.scala:172-179, 186-188, 223-232`), so the
`NumberFormatException` of an out-of-range IPv4 octet embedded in an IPv6 literal escapes. Expected values come from the
oracle (Pekko 2.0.0, JDK 17); no JDK source was read.

## Scope of Q-PATH-7

The first implementation slices worked from a Q-PATH-7 whose registered affected rows listed only AC-PATH-004, and read the
Owner's wording («Autorizo modificar la firma pública cuando sea necesario para distinguir los errores de formato numérico
... preservando la semántica observable de Pekko», `owner-decisions.tsv`) to cover AC-PATH-005, AC-PATH-006 and
`actor_selection` too. The Owner confirmed on 2026-11-29 that Q-PATH-7 does reach them, with conditions (checked below).
That extension is registered in `owner-decisions.tsv`, and the affected rows of `decisions/register.tsv` list
AC-PATH-004, 005 and 006.

### The Owner's conditions

| Condition | Evidence | State |
|---|---|---|
| Keep numeric format errors apart from the other `ActorPath` errors | Pekko catches `URISyntaxException` only (`Address.scala:172-179, 186-188, 223-232`) and raises `MalformedURLException` itself (`Address.scala:208-211`, `ActorPath.scala:73-76`). Rust: `uri_unless_malformed`, `AddressParseError`, `FromStringError`. Unit tests of each error; `sel-numeric-error` against `sel-invalid-uri` | met |
| Idiomatic Rust error types | `Result` with `NumberFormatError`, or the enums `AddressParseError` / `FromStringError`: `Display`, `std::error::Error`, `From` (`actor/errors.rs`) | met |
| Behaviour of each API as in Pekko 2.0.0 | consumer table below | met for the ported consumers |
| Do not propagate what Pekko catches, transforms or resolves otherwise | syntax error and unusable address select under `deadLetters` (`ActorRefProvider.scala:267-271`): `sel-missing`, `sel-invalid-uri`; `fromString` turns them into `MalformedURLException`; an octet over 255 that is still an `int` stays a syntax error (`sel-numeric-error`, `bad-ipv6-ipv4-octet-over`). No consumer in the actor module catches the `NumberFormatException` | met; no divergence found |
| No API change foreign to the decision | `actor_path_extractor` is crate-private again (it was `#[doc(hidden)] pub` for the harness only). Superseded 2026-11-29: the Owner authorized the public surface and AC-PATH-006 publishes it | met |
| Consumers and dependent contracts verified by TDD and oracle | consumer table; "Traceability". RED was observed only for the original fixes; tests added over existing behaviour had none | met for ported consumers, with that limit |
| Register the extension in `owner-decisions.tsv` | `owner-decisions.tsv`, Q-PATH-7 (registered apart from these slices) | met |

### Consumers in Pekko's actor module

Searched in `actor/src/main` for `AddressFromURIString`, `RelativeActorPath`, `ActorPathExtractor`, `fromString(`,
`resolveActorRef(`, `actorSelection(` and `new URI(`. Paths are under `org/apache/pekko/`.

| Pekko consumer | `NumberFormatException` | Rust | Tests |
|---|---|---|---|
| `actorSelection(String)`, system and context: `RelativeActorPath`, then `ActorPathExtractor` (`actor/ActorRefProvider.scala:262-272`) | escapes; `None` of both selects under `deadLetters` | `ActorSelection::new` returns it; same `deadLetters` | `classic_actor_selection_numeric_error.rs`; `sel-numeric-*`, `sel-invalid-uri`, `sel-missing` |
| `ActorPath.fromString`, `ActorPaths.fromString` (`actor/ActorPath.scala:37, 73-76`) | escapes; `None` is `MalformedURLException` | `ActorPath::from_string`: `FromStringError` | `ipv4_octet_overflow_in_ipv6_host_...`; `nfe-uri-ipv6-*`, `bad-ipv6-ipv4-octet-over` |
| `AddressFromURIString.apply` / `parse` (`actor/Address.scala:208-217`); no caller in the module | escapes; `None` is `MalformedURLException` | `Address::parse`; no caller in `src` | `parse_lets_the_number_format_error_...`; pa-0431, pa-0432 |
| `LocalActorRefProvider.resolveActorRef(String)` (`actor/ActorRefProvider.scala:629-634`) | escapes (no catch); `None` or foreign address is `deadLetters` | not ported (AC-REF-017, AC-SYS-024) | owed by those rows |
| `SerializedActorRef.readResolve`, through `resolveActorRef` (`actor/ActorRef.scala:450-458`) | escapes (no catch) | not ported (AC-REF-023) | owed by that row |
| Group router: `routeeFor` calls `context.actorSelection` in `RoutedActorCell.start` (`routing/RouterConfig.scala:170-171`, `routing/RoutedActorCell.scala:122-125`) | escapes (no catch) | not ported (AC-RT-003.1) | owed by that row |

No other caller was found: the deployer, the settings and the provider selection parse no address.
`io/dns/DnsSettings.scala:202` calls `new URI` itself, outside these functions. Delivering a selection message parses no
URI; its `#uid` that is no number is another error (Q-REF-8, open, untouched).

Consumers of `resolveActorRef` in `actor-typed/src/main` (paths under `org/apache/pekko/actor/typed/`). Typed is not
ported, so all are owed; none catches at the call site:

| Pekko consumer | `NumberFormatException` | Owed by |
|---|---|---|
| `ActorRefResolver.resolveActorRef`, which calls the classic provider (`ActorRefResolver.scala:87`) | escapes | AT-REF-007 |
| `MiscMessageSerializer.fromBinary`, through the resolver (`internal/MiscMessageSerializer.scala:49`) | escapes | AT-SER-001 |
| `SerializedActorRef.readResolve`, through the resolver (`ActorRef.scala:117`) | escapes | AT-SER-003 |

## Public API change

All rows are breaking. The crate has no release yet, so there is no published consumer (`cargo semver-checks` starts at
the first release).

| Item | Before | After |
|---|---|---|
| `actor::Address::parse` | `Result<Address, MalformedUrlError>` | `Result<Address, AddressParseError>` (new enum: `MalformedUrl`, `NumberFormat`) |
| `actor::relative_actor_path_elements` | `Option<Vec<String>>` | `Result<Option<Vec<String>>, NumberFormatError>` |
| `actor::system::ActorSystem::actor_selection` | `ActorSelection` | `Result<ActorSelection, NumberFormatError>` |
| `actor::props::ActorContext::actor_selection` | `ActorSelection` | `Result<ActorSelection, NumberFormatError>` |

`actor_path_extractor` stays crate-private (its return type is now a `Result`). `ActorPathExtractor` is a public object in
Pekko (`Address.scala:222`, no access modifier), and AC-PATH-006 is inventoried as `public`; publishing it is not needed
to tell the errors apart, so it is not done here (Q-PATH-8, proposed). Superseded 2026-11-29: the extractor is public (`docs/evidence/slices/classic-s100-ref-identity-006.md`).

Impact on callers:

- `Address::parse`: `?` into a function returning `MalformedUrlError` no longer compiles; match on `AddressParseError`. The
  Scala extractor `AddressFromURIString.unapply(String)` is the same match with `MalformedUrl` read as `None`.
- `actor_selection`: every call has to handle the `Result`. In the repository the callers are tests and the
  `classic-parity` harness.
- `ActorPath::from_string` is unchanged (`FromStringError` already had the `NumberFormat` variant).

## Impact on dependent contracts

- AC-PATH-007 (`fromString`): no change.
- AC-REF-011 (`actorSelection` from a string): signature changes and the exception now reaches the caller; the row and its
  contract block show the new signature. Its open question Q-REF-8 (a `#uid` that is no number, met while delivering) is a
  different path and stays open; the row stays `partial`.
- AC-REF-013, AC-REF-014: no behaviour change intended; the recorded cases replay in `tests/recorded_pekko.rs` (see "Checks").
- `resolveActorRef(String)`, `SerializedActorRef` and group routers are not ported (consumer table).

## Traceability

Recorded cases are replayed in process by `tests/recorded_pekko.rs`.

### AC-PATH-004 — done

| Clause | Evidence |
|---|---|
| `proto://system` without port; `proto://sys@host:port` needs both | `AD-*` (pa-0122..pa-0173); `address.rs` `parse` tests |
| Anything else: `MalformedURLException(addr)`; port over `Int.MaxValue` | `AD-*` (e.g. pa-0139, pa-0154); `parse_rejects_with_the_input_as_message` |
| `java.net.URI`: `_` and non-ASCII hosts, decoded user info only, raw rest, IPv6 brackets | `AD-*`, `UTF-AD-*`, `UTF-FS-*` |
| `NumberFormatException` escapes (A5) | pa-0431, pa-0432; `parse_lets_the_number_format_error_of_an_embedded_ipv4_octet_escape` |
| Spec A1, A2, A3 (`ActorPathSpec.scala:41-49, 204`) | `tests/actor_path_spec.rs` |
| Java `null` URI (Q-PATH-4, accepted) | not representable with `&str` |
| `uri.rs` provenance (Q-PATH-6) | clean-room header; `check.py` `PENDING_CLEANROOM` is empty |
| Dependency AC-PATH-001 | `done` (Q-X-25 not needed) |

RED, as recorded by the implementation session (`cargo test -p rakka-actor --lib number_format_error_of_an_embedded`, before
the fix): `left: ("MalformedURLException", "pekko://sys@[::1.2.3.99999999999]:1")`, `right: ("NumberFormatException", ...)`.
GREEN after.

### AC-PATH-005 — done

| Clause | Evidence |
|---|---|
| Relative URI: raw elements, fragment on the last, leading empty element, query dropped | `RP-*`, pa-0048..pa-0051; `relative_actor_path_elements_follow_java_net_uri` |
| Absolute URI or `URISyntaxException`: `None` | `RP-*`; same unit test |
| `NumberFormatException` escapes (A5) | pa-0433, pa-0434 |
| Consumer `actorSelection` (system and context); 256 stays a miss | `sel-numeric-error`, `sel-numeric-context` |
| Spec A1..A4 (`RelativeActorPathSpec.scala:27-40`) | `tests/relative_actor_path_spec.rs` |
| Dependency AC-PATH-004 | `done` |
| Unit: class and message (pa-0433, pa-0434); `Ok(None)` for `//[::1.2.3.256]/a` (pa-0439) | `actor::path::tests::relative_actor_path_elements_keep_the_number_format_error_of_an_embedded_ipv4_octet` |
| Integration, system: error returned (relative and absolute), 256 is a dead letter, no other one | `tests/classic_actor_selection_numeric_error.rs`: `system_actor_selection_returns_the_error_and_publishes_nothing` |
| Integration, context: error returned, the actor keeps receiving, 256 is a dead letter | same file: `context_actor_selection_returns_the_error_and_the_actor_keeps_receiving` |

An independent review of slice 4 concluded that the row may be `done` once the gates pass; the change that marks it
`done` is integrated only after that gate.

Substituted boundary of the integration tests: none. "No other dead letter" is bounded by a later dead letter (`last`, to
`/deadLetters`) that the test publishes itself, not by waiting.

### AC-PATH-006 — partial

| Clause | Evidence |
|---|---|
| Address and elements without the leading empty one, fragment kept | `AP-01`, `AP-04`..`AP-07`; pa-0002, pa-0003 and `FS-*` through `fromString` |
| `URISyntaxException` or invalid address: `None` | `AP-02`, `AP-03`, `AP-08` |
| `getRawPath` null: `None` | `AP-09` (opaque `pekko:sys`); also `fromString` (pa-0086, pa-0087) and `sel-invalid-uri` |
| `NumberFormatException` escapes (A4) | extractor: fixture line `AP-NFE-01`, its unit test below and the recorded case `pa-0443` (since 2026-11-29); `fromString`: `ipv4_octet_overflow_in_ipv6_host_is_number_format_exception_with_jdk17_message` |
| Dependency AC-PATH-004 (and `PathUtils` of 005) | 004 `done` |
| Unit: every `AP-*` line, byte for byte | `actor::path::tests::actor_path_extractor_cases_match_pekko_oracle` |
| Integration: invalid address, opaque URI and syntax error through `actorSelection` select under `deadLetters` | `tests/classic_actor_selection_numeric_error.rs`: `actor_selection_of_an_absolute_uri_without_an_address_selects_dead_letters`; `sel-invalid-uri` (also from a context) |

The row stays `partial`: Q-PATH-8 is not yet registered. The extractor's error cannot be reached through
`actorSelection`, because `RelativeActorPath` parses the same URI first (`selection.rs`).

Public surface (Q-PATH-8). `actor_path_extractor` is public since `docs/evidence/slices/classic-s100-ref-identity-006.md`,
and `ActorPath::from_string` calls it. On top of it `from_string` returns an `ActorPath`; fails with `MalformedURLException`
where the extractor gives `None`; drops empty elements, which the extractor keeps (`AP-07`, `AP-11`); and splits `name#uid`,
so a uid that is no number raises `NumberFormatException`, while the extractor keeps the text (`AP-10`). An earlier version of
this paragraph cited `AP-01` for that last point; `AP-01` is `a#7`, whose uid is a number.

### The `AP-*` fixture (AC-PATH-006)

While the extractor was crate-private, the ten `AP-*` ids of the time were listed as `UNIT_TESTED` and their expected
lines kept in `crates/rakka-actor/tests/fixtures/pekko-2.0.0-actor-path-extractor.txt`, compared by
`actor_path_extractor_cases_match_pekko_oracle`. Both are kept. The check of the file against the oracle (Pekko 2.0.0,
JDK 17; it runs no Rust), from the repository root:

```sh
mvn -o -q -f oracle/pom.xml package   # offline; drop -o if the dependencies are not cached
oracle/run.sh path-address-all | grep '^AP-' | head -10 | cmp - crates/rakka-actor/tests/fixtures/pekko-2.0.0-actor-path-extractor.txt
```

Result on 2026-11-29, tree of `9619b2a8` (JDK 17.0.21, `pekko-actor_2.13-2.0.0.jar`): the command without `head -10`, when
the oracle had only those ten `AP-*` lines, exited 0. Repeated with `head -10` for the slice that published the extractor:
exit 0. The same ten cases are now recorded replay cases (`pa-0440`..`pa-0449`), with seven more (`pa-0450`..`pa-0456`).

### History of the tests of AC-PATH-005 and AC-PATH-006

In chronological order.

RED of 005 and 006, as recorded by the implementation session (`cargo test -p rakka-actor --test recorded_pekko`,
signatures changed but the error still swallowed):
`case pa-0433 (...): expected "... -> ERR NumberFormatException [...]", got "... -> ok none"` and
`assertion failed: case sel-numeric-error`. GREEN after the one-line fix in `uri_unless_malformed`.

The unit and integration tests of the AC-PATH-005 and AC-PATH-006 tables were held until the Owner confirmed the scope of Q-PATH-7 (see
"Scope of Q-PATH-7") and were written later (`slice/classic-path-numeric-int-4`), with the file editing tool, under the
Owner's authorization of 2026-11-29. The behaviour already existed, so **no RED was observed
for them**: that would have needed altering production code, which was not done. They passed on their first run.

They count only once they pass the gates. Run on `-4`: `cargo test -p rakka-actor -j 4` (1155 passed, 0 failed, 78 suites;
the new integration file repeated 30 more times without failure), `cargo clippy -j 4 --workspace --all-targets -- -D
warnings`, `cargo fmt --all --check`, `tools/package/check.py`, `test_mutant_patterns.py` and
`test_coverage_matches_recordings.py`.

pa-0439, `sel-numeric-context` and `sel-invalid-uri` were recorded from Pekko 2.0.0 (JDK 17) with
`rust-anything app record` (it runs `oracle/run.sh`, never Rust).

`slice/classic-path-numeric-int-5` (the Owner's conditions) added `sel-invalid-uri`, its integration test and the fixture
test over behaviour that already existed: **no RED was observed** for them. Run on it: `cargo test -p rakka-actor -j 4`
(1154 passed, 0 failed, 78 suites), `cargo clippy -j 4 --workspace --all-targets -- -D warnings`, `cargo fmt --all
--check`, `tools/package/check.py`, `test_mutant_patterns.py` and `test_coverage_matches_recordings.py`. Not run: replay,
`cargo test --workspace`, `cargo deny`, coverage and mutants.

## Checks

Q-X-23 suspends only mutation testing at the PR level. Replay (`tools/parity/replay.py`), tests, clippy, fmt, `cargo deny`
and coverage of at least 95 % per crate are required before merge. The gates are run per PR by the coordinator.

Run on the stack `slice/classic-path-numeric-int-1`, `-2`, `-3`:

| Command | Branches | Result |
|---|---|---|
| `python3.12 tools/package/check.py` | 1, 2, 3 | `failures=0` |
| `python3.12 -I -m unittest discover -s tools/gates -p test_mutant_patterns.py` | 1, 2, 3 | 8 tests, OK |
| `python3.12 -I -m unittest discover -s tools/parity -p test_coverage_matches_recordings.py` | 1, 2, 3 | 6 tests, OK |
| `cargo build --workspace --all-targets -j 2` | 1, 2, 3 | finished |
| `cargo test -p rakka-actor -j 2` | 2, 3 | 1149 passed, 0 failed (77 suites) |
| `cargo clippy --workspace --all-targets -j 2 -- -D warnings` | 2, 3 | no warnings |
| `cargo fmt --all --check` | 2, 3 | exit 0 |

Not run here: `tools/parity/replay.py`, `cargo test --workspace`, `cargo deny`, coverage, `tools/gates/gates.py` (left to the
coordinator) and mutants (Q-X-23; the two new ones are in `mutation-pending.tsv`).
