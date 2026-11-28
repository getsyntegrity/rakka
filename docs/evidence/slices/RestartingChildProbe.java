// Evidence probe: can Pekko 2.0.0 publish Error "restarting <child>" (FaultHandling.scala:293-297) through public SPIs?
// Not part of any build or gate. It does: a public executor throws, from the child's restart send, a NoStackTrace
// exception whose getMessage throws (Dispatch.scala:143-146), so the report of the send error itself fails.
//
// Run from the repository root, with JDK 17, against the unmodified jars of the oracle:
//   mvn -f oracle/pom.xml package
//   javac -d /tmp/e1-probe -cp "oracle/target/lib/*" docs/evidence/slices/RestartingChildProbe.java
//   java -cp "/tmp/e1-probe:oracle/target/lib/*" RestartingChildProbe runtime interrupted no-stack-trace unreadable
//
// Observed (2026-11-28; the last line in 11 of 11 runs):
//   runtime:        .../g/p/child | IllegalStateException | swallowing exception during message send
//   interrupted:    .../g/p/child | InterruptedException  | interrupted during message send
//   no-stack-trace: .../g/p/child | Quiet                 | swallowing exception during message send: quiet
//   unreadable:     .../g/p       | IllegalStateException | restarting Actor[pekko://probe/user/g/p/child#uid]
// Every run also prints the parent's own failure first, and ends with "(termination timed out)".
// It sleeps to order the steps: a probe, not a test.
import com.typesafe.config.Config;
import com.typesafe.config.ConfigFactory;
import java.util.List;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;
import org.apache.pekko.actor.*;
import org.apache.pekko.dispatch.*;
import org.apache.pekko.event.Logging;
import org.apache.pekko.japi.pf.DeciderBuilder;

public final class RestartingChildProbe {
  static final AtomicBoolean armed = new AtomicBoolean();
  static volatile String kind;

  /** A user exception mixing in the public trait `scala.util.control.NoStackTrace`. */
  static class Quiet extends RuntimeException implements scala.util.control.NoStackTrace {
    Quiet() { super("quiet"); }
  }

  /** The same, whose `getMessage` throws. `Dispatch.handleException` calls it to build its report (Dispatch.scala:143-146). */
  static final class QuietAndUnreadable extends Quiet {
    @Override public String getMessage() { throw new IllegalStateException("getMessage"); }
    @Override public String toString() { return "QuietAndUnreadable"; }
  }

  @SuppressWarnings("unchecked")
  static <T extends Throwable> void sneaky(Throwable t) throws T { throw (T) t; }

  /** A public `ExecutorServiceConfigurator`: one `execute` throws once armed. */
  public static final class Configurator extends ExecutorServiceConfigurator {
    public Configurator(Config config, DispatcherPrerequisites prerequisites) { super(config, prerequisites); }
    @Override public ExecutorServiceFactory createExecutorServiceFactory(String id, ThreadFactory threadFactory) {
      return () -> new ThreadPoolExecutor(1, 1, 0, TimeUnit.SECONDS, new LinkedBlockingQueue<>(), threadFactory) {
        @Override public void execute(Runnable command) {
          if (armed.compareAndSet(true, false)) {
            switch (kind) {
              case "runtime" -> throw new IllegalStateException("execute");
              case "interrupted" -> RestartingChildProbe.<RuntimeException>sneaky(new InterruptedException("execute"));
              case "no-stack-trace" -> throw new Quiet();
              case "unreadable" -> throw new QuietAndUnreadable();
              default -> throw new IllegalArgumentException(kind);
            }
          }
          super.execute(command);
        }
      };
    }
  }

  public static final class Child extends AbstractActor {
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  /** Keeps its child across the restart; arms the executor after the new instance is up, before the survivors restart. */
  public static final class Parent extends AbstractActor {
    @Override public void preStart() {
      getContext().actorOf(Props.create(Child.class).withDispatcher("probe-dispatcher"), "child");
    }
    @Override public void preRestart(Throwable reason, java.util.Optional<Object> message) {}
    @Override public void postRestart(Throwable reason) throws Exception {
      Thread.sleep(300); // lets the child finish its Suspend turn, so that its restart has to schedule it
      armed.set(true);
    }
    @Override public Receive createReceive() {
      return receiveBuilder().matchEquals("fail", m -> { throw new IllegalStateException("parent"); }).build();
    }
  }

  public static final class Grandparent extends AbstractActor {
    @Override public SupervisorStrategy supervisorStrategy() {
      return new OneForOneStrategy(-1, scala.concurrent.duration.Duration.Inf(),
          DeciderBuilder.matchAny(e -> (SupervisorStrategy.Directive) SupervisorStrategy.restart()).build());
    }
    @Override public Receive createReceive() {
      return receiveBuilder().matchEquals("make", m -> getSender().tell(getContext().actorOf(Props.create(Parent.class), "p"), getSelf())).build();
    }
  }

  public static final class Errors extends AbstractActor {
    private final List<String> seen;
    Errors(List<String> seen) { this.seen = seen; }
    @Override public Receive createReceive() {
      return receiveBuilder().match(Logging.Error.class, e -> {
        String cause;
        try { cause = e.cause().getClass().getSimpleName(); } catch (Throwable t) { cause = "?"; }
        seen.add(e.logSource() + " | " + cause + " | " + String.valueOf(e.message()).replaceAll("#-?\\d+", "#uid"));
      }).build();
    }
  }

  public static void main(String[] args) throws Exception {
    for (String each : args) {
      kind = each;
      armed.set(false);
      ActorSystem system = ActorSystem.create("probe", ConfigFactory.parseString(
          "pekko.loglevel = OFF\npekko.stdout-loglevel = OFF\n"
              + "probe-dispatcher { type = Dispatcher, executor = \"RestartingChildProbe$Configurator\" }\n"));
      List<String> seen = new CopyOnWriteArrayList<>();
      ActorRef errors = system.actorOf(Props.create(Errors.class, () -> new Errors(seen)));
      system.eventStream().subscribe(errors, Logging.Error.class);
      ActorRef g = system.actorOf(Props.create(Grandparent.class), "g");
      ActorRef p = (ActorRef) org.apache.pekko.pattern.Patterns.ask(g, "make", java.time.Duration.ofSeconds(5)).toCompletableFuture().get();
      Thread.sleep(300);
      p.tell("fail", ActorRef.noSender());
      Thread.sleep(1500);
      System.out.println(each + ":");
      for (String line : seen) System.out.println("  " + line);
      system.terminate();
      try { system.getWhenTerminated().toCompletableFuture().get(5, TimeUnit.SECONDS); } catch (TimeoutException stuck) { System.out.println("  (termination timed out)"); }
    }
    System.exit(0);
  }
}
