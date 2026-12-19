//! Slice 3b-4: while an actor that failed on its own waits for its supervisor, its whole subtree is suspended; `Resume` / `Restart` / `Stop` then
//! recover it. Recorded from Pekko 2.0.0 first (`cases/scenario-3b4.jsonl`, `rust/app-cases/`). The supervisor's decision is held pending by a
//! barrier (a `Condvar`), not by a sleep; the only timed step is the bounded wait that proves an absence.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{RunningSystem, owned_strings, snapshot_of, wait_until};
use jvm_view::Thrown;

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};

type Log = Arc<Mutex<Vec<String>>>;
type Hold = Arc<(Mutex<bool>, Condvar)>;
type Make = Arc<dyn Fn() -> Box<dyn Actor> + Send + Sync>;

/// proves an absence: `log` still has `len` entries after a bounded wait
fn stays_at(log: &Log, len: usize) -> bool {
    let end = Instant::now() + Duration::from_millis(300);
    while Instant::now() < end {
        if snapshot_of(log).len() > len {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}

/// records lifecycle and messages; `boom` makes it fail; `kid` is the name of the child it creates on start (if any)
struct Node {
    log: Log,
    kid: Option<(&'static str, Make)>,
    slot: Arc<Mutex<Option<ActorRef>>>,
}

impl Actor for Node {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.log.lock().unwrap().push("pre-start".into());
        if let Some((name, make)) = &self.kid
            && self.slot.lock().unwrap().is_none()
        {
            let make = make.clone();
            *self.slot.lock().unwrap() = Some(
                c.actor_of_named(Props::new(move || BoxActor(make())), name)
                    .unwrap(),
            );
        }
        Ok(())
    }
    fn post_stop(&mut self, _c: &mut ActorContext) -> Result<(), Failure> {
        self.log.lock().unwrap().push("post-stop".into());
        Ok(())
    }
    fn pre_restart(
        &mut self,
        c: &mut ActorContext,
        _r: &Failure,
        _m: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.log.lock().unwrap().push("pre-restart".into());
        for k in c.children() {
            c.stop(&k);
        }
        self.post_stop(c)
    }
    fn post_restart(&mut self, c: &mut ActorContext, _r: &Failure) -> Result<(), Failure> {
        self.log.lock().unwrap().push("post-restart".into());
        self.pre_start(c)
    }
    fn receive(&mut self, _c: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(m) = msg.downcast_ref::<String>() else {
            return Ok(Handled::No);
        };
        self.log.lock().unwrap().push(m.clone());
        if m == "boom" {
            return Err(Thrown::illegal_state("boom").raised());
        }
        Ok(Handled::Yes)
    }
}

struct BoxActor(Box<dyn Actor>);

impl Actor for BoxActor {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.0.pre_start(c)
    }
    fn post_stop(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.0.post_stop(c)
    }
    fn pre_restart(
        &mut self,
        c: &mut ActorContext,
        r: &Failure,
        m: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.0.pre_restart(c, r, m)
    }
    fn post_restart(&mut self, c: &mut ActorContext, r: &Failure) -> Result<(), Failure> {
        self.0.post_restart(c, r)
    }
    fn receive(&mut self, c: &mut ActorContext, m: &AnyMessage) -> Result<Handled, Failure> {
        self.0.receive(c, m)
    }
}

/// `g`: creates `p`, decides `directive` for `boom` but only after the hold is opened.
struct Top {
    log: Log,
    hold: Hold,
    directive: Directive,
    make_p: Make,
    p_slot: Arc<Mutex<Option<ActorRef>>>,
}

impl Actor for Top {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        let make = self.make_p.clone();
        let p = c
            .actor_of_named(Props::new(move || BoxActor(make())), "p")
            .unwrap();
        c.watch(&p)?;
        *self.p_slot.lock().unwrap() = Some(p);
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let (log, hold, directive) = (self.log.clone(), self.hold.clone(), self.directive);
        OneForOneStrategy::new(-1, move |e: &Failure| {
            log.lock().unwrap().push(format!("decide {e}"));
            let open = hold.0.lock().unwrap();
            drop(
                hold.1
                    .wait_timeout_while(open, Duration::from_secs(30), |o| !*o)
                    .unwrap(),
            );
            directive
        })
        .into()
    }
    fn receive(&mut self, _c: &mut ActorContext, m: &AnyMessage) -> Result<Handled, Failure> {
        if m.is::<rakka_actor::dispatch::Terminated>() {
            self.log.lock().unwrap().push("terminated p".into());
        }
        Ok(Handled::Yes)
    }
}

