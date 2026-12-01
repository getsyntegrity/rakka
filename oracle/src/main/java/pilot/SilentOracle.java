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
      case "default-dispatcher-config" -> defaultDispatcherConfig();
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

  private static final String DEFAULT_DISPATCHER = "pekko.actor.default-dispatcher.";

  /** Reports each message it takes; "hold" keeps its thread until the latch opens. */
  static final class Reporter extends AbstractActor {
    private final List<String> taken;
    private final java.util.concurrent.CountDownLatch released;

    Reporter(List<String> taken, java.util.concurrent.CountDownLatch released) {
      this.taken = taken;
      this.released = released;
    }

    @Override
    public Receive createReceive() {
      return receiveBuilder().matchAny(message -> {
        taken.add(getSelf().path().name() + message.toString().replace("hold", ""));
        if (message.equals("hold")) released.await(10, TimeUnit.SECONDS);
      }).build();
    }
  }

  private static ActorRef reporter(ActorSystem system, List<String> taken,
      java.util.concurrent.CountDownLatch released, String name) {
    return system.actorOf(Props.create(Reporter.class, () -> new Reporter(taken, released)), name);
  }

  private static void await(List<String> taken, int count) throws InterruptedException {
    long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
    while (taken.size() < count) {
      if (System.nanoTime() > deadline) throw new IllegalStateException("timed out after " + taken);
      Thread.sleep(2);
    }
  }

  /** How many actors of six that never give their thread back get to run. */
  private static void parallelism(String label, String config) throws Exception {
    ActorSystem system = system("par", config);
    List<String> taken = new CopyOnWriteArrayList<>();
    java.util.concurrent.CountDownLatch released = new java.util.concurrent.CountDownLatch(1);
    for (int i = 0; i < 6; i++) reporter(system, taken, released, "a" + i).tell("hold", ActorRef.noSender());
    Thread.sleep(600);
    LOG.add(label + ": running=" + taken.size());
    released.countDown();
    await(taken, 6);
    terminate(system);
  }

  /** The order in which one thread takes four messages of each of two actors. */
  private static void throughput(int throughput) throws Exception {
    ActorSystem system = system("thr", DEFAULT_DISPATCHER + "executor = thread-pool-executor\n"
        + DEFAULT_DISPATCHER + "thread-pool-executor.fixed-pool-size = 1\n"
        + DEFAULT_DISPATCHER + "throughput = " + throughput);
    List<String> taken = new CopyOnWriteArrayList<>();
    java.util.concurrent.CountDownLatch released = new java.util.concurrent.CountDownLatch(1);
    ActorRef gate = reporter(system, taken, released, "g");
    ActorRef a = reporter(system, taken, released, "a");
    ActorRef b = reporter(system, taken, released, "b");
    a.tell("0", ActorRef.noSender());
    b.tell("0", ActorRef.noSender());
    await(taken, 2);
    Thread.sleep(100);
    taken.clear();
    gate.tell("hold", ActorRef.noSender());
    await(taken, 1);
    for (int i = 1; i <= 4; i++) a.tell("" + i, ActorRef.noSender());
    for (int i = 1; i <= 4; i++) b.tell("" + i, ActorRef.noSender());
    released.countDown();
    await(taken, 9);
    LOG.add("throughput " + throughput + ": " + String.join(" ", taken.subList(1, 9)));
    terminate(system);
  }

  private static void defaultDispatcherConfig() throws Exception {
    String forkJoin = DEFAULT_DISPATCHER + "fork-join-executor.";
    parallelism("fork-join 2", forkJoin + "parallelism-min = 2\n" + forkJoin + "parallelism-max = 2");
    parallelism("fork-join factor",
        forkJoin + "parallelism-min = 1\n" + forkJoin + "parallelism-factor = 100.0\n"
            + forkJoin + "parallelism-max = 3");
    parallelism("thread pool 4", DEFAULT_DISPATCHER + "executor = thread-pool-executor\n"
        + DEFAULT_DISPATCHER + "thread-pool-executor.fixed-pool-size = 4");
    throughput(1);
    throughput(3);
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
