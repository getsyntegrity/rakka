package pilot;

import com.typesafe.config.Config;
import java.util.concurrent.ConcurrentLinkedQueue;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.DeadLetter;
import org.apache.pekko.dispatch.Envelope;
import org.apache.pekko.dispatch.MailboxType;
import org.apache.pekko.dispatch.MessageQueue;
import scala.Option;
import scala.util.control.NoStackTrace;

/** The mailbox of the `refusing-dead-letters` subscriber: it refuses the `DeadLetter` of a message sent to "a" with an
 *  exception whose `getMessage`, which `Dispatch.handleException` calls to report it, fails too (AC-SUP-016). */
public final class Refusing implements MailboxType {
  public Refusing(ActorSystem.Settings settings, Config config) {}

  static final class Unreadable extends RuntimeException implements NoStackTrace {
    private final int depth;
    Unreadable(int depth) { this.depth = depth; }
    @Override public String getMessage() {
      if (depth > 1) throw new Unreadable(depth - 1);
      throw new IllegalStateException("unreportable");
    }
    @Override public String toString() { return "Unreadable"; }
  }

  private static final class Queue implements MessageQueue {
    private final ConcurrentLinkedQueue<Envelope> queue = new ConcurrentLinkedQueue<>();
    @Override public void enqueue(ActorRef receiver, Envelope envelope) {
      if (envelope.message() instanceof DeadLetter dead && dead.recipient().path().name().equals("a")) throw new Unreadable(2);
      queue.add(envelope);
    }
    @Override public Envelope dequeue() { return queue.poll(); }
    @Override public int numberOfMessages() { return queue.size(); }
    @Override public boolean hasMessages() { return !queue.isEmpty(); }
    @Override public void cleanUp(ActorRef owner, MessageQueue deadLetters) {}
  }

  @Override public MessageQueue create(Option<ActorRef> owner, Option<ActorSystem> system) { return new Queue(); }
}
