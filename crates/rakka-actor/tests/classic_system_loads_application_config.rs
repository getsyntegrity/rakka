// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
//! Integration: `ActorSystem::create(name)` reads `application.conf` of the working directory, as Pekko 2.0.0 reads the
//! one of its class path (recorded case `si-create-loads`). The working directory belongs to the whole process, so this
//! binary holds one test.

#[path = "../examples/classic-parity/silent_cases.rs"]
#[allow(dead_code)]
mod silent_cases;
#[path = "../examples/classic-parity/silent_deployment_cases.rs"]
#[allow(dead_code)]
mod silent_deployment_cases;

#[test]
fn create_reads_application_conf_as_pekko_does() {
    let recorded = include_str!("../../../rust/app-cases/si-create-loads.stdout");
    let observed = silent_cases::run("create-loads-application-config").expect("ran");
    assert_eq!(observed + "\n", recorded);

    // an application.conf that cannot be read is an error, never an empty configuration
    let directory = std::env::temp_dir().join(format!("rakka-unreadable-{}", std::process::id()));
    std::fs::create_dir_all(directory.join("application.conf")).unwrap();
    std::env::set_current_dir(&directory).unwrap();
    let rejected = rakka_actor::actor::system::ActorSystem::create("app").err();
    std::env::set_current_dir(std::env::temp_dir()).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    let class = rejected.map(|e| e.simple_class_name());
    assert_eq!(class, Some("IO"));
}
