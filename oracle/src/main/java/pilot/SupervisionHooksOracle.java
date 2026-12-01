package pilot;

import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.apache.pekko.actor.AbstractActor;
import org.apache.pekko.actor.ActorContext;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.ChildRestartStats;
import org.apache.pekko.actor.DeathPactException;
import org.apache.pekko.actor.Kill;
import org.apache.pekko.actor.OneForOneStrategy;
import org.apache.pekko.actor.Props;
import org.apache.pekko.actor.SupervisorStrategy;
import org.apache.pekko.actor.Terminated;
import org.apache.pekko.event.Logging;
import org.apache.pekko.japi.pf.DeciderBuilder;
import scala.collection.Iterable;
import scala.concurrent.duration.Duration;

/** The extension points of a supervisor strategy, driven by {@link SupervisionOracle}. */
final class SupervisionHooksOracle {
  private SupervisionHooksOracle() {}

  private static final LinkedBlockingQueue<String> EVENTS = new LinkedBlockingQueue<>();
  private static final LinkedBlockingQueue<ActorRef> REFS = new LinkedBlockingQueue<>();

  static void run(String name, ActorSystem system, Consumer<String> log) throws Exception {
    switch (name) {
      case "hooks-sender" -> sender(system, log);
      case "hooks-order" -> order(system, log);
      case "hooks-death-pact" -> deathPact(system, log);
      case "hooks-similar-kid" -> similarKid(system, log);
      case "hooks-kid-during-restart" -> kidDuringRestart(system, log);
      case "hooks-escalate-and-throw" -> escalateAndThrow(system, log);
      case "hooks-restart-unsuspended" -> restartUnsuspended(system, log, false);
      case "hooks-restart-unsuspended-resume" -> restartUnsuspended(system, log, true);
      default -> throw new IllegalArgumentException("unknown scenario " + name);
    }
  }

  private static String next() throws Exception {
    String event = EVENTS.poll(10, TimeUnit.SECONDS);
    if (event == null) throw new IllegalStateException("no event");
    return event;
  }

  private static void take(Consumer<String> log, int count) throws Exception {
    for (int i = 0; i < count; i++) log.accept(next());
  }

  private static ActorRef born() throws Exception { return REFS.poll(10, TimeUnit.SECONDS); }

  private static String name(ActorRef actor) { return actor.path().name(); }

  private static scala.PartialFunction<Throwable, SupervisorStrategy.Directive> deciding(
      SupervisorStrategy.Directive directive) {
    return DeciderBuilder.matchAny(e -> directive).build();
  }

  static final class Worker extends AbstractActor {
    @Override public void preRestart(Throwable reason, Optional<Object> message) {}
    @Override public void postRestart(Throwable reason) { EVENTS.add(name(getSelf()) + " restarted"); }
    @Override public void postStop() { EVENTS.add(name(getSelf()) + " stopped"); }
    @Override public Receive createReceive() {
      return receiveBuilder()
          .matchEquals("ping", m -> EVENTS.add(name(getSelf()) + " pong"))
          .match(String.class, m -> { throw new IllegalStateException(m); })
          .build();
    }
  }

  static Props worker() { return Props.create(Worker.class, Worker::new); }

  record Spawn(Props props, String name) {}

  record Stop(ActorRef child) {}

  static class Boss extends AbstractActor {
    private final SupervisorStrategy strategy;
    private final List<String> names;
    Boss(SupervisorStrategy strategy, List<String> names) {
      this.strategy = strategy;
      this.names = names;
    }
    @Override public SupervisorStrategy supervisorStrategy() { return strategy; }
    @Override public void preStart() {
      for (String child : names) REFS.add(getContext().actorOf(worker(), child));
    }
    @Override public void postRestart(Throwable reason) { EVENTS.add(name(getSelf()) + " restarted"); }
    @Override public Receive createReceive() {
      return receiveBuilder()
          .match(Spawn.class, s -> REFS.add(getContext().actorOf(s.props(), s.name())))
          .match(Stop.class, s -> getContext().stop(s.child()))
          .match(String.class, m -> { throw new IllegalStateException(m); })
          .build();
    }
  }

  private static Props boss(SupervisorStrategy strategy, String... names) {
    List<String> children = Arrays.asList(names);
    return Props.create(Boss.class, () -> new Boss(strategy, children));
  }

  /** The decider reads {@code sender()} of the supervisor. */
  static final class SenderSeen extends AbstractActor {
    @Override public SupervisorStrategy supervisorStrategy() {
      return new OneForOneStrategy(DeciderBuilder.matchAny(e -> {
        EVENTS.add("decide " + name(getSender()) + " " + e.getClass().getName());
        return (SupervisorStrategy.Directive) SupervisorStrategy.stop();
      }).build());
    }
    @Override public void preStart() { REFS.add(getContext().actorOf(worker(), "child")); }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  private static void sender(ActorSystem system, Consumer<String> log) throws Exception {
    system.actorOf(Props.create(SenderSeen.class, SenderSeen::new), "boss");
    born().tell(Kill.getInstance(), ActorRef.noSender());
    take(log, 2);
  }

