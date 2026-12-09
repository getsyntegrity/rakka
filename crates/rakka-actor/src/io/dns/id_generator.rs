// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/io/dns/IdGenerator.scala (Apache-2.0).

//! 16-bit DNS message id generators (AC-IO-009.7).
//!
//! The entropy source is separate from the id algorithms: ids are derived from bytes
//! given by an [`EntropySource`], so tests inject deterministic bytes and production
//! uses the operating system ([`OsEntropy`]).
//!
//! Observable difference from Pekko: `nextId()` cannot fail there; here an entropy
//! failure is returned as [`EntropyError`] and never replaced by a weaker source.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

/// The operating system could not provide (or a test source ran out of) entropy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntropyError(String);

impl fmt::Display for EntropyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "entropy source failed: {}", self.0)
    }
}

impl std::error::Error for EntropyError {}

/// Supplies random bytes; the only place that decides where entropy comes from.
pub trait EntropySource: Send + Sync {
    /// Fills `buffer` completely, or fails without any partial-result fallback.
    fn fill(&self, buffer: &mut [u8]) -> Result<(), EntropyError>;
}

/// Cryptographic entropy from the operating system (`getrandom`).
#[derive(Clone, Copy, Debug, Default)]
pub struct OsEntropy;

impl EntropySource for OsEntropy {
    fn fill(&self, buffer: &mut [u8]) -> Result<(), EntropyError> {
        getrandom::fill(buffer).map_err(|error| EntropyError(error.to_string()))
    }
}

/// `IdGenerator.Policy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdGeneratorPolicy {
    ThreadLocalRandom,
    SecureRandom,
    EnhancedDoubleHashRandom,
}

/// `IdGenerator`: thread-safe source of 16-bit DNS ids (`Short` on the JVM; the same
/// 16 bits on the wire, here as `u16`).
pub trait DnsIdGenerator: Send + Sync {
    fn next_id(&self) -> Result<u16, EntropyError>;
}

/// `IdGenerator.apply(policy)` with an explicit entropy source.
pub fn generator_for_policy(
    policy: IdGeneratorPolicy,
    entropy: Arc<dyn EntropySource>,
) -> Result<Box<dyn DnsIdGenerator>, EntropyError> {
    // ThreadLocalRandom and SecureRandom share one implementation: see the module
    // docs and the AC-IO-009.7 contract for the difference from the JVM.
    match policy {
        IdGeneratorPolicy::ThreadLocalRandom | IdGeneratorPolicy::SecureRandom => {
            Ok(Box::new(RandomIdGenerator::new(entropy)))
        }
        IdGeneratorPolicy::EnhancedDoubleHashRandom => Ok(Box::new(
            EnhancedDoubleHashGenerator::from_entropy(&*entropy)?,
        )),
    }
}

/// `IdGenerator.random`: a fresh uniformly random id per call.
pub struct RandomIdGenerator {
    entropy: Arc<dyn EntropySource>,
}

impl RandomIdGenerator {
    pub fn new(entropy: Arc<dyn EntropySource>) -> Self {
        RandomIdGenerator { entropy }
    }
}

impl DnsIdGenerator for RandomIdGenerator {
    fn next_id(&self) -> Result<u16, EntropyError> {
        let mut draw = [0u8; 2];
        self.entropy.fill(&mut draw)?;
        // nextInt(65536) + Short.MinValue, truncated to a Short: 65536 is a power of
        // two, so two uniform bytes are exactly `nextInt(65536)` without rejection.
        let drawn = i32::from(u16::from_le_bytes(draw));
        Ok((drawn + i32::from(i16::MIN)) as i16 as u16)
    }
}

/// `IdGenerator.EnhancedDoubleHashGenerator`: tetrahedral pseudo-random sequence from
/// a seed. Not a cryptographic generator, whatever the quality of its seed.
pub struct EnhancedDoubleHashGenerator {
    state: Mutex<DoubleHashState>,
}

struct DoubleHashState {
    index: i64,
    increment: i64,
    count: i64,
}

impl EnhancedDoubleHashGenerator {
    /// Seeds like Pekko: `index = seed.nextLong`, then `increment = seed.nextLong`.
    pub fn from_entropy(entropy: &dyn EntropySource) -> Result<Self, EntropyError> {
        let index = draw_long(entropy)?;
        let increment = draw_long(entropy)?;
        Ok(Self::new(index, increment))
    }

    /// From explicit seed values (the two `nextLong` results); cannot fail.
    pub fn new(index: i64, increment: i64) -> Self {
        Self::with_state(index, increment, 1)
    }

    fn with_state(index: i64, increment: i64, count: i64) -> Self {
        EnhancedDoubleHashGenerator {
            state: Mutex::new(DoubleHashState {
                index,
                increment,
                count,
            }),
        }
    }

