# Numeric format errors of `java.net.URI` (AC-PATH-004, 005, 006; Q-PATH-7)

Pekko 2.0.0 catches only `URISyntaxException` around `new URI(...)` (`Address.scala:172-179, 186-188, 223-232`), so the
`NumberFormatException` of an out-of-range IPv4 octet embedded in an IPv6 literal escapes. Expected values come from the
oracle (Pekko 2.0.0, JDK 17); no JDK source was read.

## Scope of Q-PATH-7

The implementation session worked from a Q-PATH-7 whose registered affected rows listed only AC-PATH-004, and read the
Owner's wording («Autorizo modificar la firma pública cuando sea necesario para distinguir los errores de formato numérico
... preservando la semántica observable de Pekko», `owner-decisions.tsv`) to cover AC-PATH-005, AC-PATH-006 and
`actor_selection` too. The Owner has since confirmed that extension and its conditions; it is registered in
`owner-decisions.tsv` and the affected rows of `decisions/register.tsv` now list AC-PATH-004, 005 and 006.

## Public API change

The first four rows are breaking; the last one only widens visibility. The crate has no release yet, so there is no
published consumer (`cargo semver-checks` starts at the first release).

| Item | Before | After |
|---|---|---|
| `actor::Address::parse` | `Result<Address, MalformedUrlError>` | `Result<Address, AddressParseError>` (new enum: `MalformedUrl`, `NumberFormat`) |
| `actor::relative_actor_path_elements` | `Option<Vec<String>>` | `Result<Option<Vec<String>>, NumberFormatError>` |
| `actor::system::ActorSystem::actor_selection` | `ActorSelection` | `Result<ActorSelection, NumberFormatError>` |
| `actor::props::ActorContext::actor_selection` | `ActorSelection` | `Result<ActorSelection, NumberFormatError>` |
| `actor::actor_path_extractor` | crate-private | `#[doc(hidden)] pub`, `Result<Option<(Address, Vec<String>)>, NumberFormatError>` (for the parity harness) |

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
- `resolveActorRef(String)` (`ActorRefProvider.scala:629-634`), the other consumer of `ActorPathExtractor` besides
  `actorSelection` and `fromString`, is not ported.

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

### AC-PATH-005 — partial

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

Tests written, pending gates and review.

Substituted boundary of the integration tests: none. "No other dead letter" is bounded by a later dead letter (`last`, to
`/deadLetters`) that the test publishes itself, not by waiting.

### AC-PATH-006 — partial

| Clause | Evidence |
|---|---|
| Address and elements without the leading empty one, fragment kept | pa-0435; pa-0002, pa-0003 and `FS-*` through `fromString` |
| `URISyntaxException` or invalid address: `None` | pa-0436, pa-0437 |
| `NumberFormatException` escapes (A4) | pa-0438; `ipv4_octet_overflow_in_ipv6_host_is_number_format_exception_with_jdk17_message` (`fromString`) |
| `getRawPath` null: `None` | only through `fromString` (pa-0086, pa-0087), which has its own code path |
| Dependency AC-PATH-004 (and `PathUtils` of 005) | 004 `done` |
| Unit: address and elements (pa-0435, pa-0440, pa-0441), empty paths `pekko://sys` and `pekko://sys/` (pa-0442, pa-0443) | `actor::path::tests::actor_path_extractor_gives_the_address_and_the_non_root_elements` |
| Unit: `Ok(None)` (pa-0436, pa-0437, `/user` pa-0444, opaque `pekko:sys` pa-0445) | `actor::path::tests::actor_path_extractor_gives_none_for_a_syntax_error_or_no_valid_address` |
| Unit: class and message (pa-0438) | `actor::path::tests::actor_path_extractor_keeps_the_number_format_error_of_an_embedded_ipv4_octet` |

Tests written, pending gates and review. No new integration test: in `actorSelection`, `RelativeActorPath` parses the same
URI first, so the extractor's error cannot be reached that way (`selection.rs`).

RED of 005 and 006, as recorded by the implementation session (`cargo test -p rakka-actor --test recorded_pekko`,
signatures changed but the error still swallowed):
`case pa-0433 (...): expected "... -> ERR NumberFormatException [...]", got "... -> ok none"` and
`assertion failed: case sel-numeric-error`. GREEN after the one-line fix in `uri_unless_malformed`.

The unit and integration tests of the two sections above were held until the Owner confirmed the scope of Q-PATH-7 (see
"Scope of Q-PATH-7") and were written later (`slice/classic-path-numeric-int-4`), with the file editing tool, under the
Owner's authorization of 2026-11-29. The behaviour already existed, so **no RED was observed
for them**: that would have needed altering production code, which was not done. They passed on their first run.

pa-0439..pa-0445 and `sel-numeric-context` were recorded from Pekko 2.0.0 (JDK 17) with `rust-anything app record`
(it runs `oracle/run.sh`, never Rust).

They count only once they pass the gates. Run on `-4`: `cargo test -p rakka-actor -j 4` (1155 passed, 0 failed, 78 suites;
the new integration file repeated 30 more times without failure), `cargo clippy -j 4 --workspace --all-targets -- -D
warnings`, `cargo fmt --all --check`, `tools/package/check.py`, `test_mutant_patterns.py` and
`test_coverage_matches_recordings.py`.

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
