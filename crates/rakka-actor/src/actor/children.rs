// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/ChildrenContainer.scala and actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala (Apache-2.0).
//! `ChildrenContainer`: the children of an actor and their termination state.
//! Mirrors `dungeon/ChildrenContainer.scala` (Normal / Terminating / Terminated, name reservation).

use std::collections::BTreeMap;

use crate::actor::actor_ref::ActorRef;
use crate::actor::{ActorError, ErrorClass};

#[derive(Clone)]
pub(crate) enum ChildStats {
    /// `ChildNameReserved`
    Reserved,
    Child(ActorRef),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SuspendReason {
    UserRequest,
    Termination,
    /// `Recreation(cause)`: waiting for the children to die before the new instance is created (the cause is kept by the cell)
    Recreation,
    /// `Creation()`: waiting for the children to die before a failed creation is retried
    Creation,
}

#[derive(Clone)]
pub(crate) enum Children {
    /// `EmptyChildrenContainer`
    Empty,
    Normal(BTreeMap<String, ChildStats>),
    Terminating {
        c: BTreeMap<String, ChildStats>,
        to_die: Vec<ActorRef>,
        reason: SuspendReason,
    },
    /// `TerminatedChildrenContainer`
    Terminated,
}

fn not_unique(name: &str) -> ActorError {
    ActorError::new(
        ErrorClass::InvalidActorName,
        format!("actor name [{name}] is not unique!"),
    )
}

impl Children {
    pub fn add(&mut self, name: &str, child: ActorRef) {
        match self {
            Children::Empty => {
                *self = Children::Normal(BTreeMap::from([(
                    name.to_string(),
                    ChildStats::Child(child),
                )]))
            }
            Children::Normal(c) | Children::Terminating { c, .. } => {
                c.insert(name.to_string(), ChildStats::Child(child));
            }
            Children::Terminated => {}
        }
    }

    fn map(&self) -> Option<&BTreeMap<String, ChildStats>> {
        match self {
            Children::Normal(c) | Children::Terminating { c, .. } => Some(c),
            _ => None,
        }
    }

    pub fn get_by_ref(&self, actor: &ActorRef) -> Option<ActorRef> {
        match self.map()?.get(actor.path().name()) {
            Some(ChildStats::Child(c)) if c == actor => Some(c.clone()),
            _ => None,
        }
    }

    /// `getByName(name)`: a real child (a reserved name is not one).
    pub fn get_by_name(&self, name: &str) -> Option<ActorRef> {
        match self.map()?.get(name) {
            Some(ChildStats::Child(c)) => Some(c.clone()),
            _ => None,
        }
    }