  private static void order(ActorSystem system, Consumer<String> log) throws Exception {
    SupervisorStrategy strategy = new OneForOneStrategy(1, Duration.Inf(),
        deciding((SupervisorStrategy.Directive) SupervisorStrategy.restart())) {
      @Override public boolean handleFailure(ActorContext context, ActorRef child, Throwable cause,
          ChildRestartStats stats, Iterable<ChildRestartStats> children) {
        EVENTS.add("handle " + name(child) + " " + cause.getClass().getName());
        return super.handleFailure(context, child, cause, stats, children);
      }
      @Override public void logFailure(ActorContext context, ActorRef child, Throwable cause,
          SupervisorStrategy.Directive decision) {
        EVENTS.add("log " + name(child) + " " + decision);
      }
      @Override public void processFailure(ActorContext context, boolean restart, ActorRef child, Throwable cause,
          ChildRestartStats stats, Iterable<ChildRestartStats> children) {
        EVENTS.add("process " + name(child) + " restart=" + restart + " of " + children.size());
        super.processFailure(context, restart, child, cause, stats, children);
        EVENTS.add("counted " + stats.maxNrOfRetriesCount());
      }
    };
    system.actorOf(boss(strategy, "a", "b"), "boss");
    ActorRef a = born();
    born();
    for (int i = 0; i < 2; i++) {
      a.tell("boom", ActorRef.noSender());
      take(log, 5);
    }
  }

  static final class EmptyWatcher extends AbstractActor {
    private final ActorRef target;
    EmptyWatcher(ActorRef target) { this.target = target; }
    @Override public void preStart() { getContext().watch(target); }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  static final class Monitor extends AbstractActor {
    private final ActorRef target;
    Monitor(ActorRef target) { this.target = target; }
    @Override public void preStart() { getContext().watch(target); }
    @Override public Receive createReceive() {
      return receiveBuilder().match(Terminated.class, t -> EVENTS.add("terminated " + name(t.actor()))).build();
    }
  }

  private static void deathPact(ActorSystem system, Consumer<String> log) throws Exception {
    SupervisorStrategy strategy = new OneForOneStrategy(SupervisorStrategy.defaultStrategy().decider()) {
      @Override public boolean handleFailure(ActorContext context, ActorRef child, Throwable cause,
          ChildRestartStats stats, Iterable<ChildRestartStats> children) {
        String dead = cause instanceof DeathPactException pact ? "Some(\"" + name(pact.dead()) + "\")" : "None";
        EVENTS.add("failed " + name(child) + " " + cause.getClass().getName() + " " + dead);
        return super.handleFailure(context, child, cause, stats, children);
      }
    };
    ActorRef boss = system.actorOf(boss(strategy, "failed"), "boss");
    ActorRef failed = born();
    boss.tell(new Spawn(Props.create(EmptyWatcher.class, () -> new EmptyWatcher(failed)), "brother"), ActorRef.noSender());
    ActorRef brother = born();
    system.actorOf(Props.create(Monitor.class, () -> new Monitor(brother)), "monitor");
    Thread.sleep(200); // the watches are registered before the kill
    failed.tell(Kill.getInstance(), ActorRef.noSender());
    int got = 0;
    while (got < 3) {
      String event = next();
      if (!event.endsWith("stopped")) {
        log.accept(event);
        got++;
      }
    }
  }

  static final class LogProbe extends AbstractActor {
    @Override public Receive createReceive() {
      return receiveBuilder()
          .match(Logging.Error.class, e -> {
            if (e.logSource().contains("/user/boss")) EVENTS.add("error " + e.message());
          })
          .build();
    }
  }

  private static void similarKid(ActorSystem system, Consumer<String> log) throws Exception {
    SupervisorStrategy strategy = new OneForOneStrategy(SupervisorStrategy.defaultStrategy().decider()) {
      @Override public void handleChildTerminated(ActorContext context, ActorRef child, Iterable<ActorRef> children) {
        int left = children.size();
        ActorRef kid = context.actorOf(Props.empty(), name(child));
        boolean green = !kid.equals(child) && kid.path().equals(child.path());
        EVENTS.add("similar kid green=" + green + " left=" + left);
      }
    };
    ActorRef boss = system.actorOf(boss(strategy, "robert"), "boss");
    ActorRef robert = born();
    ActorRef probe = system.actorOf(Props.create(LogProbe.class, LogProbe::new), "log");
    system.eventStream().subscribe(probe, Logging.Error.class);
    boss.tell(new Stop(robert), ActorRef.noSender());
    take(log, 2);
    system.stop(boss);
    log.accept(next());
  }

