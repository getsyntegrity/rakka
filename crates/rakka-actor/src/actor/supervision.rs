// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! Supervision: directives, `OneForOneStrategy` / `AllForOneStrategy` and the restart limit and window of a child.
//! Follows `SupervisorStrategy.scala` (`OneForOneStrategy`, `defaultDecider`, `ChildRestartStats`).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::actor::actor_ref::ActorRef;
use crate::actor::failure::{Failure, FailureKind};
use crate::actor::fault::Throwable;

mod hooks;
pub use hooks::{
    SupervisedChildren, SupervisorHooks, default_handle_failure, default_log_failure,
    restart_child, resume_child,
};

/// `SupervisorStrategy.Directive`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Directive {
    /// Keep the instance and its state; the failed message is lost, the next one is processed.
    Resume,
    /// Replace the instance (`preRestart`, new instance, `postRestart`).
    Restart,
    /// Stop the child.
    Stop,
    /// The supervisor does not decide: it fails itself with the child's exception and its own supervisor decides about the supervisor.
    Escalate,
}

/// Maps the failure of a child to a [`Directive`] (Pekko's `Decider`, a total function here).
pub type Decider = Arc<dyn Fn(&Failure) -> Directive + Send + Sync>;

/// `SupervisorStrategy.defaultDecider`: an actor that could not be initialized, was killed or did not handle the termination of one it
/// watched is stopped; any other failure restarts it, a panic included (Q-X-60). What is declared unrecoverable escalates (Q-SUP-20).
pub fn default_decider(cause: &Failure) -> Directive {
    match cause.kind() {
        FailureKind::Initialization { .. }
        | FailureKind::Killed
        | FailureKind::DeathPact { .. } => Directive::Stop,
        FailureKind::Unrecoverable => Directive::Escalate,
        _ if is_declared_a_stop(cause) => Directive::Stop,
        _ => Directive::Restart,
    }
}

/// Until `Throwable` is removed: one that extends what the runtime raises is decided about as what it extends.
fn is_declared_a_stop(cause: &Failure) -> bool {
    cause.downcast_ref::<Throwable>().is_some_and(|thrown| {
        thrown.is_a("org.apache.pekko.actor.ActorInitializationException")
            || thrown.is_a("org.apache.pekko.actor.ActorKilledException")
            || thrown.is_a("org.apache.pekko.actor.DeathPactException")
    })
}

/// The decider of `SupervisorStrategy.stoppingStrategy`: every failure stops the child, except what is declared unrecoverable.
fn stopping_decider(cause: &Failure) -> Directive {
    match cause.kind() {
        FailureKind::Unrecoverable => Directive::Escalate,
        _ => Directive::Stop,
    }
}

/// `OneForOneStrategy(maxNrOfRetries, decider)`: the directive applies to the failed child only.
/// `max_nr_of_retries < 0` means unlimited (Pekko's `-1`); `0` means the first restart already exceeds the limit.
/// `within_time_range` is the window of that limit; `None` is Pekko's `Duration.Inf`, no window
/// (see [`ChildRestartStats::request_restart_permission`]).
#[derive(Clone)]
pub struct OneForOneStrategy {
    pub max_nr_of_retries: i32,
    pub within_time_range: Option<Duration>,
    pub decider: Decider,
    /// `loggingEnabled`: whether the failures this strategy handles are published (default `true`).
    pub logging_enabled: bool,
}

impl OneForOneStrategy {
    pub fn new(
        max_nr_of_retries: i32,
        decider: impl Fn(&Failure) -> Directive + Send + Sync + 'static,
    ) -> Self {
        OneForOneStrategy {
            max_nr_of_retries,
            within_time_range: None,
            decider: Arc::new(decider),
            logging_enabled: true,
        }
    }

    /// The same strategy with `loggingEnabled` set to `logging_enabled`.
    pub fn with_logging_enabled(mut self, logging_enabled: bool) -> Self {
        self.logging_enabled = logging_enabled;
        self
    }

    /// `withMaxNrOfRetries`: the same strategy with another limit.
    pub fn with_max_nr_of_retries(mut self, max_nr_of_retries: i32) -> Self {
        self.max_nr_of_retries = max_nr_of_retries;
        self
    }

