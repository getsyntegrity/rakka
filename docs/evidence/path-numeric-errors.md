# Numeric format errors of `java.net.URI` (AC-PATH-004, 005, 006; Q-PATH-7)

Pekko 2.0.0 catches only `URISyntaxException` around `new URI(...)` (`Address.scala:172-179, 186-188, 223-232`), so the
`NumberFormatException` of an out-of-range IPv4 octet embedded in an IPv6 literal escapes. Expected values come from the
oracle (Pekko 2.0.0, JDK 17); no JDK source was read.

## Public API change

All breaking. The crate has no release yet, so there is no published consumer (`cargo semver-checks` starts at the first release).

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
- `actor_selection`: every call has to handle the `Result`. In Pekko the exception thrown inside `receive` fails the actor; in
  Rakka the actor decides what to do with the error, as with `actor_of`. In the repository the callers are tests and the
  `classic-parity` harness.
- `ActorPath::from_string` is unchanged (`FromStringError` already had the `NumberFormat` variant).

## Impact on dependent contracts

- AC-PATH-007 (`fromString`): no change.
- AC-REF-011 (`actorSelection` from a string): signature changes and the exception now reaches the caller. Its open question
  Q-REF-8 (a `#uid` that is no number, met while delivering) is a different path and stays open; the row stays `partial`.
- AC-REF-013, AC-REF-014: no behaviour change (the whole selection corpus replays).
- `resolveActorRef(String)` (`ActorRefProvider.scala:629-634`), the other consumer of `ActorPathExtractor`, is not ported.

## Traceability

Recorded cases are replayed in process by `tests/recorded_pekko.rs`.

### AC-PATH-004 — done

| Clause | Evidence |
|---|---|
| `proto://system` without port; `proto://sys@host:port` needs both | `AD-*` (pa-0122..pa-0173); `address.rs` `parse` tests |
| Anything else: `MalformedURLException(addr)`; port over `Int.MaxValue` | `AD-*` (e.g. pa-0139, pa-0154); `parse_rejects_with_the_input_as_message` |
| `java.net.URI`: `_` and non-ASCII hosts, decoded user info only, raw rest, IPv6 brackets | `AD-*`, `UTF-AD-*`, `UTF-FS-*` |
| `NumberFormatException` escapes | pa-0431, pa-0432; `parse_lets_the_number_format_error_of_an_embedded_ipv4_octet_escape` |
| Spec A1, A2, A3 (`ActorPathSpec.scala:41-49, 204`) | `tests/actor_path_spec.rs` |
| Java `null` URI (Q-PATH-4, accepted) | not representable with `&str` |
| `uri.rs` provenance (Q-PATH-6) | clean-room header; `check.py` `PENDING_CLEANROOM` is empty |
| Dependency AC-PATH-001 | `done` (Q-X-25 not needed) |

RED (`cargo test -p rakka-actor --lib number_format_error_of_an_embedded`, before the fix):
`left: ("MalformedURLException", "pekko://sys@[::1.2.3.99999999999]:1")`, `right: ("NumberFormatException", ...)`. GREEN after.

### AC-PATH-005 — partial

| Clause | Evidence |
|---|---|
| Relative URI: raw elements, fragment on the last, leading empty element, query dropped | `RP-*`, pa-0048..pa-0051; `relative_actor_path_elements_follow_java_net_uri` |
| Absolute URI or `URISyntaxException`: `None` | `RP-*`; same unit test |
| `NumberFormatException` escapes | pa-0433, pa-0434 |
| Consumer `actorSelection` (system and context); 256 stays a miss | `sel-numeric-error` |
| Spec A1..A4 (`RelativeActorPathSpec.scala:27-40`) | `tests/relative_actor_path_spec.rs` |
| Dependency AC-PATH-004 | `done` |
| **Pending** | hand-written unit assertion of the error; hand-written integration test of `actor_selection`'s error; independent review |

### AC-PATH-006 — partial

| Clause | Evidence |
|---|---|
| Address and elements without the leading empty one, fragment kept | pa-0435; pa-0002, pa-0003 and `FS-*` through `fromString` |
| `URISyntaxException` or invalid address: `None` | pa-0436, pa-0437 |
| `NumberFormatException` escapes | pa-0438; `ipv4_octet_overflow_in_ipv6_host_is_number_format_exception_with_jdk17_message` (`fromString`) |
| `getRawPath` null: `None` | only through `fromString` (pa-0086, pa-0087), which has its own code path |
| Dependency AC-PATH-004 (and `PathUtils` of 005) | 004 `done` |
| **Pending** | direct oracle case for an opaque URI; hand-written unit assertions of `actor_path_extractor`; independent review |

RED of 005 and 006 (`cargo test -p rakka-actor --test recorded_pekko`, signatures changed but the error still swallowed):
`case pa-0433 (...): expected "... -> ERR NumberFormatException [...]", got "... -> ok none"` and
`assertion failed: case sel-numeric-error`. GREEN after the one-line fix in `uri_unless_malformed`.

The hand-written tests of 005 and 006 are missing because the tool that runs commands refused the command appending them,
twice; the work was stopped there as the Owner's tool-refusal rule asks.

## Not run

Gates, coverage, `tools/parity/replay.py` and mutants (Q-X-23); the two new mutants are in `mutation-pending.tsv`.
