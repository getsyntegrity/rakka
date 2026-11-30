package pilot;

import com.typesafe.config.ConfigFactory;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.apache.pekko.actor.AbstractActor;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.AllForOneStrategy;
import org.apache.pekko.actor.ChildRestartStats;
import org.apache.pekko.actor.OneForOneStrategy;
import org.apache.pekko.actor.Props;
import org.apache.pekko.actor.SupervisorStrategy;
import org.apache.pekko.japi.pf.DeciderBuilder;
import scala.Option;
import scala.Tuple2;
import scala.concurrent.duration.Duration;

/** Supervision: stdin is the name of one scenario, stdout what it observed, one line of JSON. */
final class SupervisionOracle {
  private SupervisionOracle() {}

  private static final List<String> LOG = new ArrayList<>();
  private static final LinkedBlockingQueue<String> EVENTS = new LinkedBlockingQueue<>();
  private static final LinkedBlockingQueue<ActorRef> REFS = new LinkedBlockingQueue<>();

  private static synchronized void log(String line) { LOG.add(line); }

  static String run(String name) throws Exception {
    // the stdout logger would print the reported failures between the lines of the case
    ActorSystem system = ActorSystem.create("sup",
        ConfigFactory.parseString("pekko.stdout-loglevel = OFF\npekko.loglevel = OFF").withFallback(ConfigFactory.load()));
    try {
      switch (name) {
        case "window-limit" -> windowLimit(system);
        case "window-reset" -> windowReset(system);
        case "window-only" -> windowOnly(system);
        case "window-zero-retries" -> windowZeroRetries(system);
        case "window-zero-length" -> windowZeroLength(system);
        case "window-all-for-one" -> windowAllForOne(system);
        case "restart-stats" -> restartStats(system);
        case "retries-window" -> retriesWindow();
        default -> custom(name, system);
      }
    } finally {
      system.terminate();
    }
    StringBuilder out = new StringBuilder("{\"lines\":[");
    synchronized (SupervisionOracle.class) {
      for (int i = 0; i < LOG.size(); i++) {
        if (i > 0) out.append(',');
        out.append(Cli.Json.str(LOG.get(i)));
      }
    }
    return out.append("]}").toString();
  }

  private static scala.PartialFunction<Throwable, SupervisorStrategy.Directive> restarting() {
    return DeciderBuilder.matchAny(e -> (SupervisorStrategy.Directive) SupervisorStrategy.restart()).build();
  }

  private static OneForOneStrategy oneForOne(int retries, Duration within) {
    return new OneForOneStrategy(retries, within, restarting());
  }

  private static Duration millis(long value) { return Duration.create(value, TimeUnit.MILLISECONDS); }

  static final class Employee extends AbstractActor {
    @Override public void preRestart(Throwable reason, Optional<Object> message) {}
    @Override public void postRestart(Throwable reason) { EVENTS.add(getSelf().path().name() + " restarted"); }
    @Override public void postStop() { EVENTS.add(getSelf().path().name() + " stopped"); }
    @Override public Receive createReceive() {
      return receiveBuilder().matchAny(m -> { throw new RuntimeException("Crashing..."); }).build();
    }
  }

  static final class Boss extends AbstractActor {
    private final SupervisorStrategy strategy;
    private final List<String> names;
    Boss(SupervisorStrategy strategy, List<String> names) {
      this.strategy = strategy;
      this.names = names;
    }
    @Override public SupervisorStrategy supervisorStrategy() { return strategy; }
    @Override public void preStart() {
      for (String name : names) REFS.add(getContext().actorOf(Props.create(Employee.class, Employee::new), name));
    }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  private static List<ActorRef> office(ActorSystem system, SupervisorStrategy strategy, String... children)
      throws Exception {
    List<String> names = Arrays.asList(children);
    system.actorOf(Props.create(Boss.class, () -> new Boss(strategy, names)), "boss");
    List<ActorRef> refs = new ArrayList<>();
    for (int i = 0; i < children.length; i++) refs.add(REFS.poll(10, TimeUnit.SECONDS));
    return refs;
  }

  private static String next() throws Exception {
    String event = EVENTS.poll(10, TimeUnit.SECONDS);
    if (event == null) throw new IllegalStateException("no event");
    return event;
  }