    /// The same strategy with a window for its limit.
    pub fn with_within_time_range(mut self, within_time_range: Duration) -> Self {
        self.within_time_range = Some(within_time_range);
        self
    }

    /// `SupervisorStrategy.stoppingStrategy`: unlimited, one for one, every failed `Exception` stops its child.
    pub fn stopping_strategy() -> Self {
        OneForOneStrategy::new(-1, stopping_decider)
    }

    /// `SupervisorStrategy.defaultStrategy`: unlimited retries, [`default_decider`].
    pub fn default_strategy() -> Self {
        OneForOneStrategy::new(-1, default_decider)
    }
}

/// `AllForOneStrategy(maxNrOfRetries, decider)`: Resume applies to the failed child only; Restart and Stop (and the stop that follows an exhausted
/// restart limit) apply to **all** children of the supervisor. Same parameters as [`OneForOneStrategy`].
#[derive(Clone)]
pub struct AllForOneStrategy {
    pub max_nr_of_retries: i32,
    pub within_time_range: Option<Duration>,
    pub decider: Decider,
    /// `loggingEnabled`: whether the failures this strategy handles are published (default `true`).
    pub logging_enabled: bool,
}

impl AllForOneStrategy {
    pub fn new(
        max_nr_of_retries: i32,
        decider: impl Fn(&Failure) -> Directive + Send + Sync + 'static,
    ) -> Self {
        AllForOneStrategy {
            max_nr_of_retries,
            within_time_range: None,
            decider: Arc::new(decider),
            logging_enabled: true,
        }
    }

    /// The same strategy with `loggingEnabled` set to `logging_enabled`.
    pub fn with_logging_enabled(mut self, logging_enabled: bool) -> Self {
        self.logging_enabled = logging_enabled;
        self
    }

    /// The same strategy with a window for its limit.
    pub fn with_within_time_range(mut self, within_time_range: Duration) -> Self {
        self.within_time_range = Some(within_time_range);
        self
    }
}

/// `SupervisorStrategy`: what [`Actor::supervisor_strategy`](crate::props::Actor::supervisor_strategy) returns.
#[derive(Clone)]
pub enum SupervisorStrategy {
    OneForOne(OneForOneStrategy),
    AllForOne(AllForOneStrategy),
    /// A strategy of one's own (Pekko: a subclass of `SupervisorStrategy`).
    Custom(Arc<dyn SupervisorHooks>),
}

impl SupervisorStrategy {
    /// The strategy that `hooks` makes.
    pub fn custom(hooks: impl SupervisorHooks) -> Self {
        SupervisorStrategy::Custom(Arc::new(hooks))
    }

    /// The extension points of the strategy, whichever it is.
    pub(crate) fn hooks(&self) -> &dyn SupervisorHooks {
        match self {
            SupervisorStrategy::OneForOne(s) => s,
            SupervisorStrategy::AllForOne(s) => s,
            SupervisorStrategy::Custom(s) => s.as_ref(),
        }
    }
}

impl From<OneForOneStrategy> for SupervisorStrategy {
    fn from(s: OneForOneStrategy) -> Self {
        SupervisorStrategy::OneForOne(s)
    }
}

impl From<AllForOneStrategy> for SupervisorStrategy {
    fn from(s: AllForOneStrategy) -> Self {
        SupervisorStrategy::AllForOne(s)
    }
}

impl Default for SupervisorStrategy {
    fn default() -> Self {
        OneForOneStrategy::default_strategy().into()
    }
}

impl Default for OneForOneStrategy {
    fn default() -> Self {
        OneForOneStrategy::default_strategy()
    }
}

type Configurator = Arc<dyn Fn() -> SupervisorStrategy + Send + Sync>;

/// The `SupervisorStrategyConfigurator`s that `pekko.actor.guardian-supervisor-strategy` can name, the counterpart of Pekko loading
/// the class by reflection (Q-X-2). A configurator is a function that creates the strategy of `/user`.
#[derive(Clone)]
pub struct SupervisorStrategies {
    configurators: BTreeMap<String, Configurator>,
}

impl SupervisorStrategies {
    /// `DefaultSupervisorStrategy`: creates [`OneForOneStrategy::default_strategy`].
    pub const DEFAULT: &'static str = "org.apache.pekko.actor.DefaultSupervisorStrategy";

