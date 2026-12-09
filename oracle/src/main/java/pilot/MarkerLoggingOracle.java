package pilot;

import com.typesafe.config.ConfigFactory;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.Consumer;
import org.apache.pekko.actor.*;
import org.apache.pekko.event.*;

/**
 * Oracle for row AC-EVT-015: what the {@code MarkerLoggingAdapter} of Apache Pekko 2.0.0 publishes (Logging.scala:1700-1766)
 * and the marker of {@code ActorLogMarker.deadLetter} (ActorLogMarker.scala:24). The events are read from the event stream.
 *
 * Output contract (one line per case): {@code <CASE-ID> -> ok [<event>|<event>]} where an event is
 * {@code <level>(<marker>[,<cause class>]):<message>}.
 */
final class MarkerLoggingOracle {
  private MarkerLoggingOracle() {}

  private static final String SOURCE = "ml-source";
  private static final String END = "ml-end";
  private static final LogMarker SECURITY = LogMarker$.MODULE$.Security();

  static final class Probe extends AbstractActor {
    private final BlockingQueue<Object> told;
    Probe(BlockingQueue<Object> told) { this.told = told; }
    @Override public Receive createReceive() { return receiveBuilder().matchAny(told::add).build(); }
  }

  private record Case(int level, Consumer<MarkerLoggingAdapter> body) {}

  private static final Map<String, Case> CASES = new LinkedHashMap<>();

  private static void define(String id, int level, Consumer<MarkerLoggingAdapter> body) {
    CASES.put(id, new Case(level, body));
  }

  private static Throwable cause(String message) { return new IllegalStateException(message); }

  private static LogMarker properties(String name, String... keysAndValues) {
    Map<String, Object> map = new LinkedHashMap<>();
    for (int i = 0; i < keysAndValues.length; i += 2) map.put(keysAndValues[i], keysAndValues[i + 1]);
    return LogMarker.create(name, map);
  }

  private static void everyLevel(MarkerLoggingAdapter log) {
    LogMarker security = SECURITY;
    log.error(security, "e {}", 1);
    log.warning(security, "w {}", 2);
    log.info(security, "i {} {}", 3, 4);
    log.debug(security, "d");
  }

  static {
    // MarkerLoggingSpec.scala:28-36 and 38-46
    define("ML-SECURITY-INFO", Logging.InfoLevel(), log -> log.info(SECURITY, "This is a security problem"));
    define("ML-ERROR-CAUSE", Logging.InfoLevel(),
        log -> log.error(SECURITY, cause("Security Exception"), "this is a security crash"));
    define("ML-ERROR-CAUSE-TEMPLATE", Logging.InfoLevel(),
        log -> log.error(SECURITY, cause("c"), "crash {} {}", "a", "b"));
    define("ML-ARRAY-ARGUMENT", Logging.InfoLevel(),
        log -> log.info(SECURITY, "{} {} {}", new Object[] {"a", "b", "c"}));
    define("ML-ARGUMENTS-LEFT", Logging.InfoLevel(), log -> log.info(SECURITY, "a", 1, 2));
    define("ML-NO-ARGUMENTS", Logging.InfoLevel(), log -> log.info(SECURITY, "keeps {}"));
    define("ML-EVERY-LEVEL", Logging.DebugLevel(), MarkerLoggingOracle::everyLevel);
    define("ML-LEVEL-INFO", Logging.InfoLevel(), MarkerLoggingOracle::everyLevel);
    define("ML-LEVEL-ERROR", Logging.ErrorLevel(), MarkerLoggingOracle::everyLevel);
    define("ML-LEVEL-OFF", Integer.MIN_VALUE, log -> {
      everyLevel(log);
      log.error(SECURITY, cause("c"), "crash");
    });
    define("ML-PROPERTIES", Logging.InfoLevel(),
        log -> log.info(properties("custom", "b", "2", "a", "1"), "with properties"));
    define("ML-NO-PROPERTIES", Logging.InfoLevel(), log -> log.info(LogMarker.create("plain"), "no properties"));
    define("ML-DEAD-LETTER", Logging.InfoLevel(),
        log -> log.info(ActorLogMarker.deadLetter("com.acme.Msg"), "dead letter"));
  }

  static List<String> ids() {
    return new ArrayList<>(CASES.keySet());
  }

  private static String describe(Logging.LogEvent event) {
    String level = event instanceof Logging.Error ? "error"
        : event instanceof Logging.Warning ? "warning"
        : event instanceof Logging.Info ? "info" : "debug";
    String marker = event instanceof Logging.LogEventWithMarker m ? m.marker().toString() : "none";
    String cause = event instanceof Logging.Error e && e.cause() != Logging.noCause()
        ? "," + e.cause().getClass().getName() : "";
    return level + "(" + marker + cause + "):" + event.message();
  }

  static String line(String id) {
    Case chosen = CASES.get(id);
    if (chosen == null) throw new IllegalArgumentException("unknown case id " + id);
    var config = ConfigFactory.parseString("pekko.loglevel = OFF\npekko.stdout-loglevel = OFF")
        .withFallback(ConfigFactory.load());
    ActorSystem system = ActorSystem.create("sys", config);
    try {
      BlockingQueue<Object> told = new LinkedBlockingQueue<>();
      ActorRef probe = system.actorOf(Props.create(Probe.class, () -> new Probe(told)), "probe");
      system.eventStream().subscribe(probe, Logging.LogEvent.class);
      var log = new MarkerLoggingAdapter(system.eventStream(), SOURCE, MarkerLoggingOracle.class,
          new DefaultLoggingFilter(() -> new Logging.LogLevel(chosen.level())));
      chosen.body().accept(log);
      // events of one publisher reach the probe in order: everything the case published precedes the end marker
      system.eventStream().publish(new Logging.Info(SOURCE, MarkerLoggingOracle.class, END));
      List<String> events = new ArrayList<>();
      while (true) {
        Object next = told.poll(10, TimeUnit.SECONDS);
        if (next == null) throw new IllegalStateException("no end marker");
        if (!(next instanceof Logging.LogEvent event) || !SOURCE.equals(event.logSource())) continue;
        if (END.equals(event.message())) break;
        events.add(describe(event));
      }
      return id + " -> ok [" + String.join("|", events) + "]";
    } catch (InterruptedException e) {
      throw new IllegalStateException(e);
    } finally {
      system.terminate();
    }
  }
}
