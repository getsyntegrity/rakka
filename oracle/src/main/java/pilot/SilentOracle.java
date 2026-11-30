package pilot;

import com.typesafe.config.ConfigFactory;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import org.apache.pekko.actor.AbstractActor;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.DeadLetter;
import org.apache.pekko.actor.Props;
import org.apache.pekko.actor.Terminated;

/**
 * Behaviour that must not differ without a word: stdin is the name of one scenario, stdout what it observed, one line of
 * JSON.
 */
final class SilentOracle {
  private SilentOracle() {}

  private static final List<String> LOG = new CopyOnWriteArrayList<>();

  private static final String QUIET = "pekko.stdout-loglevel = OFF\npekko.loglevel = OFF\n";

  static String run(String name) throws Exception {
    switch (name) {
      case "watch-missed-selection" -> watchMissedSelection();
      default -> throw new IllegalArgumentException("unknown scenario " + name);
    }
    StringBuilder out = new StringBuilder("{\"lines\":[");
    for (int i = 0; i < LOG.size(); i++) {
      if (i > 0) out.append(',');
      out.append(Cli.Json.str(LOG.get(i)));
    }
    return out.append("]}").toString();
  }

  private static ActorSystem system(String name, String config) {
    return ActorSystem.create(name, ConfigFactory.parseString(QUIET + config).withFallback(ConfigFactory.load()));
  }

  private static void terminate(ActorSystem system) throws Exception {
    system.terminate();
    system.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS);
  }

  private static void awaitLines(int count) throws InterruptedException {
    long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
    while (LOG.size() < count) {
      if (System.nanoTime() > deadline) throw new IllegalStateException("timed out after " + LOG);
      Thread.sleep(2);
    }
  }

  private static String path(ActorRef ref) {
    return ref.path().toStringWithoutAddress();
  }

  /** Watches the recipient of every dead letter, with a custom message when the dead letter is "custom". */
  static final class DeadRecipientWatcher extends AbstractActor {
    @Override
    public Receive createReceive() {
      return receiveBuilder()
          .match(DeadLetter.class, dead -> {
            if (dead.message().equals("custom")) getContext().watchWith(dead.recipient(), "gone");
            else getContext().watch(dead.recipient());
          })
          .match(Terminated.class, t -> LOG.add("terminated " + path(t.actor()) + " confirmed="
              + t.existenceConfirmed() + " address=" + t.addressTerminated()))
          .match(String.class, custom -> LOG.add(custom + " from " + path(getSender())))
          .build();
    }
  }

  private static void watchMissedSelection() throws Exception {
    ActorSystem system = system("watch", "");
    ActorRef watcher = system.actorOf(Props.create(DeadRecipientWatcher.class, DeadRecipientWatcher::new), "w");
    system.eventStream().subscribe(watcher, DeadLetter.class);
    system.actorSelection("/user/missing").tell("plain", watcher);
    awaitLines(1);
    system.actorSelection("/user/w/none").tell("custom", watcher);
    awaitLines(2);
    terminate(system);
  }
}
