// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSelection.scala and actor-tests/src/test/scala/org/apache/pekko/actor/ActorSelectionSpec.scala (Apache-2.0).
//! `ActorSelectionSpec` "compare equally", "print nicely" and "have a stringly serializable path" (`:337-359`). The spec
//! builds `ActorSelection(ref, path)`, which here is `from_elements` over the path split at `/`, so the tests live in the crate.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use super::ActorSelection;
use crate::actor::actor_ref::ActorRef;
use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, Props};
use crate::actor::system::ActorSystem;

const WAIT: Duration = Duration::from_secs(10);

struct Silent;
impl Actor for Silent {}

/// `c2`: creates `c21` and hands its reference out.
struct Parent(Sender<ActorRef>);
impl Actor for Parent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let child = ctx.actor_of_named(Props::new(|| Silent), "c21").unwrap();
        self.0.send(child).unwrap();
        Ok(())
    }
}

/// `/user/c2` and `/user/c2/c21`; the system is terminated when the test ends, also on a failed assertion.
struct Tree {
    system: ActorSystem,
    c2: ActorRef,
    c21: ActorRef,
}

impl Tree {
    fn new() -> Self {
        let system = ActorSystem::create("sys").unwrap();
        let (born, child) = channel();
        let parent = Props::new(move || Parent(born.clone()));
        let c2 = system.actor_of_named(parent, "c2").unwrap();
        let c21 = child.recv_timeout(WAIT).expect("c21");
        Tree { system, c2, c21 }
    }

    /// `ActorSelection(anchor, path)`.
    fn anchored(&self, anchor: &ActorRef, path: &str) -> ActorSelection {
        let names = path.split('/').map(str::to_owned);
        ActorSelection::from_elements(&self.system.0, anchor.clone(), names)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let ended = self.system.terminate().wait(WAIT);
        if !std::thread::panicking() {
            ended.expect("terminated").expect("terminated normally");
        }
    }
}

fn hash_of(selection: &ActorSelection) -> u64 {
    let mut hasher = DefaultHasher::new();
    selection.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn selections_compare_equally_by_anchor_and_elements() {
    let tree = Tree::new();
    let (c2, c21) = (&tree.c2, &tree.c21);
    let hello = tree.anchored(c21, "../*/hello");

    assert_eq!(hello, tree.anchored(c21, "../*/hello"));
    assert_eq!(hash_of(&hello), hash_of(&tree.anchored(c21, "../*/hello")));
    for other in [
        tree.anchored(c2, "../*/hello"),
        tree.anchored(c21, "../*/hell"),
        // one element fewer, and a name where there was a pattern
        tree.anchored(c21, "../*"),
        tree.anchored(c21, "../x/hello"),
    ] {
        assert_ne!(other, hello);
        assert_ne!(hash_of(&other), hash_of(&hello));
    }
    // empty elements are dropped before comparing
    assert_eq!(tree.anchored(c21, "..//*/hello/"), hello);
}

#[test]
fn a_selection_prints_its_anchor_with_the_uid_and_its_elements() {
    let tree = Tree::new();
    let uid = tree.c21.path().uid();
    assert_ne!(uid, 0);
    let hello = tree.anchored(&tree.c21, "../*/hello");

    let text = format!("ActorSelection[Anchor(pekko://sys/user/c2/c21#{uid}), Path(/../*/hello)]");
    assert_eq!(hello.to_string(), text);
    assert_eq!(format!("{hello:?}"), text);
    assert_eq!(hello.anchor_path(), tree.c21.path());
    assert_eq!(hello.anchor_path().uid(), uid);
    assert_eq!(hello.path_string(), "/../*/hello");
    // `deadLetters` has no uid, and no element prints as a lone `/`
    let nothing = tree.anchored(&tree.system.dead_letters(), "");
    assert_eq!(
        nothing.to_string(),
        "ActorSelection[Anchor(pekko://sys/deadLetters), Path(/)]"
    );
    assert_eq!(nothing.path_string(), "/");
}

#[test]
fn a_selection_has_a_stringly_serializable_path() {
    let tree = Tree::new();
    let select = |path: &str| tree.system.actor_selection(path).unwrap();
    for path in [tree.c2.path(), tree.c21.path()] {
        let selection = select(&path.to_string());
        assert_eq!(selection.to_serialization_format(), path.to_string());
    }
    for (path, serialized) in [
        ("/", "pekko://sys/user/c2"),
        ("../*/hello", "pekko://sys/user/c2/../*/hello"),
        ("/../*/hello", "pekko://sys/user/c2/../*/hello"),
    ] {
        let selection = tree.anchored(&tree.c2, path);
        assert_eq!(selection.to_serialization_format(), serialized);
    }
    // the root's text ends in `/`: no second one is added, and none without elements
    let root = tree.system.0.root_guardian();
    assert_eq!(
        tree.anchored(&root, "user/c2").to_serialization_format(),
        "pekko://sys/user/c2"
    );
    assert_eq!(
        tree.anchored(&root, "").to_serialization_format(),
        "pekko://sys/"
    );
}
