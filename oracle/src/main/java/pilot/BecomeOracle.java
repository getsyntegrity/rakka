package pilot;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.apache.pekko.actor.AbstractActor;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.OneForOneStrategy;
import org.apache.pekko.actor.Props;
import org.apache.pekko.actor.SupervisorStrategy;
import org.apache.pekko.actor.Terminated;
import org.apache.pekko.actor.UnhandledMessage;
import org.apache.pekko.japi.pf.DeciderBuilder;

/**
 * `context.become` / `context.unbecome` (AC-CELL-005). stdin is `<resume|restart>;<constructor commands>;<messages>`, each list
 * separated by commas. A command is `set <tag>`, `push <tag>`, `unbecome` or `fail`; every behavior answers `<tag>:<message>`
 * and obeys the message, except `unknown`, which it leaves unhandled. `receive` is `receive<n>` for the n-th instance. A
 * constructor command prefixed `again ` is obeyed only from the second instance on. The command `stop` stops the actor. A
 * fourth field `hooks` (AC-CELL-022) also records every `around*` method, hook and `unhandled` call.
 */
final class BecomeOracle {
  private BecomeOracle() {}

  private static final List<String> LOG = new ArrayList<>();
  private static final List<String> UNHANDLED = new ArrayList<>();

  private static int instances = 0;
  private static boolean hooks = false;

  private static synchronized void log(String line) { LOG.add(line); }

  static final class Hot extends AbstractActor {
    private final int instance = ++instances; // 1 for the first instance, 2 for the one of the first restart

    Hot(List<String> constructor) {
      for (String command : constructor) {
        if (!command.startsWith("again ")) obey(command);
        else if (instance > 1) obey(command.substring("again ".length()));
      }
    }

    private void obey(String command) {
      String[] words = command.split(" ", 2);
      switch (words[0]) {
        case "set" -> getContext().become(tagged(words[1]));
        case "push" -> getContext().become(tagged(words[1]), false);
        case "unbecome" -> getContext().unbecome();
        case "fail" -> throw new IllegalStateException("buh");
        case "stop" -> getContext().stop(getSelf());
        default -> {}
      }
    }

    private scala.PartialFunction<Object, scala.runtime.BoxedUnit> tagged(String tag) {
      return receiveBuilder().match(String.class, m -> !m.equals("unknown"), m -> answer(tag, m)).build().onMessage();
    }

    private void hook(String line) { if (hooks) log(line); }

    @Override public void aroundReceive(scala.PartialFunction<Object, scala.runtime.BoxedUnit> receive, Object message) {
      hook("before:" + message);
      super.aroundReceive(receive, message);
      hook("after:" + message);
    }

    @Override public void aroundPreStart() { hook("around-pre-start"); super.aroundPreStart(); }
    @Override public void aroundPostStop() { hook("around-post-stop"); super.aroundPostStop(); }
    @Override public void aroundPreRestart(Throwable reason, scala.Option<Object> message) {
      hook("around-pre-restart:" + (message.isDefined() ? message.get() : "none"));
      super.aroundPreRestart(reason, message);
    }
    @Override public void aroundPostRestart(Throwable reason) { hook("around-post-restart"); super.aroundPostRestart(reason); }
    @Override public void preStart() { hook("pre-start"); }
    @Override public void postStop() { hook("post-stop"); }
    @Override public void preRestart(Throwable reason, java.util.Optional<Object> message) { hook("pre-restart"); }
    @Override public void postRestart(Throwable reason) { hook("post-restart"); }
    @Override public void unhandled(Object message) { hook("unhandled:" + message); super.unhandled(message); }

    private void answer(String tag, String message) {
      log(tag + ":" + message);
      obey(message);
    }

    @Override public Receive createReceive() {
      return receiveBuilder().match(String.class, m -> answer("receive" + instance, m)).build();
    }
  }

  static final class Parent extends AbstractActor {
    private final boolean resume;
    private final CountDownLatch ended;

    Parent(boolean resume, List<String> constructor, List<String> messages, CountDownLatch ended) {
      this.resume = resume;
      this.ended = ended;
      ActorRef child = getContext().actorOf(Props.create(Hot.class, () -> new Hot(constructor)), "hot");
      getContext().watch(child);
      messages.forEach(m -> child.tell(m, getSelf()));
      child.tell("done", getSelf());
    }

    @Override public SupervisorStrategy supervisorStrategy() {
      return new OneForOneStrategy(3, scala.concurrent.duration.Duration.create(60, TimeUnit.SECONDS), false, DeciderBuilder.matchAny(e -> {
        if (e instanceof org.apache.pekko.actor.ActorInitializationException) {
          log("failed:" + e.getClass().getSimpleName() + ":" + e.getCause().getMessage());
          return SupervisorStrategy.stop();
        }
        log("failed:" + e.getClass().getSimpleName());
        return resume ? SupervisorStrategy.resume() : SupervisorStrategy.restart();
      }).build());
    }

    @Override public Receive createReceive() {
      return receiveBuilder().match(Terminated.class, t -> ended.countDown()).matchAny(m -> {}).build();
    }
  }

  /** Records the unhandled messages, and `end`, which the harness tells it after the last of them was published. */
  static final class Unhandled extends AbstractActor {
    private final CountDownLatch ended;

    Unhandled(CountDownLatch ended) { this.ended = ended; }

    @Override public Receive createReceive() {
      return receiveBuilder()
          .match(UnhandledMessage.class, u -> UNHANDLED.add(String.valueOf(u.message())))
          .matchEquals("end", m -> ended.countDown())
          .build();
    }
  }

  private static List<String> list(String field) {
    return field.isEmpty() ? List.of() : List.of(field.split(","));
  }

  private static String array(List<String> items) {
    return "[" + String.join(",", items.stream().map(Cli.Json::str).toList()) + "]";
  }

  static String run(String input) throws Exception {
    String[] fields = input.strip().split(";", -1);
    hooks = fields.length > 3 && fields[3].equals("hooks");
    ActorSystem system = ActorSystem.create("sys", com.typesafe.config.ConfigFactory.parseString("pekko.loglevel = OFF\npekko.stdout-loglevel = OFF"));
    try {
      CountDownLatch finished = new CountDownLatch(1), drained = new CountDownLatch(1);
      ActorRef listener = system.actorOf(Props.create(Unhandled.class, () -> new Unhandled(drained)), "unhandled");
      system.eventStream().subscribe(listener, UnhandledMessage.class);
      // the actor answers `done` or terminates; either ends the run
      boolean[] done = {false};
      List<String> constructor = list(fields[1]);
      system.actorOf(Props.create(Parent.class, () -> new Parent(fields[0].equals("resume"), constructor, list(fields[2]), finished)), "p");
      long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
      while (!done[0] && finished.getCount() > 0 && System.nanoTime() < deadline) {
        synchronized (BecomeOracle.class) { done[0] = LOG.stream().anyMatch(l -> l.endsWith(":done")); }
        Thread.sleep(5);
      }
      if (!done[0] && finished.getCount() > 0) throw new IllegalStateException("neither done nor terminated");
      listener.tell("end", ActorRef.noSender());
      if (!drained.await(10, TimeUnit.SECONDS)) throw new IllegalStateException("the listener did not end");
      synchronized (BecomeOracle.class) {
        return "{\"log\":" + array(LOG) + ",\"unhandled\":" + array(UNHANDLED) + "}";
      }
    } finally {
      system.terminate();
    }
  }
}