  private static void kidDuringRestart(ActorSystem system, Consumer<String> log) throws Exception {
    SupervisorStrategy strategy = new OneForOneStrategy(SupervisorStrategy.defaultStrategy().decider()) {
      @Override public void handleChildTerminated(ActorContext context, ActorRef child, Iterable<ActorRef> children) {
        if (name(child).equals("a")) {
          context.actorOf(worker(), "late");
          EVENTS.add("late created left=" + children.size());
        }
      }
    };
    ActorRef boss = system.actorOf(boss(strategy, "a"), "boss");
    born();
    boss.tell("fail", ActorRef.noSender());
    take(log, 4);
    system.actorSelection("/user/boss/late").tell("ping", ActorRef.noSender());
    take(log, 1);
  }

  static final class Grandparent extends AbstractActor {
    private final SupervisorStrategy inner;
    Grandparent(SupervisorStrategy inner) { this.inner = inner; }
    @Override public SupervisorStrategy supervisorStrategy() {
      return new OneForOneStrategy(DeciderBuilder.matchAny(e -> {
        EVENTS.add("grandparent " + e.getMessage());
        return (SupervisorStrategy.Directive) SupervisorStrategy.resume();
      }).build());
    }
    @Override public void preStart() { getContext().actorOf(boss(inner, "a", "b"), "boss"); }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  /** {@code restartChild(suspendFirst = false)} for a sibling that did not fail. */
  private static void restartUnsuspended(ActorSystem system, Consumer<String> log, boolean resume) throws Exception {
    SupervisorStrategy strategy = new OneForOneStrategy(DeciderBuilder.matchAny(e -> {
      if (e instanceof IllegalStateException) return (SupervisorStrategy.Directive) SupervisorStrategy.restart();
      EVENTS.add("decide " + e.getClass().getName() + " " + e.getMessage());
      if (resume && e instanceof AssertionError) return (SupervisorStrategy.Directive) SupervisorStrategy.resume();
      return (SupervisorStrategy.Directive) SupervisorStrategy.stop();
    }).build()) {
      @Override public void processFailure(ActorContext context, boolean restart, ActorRef child, Throwable cause,
          ChildRestartStats stats, Iterable<ChildRestartStats> children) {
        if (restart) restartChild(context.child("b").get(), cause, false);
        else context.stop(child);
      }
    };
    system.actorOf(boss(strategy, "a", "b"), "boss");
    ActorRef a = born();
    ActorRef b = born();
    a.tell("boom", ActorRef.noSender());
    if (resume) {
      take(log, 1);
      b.tell("ping", ActorRef.noSender());
    }
    take(log, 2);
  }

  private static void escalateAndThrow(ActorSystem system, Consumer<String> log) throws Exception {
    SupervisorStrategy strategy = new OneForOneStrategy(DeciderBuilder.matchAny(e -> {
      String message = e.getMessage();
      if (message.equals("resume")) return (SupervisorStrategy.Directive) SupervisorStrategy.resume();
      if (message.equals("escalate")) return (SupervisorStrategy.Directive) SupervisorStrategy.escalate();
      return (SupervisorStrategy.Directive) SupervisorStrategy.restart();
    }).build()) {
      @Override public boolean handleFailure(ActorContext context, ActorRef child, Throwable cause,
          ChildRestartStats stats, Iterable<ChildRestartStats> children) {
        if ("manual".equals(cause.getMessage())) {
          resumeChild(child, cause);
          return true;
        }
        return super.handleFailure(context, child, cause, stats, children);
      }
      @Override public void processFailure(ActorContext context, boolean restart, ActorRef child, Throwable cause,
          ChildRestartStats stats, Iterable<ChildRestartStats> children) {
        if ("hook".equals(cause.getMessage())) throw new IllegalStateException("process_failure failed");
        var all = children.iterator();
        while (all.hasNext()) {
          ActorRef each = all.next().child();
          restartChild(each, cause, !each.equals(child));
        }
      }
    };
    system.actorOf(Props.create(Grandparent.class, () -> new Grandparent(strategy)), "top");
    ActorRef a = born();
    ActorRef b = born();
    a.tell("boom", ActorRef.noSender());
    String[] restarted = {next(), next()};
    Arrays.sort(restarted);
    log.accept(restarted[0]);
    log.accept(restarted[1]);
    for (String resumed : new String[] {"resume", "manual"}) {
      a.tell(resumed, ActorRef.noSender());
      a.tell("ping", ActorRef.noSender());
      take(log, 1);
    }
    for (String told : new String[] {"escalate", "hook"}) {
      b.tell(told, ActorRef.noSender());
      take(log, 1);
    }
  }
}
