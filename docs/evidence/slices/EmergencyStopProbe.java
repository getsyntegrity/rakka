// Evidence probe, written by the independent review of 0215b899: can Pekko 2.0.0 reach "emergency stop"
// (dungeon/FaultHandling.scala:235-244) from an interrupted receive through public SPI? Not part of any build or gate.
// "p" throws InterruptedException with a terminated child "a" still listed: suspendChildren sends Suspend to it, which
// becomes a DeadLetter, and the user mailbox of a DeadLetter subscriber refuses it with a NoStackTrace exception whose
// getMessage throws. layers=1: the report of that send error succeeds. layers=2: the report fails too, so the send of
// Suspend throws inside handleInvokeFailure. (The PostRestartException of layers=1 is the probe's own: its postRestart
// asks for a child that is already gone.)
//
// Run from the repository root, with JDK 17, against the unmodified jars of the oracle:
//   mvn -f oracle/pom.xml package
//   javac -d /tmp/emergency-probe -cp "oracle/target/lib/*" docs/evidence/slices/EmergencyStopProbe.java
//   java -cp "/tmp/emergency-probe:oracle/target/lib/*" EmergencyStopProbe
//
// Observed (2026-11-28, 3 of 3 runs; an Error is "logSource | cause class | message", a stack trace follows the second):
//   layers=1: .../p/a | IllegalStateException   | swallowing exception during message send
//             .../p   | ActorInterruptedException | boom
//             .../p   | PostRestartException    | No value present
//   layers=2: .../p   | IllegalStateException   | emergency stop: exception in failure handling for class
//             java.lang.InterruptedException   (the only Error: no supervision decision is logged; the throw at
//             FaultHandling.scala:225 comes before the send of Failed at :228-233)
// It sleeps to order the steps: a probe, not a test.
import com.typesafe.config.Config;
import com.typesafe.config.ConfigFactory;
import java.util.List;
import java.util.concurrent.*;
import org.apache.pekko.actor.*;
import org.apache.pekko.dispatch.*;
import org.apache.pekko.event.Logging;
import org.apache.pekko.japi.pf.DeciderBuilder;
import scala.Option;

public final class EmergencyStopProbe {
  static volatile int layers;
  static final List<String> restarted = new CopyOnWriteArrayList<>();
  static volatile CountDownLatch aGone;

  static class Quiet extends RuntimeException implements scala.util.control.NoStackTrace {}
  static final class Unreadable extends Quiet {
    final int depth;
    Unreadable(int depth) { this.depth = depth; }
    @Override public String getMessage() {
      if (depth > 1) throw new Unreadable(depth - 1);
      throw new IllegalStateException("unreportable");
    }
    @Override public String toString() { return "Unreadable"; }
  }

  public static final class Queue implements MessageQueue {
    private final ConcurrentLinkedQueue<Envelope> q = new ConcurrentLinkedQueue<>();
    public void enqueue(ActorRef receiver, Envelope e) {
      if (e.message() instanceof DeadLetter d && d.recipient().path().name().equals("a")) throw new Unreadable(layers);
      q.add(e);
    }
    public Envelope dequeue() { return q.poll(); }
    public int numberOfMessages() { return q.size(); }
    public boolean hasMessages() { return !q.isEmpty(); }
    public void cleanUp(ActorRef owner, MessageQueue deadLetters) {}
  }

  public static final class Refusing implements MailboxType {
    public Refusing(ActorSystem.Settings s, Config c) {}
    public MessageQueue create(Option<ActorRef> owner, Option<ActorSystem> system) { return new Queue(); }
  }

  public static final class Ignores extends AbstractActor {
    @Override public Receive createReceive() { return receiveBuilder().matchAny(m -> {}).build(); }
  }

  public static final class Mourner extends AbstractActor {
    @Override public Receive createReceive() {
      return receiveBuilder()
          .match(ActorRef.class, r -> { getContext().watch(r); getSender().tell("watching", getSelf()); })
          .match(Terminated.class, t -> aGone.countDown()).build();
    }
  }

  public static final class Child extends AbstractActor {
    @Override public void postRestart(Throwable reason) { restarted.add(getSelf().path().name()); }
    @Override public Receive createReceive() { return receiveBuilder().build(); }
  }

  public static final class Parent extends AbstractActor {
    @Override public void preStart() {
      for (String n : new String[] {"a", "b"}) getContext().actorOf(Props.create(Child.class), n);
    }
    @Override public void preRestart(Throwable reason, java.util.Optional<Object> m) {}
    @Override public void postRestart(Throwable reason) throws Exception {
      getContext().stop(getContext().findChild("a").get());
      if (!aGone.await(5, TimeUnit.SECONDS)) System.out.println("  (a not gone)");
    }
    @Override public Receive createReceive() {
      return receiveBuilder()
          .match(ActorRef.class, mourner -> mourner.tell(getContext().findChild("a").get(), getSender()))
          .matchEquals("boom", m -> { getContext().stop(getContext().findChild("a").get()); aGone.await(5, TimeUnit.SECONDS); throw new InterruptedException("boom"); }).build();
    }
  }

  public static final class Errors extends AbstractActor {
    private final List<String> seen;
    Errors(List<String> seen) { this.seen = seen; }
    @Override public Receive createReceive() {
      return receiveBuilder().match(Logging.Error.class, e ->
          seen.add(e.logSource() + " | " + e.cause().getClass().getSimpleName() + " | "
              + String.valueOf(e.message()).replaceAll("#-?\\d+", "#uid"))).build();
    }
  }

  public static void main(String[] args) throws Exception {
    for (int n = 1; n <= 2; n++) {
      layers = n;
      restarted.clear();
      aGone = new CountDownLatch(1);
      ActorSystem system = ActorSystem.create("probe", ConfigFactory.parseString(
          "pekko.loglevel = OFF\npekko.stdout-loglevel = OFF\nrefusing { mailbox-type = \"EmergencyStopProbe$Refusing\" }\n"));
      List<String> seen = new CopyOnWriteArrayList<>();
      ActorRef errors = system.actorOf(Props.create(Errors.class, () -> new Errors(seen)));
      system.eventStream().subscribe(errors, Logging.Error.class);
      ActorRef refusing = system.actorOf(Props.create(Ignores.class).withMailbox("refusing"));
      system.eventStream().subscribe(refusing, DeadLetter.class);
      ActorRef mourner = system.actorOf(Props.create(Mourner.class));
      ActorRef p = system.actorOf(Props.create(Parent.class), "p");
      org.apache.pekko.pattern.Patterns.ask(p, mourner, java.time.Duration.ofSeconds(5)).toCompletableFuture().get();
      p.tell("boom", ActorRef.noSender()); // interrupted receive with a dead, still listed child
      Thread.sleep(1500);
      System.out.println("layers=" + n + ":");
      for (String line : seen) System.out.println("  " + line);
      System.out.println("  restarted: " + restarted);
      System.out.println("  p terminated: " + p.isTerminated()); system.terminate();
      try { system.getWhenTerminated().toCompletableFuture().get(5, TimeUnit.SECONDS); }
      catch (TimeoutException stuck) { System.out.println("  (termination timed out)"); }
    }
    System.exit(0);
  }
}
