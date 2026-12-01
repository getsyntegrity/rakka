// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/DeployerSpec.scala (Apache-2.0).
//
// The lookups of "be able to use wildcards" and "be able to use double wildcards" (:216-229) and "detect invalid deployment
// path" (:163-182), with the configuration of the spec (:46-77). A router is built by the routing module, which is not
// ported: the entry keeps the configured name (AC-CFG-012.3), which is what is compared here.

use rakka_actor::actor::system::ActorSystem;
use rakka_actor::actor::{CreateError, Deploy, Deployer, RouterConfig, Scope};
use rakka_actor::config::{Config, Settings};

const WILDCARD_DEPLOYMENTS: &str = r#"
pekko.actor.deployment {
  /some/random-service { router = round-robin-pool }
  "/some/*" { router = random-pool }
  "/*/some" { router = scatter-gather-pool }
  "/double/**" { router = random-pool }
  "/double/more/**" { router = round-robin-pool }
}
"#;

fn spec_deployer() -> Deployer {
    let config = Config::parse_string(WILDCARD_DEPLOYMENTS)
        .expect("HOCON")
        .with_fallback(&Config::default_reference())
        .resolve()
        .expect("a resolvable configuration");
    Deployer::from_settings(&Settings::new("deployer-spec", config).expect("valid settings"))
        .expect("a valid deployment section")
}

/// `deployer.lookup(service.split("/").drop(1))`, as `assertRouting` and `assertNoRouting` do (:248-263).
fn lookup(deployer: &Deployer, service: &str) -> Option<Deploy> {
    deployer.lookup(service.split('/').skip(1))
}

fn assert_routing(deployer: &Deployer, service: &str, router: &str, expected_path: &str) {
    let deploy = lookup(deployer, service).unwrap_or_else(|| panic!("{service} NOT FOUND"));
    assert_eq!(deploy.path(), expected_path, "{service}");
    assert_eq!(deploy.router_config(), &RouterConfig::opaque(router));
    assert_eq!(deploy.scope(), &Scope::NoScopeGiven);
}

#[test]
fn be_able_to_use_wildcards() {
    let deployer = spec_deployer();
    assert_routing(&deployer, "/some/wildcardmatch", "random-pool", "/some/*");
    assert_routing(
        &deployer,
        "/somewildcardmatch/some",
        "scatter-gather-pool",
        "/*/some",
    );
}

#[test]
fn be_able_to_use_double_wildcards() {
    let deployer = spec_deployer();
    for service in [
        "/double/wildcardmatch",
        "/double/wildcardmatch/anothermatch",
    ] {
        assert_routing(&deployer, service, "random-pool", "/double/**");
    }
    assert_routing(
        &deployer,
        "/double/more/anothermatch",
        "round-robin-pool",
        "/double/more/**",
    );
    assert!(lookup(&deployer, "/double").is_none());
}

#[test]
fn detect_invalid_deployment_path() {
    let config = Config::parse_string(
        "pekko.actor.deployment.\"/gul/ubåt\" { router = round-robin-pool, nr-of-instances = 2 }",
    )
    .expect("HOCON");
    let Err(error) = ActorSystem::create_from_config("invalid-path", config) else {
        panic!("a system was created with an invalid deployment path");
    };
    assert!(matches!(error, CreateError::Deployer(_)), "{error}");
    assert_eq!(error.simple_class_name(), "InvalidActorNameException");
    assert!(error.to_string().contains("[ubåt]"), "{error}");
    assert!(error.to_string().contains("[/gul/ubåt]"), "{error}");
}
