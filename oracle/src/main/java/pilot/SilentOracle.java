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
      case "configured-mailboxes" -> configuredMailboxes();
      case "required-queue" -> requiredQueue();
      case "provider-selection" -> providerSelection();
      case "deployment-dispatcher" -> deploymentDispatcher();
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
  static class Reporter extends AbstractActor {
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

  private static final String BOUNDED_ONE =
      "mailbox-type = \"org.apache.pekko.dispatch.NonBlockingBoundedMailbox\", mailbox-capacity = 1";

  /** Sends "hold" and then two messages to the actor, and returns what its mailbox did not take. */
  private static void overflow(ActorSystem system, String label, Props props, List<String> taken,
      List<String> dead, java.util.concurrent.CountDownLatch released, String name) throws Exception {
    taken.clear();
    dead.clear();
    ActorRef actor = system.actorOf(props, name);
    actor.tell("hold", ActorRef.noSender());
    // by name: {@code taken} is shared, and an actor of an earlier round may report late
    awaitLine(taken, name);
    actor.tell("1", ActorRef.noSender());
    actor.tell("2", ActorRef.noSender());
    // the dead letters published above reach the listener before this one does
    system.deadLetters().tell("barrier", ActorRef.noSender());
    awaitLine(dead, "barrier");
    dead.remove("barrier");
    LOG.add(label + ": dead=" + String.join(" ", dead));
    released.countDown();
  }

  private static void awaitLine(List<String> lines, String line) throws InterruptedException {
    long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
    while (!lines.contains(line)) {
      if (System.nanoTime() > deadline) throw new IllegalStateException("no " + line + " in " + lines);
      Thread.sleep(2);
    }
  }

  static final class DeadTexts extends AbstractActor {
    private final List<String> dead;

    DeadTexts(List<String> dead) {
      this.dead = dead;
    }

    @Override
    public Receive createReceive() {
      return receiveBuilder().match(DeadLetter.class, d -> dead.add(d.message().toString())).build();
    }
  }

  private static void refused(ActorSystem system, Props props, String name) {
    try {
      system.actorOf(props, name);
      LOG.add(name + ": created");
    } catch (Exception e) {
      LOG.add(name + ": " + e.getClass().getSimpleName() + ": " + e.getMessage() + " cause=" + e.getCause());
    }
  }

  private static ActorRef deadTexts(ActorSystem system, List<String> dead) {
    ActorRef listener = system.actorOf(Props.create(DeadTexts.class, () -> new DeadTexts(dead)), "dead");
    system.eventStream().subscribe(listener, DeadLetter.class);
    return listener;
  }

  private static void configuredMailboxes() throws Exception {
    ActorSystem system = system("mbx",
        "small { " + BOUNDED_ONE + " }\n"
            + "unknown { mailbox-type = \"app.NoSuchMailbox\" }\n"
            + "empty { mailbox-type = \"\" }\n"
            + "pekko.actor.deployment.\"/deployed\".mailbox = small");
    List<String> taken = new CopyOnWriteArrayList<>();
    List<String> dead = new CopyOnWriteArrayList<>();
    deadTexts(system, dead);
    java.util.concurrent.CountDownLatch released = new java.util.concurrent.CountDownLatch(1);
    Props plain = Props.create(Reporter.class, () -> new Reporter(taken, released));
    overflow(system, "deployment mailbox", plain, taken, dead, released, "deployed");
    java.util.concurrent.CountDownLatch again = new java.util.concurrent.CountDownLatch(1);
    Props selected = Props.create(Reporter.class, () -> new Reporter(taken, again)).withMailbox("small");
    overflow(system, "props mailbox", selected, taken, dead, again, "selected");
    refused(system, plain.withMailbox("unknown"), "u");
    refused(system, plain.withMailbox("empty"), "e");
    refused(system, plain.withMailbox("missing"), "m");
    terminate(system);

    try {
      terminate(system("mbx", "pekko.actor.default-mailbox.mailbox-type = \"app.NoSuchMailbox\""));
      LOG.add("default mailbox: created");
    } catch (Exception e) {
      LOG.add("default mailbox: " + e.getClass().getSimpleName() + ": " + e.getMessage());
    }
  }

  private static void provider(String label, String name, String config) {
    try {
      ActorSystem system = system(name, config);
      LOG.add(label + ": created " + ((org.apache.pekko.actor.ExtendedActorSystem) system).provider()
          .getClass().getSimpleName());
      terminate(system);
    } catch (Exception e) {
      LOG.add(label + ": " + e.getClass().getSimpleName() + ": " + e.getMessage());
    }
  }

  /** The class path holds pekko-actor only, as rakka does. */
  private static void providerSelection() {
    String key = "pekko.actor.provider = ";
    String badPath = "\npekko.actor.deployment.\"/a b\".dispatcher = x";
    for (String value : new String[] {"local", "\"org.apache.pekko.actor.LocalActorRefProvider\"", "remote",
        "cluster", "\"org.apache.pekko.remote.RemoteActorRefProvider\"", "\"app.NoSuchProvider\""}) {
      provider(value.replace("\"", ""), "prov", key + value);
    }
    provider("remote and a bad name", "a b", key + "remote");
    provider("remote and a bad deployment path", "prov", key + "remote" + badPath);
  }

  /** The name of the current thread without its number. */
  private static String threads() {
    return Thread.currentThread().getName().replaceAll("[0-9]+$", "");
  }

  /** Logs where it is on "where"; makes a child of itself on "child". */
  static final class Located extends AbstractActor {
    @Override
    public Receive createReceive() {
      return receiveBuilder()
          .matchEquals("where", m -> LOG.add(path(getSelf()) + " on " + threads()))
          .matchEquals("child", m -> getContext()
              .actorOf(Props.create(Located.class, Located::new), "c").tell("where", getSelf()))
          .build();
    }
  }

  static final class Warnings extends AbstractActor {
    @Override
    public Receive createReceive() {
      return receiveBuilder()
          .match(org.apache.pekko.event.Logging.Warning.class, w -> {
            if (String.valueOf(w.message()).contains("router"))
              LOG.add("warning " + w.logClass().getSimpleName() + ": " + w.message());
          })
          .build();
    }
  }

  private static ActorRef located(ActorSystem system, String name) {
    return system.actorOf(Props.create(Located.class, Located::new), name);
  }

  private static void ask(ActorRef actor, String message) throws Exception {
    int before = LOG.size();
    actor.tell(message, ActorRef.noSender());
    awaitLines(before + 1);
  }

  private static void deploymentDispatcher() throws Exception {
    String deployment = "pekko.actor.deployment.";
    String pool = "type = Dispatcher, executor = thread-pool-executor, thread-pool-executor.fixed-pool-size = 1";
    String bounded = "org.apache.pekko.dispatch.BoundedMessageQueueSemantics";
    ActorSystem system = system("disp",
        "own { " + pool + " }\n"
            + "boxed { " + pool + ", " + BOUNDED_ONE + " }\n"
            + "unboxed { " + pool + ", mailbox-type = \"app.NoSuchMailbox\" }\n"
            + "strict { " + pool + ", mailbox-requirement = \"" + bounded + "\" }\n"
            + "fifo { mailbox-type = \"org.apache.pekko.dispatch.UnboundedMailbox\" }\n"
            + "alias = own\nstrictAlias = strict\n"
            + "loop = loop2\nloop2 = loop\n"
            + "dangling = nowhere\nnumber = 1\n"
            // a warning is only logged at this level; no logger prints it
            + "pekko.loglevel = WARNING\npekko.loggers = []\n"
            + "pekko.actor.debug.router-misconfiguration = on\n"
            + deployment + "\"/a\".dispatcher = own\n"
            + deployment + "\"/b\".dispatcher = alias\n"
            + deployment + "\"/p\".dispatcher = own\n"
            + deployment + "\"/p/c\".dispatcher = \"..\"\n"
            + deployment + "\"/top\".dispatcher = \"..\"\n"
            + deployment + "\"/missing\".dispatcher = nowhere\n"
            + deployment + "\"/looped\".dispatcher = loop\n"
            + deployment + "\"/dangling\".dispatcher = dangling\n"
            + deployment + "\"/number\".dispatcher = number\n"
            + deployment + "\"/unboxed\".dispatcher = unboxed\n"
            + deployment + "\"/strict\" { dispatcher = strictAlias, mailbox = fifo }\n"
            + deployment + "\"/boxed\".dispatcher = boxed\n"
            + deployment + "\"/pool\" { router = round-robin-pool, nr-of-instances = 3 }");
    ActorRef warnings = system.actorOf(Props.create(Warnings.class, Warnings::new), "warnings");
    system.eventStream().subscribe(warnings, org.apache.pekko.event.Logging.Warning.class);
    for (String name : new String[] {"a", "b", "top", "plain"}) ask(located(system, name), "where");
    ActorRef parent = located(system, "p");
    ask(parent, "child");
    Props plain = Props.create(Located.class, Located::new);
    for (String name : new String[] {"missing", "missing", "looped", "dangling", "number", "unboxed", "strict"}) {
      refused(system, plain, name);
    }
    List<String> taken = new CopyOnWriteArrayList<>();
    List<String> dead = new CopyOnWriteArrayList<>();
    deadTexts(system, dead);
    java.util.concurrent.CountDownLatch released = new java.util.concurrent.CountDownLatch(1);
    Props held = Props.create(Reporter.class, () -> new Reporter(taken, released));
    overflow(system, "the mailbox of a dispatcher", held, taken, dead, released, "boxed");
    int before = LOG.size();
    ActorRef routed = located(system, "pool");
    awaitLines(before + 1);
    for (int i = 0; i < 2; i++) ask(routed, "where");
    terminate(system);
  }

  /** A reporter that requires a bounded queue. */
  static final class BoundedReporter extends Reporter implements
      org.apache.pekko.dispatch.RequiresMessageQueue<org.apache.pekko.dispatch.BoundedMessageQueueSemantics> {
    BoundedReporter(List<String> taken, java.util.concurrent.CountDownLatch released) {
      super(taken, released);
    }
  }

  private static void requiredQueue() throws Exception {
    String requirements = "pekko.actor.mailbox.requirements.\"org.apache.pekko.dispatch.";
    ActorSystem system = system("req",
        "small { " + BOUNDED_ONE + " }\n" + requirements + "BoundedMessageQueueSemantics\" = small");
    List<String> taken = new CopyOnWriteArrayList<>();
    List<String> dead = new CopyOnWriteArrayList<>();
    deadTexts(system, dead);
    java.util.concurrent.CountDownLatch released = new java.util.concurrent.CountDownLatch(1);
    Props bounded = Props.create(BoundedReporter.class, () -> new BoundedReporter(taken, released));
    overflow(system, "requires a bounded queue", bounded, taken, dead, released, "bounded");
    java.util.concurrent.CountDownLatch again = new java.util.concurrent.CountDownLatch(1);
    Props plain = Props.create(Reporter.class, () -> new Reporter(taken, again));
    overflow(system, "requires nothing", plain, taken, dead, again, "plain");
    terminate(system);
    try {
      terminate(system("req", requirements + "NoSuchSemantics\" = some-mailbox"));
      LOG.add("a missing class: created");
    } catch (Exception e) {
      LOG.add("a missing class: " + e.getClass().getSimpleName() + ": " + e.getMessage());
    }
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