    /// `StoppingSupervisorStrategy`: creates [`OneForOneStrategy::stopping_strategy`].
    pub const STOPPING: &'static str = "org.apache.pekko.actor.StoppingSupervisorStrategy";

    /// Makes `name` create its strategy with `configurator`, replacing what the name created before.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        configurator: impl Fn() -> SupervisorStrategy + Send + Sync + 'static,
    ) {
        self.configurators
            .insert(name.into(), Arc::new(configurator));
    }

    /// `create()` of the configurator registered under exactly `name`.
    pub(crate) fn create(&self, name: &str) -> Option<SupervisorStrategy> {
        self.configurators
            .get(name)
            .map(|configurator| configurator())
    }
}

/// The two configurators of Pekko.
impl Default for SupervisorStrategies {
    fn default() -> Self {
        let mut strategies = SupervisorStrategies {
            configurators: BTreeMap::new(),
        };
        strategies.register(Self::DEFAULT, || {
            OneForOneStrategy::default_strategy().into()
        });
        strategies.register(Self::STOPPING, || {
            OneForOneStrategy::stopping_strategy().into()
        });
        strategies
    }
}

impl fmt::Debug for SupervisorStrategies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.configurators.keys()).finish()
    }
}

/// `ChildRestartStats`: what a supervisor remembers of the restarts of one child. A clone is the same counter.
#[derive(Clone)]
pub struct ChildRestartStats {
    child: ActorRef,
    restarts: Arc<Mutex<RestartCount>>,
}

impl ChildRestartStats {
    /// The statistics of a child that was never restarted.
    pub fn new(child: ActorRef) -> Self {
        Self::with_count(child, 0)
    }

    /// The statistics of a child with `max_nr_of_retries_count` restarts counted and no window open.
    pub fn with_count(child: ActorRef, max_nr_of_retries_count: i32) -> Self {
        let restarts = RestartCount {
            count: max_nr_of_retries_count,
            window_start: None,
        };
        ChildRestartStats {
            child,
            restarts: Arc::new(Mutex::new(restarts)),
        }
    }

    pub fn child(&self) -> &ActorRef {
        &self.child
    }

    /// `maxNrOfRetriesCount`.
    pub fn max_nr_of_retries_count(&self) -> i32 {
        self.restarts().count
    }

    /// `requestRestartPermission`. A negative `max_nr_of_retries` is no limit and `0` refuses every restart. Without a window
    /// the first `max_nr_of_retries` requests are granted and every later one is refused.
    ///
    /// With a window (a missing limit counts as 1) the first request opens it, it does not slide, and the requests inside it are
    /// granted while they are within the limit; the first request after it closes opens a new one and is granted. The window is
    /// taken in whole milliseconds, at most `i32::MAX` of them.
    pub fn request_restart_permission(
        &self,
        max_nr_of_retries: i32,
        within_time_range: Option<Duration>,
    ) -> bool {
        let now = Instant::now();
        self.restarts()
            .request_at(max_nr_of_retries, within_time_range, now)
    }

    fn restarts(&self) -> std::sync::MutexGuard<'_, RestartCount> {
        self.restarts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `maxNrOfRetriesCount` and `restartTimeWindowStartNanos`.
#[derive(Debug, Default)]
struct RestartCount {
    count: i32,
    window_start: Option<Instant>,
}

impl RestartCount {
    fn request_at(&mut self, max: i32, within: Option<Duration>, now: Instant) -> bool {
        let limit = (max >= 0).then_some(max); // `maxNrOfRetriesOption`
        match (limit, within) {
            (Some(retries), _) if retries < 1 => false,
            (Some(retries), None) => {
                self.count = self.count.wrapping_add(1); // a JVM `Int`: it wraps, it never fails
                self.count <= retries
            }
            (retries, Some(within)) => self.request_in_window(retries.unwrap_or(1), within, now),
            (None, None) => true,
        }
    }

