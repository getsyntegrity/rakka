// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/ActorSystemSpec.scala:215-289 (Apache-2.0).
//! `system.registerOnTermination` and `whenTerminated` (`ActorSystem.scala:1115-1116,1335-1368`). Expected values are those
//! of the recorded cases `sl-callbacks-*`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::system::ActorSystem;

const WAIT: Duration = Duration::from_secs(10);

fn ended(system: &ActorSystem) {
    let outcome = system.when_terminated().wait(WAIT).expect("ended");
    outcome.expect("terminated normally");
}

#[test]
fn callbacks_run_in_reverse_order_of_registration_before_termination_is_reported() {
    let system = ActorSystem::create("callbacks-order").unwrap();
    let ran = Arc::new(Mutex::new(Vec::new()));
    for number in 1..=10 {
        let ran = ran.clone();
        system
            .register_on_termination(move || {
                // a slow callback: termination is only reported once it is done (ActorSystemSpec.scala:237-251)
                std::thread::sleep(Duration::from_millis(5));
                ran.lock().unwrap().push(number);
            })
            .unwrap();
    }
    assert!(ran.lock().unwrap().is_empty());
    assert!(!system.when_terminated().is_completed());

    let from_terminate = system.terminate();
    from_terminate.wait(WAIT).expect("ended").expect("normally");

    assert_eq!(*ran.lock().unwrap(), [10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    assert!(Arc::ptr_eq(&from_terminate, &system.when_terminated()));
}

#[test]
fn registering_after_termination_is_rejected() {
    let system = ActorSystem::create("callbacks-late").unwrap();
    system.terminate();
    ended(&system);
    let rejected = system.register_on_termination(|| ()).unwrap_err();
    assert_eq!(
        rejected.to_string(),
        "java.util.concurrent.RejectedExecutionException: ActorSystem already terminated."
    );
}

#[test]
fn a_callback_cannot_register_another_one() {
    let system = ActorSystem::create("callbacks-nested").unwrap();
    let (tell, told) = channel();
    let inner = system.clone();
    system
        .register_on_termination(move || {
            let again = inner.register_on_termination(|| ());
            tell.send(again.is_err()).unwrap();
        })
        .unwrap();
    system.terminate();
    ended(&system);
    assert!(told.recv_timeout(WAIT).unwrap());
}

#[test]
fn a_callback_that_fails_does_not_stop_the_others_nor_the_report() {
    let system = ActorSystem::create("callbacks-failing").unwrap();
    let ran = Arc::new(AtomicUsize::new(0));
    let count = |ran: &Arc<AtomicUsize>| {
        let ran = ran.clone();
        move || {
            ran.fetch_add(1, Ordering::SeqCst);
        }
    };
    system.register_on_termination(count(&ran)).unwrap();
    system
        .register_on_termination(|| panic!("callback failed"))
        .unwrap();
    system.register_on_termination(count(&ran)).unwrap();
    system.terminate();
    ended(&system);
    assert_eq!(ran.load(Ordering::SeqCst), 2);
}

#[test]
fn registering_while_terminating_runs_the_callback_once_or_rejects_it() {
    for round in 0..50 {
        let system = ActorSystem::create(&format!("callbacks-race-{round}")).unwrap();
        let seen = Arc::new(AtomicUsize::new(0));
        system.terminate();
        let counted = seen.clone();
        let accepted = system.register_on_termination(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        if accepted.is_err() {
            seen.fetch_add(1, Ordering::SeqCst);
        }
        ended(&system);
        assert_eq!(seen.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn callbacks_run_on_the_default_dispatcher() {
    let system = ActorSystem::create("callbacks-thread").unwrap();
    let (tell, told) = channel();
    system
        .register_on_termination(move || {
            let name = std::thread::current().name().map(str::to_owned);
            tell.send(name.unwrap_or_default()).unwrap();
        })
        .unwrap();
    system.terminate();
    ended(&system);
    let thread = told.recv_timeout(WAIT).unwrap();
    assert!(
        thread.starts_with("callbacks-thread-pekko.actor.default-dispatcher-"),
        "{thread}"
    );
}

#[test]
fn the_scheduler_is_stopped_only_after_the_callbacks() {
    // `registerOnTermination(stopScheduler())` is the first registration of a system, so it runs last
    let system = ActorSystem::create("callbacks-scheduler").unwrap();
    let (tell, told) = channel();
    let inner = system.clone();
    system
        .register_on_termination(move || {
            let hour = Duration::from_secs(3600);
            let scheduled =
                inner
                    .scheduler()
                    .schedule_once(hour, &inner.dead_letters(), "never", None);
            tell.send(scheduled.is_ok()).unwrap();
        })
        .unwrap();
    system.terminate();
    ended(&system);
    assert!(told.recv_timeout(WAIT).unwrap());
    let after =
        system
            .scheduler()
            .schedule_once(Duration::ZERO, &system.dead_letters(), "late", None);
    assert!(after.is_err());
}