struct World {
    _system: RunningSystem,
    g: Log,
    p: Log,
    c: Log,
    gc: Log,
    c2: Log,
    gc_ref: Option<ActorRef>,
    c2_ref: Option<ActorRef>,
    hold: Hold,
    p_ref: ActorRef,
    c_ref: ActorRef,
}

impl World {
    fn open(&self) {
        *self.hold.0.lock().unwrap() = true;
        self.hold.1.notify_all();
    }
}

/// g -> p (fails on `boom`) -> c (active child) [-> gc (grandchild)] [and a second child c2 of p]
fn world(directive: Directive) -> World {
    world_with(directive, false, false)
}

fn node(log: &Log, kid: Option<(&'static str, Make)>, slot: &Arc<Mutex<Option<ActorRef>>>) -> Make {
    let (log, slot) = (log.clone(), slot.clone());
    Arc::new(move || {
        Box::new(Node {
            log: log.clone(),
            kid: kid.clone(),
            slot: slot.clone(),
        })
    })
}

fn world_with(directive: Directive, grandchild: bool, second: bool) -> World {
    let system = RunningSystem::create("sys");
    let (g, p, c, gc, c2) = (
        Log::default(),
        Log::default(),
        Log::default(),
        Log::default(),
        Log::default(),
    );
    let hold: Hold = Default::default();
    let (c_slot, gc_slot, c2_slot, p_slot): (Slot, Slot, Slot, Slot) = Default::default();
    let make_gc = node(&gc, None, &Default::default());
    let make_c = node(&c, grandchild.then(|| ("gc", make_gc.clone())), &gc_slot);
    let make_c2 = node(&c2, None, &Default::default());
    // `p` owns c (and c2): a small actor creating both on start
    let make_p: Make = {
        let (p, c_slot, c2_slot) = (p.clone(), c_slot.clone(), c2_slot.clone());
        Arc::new(move || {
            Box::new(Parent {
                node: Node {
                    log: p.clone(),
                    kid: Some(("c", make_c.clone())),
                    slot: c_slot.clone(),
                },
                second: second.then(|| ("c2", make_c2.clone(), c2_slot.clone())),
            })
        })
    };
    {
        let (g, hold, make_p, p_slot) = (g.clone(), hold.clone(), make_p.clone(), p_slot.clone());
        system
            .actor_of_named(
                Props::new(move || Top {
                    log: g.clone(),
                    hold: hold.clone(),
                    directive,
                    make_p: make_p.clone(),
                    p_slot: p_slot.clone(),
                }),
                "g",
            )
            .unwrap();
    }
    wait_until("children started", || {
        snapshot_of(&c) == ["pre-start"]
            && (!grandchild || snapshot_of(&gc) == ["pre-start"])
            && (!second || snapshot_of(&c2) == ["pre-start"])
    });
    let get = |s: &Slot| s.lock().unwrap().clone();
    World {
        _system: system,
        g,
        p,
        c,
        gc,
        c2,
        hold,
        p_ref: get(&p_slot).unwrap(),
        c_ref: get(&c_slot).unwrap(),
        gc_ref: get(&gc_slot),
        c2_ref: get(&c2_slot),
    }
}

type Slot = Arc<Mutex<Option<ActorRef>>>;

/// `p`: a `Node` that also creates a second child when asked
struct Parent {
    node: Node,
    second: Option<(&'static str, Make, Slot)>,
}

impl Actor for Parent {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.node.pre_start(c)?;
        if let Some((name, make, slot)) = &self.second
            && slot.lock().unwrap().is_none()
        {
            let make = make.clone();
            *slot.lock().unwrap() = Some(
                c.actor_of_named(Props::new(move || BoxActor(make())), name)
                    .unwrap(),
            );
        }
        Ok(())
    }
    fn post_stop(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.node.post_stop(c)
    }
    fn pre_restart(
        &mut self,
        c: &mut ActorContext,
        r: &Failure,
        m: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.node.pre_restart(c, r, m)
    }
    fn post_restart(&mut self, c: &mut ActorContext, r: &Failure) -> Result<(), Failure> {
        self.node.log.lock().unwrap().push("post-restart".into());
        let _ = r;
        self.pre_start(c)
    }
    fn receive(&mut self, c: &mut ActorContext, m: &AnyMessage) -> Result<Handled, Failure> {
        self.node.receive(c, m)
    }
}

fn tell(r: &ActorRef, m: &str) {
    r.tell(m.to_string(), None);
}

/// s01-resume-subtree: while `g` has not decided, `c` (a child of the failed `p`) processes nothing; after `Resume` it processes
/// what arrived meanwhile, in order, and `p` keeps going.
#[test]
fn the_children_of_an_actor_that_failed_are_suspended_until_its_supervisor_decides() {
    let w = world(Directive::Resume);
    tell(&w.c_ref, "m0");
    wait_until("m0", || snapshot_of(&w.c).len() == 2);
    tell(&w.p_ref, "boom");
    wait_until("g is deciding", || !snapshot_of(&w.g).is_empty());
    tell(&w.c_ref, "x1");
    tell(&w.c_ref, "x2");
    assert!(
        stays_at(&w.c, 2),
        "c must not process anything while its parent waits for the decision: {:?}",
        snapshot_of(&w.c)
    );
    w.open();
    wait_until("c recovers", || snapshot_of(&w.c).len() == 4);
    tell(&w.p_ref, "pm");
    wait_until("p recovers", || snapshot_of(&w.p).len() == 3);
    assert_eq!(
        snapshot_of(&w.c),
        owned_strings(&["pre-start", "m0", "x1", "x2"])
    );
    assert_eq!(
        snapshot_of(&w.p),
        owned_strings(&["pre-start", "boom", "pm"])
    );
}

fn pause(w: &World) {
    tell(&w.c_ref, "m0");
    wait_until("m0", || snapshot_of(&w.c).len() == 2);
    tell(&w.p_ref, "boom");
    wait_until("g is deciding", || !snapshot_of(&w.g).is_empty());
}

/// s02-restart-subtree: the child is stopped by the restart without ever processing what arrived during the pause.
#[test]
fn a_restart_stops_the_suspended_child_without_processing_its_mailbox() {
    let w = world(Directive::Restart);
    pause(&w);
    tell(&w.c_ref, "x1");
    tell(&w.c_ref, "x2");
    assert!(stays_at(&w.c, 2));
    w.open();
    wait_until("p restarted", || snapshot_of(&w.p).len() == 6);
    wait_until("c stopped", || snapshot_of(&w.c).len() == 3);
    assert_eq!(
        snapshot_of(&w.c),
        owned_strings(&["pre-start", "m0", "post-stop"])
    );
    assert_eq!(
        snapshot_of(&w.p),
        owned_strings(&[
            "pre-start",
            "boom",
            "pre-restart",
            "post-stop",
            "post-restart",
            "pre-start"
        ])
    );
}

/// s03-stop-subtree
#[test]
fn a_stop_terminates_the_suspended_subtree() {
    let w = world(Directive::Stop);
    pause(&w);
    tell(&w.c_ref, "x1");
    assert!(stays_at(&w.c, 2));
    w.open();
    wait_until("g saw p terminate", || snapshot_of(&w.g).len() == 2);
    wait_until("c stopped", || snapshot_of(&w.c).len() == 3);
    assert_eq!(
        snapshot_of(&w.c),
        owned_strings(&["pre-start", "m0", "post-stop"])
    );
    assert_eq!(
        snapshot_of(&w.p),
        owned_strings(&["pre-start", "boom", "post-stop"])
    );
}

/// s04-two-children-resume: every child of the failed actor is suspended and resumed, not only one.
#[test]
fn all_children_are_suspended_and_resumed() {
    let w = world_with(Directive::Resume, false, true);
    let c2 = w.c2_ref.clone().unwrap();
    tell(&c2, "n0");
    wait_until("n0", || snapshot_of(&w.c2).len() == 2);
    pause(&w);
    tell(&w.c_ref, "x1");
    tell(&c2, "y1");
    tell(&c2, "y2");
    assert!(stays_at(&w.c, 2) && stays_at(&w.c2, 2));
    w.open();
    wait_until("both recover", || {
        snapshot_of(&w.c).len() == 3 && snapshot_of(&w.c2).len() == 4
    });
    assert_eq!(
        snapshot_of(&w.c2),
        owned_strings(&["pre-start", "n0", "y1", "y2"])
    );
}

/// s05-grandchild-resume / s06-grandchild-restart: the suspension is recursive.
#[test]
fn the_suspension_reaches_the_grandchildren() {
    let w = world_with(Directive::Resume, true, false);
    let gc = w.gc_ref.clone().unwrap();
    tell(&gc, "g0");
    wait_until("g0", || snapshot_of(&w.gc).len() == 2);
    pause(&w);
    tell(&gc, "z1");
    tell(&gc, "z2");
    assert!(
        stays_at(&w.gc, 2),
        "the grandchild must be suspended too: {:?}",
        snapshot_of(&w.gc)
    );
    w.open();
    wait_until("gc recovers", || snapshot_of(&w.gc).len() == 4);
    tell(&w.c_ref, "after");
    wait_until("c works again", || snapshot_of(&w.c).len() == 3);
}
