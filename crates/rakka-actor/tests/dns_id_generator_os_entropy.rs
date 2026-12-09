// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/io/dns/IdGeneratorSpec.scala (Apache-2.0).

//! Integration: the real operating-system entropy source behind each id policy
//! (AC-IO-009.7, IdGeneratorSpec:26-38). Uses real OS entropy, so it asserts only
//! what the contract fixes (success, and that every id is a 16-bit value); it never
//! asserts randomness properties that could fail intermittently.

use std::sync::Arc;

use rakka_actor::io::dns::id_generator::{
    EntropySource, IdGeneratorPolicy, OsEntropy, generator_for_policy,
};

#[test]
fn every_policy_produces_ids_from_the_operating_system() {
    for policy in [
        IdGeneratorPolicy::ThreadLocalRandom,
        IdGeneratorPolicy::SecureRandom,
        IdGeneratorPolicy::EnhancedDoubleHashRandom,
    ] {
        let generator = generator_for_policy(policy, Arc::new(OsEntropy)).expect("OS entropy");
        for _ in 0..100 {
            // u16 is the full Short range [Short.MinValue, Short.MaxValue] on the wire.
            generator.next_id().expect("OS entropy");
        }
    }
}

#[test]
fn operating_system_entropy_fills_a_whole_buffer() {
    let mut buffer = [0u8; 64];
    OsEntropy.fill(&mut buffer).expect("OS entropy");
}

#[test]
fn generators_are_shareable_across_threads() {
    let generator = generator_for_policy(
        IdGeneratorPolicy::EnhancedDoubleHashRandom,
        Arc::new(OsEntropy),
    )
    .expect("OS entropy");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..100 {
                    generator.next_id().expect("never fails after seeding");
                }
            });
        }
    });
}