    pub fn children(&self) -> Vec<ActorRef> {
        self.map()
            .map(|c| {
                c.values()
                    .filter_map(|s| {
                        if let ChildStats::Child(r) = s {
                            Some(r.clone())
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `removeChildAndGetStateChange(child)`: the reason the container was waiting for, once its last dying child is gone.
    pub fn remove(&mut self, child: &ActorRef) -> Option<SuspendReason> {
        let name = child.path().name().to_string();
        match self {
            Children::Normal(c) => {
                c.remove(&name);
                if c.is_empty() {
                    *self = Children::Empty;
                }
                None
            }
            Children::Terminating { c, to_die, reason } => {
                to_die.retain(|r| r != child);
                c.remove(&name);
                if !to_die.is_empty() {
                    return None;
                }
                let reason = *reason;
                *self = match reason {
                    SuspendReason::Termination => Children::Terminated,
                    SuspendReason::UserRequest
                    | SuspendReason::Recreation
                    | SuspendReason::Creation => {
                        let c = std::mem::take(c);
                        if c.is_empty() {
                            Children::Empty
                        } else {
                            Children::Normal(c)
                        }
                    }
                };
                Some(reason)
            }
            Children::Empty | Children::Terminated => None,
        }
    }

    /// `shallDie(actor)`.
    pub fn shall_die(&mut self, actor: &ActorRef) {
        match self {
            Children::Normal(c) => {
                *self = Children::Terminating {
                    c: std::mem::take(c),
                    to_die: vec![actor.clone()],
                    reason: SuspendReason::UserRequest,
                }
            }
            Children::Terminating { to_die, .. } => {
                if !to_die.contains(actor) {
                    to_die.push(actor.clone());
                }
            }
            Children::Empty | Children::Terminated => {}
        }
    }

    /// `initChild(ref)` (`Children.scala:169-179`): the reserved name becomes a real child; a name that is already a child stays as
    /// it is; a name nobody reserved is not registered (false). The child may be gone already when this runs late.
    pub fn init_child(&mut self, child: &ActorRef) -> bool {
        let name = child.path().name();
        match self {
            Children::Normal(c) | Children::Terminating { c, .. } => match c.get(name) {
                Some(ChildStats::Child(_)) => true,
                Some(ChildStats::Reserved) => {
                    c.insert(name.to_string(), ChildStats::Child(child.clone()));
                    true
                }
                None => false,
            },
            Children::Empty | Children::Terminated => false,
        }
    }

    /// `reserve(name)`.
    pub fn reserve(&mut self, name: &str) -> Result<(), ActorError> {
        match self {
            Children::Empty => {
                *self =
                    Children::Normal(BTreeMap::from([(name.to_string(), ChildStats::Reserved)]));
                Ok(())
            }
            Children::Normal(c) => {
                if c.contains_key(name) {
                    return Err(not_unique(name));
                }
                c.insert(name.to_string(), ChildStats::Reserved);
                Ok(())
            }
            Children::Terminating { c, reason, .. } => {
                if *reason == SuspendReason::Termination {
                    return Err(ActorError::new(
                        ErrorClass::IllegalState,
                        format!("cannot reserve actor name '{name}': terminating"),
                    ));
                }
                if c.contains_key(name) {
                    return Err(not_unique(name));
                }
                c.insert(name.to_string(), ChildStats::Reserved);
                Ok(())
            }
            Children::Terminated => Err(ActorError::new(
                ErrorClass::IllegalState,
                format!("cannot reserve actor name '{name}': already terminated"),
            )),
        }
    }

    /// `unreserve(name)`; used when creating a child fails after its name was reserved.
    pub fn unreserve(&mut self, name: &str) {
        match self {
            Children::Normal(c) => {
                if matches!(c.get(name), Some(ChildStats::Reserved)) {
                    c.remove(name);
                    if c.is_empty() {
                        *self = Children::Empty;
                    }
                }
            }
            Children::Terminating { c, .. } => {
                if matches!(c.get(name), Some(ChildStats::Reserved)) {
                    c.remove(name);
                }
            }
            Children::Empty | Children::Terminated => {}
        }
    }

    /// `setChildrenTerminationReason(Recreation(cause))`: true only if children are already terminating.
    pub fn set_recreation_reason(&mut self) -> bool {
        if let Children::Terminating { reason, .. } = self {
            *reason = SuspendReason::Recreation;
            true
        } else {
            false
        }
    }

    /// `setChildrenTerminationReason(Creation())`: true only if children are already terminating.
    pub fn set_creation_reason(&mut self) -> bool {
        if let Children::Terminating { reason, .. } = self {
            *reason = SuspendReason::Creation;
            true
        } else {
            false
        }
    }

    /// `isTerminating`: only a container that waits for children with reason `Termination`.
    pub fn is_terminating(&self) -> bool {
        match self {
            Children::Terminated => true,
            Children::Terminating { reason, .. } => *reason == SuspendReason::Termination,
            _ => false,
        }
    }

    /// `setChildrenTerminationReason(Termination)`: true only if children are already terminating.
    pub fn set_termination_reason(&mut self) -> bool {
        if let Children::Terminating { reason, .. } = self {
            *reason = SuspendReason::Termination;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(r: Result<(), ActorError>) -> (ErrorClass, String) {
        let e = r.unwrap_err();
        (e.class(), e.message().to_string())
    }

    fn not_unique_msg() -> (ErrorClass, String) {
        (
            ErrorClass::InvalidActorName,
            "actor name [a] is not unique!".to_string(),
        )
    }

    #[test]
    fn reserving_a_name_twice_is_rejected_and_unreserve_frees_it() {
        let mut c = Children::Empty;
        c.reserve("a").unwrap();
        c.reserve("b").unwrap();
        assert_eq!(msg(c.reserve("a")), not_unique_msg());
        c.unreserve("a");
        c.reserve("a").unwrap();
        c.unreserve("a");
        c.unreserve("b");
        assert!(
            matches!(c, Children::Empty),
            "last reservation removed returns to the empty container"
        );
    }

    #[test]
    fn unreserve_of_unknown_name_changes_nothing() {
        let mut c = Children::Empty;
        c.unreserve("a");
        assert!(matches!(c, Children::Empty));
        c.reserve("a").unwrap();
        c.unreserve("zzz");
        assert_eq!(msg(c.reserve("a")), not_unique_msg());
    }

    #[test]
    fn terminating_by_user_request_still_reserves_but_by_termination_does_not() {
        let mut c = Children::Terminating {
            c: BTreeMap::new(),
            to_die: vec![],
            reason: SuspendReason::UserRequest,
        };
        c.reserve("a").unwrap();
        assert_eq!(msg(c.reserve("a")), not_unique_msg());
        c.unreserve("a");
        c.reserve("a").unwrap();

        let mut t = Children::Terminating {
            c: BTreeMap::new(),
            to_die: vec![],
            reason: SuspendReason::Termination,
        };
        assert_eq!(
            msg(t.reserve("a")),
            (
                ErrorClass::IllegalState,
                "cannot reserve actor name 'a': terminating".to_string()
            )
        );
        t.unreserve("a");
    }

    #[test]
    fn a_terminated_container_refuses_names() {
        let mut c = Children::Terminated;
        assert_eq!(
            msg(c.reserve("a")),
            (
                ErrorClass::IllegalState,
                "cannot reserve actor name 'a': already terminated".to_string()
            )
        );
        c.unreserve("a");
        assert!(matches!(c, Children::Terminated));
    }

    /// What Pekko 2.0.0 throws from `reserveChild` while a cell terminates and after (`oracle/run.sh child-reservation-all`). This
    /// covers `reserve` only: `actorOf` checks `isTerminating` first, and the race between that check and the reservation is
    /// covered by `child_reservation_race_tests.rs`.
    #[test]
    fn reserving_while_terminating_gives_the_texts_pekko_gives() {
        let golden = include_str!("../../../../cases/oracle-only/child-reservation.golden");
        let waiting = Children::Terminating {
            c: BTreeMap::new(),
            to_die: vec![],
            reason: SuspendReason::Termination,
        };
        let observed = [waiting, Children::Terminated].map(|mut container| {
            let refused = container.reserve("kid").unwrap_err();
            format!("{}: {}", refused.class().java_name(), refused.message())
        });
        let recorded: Vec<&str> = golden
            .lines()
            .filter_map(|line| line.split_once(" -> "))
            .map(|(_, thrown)| thrown)
            .collect();
        assert_eq!(recorded, observed);
    }

    /// `removeChildAndGetStateChange` (`ChildrenContainer.scala:150-226`): while another child is still dying there is no
    /// state change; the reason comes with the last one, and the container is normal again.
    #[test]
    fn the_reason_of_a_wait_comes_with_the_last_dying_child() {
        let system = crate::actor::system::ActorSystem::create("last-dying").unwrap();
        let children = [system.dead_letters(), system.0.root_guardian()];
        let mut container = Children::Empty;
        for child in &children {
            container.add(child.path().name(), child.clone());
            container.shall_die(child);
        }
        assert!(container.set_recreation_reason());
        assert!(container.remove(&children[0]).is_none());
        assert!(matches!(
            container.remove(&children[1]),
            Some(SuspendReason::Recreation)
        ));
        assert!(matches!(container, Children::Empty));
        system
            .terminate()
            .wait(std::time::Duration::from_secs(10))
            .unwrap()
            .expect("terminated normally");
    }

    /// `children` and `getByName` see only `ChildRestartStats` (`ChildrenContainer.scala:69-73`, `Children.scala:53-56`).
    #[test]
    fn a_reserved_name_is_not_a_child() {
        let mut reserved = Children::Empty;
        reserved.reserve("a").unwrap();
        assert!(reserved.get_by_name("a").is_none());
        assert!(reserved.children().is_empty());
    }

    /// `initChild` (`Children.scala:169-179`): only a reserved name becomes a child, and a child that is gone is never added.
    #[test]
    fn init_child_registers_only_a_reserved_name() {
        let system = crate::actor::system::ActorSystem::create("init-child").unwrap();
        let child = system.dead_letters(); // any reference will do: only its name matters
        let name = child.path().name().to_owned();

        for mut gone in [Children::Empty, Children::Terminated] {
            assert!(!gone.init_child(&child));
            assert!(gone.get_by_ref(&child).is_none());
        }

        let mut nobody_reserved = Children::Normal(BTreeMap::new());
        assert!(!nobody_reserved.init_child(&child));
        assert!(nobody_reserved.children().is_empty());

        let mut reserved = Children::Empty;
        reserved.reserve(&name).unwrap();
        assert!(reserved.init_child(&child));
        assert_eq!(reserved.children(), vec![child.clone()]);
        assert!(
            reserved.init_child(&child),
            "a name that is already a child stays a child"
        );
        assert_eq!(reserved.children().len(), 1);

        system
            .terminate()
            .wait(std::time::Duration::from_secs(10))
            .unwrap()
            .expect("terminated normally");
    }
}
