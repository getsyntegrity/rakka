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
      case "create-loads-application-config" -> createLoadsApplicationConfig();
      default -> throw new IllegalArgumentException("unknown scenario " + name);
    }
    StringBuilder out = new StringBuilder("{\"lines\":[");
    for (int i = 0; i < LOG.size(); i++) {
      if (i > 0) out.append(',');
      out.append(Cli.Json.str(LOG.get(i)));
    }
    return out.append("]}").toString();
  }

  /** {@code ActorSystem.create(name)} with {@code application} as the application.conf of the class path. */
  private static void createWith(String label, String name, String application) throws Exception {
    java.nio.file.Path directory = java.nio.file.Files.createTempDirectory("silent");
    java.nio.file.Path file = directory.resolve("application.conf");
    ClassLoader before = Thread.currentThread().getContextClassLoader();
    try {
      if (application != null) java.nio.file.Files.writeString(file, application);
      Thread.currentThread().setContextClassLoader(
          new java.net.URLClassLoader(new java.net.URL[] {directory.toUri().toURL()}, before));
      ConfigFactory.invalidateCaches();
      ActorSystem system = ActorSystem.create(name);
      LOG.add(label + ": greeting=" + (system.settings().config().hasPath("app.greeting")
              ? system.settings().config().getString("app.greeting") : "-")
          + " log-dead-letters=" + system.settings().LogDeadLetters()
          + " creation-timeout=" + system.settings().CreationTimeout().duration().toMillis() + "ms");
      terminate(system);
    } catch (Exception e) {
      LOG.add(label + ": rejected=" + e.getClass().getSimpleName());
    } finally {
      Thread.currentThread().setContextClassLoader(before);
      java.nio.file.Files.deleteIfExists(file);
      java.nio.file.Files.delete(directory);
    }
  }

  private static void createLoadsApplicationConfig() throws Exception {
    // system properties override every file: they only keep the loggers quiet
    System.setProperty("pekko.loglevel", "OFF");
    System.setProperty("pekko.stdout-loglevel", "OFF");
    createWith("no application.conf", "app", null);
    createWith("application.conf", "app",
        "app.base = hel\napp.greeting = ${app.base}lo\npekko.log-dead-letters = off\n"
            + "pekko.actor.creation-timeout = 7s\n");
    createWith("another version", "app", "pekko.version = \"0.0.1\"\n");
    createWith("a syntax error", "app", "app = [\n");
    createWith("a syntax error and a bad name", "a b", "app = [\n");
    createWith("a bad name", "a b", "app.greeting = hi\n");
    createWith("a bad value", "app", "pekko.actor.creation-timeout = soon\n");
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