    /// `retriesInWindowOkay`.
    fn request_in_window(&mut self, retries: i32, within: Duration, now: Instant) -> bool {
        let window = Duration::from_millis(window_millis(within));
        let done = self.count.wrapping_add(1);
        let start = *self.window_start.get_or_insert(now);
        if now.saturating_duration_since(start) <= window {
            self.count = done;
            done <= retries
        } else {
            self.count = 1;
            self.window_start = Some(now);
            true
        }
    }
}

/// `math.min(Int.MaxValue.toLong, d.toMillis).toInt` (`FaultHandling.scala:550,662-663`).
fn window_millis(within: Duration) -> u64 {
    within.as_millis().min(i32::MAX as u128) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::cell::thrown;

    fn grants(max: i32, requests: usize) -> Vec<bool> {
        let mut count = RestartCount::default();
        (0..requests)
            .map(|_| count.request_at(max, None, Instant::now()))
            .collect()
    }

    #[test]
    fn zero_retries_refuse_the_first_restart() {
        assert_eq!(grants(0, 3), [false, false, false]);
    }

    #[test]
    fn the_last_allowed_restart_is_granted_and_the_first_beyond_it_is_refused() {
        assert_eq!(grants(1, 3), [true, false, false]);
        assert_eq!(grants(2, 4), [true, true, false, false]);
        assert_eq!(grants(3, 5), [true, true, true, false, false]);
    }

    #[test]
    fn a_negative_limit_is_unlimited() {
        assert!(grants(-1, 50).into_iter().all(|g| g));
        assert!(grants(-5, 50).into_iter().all(|g| g));
    }

    #[test]
    fn a_strategy_logs_unless_it_is_disabled_and_names_its_own_class() {
        let one = OneForOneStrategy::default_strategy();
        let all = AllForOneStrategy::new(-1, default_decider);
        let quiet_one = SupervisorStrategy::from(one.clone().with_logging_enabled(false));
        let quiet_all = SupervisorStrategy::from(all.clone().with_logging_enabled(false));
        assert!(!quiet_one.hooks().logging_enabled() && !quiet_all.hooks().logging_enabled());
        for (strategy, class) in [(one.into(), "OneForOne"), (all.into(), "AllForOne")] {
            let strategy: SupervisorStrategy = strategy;
            assert!(strategy.hooks().logging_enabled());
            let expected = format!("org.apache.pekko.actor.{class}Strategy");
            assert_eq!(strategy.hooks().strategy_class_name(), expected);
        }
    }

    #[test]
    fn the_default_decider_escalates_what_is_not_an_exception() {
        for class in ["java.lang.Error", "java.lang.Throwable"] {
            let cause = Throwable::new(class, Some("boom"));
            assert_eq!(
                default_decider(&thrown(cause)),
                Directive::Escalate,
                "{class}"
            );
        }
    }

    /// Q-X-60 and Q-SUP-20: the kinds without an old value behind them.
    #[test]
    fn the_default_deciders_decide_by_kind() {
        let panic = || Failure::panicked(Box::new("boom"));
        let declared = || Failure::unrecoverable(fmt::Error);
        let stopping = OneForOneStrategy::stopping_strategy().decider;
        for (failure, default, stops) in [
            (
                Failure::from(fmt::Error),
                Directive::Restart,
                Directive::Stop,
            ),
            (panic(), Directive::Restart, Directive::Stop),
            (Failure::killed(), Directive::Stop, Directive::Stop),
            (declared(), Directive::Escalate, Directive::Escalate),
        ] {
            assert_eq!(default_decider(&failure), default, "{failure}");
            assert_eq!(stopping(&failure), stops, "{failure}");
        }
    }

    #[test]
    fn the_default_decider_decides_by_subtype() {
        let of = |class: &str, superclass: &str| {
            Throwable::new(class, None).with_superclasses([superclass])
        };
        let actor = |name: &str| format!("org.apache.pekko.actor.{name}");
        for (cause, expected) in [
            (
                of("a.Init", &actor("ActorInitializationException")),
                Directive::Stop,
            ),
            (
                of("a.Kill", &actor("ActorKilledException")),
                Directive::Stop,
            ),
            (of("a.Pact", &actor("DeathPactException")), Directive::Stop),
            (Throwable::new("a.Unknown", None), Directive::Restart),
            (of("a.Checked", "java.lang.Exception"), Directive::Restart),
            (of("a.Assert", "java.lang.Error"), Directive::Escalate),
            (of("a.Bare", "java.lang.Throwable"), Directive::Escalate),
        ] {
            let class = cause.class().to_owned();
            assert_eq!(default_decider(&thrown(cause)), expected, "{class}");
        }
    }

    /// AC-SUP-005: `{ case _: Exception => Stop }`; what it does not cover escalates.
    #[test]
    fn the_stopping_strategy_stops_every_exception_and_escalates_the_rest() {
        let s = OneForOneStrategy::stopping_strategy();
        assert_eq!(s.max_nr_of_retries, -1);
        assert!(s.logging_enabled);
        assert_eq!(
            (s.decider)(&thrown(Throwable::illegal_state("x"))),
            Directive::Stop
        );
        assert_eq!(
            (s.decider)(&thrown(Throwable::new("a.Unknown", None))),
            Directive::Stop
        );
        assert_eq!(
            (s.decider)(&thrown(Throwable::new("java.lang.Error", None))),
            Directive::Escalate
        );
    }

    /// AC-SUP-005: `DefaultSupervisorStrategy` and `StoppingSupervisorStrategy` create the two strategies.
    #[test]
    fn the_two_configurators_of_pekko_create_its_two_strategies() {
        let strategies = SupervisorStrategies::default();
        let error = thrown(Throwable::illegal_state("x"));
        for (name, expected) in [
            (SupervisorStrategies::DEFAULT, Directive::Restart),
            (SupervisorStrategies::STOPPING, Directive::Stop),
        ] {
            let Some(SupervisorStrategy::OneForOne(created)) = strategies.create(name) else {
                panic!("{name} creates a one for one strategy");
            };
            assert!(created.logging_enabled);
            assert_eq!(created.max_nr_of_retries, -1, "{name}");
            assert_eq!((created.decider)(&error), expected, "{name}");
        }
        assert!(strategies.create("no.SuchStrategy").is_none());
        assert_eq!(
            format!("{strategies:?}"),
            format!(
                "{{{:?}, {:?}}}",
                SupervisorStrategies::DEFAULT,
                SupervisorStrategies::STOPPING
            )
        );
    }

    fn at(count: &mut RestartCount, max: i32, window_ms: u64, now: Instant) -> bool {
        count.request_at(max, Some(Duration::from_millis(window_ms)), now)
    }

    /// `retriesInWindowOkay` (`FaultHandling.scala:66-87`): the window opens at the first request and does not slide.
    #[test]
    fn the_window_opens_at_the_first_request_and_does_not_slide() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut count = RestartCount::default();
        assert!(at(&mut count, 2, 100, after(0)));
        assert!(at(&mut count, 2, 100, after(90)));
        assert!(!at(&mut count, 2, 100, after(100)), "the bound is inside");
        assert_eq!(count.count, 3, "a refused request is counted too");
        assert!(at(&mut count, 2, 100, after(101)), "a new window");
        assert_eq!((count.count, count.window_start), (1, Some(after(101))));
    }

