// Derived from Apache Pekko 2.0.0 actor-tests/src/test/java/org/apache/pekko/japi/ThrowablesTest.java and actor/src/main/scala/org/apache/pekko/japi/Throwables.scala (Apache-2.0).
//! AC-JAPI-005.3: `Throwables.isFatal` / `isNonFatal`, as `Throwable::is_fatal` / `is_non_fatal`.

use rakka_actor::actor::fault::Throwable;

/// Recorded from Pekko 2.0.0 on the JVM with `rust-anything record`; never edited by hand. 39 names, asked both ways:
/// 38 name a JVM or Scala type (`ControlThrowable` and `BreakControl` are recorded through the same class) and one,
/// `com.example.UserError`, names none.
const RECORDED: &str = include_str!("oracle/japi-throwables.jsonl");

fn of(class: &str) -> Throwable {
    Throwable::new(class, None)
}

#[test]
fn an_illegal_argument_exception_is_non_fatal() {
    assert!(of("java.lang.IllegalArgumentException").is_non_fatal());
}

#[test]
fn the_errors_of_the_java_spec_are_fatal() {
    for class in [
        "java.lang.StackOverflowError",
        "java.lang.ThreadDeath",
        "java.lang.InterruptedException",
        "java.lang.LinkageError",
    ] {
        assert!(of(class).is_fatal(), "{class}");
    }
}

#[test]
fn every_class_is_classified_as_pekko_classified_it() {
    let mut cases = 0;
    for line in RECORDED.lines() {
        let fatal_asked = line.starts_with(r#"{"fn":"isFatal""#);
        let class = line.split('"').nth(7).expect("class name");
        let expected = line.contains(r#""ok":true"#);
        let thrown = of(class);
        let actual = if fatal_asked {
            thrown.is_fatal()
        } else {
            thrown.is_non_fatal()
        };
        assert_eq!(actual, expected, "{line}");
        cases += 1;
    }
    assert_eq!(cases, 78);
}

#[test]
fn a_class_declared_under_a_fatal_one_is_fatal() {
    let declared = of("com.example.Broken").with_superclasses(["java.lang.LinkageError"]);
    assert!(declared.is_fatal());
}
