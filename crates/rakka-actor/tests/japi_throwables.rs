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

/// Real JVM instances and Pekko's verdicts on them: class, supertypes, cause, `isFatal`, `isNonFatal`. Recorded by the
/// pilot's `ThrowableShapes.java`; never edited by hand.
const SHAPES: &str = include_str!("oracle/japi-throwables-shapes.tsv");

#[test]
fn every_jvm_shape_is_classified_as_pekko_classified_it() {
    let mut cases = 0;
    for line in SHAPES.lines() {
        let [class, supertypes, cause, fatal, non_fatal] = line.split('\t').collect::<Vec<_>>()[..]
        else {
            panic!("{line}")
        };
        let mut thrown = of(class).with_superclasses(supertypes.split(','));
        if cause != "-" {
            thrown = thrown.with_cause(of(cause));
        }
        assert_eq!(thrown.is_fatal().to_string(), fatal, "{line}");
        assert_eq!(thrown.is_non_fatal().to_string(), non_fatal, "{line}");
        // A class the runtime knows needs no declaration to have the JVM's supertypes and verdict.
        if class.starts_with("org.apache.pekko.") {
            let undeclared = of(class);
            assert!(supertypes.split(',').all(|s| undeclared.is_a(s)), "{line}");
            assert_eq!(undeclared.is_fatal().to_string(), fatal, "{line}");
        }
        cases += 1;
    }
    assert_eq!(cases, 15);
}