    #[test]
    fn a_window_without_a_limit_counts_as_a_limit_of_one() {
        let start = Instant::now();
        let mut count = RestartCount::default();
        assert!(at(&mut count, -1, 100, start));
        assert!(!at(&mut count, -1, 100, start));
    }

    /// `maxNrOfRetries == 0` refuses before the window is looked at (`FaultHandling.scala:56`).
    #[test]
    fn zero_retries_open_no_window() {
        let mut count = RestartCount::default();
        assert!(!at(&mut count, 0, 100, Instant::now()));
        assert_eq!((count.count, count.window_start), (0, None));
    }

    /// `toMillis` truncates and `math.min(Int.MaxValue, _)` saturates (`FaultHandling.scala:550,662-663`).
    #[test]
    fn the_window_is_whole_milliseconds_capped_at_the_largest_jvm_int() {
        let start = Instant::now();
        let mut count = RestartCount::default();
        let sub_millisecond = Some(Duration::from_micros(1_900));
        assert!(count.request_at(1, sub_millisecond, start));
        assert!(
            count.request_at(1, sub_millisecond, start + Duration::from_micros(1_500)),
            "1.9 ms is a window of 1 ms"
        );
        let cap = Duration::from_millis(i32::MAX as u64);
        for window in [Duration::MAX, cap * 2] {
            let mut count = RestartCount::default();
            assert!(count.request_at(1, Some(window), start));
            assert!(!count.request_at(1, Some(window), start + cap));
            assert!(count.request_at(1, Some(window), start + cap + Duration::from_nanos(1)));
        }
    }

