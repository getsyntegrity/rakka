// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala (Apache-2.0).
//! Order and text of a reference, over a double that is nothing but a path (uids chosen by the test).

use std::cmp::Ordering;
use std::sync::Arc;

use super::{ActorRef, InternalActorRef};
use crate::actor::props::AnyMessage;
use crate::actor::{ActorPath, Address};
use crate::dispatch::sysmsg::SystemMessage;

/// A reference that is nothing but its path: identity, order and text read nothing else.
struct PathOnly(ActorPath);

impl InternalActorRef for PathOnly {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, _: AnyMessage, _: Option<ActorRef>) {}
    fn send_system(&self, _: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

fn root() -> ActorPath {
    ActorPath::root(Address::local("pekko", "sys"))
}

fn at(path: ActorPath) -> ActorRef {
    ActorRef(Arc::new(PathOnly(path)))
}

fn child(name: &str, uid: i32) -> ActorRef {
    at(root().child_with_uid(name, uid).unwrap())
}

/// `ActorRef.toString` (`ActorRef.scala:186-188`): the uid is a signed decimal, left out when undefined.
#[test]
fn the_text_carries_the_uid_only_when_it_is_defined() {
    for (uid, text) in [
        (0, "Actor[pekko://sys/a]"),
        (7, "Actor[pekko://sys/a#7]"),
        (-7, "Actor[pekko://sys/a#-7]"),
        (i32::MIN, "Actor[pekko://sys/a#-2147483648]"),
    ] {
        let reference = child("a", uid);
        assert_eq!(reference.to_string(), text);
        assert_eq!(format!("{reference:?}"), text);
    }
    assert_eq!(at(root()).to_string(), "Actor[pekko://sys/]");
}

/// `ActorRef.compareTo` (`ActorRef.scala:123-131`): the same path is ordered by the signed uid.
#[test]
fn refs_of_one_path_are_ordered_by_uid() {
    for (left, right, order) in [
        (1, 2, Ordering::Less),
        (2, 2, Ordering::Equal),
        (3, 2, Ordering::Greater),
        (-1, 0, Ordering::Less),
        (i32::MAX, i32::MIN, Ordering::Greater),
    ] {
        let (left, right) = (child("a", left), child("a", right));
        assert_eq!(left.cmp(&right), order);
        assert_eq!(left.partial_cmp(&right), Some(order));
        assert_eq!(order == Ordering::Equal, left == right);
    }
}

/// `ActorRef.compareTo`: the path decides before the uid, by `ActorPath.compareTo` (leaf name first, a root after a child).
#[test]
fn the_path_is_compared_before_the_uid() {
    assert!(child("a", 9) < child("b", 1));
    assert!(child("b", 1) > child("a", 9));
    let below = at(child("z", 1).path().child("a#5").unwrap());
    assert!(below < child("b", 1), "the leaf names decide: a < b");
    assert!(child("z", 1) < at(root()), "a root sorts after a child");
    let mut refs = [at(root()), child("b", 1), child("a", 2), child("a", 1)];
    refs.sort();
    let texts = refs.map(|reference| reference.to_string());
    let expected = [
        "Actor[pekko://sys/a#1]",
        "Actor[pekko://sys/a#2]",
        "Actor[pekko://sys/b#1]",
        "Actor[pekko://sys/]",
    ];
    assert_eq!(texts, expected);
}