  private static void crash(ActorRef child, int times) throws Exception {
    for (int i = 0; i < times; i++) {
      child.tell("crash", ActorRef.noSender());
      log(next());
    }
  }

  private static void windowLimit(ActorSystem system) throws Exception {
    crash(office(system, oneForOne(2, millis(60_000)), "a").get(0), 3);
  }

  private static void windowReset(ActorSystem system) throws Exception {
    ActorRef a = office(system, oneForOne(2, millis(500)), "a").get(0);
    crash(a, 2);
    Thread.sleep(700);
    log("window closed");
    crash(a, 3);
  }

  private static void windowOnly(ActorSystem system) throws Exception {
    crash(office(system, oneForOne(-1, millis(60_000)), "a").get(0), 2);
  }

  private static void windowZeroRetries(ActorSystem system) throws Exception {
    crash(office(system, oneForOne(0, millis(60_000)), "a").get(0), 1);
  }

  private static void windowZeroLength(ActorSystem system) throws Exception {
    ActorRef a = office(system, oneForOne(1, Duration.Zero()), "a").get(0);
    for (int i = 0; i < 4; i++) {
      Thread.sleep(5);
      crash(a, 1);
    }
  }

  private static void windowAllForOne(ActorSystem system) throws Exception {
    AllForOneStrategy strategy = new AllForOneStrategy(1, millis(60_000), restarting());
    ActorRef a = office(system, strategy, "a", "b").get(0);
    for (int round = 0; round < 2; round++) {
      a.tell("crash", ActorRef.noSender());
      String[] seen = {next(), next()};
      Arrays.sort(seen);
      log(seen[0]);
      log(seen[1]);
    }
  }

  private static void custom(String name, ActorSystem system) throws Exception {
    SupervisionHooksOracle.run(name, system, SupervisionOracle::log);
  }

  private static Tuple2<Option<Object>, Option<Object>> window(Integer retries, Integer millis) {
    Option<Object> first = retries == null ? Option.empty() : Option.apply((Object) retries);
    Option<Object> second = millis == null ? Option.empty() : Option.apply((Object) millis);
    return new Tuple2<>(first, second);
  }

  private static void request(ChildRestartStats stats, Integer retries, Integer millis) {
    boolean granted = stats.requestRestartPermission(window(retries, millis));
    log("retries=" + retries + " window=" + millis + " granted=" + granted + " count=" + stats.maxNrOfRetriesCount());
  }

  private static void restartStats(ActorSystem system) {
    ActorRef child = system.deadLetters();
    ChildRestartStats counted = new ChildRestartStats(child, 0, 0L);
    request(counted, null, null);
    request(counted, 0, null);
    request(counted, 0, 60_000);
    request(counted, 1, null);
    request(counted, 1, null);
    ChildRestartStats windowed = new ChildRestartStats(child, 0, 0L);
    request(windowed, null, 60_000);
    request(windowed, null, 60_000);
    request(new ChildRestartStats(child, Integer.MAX_VALUE, 0L), Integer.MAX_VALUE, null);
    request(new ChildRestartStats(child, Integer.MAX_VALUE, 0L), 1, 60_000);
  }

  /** The private `retriesWindow` of a strategy: how a finite window is truncated and capped, and what is no window. */
  private static void retriesWindow() throws Exception {
    long cap = Integer.MAX_VALUE;
    Duration[] windows = {
      Duration.create(1_900, TimeUnit.MICROSECONDS), Duration.create(999, TimeUnit.MICROSECONDS), Duration.Zero(),
      millis(cap - 1), millis(cap), millis(cap + 1), Duration.create(365, TimeUnit.DAYS), millis(-1), Duration.Inf()
    };
    for (Duration within : windows) {
      OneForOneStrategy strategy = oneForOne(-1, within);
      var field = OneForOneStrategy.class.getDeclaredField("retriesWindow");
      field.setAccessible(true);
      Tuple2<?, ?> value = (Tuple2<?, ?>) field.get(strategy);
      String nanos = within.isFinite() ? Long.toString(within.toNanos()) : "inf";
      log(nanos + " " + value._2());
    }
  }
}
