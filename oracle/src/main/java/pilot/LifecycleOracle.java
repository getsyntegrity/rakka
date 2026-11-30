package pilot;

import com.typesafe.config.ConfigFactory;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.Terminated;
import scala.concurrent.Await;
import scala.concurrent.Future;
import scala.concurrent.duration.Duration;

/** The system and actor life cycle: stdin is the name of one scenario, stdout what it observed, one line of JSON. */
final class LifecycleOracle {
  private LifecycleOracle() {}

  private static final List<String> LOG = new ArrayList<>();

  private static synchronized void log(String line) { LOG.add(line); }

  private static Duration wait10() { return Duration.create(10, TimeUnit.SECONDS); }

  static String run(String name) throws Exception {
    // the stdout logger would print the reported failures between the lines of the case
    ActorSystem system = ActorSystem.create("lc",
        ConfigFactory.parseString("pekko.stdout-loglevel = OFF\npekko.loglevel = OFF").withFallback(ConfigFactory.load()));
    switch (name) {
      case "callbacks-order" -> callbacksOrder(system);
      case "callbacks-rejected" -> callbacksRejected(system);
      case "callbacks-failing" -> callbacksFailing(system);
      case "callbacks-during-terminate" -> callbacksDuringTerminate(system);
      default -> throw new IllegalArgumentException("unknown scenario " + name);
    }
    StringBuilder out = new StringBuilder("{\"lines\":[");
    synchronized (LifecycleOracle.class) {
      for (int i = 0; i < LOG.size(); i++) {
        if (i > 0) out.append(',');
        out.append(Cli.Json.str(LOG.get(i)));
      }
    }
    return out.append("]}").toString();
  }

  private static void awaitEnd(ActorSystem system) throws Exception {
    Terminated end = Await.result(system.whenTerminated(), wait10());
    log("terminated " + end.actor().path().toStringWithoutAddress() + " confirmed=" + end.existenceConfirmed()
        + " address=" + end.addressTerminated());
  }

  private static void callbacksOrder(ActorSystem system) throws Exception {
    for (int i = 1; i <= 5; i++) {
      final int number = i;
      system.registerOnTermination(() -> {
        try { Thread.sleep(5); } catch (InterruptedException e) { throw new IllegalStateException(e); }
        log("callback " + number + " on default dispatcher="
            + Thread.currentThread().getName().startsWith("lc-pekko.actor.default-dispatcher-"));
      });
    }
    log("completed before terminate=" + system.whenTerminated().isCompleted());
    Future<Terminated> first = system.terminate();
    awaitEnd(system);
    log("terminate returns whenTerminated=" + (first == system.whenTerminated()));
    log("completed after=" + system.whenTerminated().isCompleted());
  }

  private static void register(ActorSystem system, String label, Runnable callback) {
    try {
      system.registerOnTermination(callback);
      log(label + " accepted");
    } catch (Exception e) {
      log(label + " " + e.getClass().getName() + ": " + e.getMessage());
    }
  }

  private static void callbacksRejected(ActorSystem system) throws Exception {
    register(system, "first", () -> register(system, "from a callback", () -> log("never")));
    system.terminate();
    awaitEnd(system);
    register(system, "after termination", () -> log("never"));
  }

  private static void callbacksFailing(ActorSystem system) throws Exception {
    system.registerOnTermination(() -> log("callback 1"));
    system.registerOnTermination((Runnable) () -> { throw new IllegalStateException("callback failed"); });
    system.registerOnTermination(() -> log("callback 3"));
    system.terminate();
    awaitEnd(system);
  }

  private static void callbacksDuringTerminate(ActorSystem system) throws Exception {
    AtomicInteger seen = new AtomicInteger();
    system.terminate();
    try {
      system.registerOnTermination((Runnable) () -> seen.incrementAndGet());
    } catch (Exception e) {
      seen.incrementAndGet();
    }
    awaitEnd(system);
    log("callback or rejection " + seen.get());
  }
}
