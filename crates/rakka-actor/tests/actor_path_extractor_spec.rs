// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Address.scala and actor-tests/src/test/scala/org/apache/pekko/actor/ActorPathSpec.scala (Apache-2.0).
//! `ActorPathExtractor.unapply` through the public API (AC-PATH-006). Expected values are the Pekko 2.0.0 oracle's (`AP-*`).

use rakka_actor::actor::{ActorPath, Address, actor_path_extractor};

fn extracted(input: &str) -> (Address, Vec<String>) {
    actor_path_extractor(input)
        .expect("no number format error")
        .unwrap_or_else(|| panic!("{input} is an actor path"))
}

fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// `ActorPathSpec.scala:26-49`: the address and the elements of both protocols.
#[test]
fn the_address_and_the_elements_below_the_root_are_extracted() {
    for protocol in ["pekko", "akka"] {
        let (address, elements) = extracted(&format!("{protocol}://my_sys@host:1234/some/ref"));
        assert_eq!(address, Address::remote(protocol, "my_sys", "host", 1234));
        assert_eq!(elements, owned(&["some", "ref"]));
    }
}

/// The elements are the raw pieces of the path: none is dropped, decoded or split into name and uid, which
/// `ActorPath::from_string` all does on top of them.
#[test]
fn the_elements_are_kept_as_they_are_written() {
    for (input, elements) in [
        ("pekko://sys", &[][..]),
        ("pekko://sys/", &[""][..]),
        ("pekko://sys/user//a/", &["user", "", "a", ""][..]),
        ("pekko://sys/user/a#7", &["user", "a#7"][..]),
        ("pekko://sys/user/a#x", &["user", "a#x"][..]),
        ("pekko://sys/user/a?q=1", &["user", "a"][..]),
        ("pekko://sys/user/a%20b", &["user", "a%20b"][..]),
        ("pekko://sys/#12", &["#12"][..]),
        ("pekko://sys#12", &[][..]),
    ] {
        assert_eq!(extracted(input).1, owned(elements), "{input}");
    }
    assert!(ActorPath::from_string("pekko://sys/user/a#x").is_err());
}

/// `None` where Pekko's extractor answers `None`.
#[test]
fn text_that_is_no_absolute_actor_path_extracts_nothing() {
    for input in [
        "pekko://sys@in_valid:1/user",
        "pekko://sys/a b",
        "/user",
        "pekko:sys",
        "pekko://sys@[::1.2.3.256]:1/user",
    ] {
        assert_eq!(actor_path_extractor(input), Ok(None), "{input}");
    }
}

/// Only `URISyntaxException` is caught: the `NumberFormatException` of an embedded IPv4 octet escapes.
#[test]
fn an_embedded_ipv4_octet_that_overflows_is_a_number_format_error() {
    let error = actor_path_extractor("pekko://sys@[::1.2.3.99999999999]:1/user/a")
        .expect_err("the octet overflows");
    assert_eq!(error.java_class(), "NumberFormatException");
    assert_eq!(error.message(), "Error at index 9 in: \"99999999999\"");
}