    /// The next id; never fails because entropy is only used for seeding.
    pub fn generate(&self) -> u16 {
        // Poisoning only records that another thread panicked while holding the lock;
        // the state is updated by wrapping arithmetic that cannot panic, so it is
        // always consistent and the guard is taken over.
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let id = state.index as u16;
        state.index = state.index.wrapping_sub(state.increment);
        // Tetrahedral term: the pre-increment count is subtracted, then count grows.
        state.increment = state.increment.wrapping_sub(state.count);
        state.count = state.count.wrapping_add(1);
        id
    }
}

fn draw_long(entropy: &dyn EntropySource) -> Result<i64, EntropyError> {
    let mut draw = [0u8; 8];
    entropy.fill(&mut draw)?;
    Ok(i64::from_le_bytes(draw))
}

impl DnsIdGenerator for EnhancedDoubleHashGenerator {
    fn next_id(&self) -> Result<u16, EntropyError> {
        Ok(self.generate())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Deterministic source: hands out `bytes` in order and fails once exhausted.
    struct SequenceEntropy {
        bytes: Mutex<VecDeque<u8>>,
    }

    impl SequenceEntropy {
        fn of(bytes: &[u8]) -> Arc<Self> {
            Arc::new(SequenceEntropy {
                bytes: Mutex::new(bytes.iter().copied().collect()),
            })
        }
    }

    impl EntropySource for SequenceEntropy {
        fn fill(&self, buffer: &mut [u8]) -> Result<(), EntropyError> {
            let mut available = self.bytes.lock().unwrap();
            if available.len() < buffer.len() {
                available.clear();
                return Err(EntropyError("exhausted".to_string()));
            }
            for slot in buffer {
                *slot = available.pop_front().unwrap();
            }
            Ok(())
        }
    }

    fn seed_bytes(index: i64, increment: i64) -> Vec<u8> {
        let mut seed = index.to_le_bytes().to_vec();
        seed.extend_from_slice(&increment.to_le_bytes());
        seed
    }

    fn random_ids(bytes: &[u8], count: usize) -> Vec<Result<u16, EntropyError>> {
        let generator = RandomIdGenerator::new(SequenceEntropy::of(bytes));
        (0..count).map(|_| generator.next_id()).collect()
    }

    fn enhanced_ids(index: i64, increment: i64, count: usize) -> Vec<u16> {
        let generator = EnhancedDoubleHashGenerator::new(index, increment);
        (0..count).map(|_| generator.generate()).collect()
    }

    // Random policies: (nextInt(65536) + Short.MinValue).toShort, IdGeneratorSpec:26-38

    #[test]
    fn random_id_maps_lowest_draw_to_short_min_value() {
        assert_eq!(random_ids(&[0, 0], 1), vec![Ok(0x8000)]);
    }

    #[test]
    fn random_id_maps_highest_draw_to_short_max_value() {
        assert_eq!(random_ids(&[0xFF, 0xFF], 1), vec![Ok(0x7FFF)]);
    }

    #[test]
    fn random_id_maps_draw_32768_to_zero() {
        assert_eq!(random_ids(&[0x00, 0x80], 1), vec![Ok(0)]);
    }

    #[test]
    fn random_id_uses_two_fresh_bytes_per_call() {
        assert_eq!(random_ids(&[1, 0, 2, 0], 2), vec![Ok(0x8001), Ok(0x8002)]);
    }

    #[test]
    fn random_id_returns_entropy_failure_without_fallback() {
        let outcomes = random_ids(&[1, 0], 2);
        assert_eq!(outcomes[0], Ok(0x8001));
        assert_eq!(outcomes[1], Err(EntropyError("exhausted".to_string())));
    }

    // Enhanced double hash: pinned from IdGenerator.scala:69-93

    #[test]
    fn enhanced_sequence_from_zero_seed_is_tetrahedral() {
        assert_eq!(enhanced_ids(0, 0, 7), vec![0, 0, 1, 4, 10, 20, 35]);
    }

    #[test]
    fn enhanced_sequence_subtracts_a_shrinking_increment() {
        // index 100, increment 10, count 1: 100, 90 (inc 9), 81 (inc 7), 74 (inc 4), 70.
        assert_eq!(enhanced_ids(100, 10, 5), vec![100, 90, 81, 74, 70]);
    }

    #[test]
    fn enhanced_id_keeps_the_low_sixteen_bits_of_index() {
        assert_eq!(enhanced_ids(0x1_2345, 0, 1), vec![0x2345]);
        assert_eq!(enhanced_ids(-1, 0, 1), vec![0xFFFF]);
    }

    #[test]
    fn enhanced_index_wraps_on_long_overflow() {
        assert_eq!(enhanced_ids(i64::MAX, -1, 2), vec![0xFFFF, 0]);
    }

    #[test]
    fn enhanced_increment_wraps_on_long_underflow() {
        let generator = EnhancedDoubleHashGenerator::with_state(5, i64::MIN, 1);
        assert_eq!(generator.generate(), 5);
        let state = generator.state.lock().unwrap();
        assert_eq!(state.index, i64::MIN + 5);
        assert_eq!(state.increment, i64::MAX);
        assert_eq!(state.count, 2);
    }

    #[test]
    fn enhanced_count_wraps_at_long_max() {
        let generator = EnhancedDoubleHashGenerator::with_state(0, 0, i64::MAX);
        generator.generate();
        generator.generate();
        let state = generator.state.lock().unwrap();
        assert_eq!(state.count, i64::MIN + 1);
        assert_eq!(state.increment, 1);
    }

    #[test]
    fn enhanced_next_id_is_ok_and_follows_the_sequence() {
        let generator = EnhancedDoubleHashGenerator::new(0, 0);
        assert_eq!(generator.next_id(), Ok(0));
        assert_eq!(generator.next_id(), Ok(0));
        assert_eq!(generator.next_id(), Ok(1));
    }

    #[test]
    fn enhanced_seeded_from_entropy_reads_index_then_increment_as_longs() {
        let entropy = SequenceEntropy::of(&seed_bytes(100, 10));
        let generator = EnhancedDoubleHashGenerator::from_entropy(&*entropy).unwrap();
        let ids: Vec<u16> = (0..5).map(|_| generator.generate()).collect();
        assert_eq!(ids, vec![100, 90, 81, 74, 70]);
    }

    #[test]
    fn enhanced_seeding_fails_when_entropy_is_missing_entirely() {
        let result = EnhancedDoubleHashGenerator::from_entropy(&*SequenceEntropy::of(&[]));
        assert!(result.is_err());
    }

    #[test]
    fn enhanced_seeding_fails_when_only_the_index_could_be_drawn() {
        let result = EnhancedDoubleHashGenerator::from_entropy(&*SequenceEntropy::of(&[7; 8]));
        assert!(result.is_err());
    }

    #[test]
    fn enhanced_generator_survives_a_poisoned_lock() {
        let generator = Arc::new(EnhancedDoubleHashGenerator::new(0, 0));
        let poisoner = Arc::clone(&generator);
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.state.lock().unwrap();
            panic!("poison the lock");
        })
        .join();
        assert_eq!(generator.generate(), 0);
        assert_eq!(generator.generate(), 0);
        assert_eq!(generator.generate(), 1);
    }

    #[test]
    fn enhanced_concurrent_callers_consume_the_sequence_exactly_once() {
        const THREADS: usize = 8;
        const PER_THREAD: usize = 250;
        let generator = EnhancedDoubleHashGenerator::new(12345, -678);
        let mut collected: Vec<u16> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..THREADS)
                .map(|_| {
                    scope.spawn(|| {
                        (0..PER_THREAD)
                            .map(|_| generator.generate())
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().unwrap())
                .collect()
        });
        let mut expected = enhanced_ids(12345, -678, THREADS * PER_THREAD);
        collected.sort_unstable();
        expected.sort_unstable();
        assert_eq!(collected, expected);
    }

    // Policy selection (IdGenerator.apply)

    #[test]
    fn thread_local_and_secure_policies_draw_a_random_id_per_call() {
        for policy in [
            IdGeneratorPolicy::ThreadLocalRandom,
            IdGeneratorPolicy::SecureRandom,
        ] {
            let generator = generator_for_policy(policy, SequenceEntropy::of(&[0, 0])).unwrap();
            assert_eq!(generator.next_id(), Ok(0x8000), "{policy:?}");
            assert!(generator.next_id().is_err(), "{policy:?}");
        }
    }

    #[test]
    fn enhanced_policy_seeds_from_the_entropy_source() {
        let entropy = SequenceEntropy::of(&seed_bytes(0, 0));
        let generator =
            generator_for_policy(IdGeneratorPolicy::EnhancedDoubleHashRandom, entropy).unwrap();
        let ids: Vec<u16> = (0..4).map(|_| generator.next_id().unwrap()).collect();
        assert_eq!(ids, vec![0, 0, 1, 4]);
    }

    #[test]
    fn enhanced_policy_reports_seeding_failure() {
        let result = generator_for_policy(
            IdGeneratorPolicy::EnhancedDoubleHashRandom,
            SequenceEntropy::of(&[1]),
        );
        assert!(result.is_err());
    }

    #[test]
    fn entropy_error_message_names_the_cause() {
        assert_eq!(
            EntropyError("boom".to_string()).to_string(),
            "entropy source failed: boom"
        );
    }
}
