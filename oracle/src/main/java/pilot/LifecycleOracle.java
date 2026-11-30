package pilot;

import com.typesafe.config.ConfigFactory;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.apache.pekko.actor.AbstractActor;
import org.apache.pekko.actor.AbstractActor.Receive;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.ExtendedActorSystem;
import org.apache.pekko.actor.Identify;
import org.apache.pekko.actor.OneForOneStrategy;
import org.apache.pekko.actor.PoisonPill;
import org.apache.pekko.actor.Props;
import org.apache.pekko.actor.SupervisorStrategy;
import org.apache.pekko.actor.Terminated;
import org.apache.pekko.actor.UnhandledMessage;
import org.apache.pekko.event.Logging;
import org.apache.pekko.japi.pf.DeciderBuilder;
import org.apache.pekko.pattern.Patterns;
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
        ConfigFactory.parseString("pekko.stdout-loglevel = OFF\npekko.loglevel = OFF\n"
            + "pekko.actor.deployment.\"/deployed\".mailbox = missing-mailbox").withFallback(ConfigFactory.load()));
    switch (name) {
      case "callbacks-order" -> callbacksOrder(system);
      case "callbacks-rejected" -> callbacksRejected(system);
      case "callbacks-failing" -> callbacksFailing(system);
      case "callbacks-during-terminate" -> callbacksDuringTerminate(system);
      case "callbacks-dispatcher" -> callbacksDispatcher(system);
      case "behaviors-handled" -> behaviorsHandled(system);
      case "behaviors-death-pact" -> behaviorsDeathPact(system);
      case "behaviors-post-stop" -> behaviorsPostStop(system);
      case "context-accessors" -> contextAccessors(system);
      case "context-task-failure" -> contextTaskFailure(system);
      case "system-actor-of" -> systemActorOf(system);
      case "system-actor-order" -> systemActorOrder(system);
      case "props-released" -> propsReleased(system);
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

  private static void callbacksDispatcher(ActorSystem system) throws Exception {
    system.registerOnTermination((Runnable) () -> {
      try {
        CountDownLatch ran = new CountDownLatch(1);
        system.dispatcher().execute(ran::countDown);
        log("task ran=" + ran.await(5, TimeUnit.SECONDS));
        org.apache.pekko.actor.Cancellable send = system.scheduler().scheduleOnce(
            Duration.create(1, TimeUnit.MILLISECONDS), system.deadLetters(), "late", system.dispatcher(),
            ActorRef.noSender());
        Thread.sleep(300);
        log("scheduled send fired=" + !send.cancel());
      } catch (InterruptedException e) {
        throw new IllegalStateException(e);
      }
    });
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

  private static void await(CountDownLatch latch) throws Exception {
    if (!latch.await(10, TimeUnit.SECONDS)) throw new IllegalStateException("timed out");
  }

  /** Records what an event stream subscriber gets, one latch count per event. */
  static final class Heard extends AbstractActor {
    private final CountDownLatch heard;
    Heard(CountDownLatch heard) { this.heard = heard; }
    @Override public Receive createReceive() {
      return receiveBuilder()
          .match(UnhandledMessage.class, e -> { log("unhandled " + e.getMessage()); heard.countDown(); })
          .match(Logging.Error.class, e -> {
            log("error source=" + e.logSource().replaceAll(".*/user/", "/user/") + " message=" + e.message());
            heard.countDown();
          })
          .build();
    }
  }

  private static ActorRef subscribe(ActorSystem system, Class<?> channel, CountDownLatch heard) {
    ActorRef listener = system.actorOf(Props.create(Heard.class, () -> new Heard(heard)), "heard");
    system.eventStream().subscribe(listener, channel);
    return listener;
  }

  static final class Switching extends AbstractActor {
    @Override public Receive createReceive() {
      return receiveBuilder().match(String.class, m -> {
        switch (m) {
          case "empty" -> getContext().become(org.apache.pekko.actor.Actor.emptyBehavior$.MODULE$);
          case "ignore" -> getContext().become(org.apache.pekko.actor.Actor.ignoringBehavior$.MODULE$);
          default -> log("received " + m);
        }
      }).build();
    }
  }

  private static void behaviorsHandled(ActorSystem system) throws Exception {
    log("empty isDefinedAt=" + org.apache.pekko.actor.Actor.emptyBehavior$.MODULE$.isDefinedAt("x"));
    log("ignoring isDefinedAt=" + org.apache.pekko.actor.Actor.ignoringBehavior$.MODULE$.isDefinedAt("x"));
    CountDownLatch first = new CountDownLatch(1);
    CountDownLatch all = new CountDownLatch(2);
    CountDownLatch both = new CountDownLatch(1) {
      @Override public void countDown() { first.countDown(); all.countDown(); }
    };
    subscribe(system, UnhandledMessage.class, both);
    ActorRef emptied = system.actorOf(Props.create(Switching.class, Switching::new));
    for (String m : new String[] {"a", "empty", "b"}) emptied.tell(m, ActorRef.noSender());
    await(first);
    ActorRef ignoring = system.actorOf(Props.create(Switching.class, Switching::new));
    for (String m : new String[] {"ignore", "c", "empty"}) ignoring.tell(m, ActorRef.noSender());
    Await.result(Patterns.ask(ignoring, new Identify(1), 10000), wait10());
    emptied.tell("sentinel", ActorRef.noSender());
    await(all);
  }

  /** Watches a child, switches to a behavior and stops the child. */
  static final class Watcher extends AbstractActor {
    private final scala.PartialFunction<Object, scala.runtime.BoxedUnit> behavior;
    private final CountDownLatch done;
    Watcher(scala.PartialFunction<Object, scala.runtime.BoxedUnit> behavior, CountDownLatch done) {
      this.behavior = behavior;
      this.done = done;
    }
    @Override public void preStart() {
      ActorRef kid = getContext().actorOf(Props.create(Switching.class, Switching::new), "kid");
      getContext().watch(kid);
      getContext().become(behavior);
      getContext().stop(kid);
    }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
    @Override public void aroundReceive(scala.PartialFunction<Object, scala.runtime.BoxedUnit> receive, Object msg) {
      if (msg instanceof org.apache.pekko.actor.Terminated t) {
        log(getSelf().path().name() + " got Terminated of " + t.actor().path().name());
        super.aroundReceive(receive, msg);
        log(getSelf().path().name() + " went on");
        done.countDown();
      } else {
        super.aroundReceive(receive, msg);
      }
    }
  }

  static final class Supervising extends AbstractActor {
    private final CountDownLatch emptyFailed;
    private final CountDownLatch ignoringDone;
    Supervising(CountDownLatch emptyFailed, CountDownLatch ignoringDone) {
      this.emptyFailed = emptyFailed;
      this.ignoringDone = ignoringDone;
    }
    @Override public SupervisorStrategy supervisorStrategy() {
      return new OneForOneStrategy(false, DeciderBuilder.matchAny(cause -> {
        log("child failed " + cause.getClass().getName());
        emptyFailed.countDown();
        return SupervisorStrategy.stop();
      }).build());
    }
    @Override public void preStart() {
      getContext().actorOf(Props.create(Watcher.class,
          () -> new Watcher(org.apache.pekko.actor.Actor.emptyBehavior$.MODULE$, emptyFailed)), "empty");
    }
    @Override public Receive createReceive() {
      return receiveBuilder().matchEquals("ignoring", m -> getContext().actorOf(Props.create(Watcher.class,
          () -> new Watcher(org.apache.pekko.actor.Actor.ignoringBehavior$.MODULE$, ignoringDone)), "ignoring")).build();
    }
  }

  private static void behaviorsDeathPact(ActorSystem system) throws Exception {
    CountDownLatch emptyFailed = new CountDownLatch(1);
    CountDownLatch ignoringDone = new CountDownLatch(1);
    ActorRef parent = system.actorOf(Props.create(Supervising.class,
        () -> new Supervising(emptyFailed, ignoringDone)), "parent");
    await(emptyFailed);
    parent.tell("ignoring", ActorRef.noSender());
    await(ignoringDone);
  }

  static final class FailingStop extends AbstractActor {
    @Override public Receive createReceive() { return AbstractActor.emptyBehavior(); }
    @Override public void postStop() { throw new IllegalStateException("hurrah"); }
  }

  private static void behaviorsPostStop(ActorSystem system) throws Exception {
    CountDownLatch heard = new CountDownLatch(1);
    subscribe(system, Logging.Error.class, heard);
    ActorRef actor = system.actorOf(Props.create(FailingStop.class, FailingStop::new), "failing");
    actor.tell(PoisonPill.getInstance(), ActorRef.noSender());
    await(heard);
    log("stopped=" + Patterns.gracefulStop(actor, java.time.Duration.ofSeconds(10)).toCompletableFuture().get());
  }

  static final class Reports extends AbstractActor {
    private final CountDownLatch tasks;
    Reports(CountDownLatch tasks) { this.tasks = tasks; }
    @Override public void preStart() {
      String name = getSelf().path().name();
      log(getContext().getSelf().path().toStringWithoutAddress() + " parent="
          + getContext().getParent().path().toStringWithoutAddress() + " system=" + getContext().getSystem().name());
      if (name.equals("first")) {
        ActorRef again = getContext().actorOf(getContext().props(), "again");
        log("children=" + getContext().getChildren().iterator().next().path().name()
            + " child=" + getContext().findChild("again").map(again::equals).orElse(false)
            + " missing=" + getContext().findChild("missing").isPresent());
      }
      getContext().getDispatcher().execute(() -> {
        log(name + " task on default="
            + Thread.currentThread().getName().startsWith("lc-pekko.actor.default-dispatcher-"));
        tasks.countDown();
      });
    }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  private static void contextAccessors(ActorSystem system) throws Exception {
    CountDownLatch tasks = new CountDownLatch(2);
    system.actorOf(Props.create(Reports.class, () -> new Reports(tasks)), "first");
    await(tasks);
    synchronized (LifecycleOracle.class) { java.util.Collections.sort(LOG); }
  }

  private static void contextTaskFailure(ActorSystem system) throws Exception {
    CountDownLatch heard = new CountDownLatch(1);
    subscribe(system, Logging.Error.class, heard);
    system.dispatcher().execute(() -> { throw new IllegalStateException("boom"); });
    await(heard);
    CountDownLatch ran = new CountDownLatch(1);
    system.dispatcher().execute(ran::countDown);
    await(ran);
    log("still running tasks");
  }

  static final class Stops extends AbstractActor {
    private final CountDownLatch stopped;
    Stops(CountDownLatch stopped) { this.stopped = stopped; }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
    @Override public void postStop() {
      log("stopped " + getSelf().path().toStringWithoutAddress());
      stopped.countDown();
    }
  }

  private static Props stops(CountDownLatch stopped) {
    return Props.create(Stops.class, () -> new Stops(stopped));
  }

  private static void make(ExtendedActorSystem system, String name) {
    try {
      ActorRef actor = system.systemActorOf(stops(new CountDownLatch(1)), name);
      log("made " + actor.path().toStringWithoutAddress() + " under system guardian="
          + actor.path().parent().equals(system.systemGuardian().path()));
    } catch (Exception e) {
      log("[" + name + "] " + e.getClass().getName() + ": " + e.getMessage().replaceAll("#-?[0-9]+", ""));
    }
  }

  private static void systemActorOf(ActorSystem system) throws Exception {
    ExtendedActorSystem extended = (ExtendedActorSystem) system;
    for (String name : new String[] {"mine", "mine", "", "a/b", "deployed"}) make(extended, name);
    system.terminate();
    awaitEnd(system);
    make(extended, "late");
  }

  private static void systemActorOrder(ActorSystem system) throws Exception {
    CountDownLatch stopped = new CountDownLatch(1);
    ExtendedActorSystem extended = (ExtendedActorSystem) system;
    ActorRef first = extended.systemActorOf(stops(stopped), "alone");
    system.stop(first);
    await(stopped);
    extended.systemActorOf(stops(new CountDownLatch(1)), "last");
    system.actorOf(stops(new CountDownLatch(1)), "first");
    system.terminate();
    awaitEnd(system);
  }

  private static void propsReleased(ActorSystem system) throws Exception {
    Props props = stops(new CountDownLatch(2));
    ActorRef actor = system.actorOf(props, "holder");
    Await.result(Patterns.ask(actor, new Identify(1), 10000), wait10());
    org.apache.pekko.actor.ActorRefWithCell cell = (org.apache.pekko.actor.ActorRefWithCell) actor;
    log("retained while running=" + (cell.underlying().props() == props));
    log("stopped=" + Patterns.gracefulStop(actor, java.time.Duration.ofSeconds(10)).toCompletableFuture().get());
    // the fields are cleared after the watchers were told (LocalActorRefProviderSpec.scala:121-127)
    for (int i = 0; i < 1000 && cell.underlying().props() == props; i++) Thread.sleep(5);
    log("released=" + (cell.underlying().props() != props));
  }
}
