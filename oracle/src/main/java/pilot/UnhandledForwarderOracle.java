package pilot;

import com.typesafe.config.ConfigFactory;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.Consumer;
import org.apache.pekko.actor.*;
import org.apache.pekko.event.Logging;

/**
 * Oracle for row AC-EVT-010: the {@code Debug} that {@code pekko.actor.debug.unhandled} adds for an {@code UnhandledMessage}
 * (Logging.scala:164-173) and the actor that publishes it.
 *
 * Output contract (one line per case): {@code <CASE-ID> -> ok <result>}; the uid of a ref text is printed as {@code #uid}.
 */
final class UnhandledForwarderOracle {
  private UnhandledForwarderOracle() {}

  static final class Probe extends AbstractActor {
    private final BlockingQueue<Object> told;
    Probe(BlockingQueue<Object> told) { this.told = told; }
    @Override public Receive createReceive() { return receiveBuilder().matchAny(told::add).build(); }
  }

  static final class Silent extends AbstractActor {
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  static final class Parent extends AbstractActor {
    @Override public Receive createReceive() {
      return receiveBuilder()
          .matchEquals("child", m -> sender().tell(getContext().actorOf(Props.create(Silent.class, Silent::new), "kid"), self()))
          .build();
    }
  }

  private record Run(ActorSystem system, ActorRef probe, BlockingQueue<Object> told) {
    Object next() {
      try {
        Object event = told.poll(10, TimeUnit.SECONDS);
        if (event == null) throw new IllegalStateException("no event");
        return event;
      } catch (InterruptedException e) {
        throw new IllegalStateException(e);
      }
    }

    /** The next `Debug` of an unhandled message. */
    String debug() {
      while (true) {
        if (next() instanceof Logging.Debug d && d.message().toString().startsWith("unhandled message from")) {
          return d.logSource() + " " + d.logClass().getName() + " " + d.message().toString().replaceAll("#-?\\d+", "#uid");
        }
      }
    }

    ActorRef silent() {
      return system.actorOf(Props.create(Silent.class, Silent::new), "silent");
    }
  }

  private static final Map<String, Boolean> FLAGS = new LinkedHashMap<>();
  private static final Map<String, java.util.function.Function<Run, String>> CASES = new LinkedHashMap<>();

  private static void define(String id, boolean flag, java.util.function.Function<Run, String> body) {
    FLAGS.put(id, flag);
    CASES.put(id, body);
  }

  private static String identity(Run run) {
    run.system.actorSelection("/system/UnhandledMessageForwarder").tell(new Identify(1), run.probe);
    while (true) {
      if (run.next() instanceof ActorIdentity identity) {
        return identity.getActorRef().map(ref -> ref.path().toString()).orElse("none");
      }
    }
  }

  static {
    define("UF-PUBLISHED", true, run -> {
      ActorRef none = run.system.deadLetters();
      run.system.eventStream().publish(new UnhandledMessage(42, none, none));
      return run.debug();
    });
    define("UF-TOP-LEVEL", true, run -> {
      run.silent().tell("x", ActorRef.noSender());
      return run.debug();
    });
    define("UF-CHILD", true, run -> {
      ActorRef silent = run.silent();
      run.system.actorOf(Props.create(Parent.class, Parent::new), "parent").tell("child", run.probe);
      Object kid;
      while (!((kid = run.next()) instanceof ActorRef)) {}
      ((ActorRef) kid).tell(true, silent);
      return run.debug();
    });
    define("UF-USER-GUARDIAN", true, run -> {
      run.system.actorSelection("/user").tell("ignored", ActorRef.noSender());
      return run.debug();
    });
    define("UF-OFF", false, run -> {
      run.system.eventStream().subscribe(run.probe, UnhandledMessage.class);
      run.system.actorSelection("/user").tell("ignored", ActorRef.noSender());
      while (!(run.next() instanceof UnhandledMessage)) {}
      try { Thread.sleep(300); } catch (InterruptedException e) { throw new IllegalStateException(e); }
      boolean debug = run.told.stream().anyMatch(e -> e instanceof Logging.Debug d && d.message().toString().startsWith("unhandled"));
      return "debug=" + debug;
    });
    define("UF-FORWARDER-ON", true, UnhandledForwarderOracle::identity);
    define("UF-FORWARDER-OFF", false, UnhandledForwarderOracle::identity);
    define("UF-ROOT-GUARDIAN", true, run -> {
      run.system.actorSelection("/").tell("ignored", ActorRef.noSender());
      return run.debug();
    });
  }

  static List<String> ids() {
    return new ArrayList<>(CASES.keySet());
  }

  static String line(String id) {
    var body = CASES.get(id);
    if (body == null) throw new IllegalArgumentException("unknown case id " + id);
    var config = ConfigFactory.parseString(
        "pekko.loglevel = OFF\npekko.stdout-loglevel = OFF\npekko.actor.debug.unhandled = " + FLAGS.get(id))
        .withFallback(ConfigFactory.load());
    ActorSystem system = ActorSystem.create("sys", config);
    try {
      BlockingQueue<Object> told = new LinkedBlockingQueue<>();
      ActorRef probe = system.actorOf(Props.create(Probe.class, () -> new Probe(told)), "probe");
      system.eventStream().subscribe(probe, Logging.Debug.class);
      return id + " -> ok " + body.apply(new Run(system, probe, told));
    } finally {
      system.terminate();
    }
  }
}