    /// What Pekko makes of each finite window (`oracle/run.sh supervision`, scenario `retries-window`). A negative window is
    /// no window there; a [`Duration`] cannot be negative.
    #[test]
    fn the_window_pekko_keeps_for_a_duration() {
        let golden = include_str!("../../../../cases/oracle-only/restart-window.golden");
        let kept: Vec<(u64, u64)> = golden
            .split('"')
            .filter_map(|line| {
                let (nanos, kept) = line.split_once(" Some(")?;
                Some((nanos.parse().ok()?, kept.strip_suffix(')')?.parse().ok()?))
            })
            .collect();
        assert_eq!(kept.len(), 7);
        for (nanos, millis) in kept {
            assert_eq!(
                window_millis(Duration::from_nanos(nanos)),
                millis,
                "{nanos} ns"
            );
        }
    }

    /// `maxNrOfRetriesCount += 1` is a JVM `Int` (`FaultHandling.scala:59`): at the largest limit, without a window, the count wraps
    /// instead of failing, and the restart is still granted.
    #[test]
    fn the_count_of_the_largest_limit_wraps_as_a_jvm_int() {
        let mut count = RestartCount {
            count: i32::MAX,
            window_start: None,
        };
        assert!(count.request_at(i32::MAX, None, Instant::now()));
        assert_eq!(count.count, i32::MIN);
    }

    /// `maxNrOfRetriesCount + 1` is a JVM `Int` inside a window too.
    #[test]
    fn the_count_inside_a_window_wraps_as_a_jvm_int() {
        let start = Instant::now();
        let mut count = RestartCount {
            count: i32::MAX,
            window_start: Some(start),
        };
        assert!(at(&mut count, 1, 100, start));
        assert_eq!(count.count, i32::MIN);
    }

    #[test]
    fn the_builders_keep_the_rest_of_the_strategy() {
        let base = OneForOneStrategy::default_strategy().with_logging_enabled(false);
        let changed = base
            .clone()
            .with_max_nr_of_retries(3)
            .with_within_time_range(Duration::from_secs(1));
        assert_eq!((base.max_nr_of_retries, base.within_time_range), (-1, None));
        assert_eq!(changed.max_nr_of_retries, 3);
        assert_eq!(changed.within_time_range, Some(Duration::from_secs(1)));
        assert!(!changed.logging_enabled);
        assert!(Arc::ptr_eq(&base.decider, &changed.decider));
        let all = AllForOneStrategy::new(-1, default_decider);
        assert_eq!(all.within_time_range, None);
        let all = all.with_within_time_range(Duration::from_secs(2));
        assert_eq!(all.within_time_range, Some(Duration::from_secs(2)));
    }

    /// `ChildRestartStats` is a public value of Pekko: clones are the same counter, as the references handed to a strategy are.
    #[test]
    fn the_clones_of_a_childs_statistics_share_the_counter() {
        let system = crate::actor::system::ActorSystem::create("restart-stats").unwrap();
        let child = system.dead_letters();
        let stats = ChildRestartStats::new(child.clone());
        assert_eq!(stats.child(), &child);
        assert_eq!(stats.max_nr_of_retries_count(), 0);
        assert!(stats.clone().request_restart_permission(1, None));
        assert!(!stats.request_restart_permission(1, None));
        assert_eq!(stats.max_nr_of_retries_count(), 2);
        let overflowed = ChildRestartStats::with_count(child, i32::MAX);
        assert!(overflowed.request_restart_permission(i32::MAX, None));
        assert_eq!(overflowed.max_nr_of_retries_count(), i32::MIN);
        system
            .terminate()
            .wait(Duration::from_secs(10))
            .unwrap()
            .expect("terminated normally");
    }

    #[test]
    fn the_default_strategy_is_unlimited_and_decides_by_class() {
        let s = OneForOneStrategy::default();
        assert_eq!(s.max_nr_of_retries, -1);
        assert_eq!(
            (s.decider)(&thrown(Throwable::illegal_state("x"))),
            Directive::Restart
        );
        for stop in [
            "ActorKilledException",
            "DeathPactException",
            "ActorInitializationException",
            "PostRestartException",
            "PreRestartException",
        ] {
            assert_eq!(
                default_decider(&thrown(Throwable::new(
                    format!("org.apache.pekko.actor.{stop}"),
                    None
                ))),
                Directive::Stop,
                "{stop}"
            );
        }
    }
}
