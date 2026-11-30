package pilot;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.apache.pekko.actor.AbstractActor;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.AllDeadLetters;
import org.apache.pekko.actor.DeadLetter;
import org.apache.pekko.actor.Dropped;
import org.apache.pekko.actor.Props;
import org.apache.pekko.util.MessageBufferMap;

/**
 * What {@code MessageBufferMap.drop(id, reason, ref)} delivers (AC-UTIL-010): to {@code deadLetters}, as seen by the
 * subscribers of the event stream, and to an ordinary actor. Two messages are buffered, one without a sender.
 */
final class MessageBufferDropOracle {
  private MessageBufferDropOracle() {}

  static String toDeadLetters() throws Exception {
    return deliver(system -> system.deadLetters(), "DeadLetter", "AllDeadLetters");
  }

  static String toAnActor() throws Exception {
    return deliver(null, "target");
  }

  private interface Destination {
    ActorRef of(ActorSystem system);
  }

  /** The listeners named after a channel subscribe to it; {@code target} is the destination itself. */
  private static String deliver(Destination destination, String... names) throws Exception {
    ActorSystem system = ActorSystem.create("mb", com.typesafe.config.ConfigFactory.parseString(
        "pekko.loglevel = OFF, pekko.stdout-loglevel = OFF, pekko.log-dead-letters = off"));
    try {
      List<LinkedBlockingQueue<String>> queues = new ArrayList<>();
      ActorRef target = null;
      for (String name : names) {
        LinkedBlockingQueue<String> queue = new LinkedBlockingQueue<>();
        queues.add(queue);
        ActorRef listener = system.actorOf(Props.create(Listener.class, () -> new Listener(queue)), name);
        if (name.equals("target")) target = listener;
        else system.eventStream().subscribe(listener, name.equals("DeadLetter") ? DeadLetter.class : AllDeadLetters.class);
      }
      MessageBufferMap<String> map = new MessageBufferMap<>();
      map.append("id", "m1", null);
      map.append("id", "m2", system.deadLetters());
      ActorRef to = destination == null ? target : destination.of(system);
      StringBuilder line = new StringBuilder("dropped=" + map.drop("id", "why", to) + " ids=" + map.size());
      to.tell("last-message", ActorRef.noSender());
      for (int i = 0; i < names.length; i++) {
        line.append("; ").append(names[i]).append(':');
        String seen;
        do {
          seen = queues.get(i).poll(10, TimeUnit.SECONDS);
          if (seen == null) throw new IllegalStateException("nothing more for " + names[i]);
          line.append(' ').append(seen);
        } while (!seen.contains("last-message"));
      }
      return line.toString();
    } finally {
      system.terminate();
      system.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS);
    }
  }

  private static String show(Object value, ActorSystem system) {
    if (value == null) return "noSender";
    if (value instanceof ActorRef ref) return ref.equals(system.deadLetters()) ? "deadLetters" : ref.path().name();
    if (value instanceof DeadLetter letter)
      return "DeadLetter(" + show(letter.message(), system) + "," + show(letter.sender(), system) + ","
          + show(letter.recipient(), system) + ")";
    if (value instanceof Dropped dropped)
      return "Dropped(" + show(dropped.message(), system) + "," + dropped.reason() + "," + show(dropped.sender(), system) + ","
          + show(dropped.recipient(), system) + ")";
    return value.toString();
  }

  static final class Listener extends AbstractActor {
    private final LinkedBlockingQueue<String> seen;

    Listener(LinkedBlockingQueue<String> seen) {
      this.seen = seen;
    }

    @Override
    public Receive createReceive() {
      return receiveBuilder()
          .matchAny(message -> seen.add(show(message, getContext().getSystem()) + " from "
              + show(getSender(), getContext().getSystem())))
          .build();
    }
  }
}
