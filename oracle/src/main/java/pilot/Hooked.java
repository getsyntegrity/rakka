package pilot;

import com.typesafe.config.Config;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.atomic.AtomicInteger;
import org.apache.pekko.actor.ActorRef;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.DeadLetter;
import org.apache.pekko.dispatch.Envelope;
import org.apache.pekko.dispatch.MailboxType;
import org.apache.pekko.dispatch.MessageQueue;
import scala.Option;

/** The mailbox of the `hooked-dead-letters` subscriber: on the `nth` `DeadLetter` of a message sent to "a", on the thread
 *  that sends that message, it does `then` (AC-SUP-001): `select` sends through a selection to "b", a sibling of "a";
 *  `refuse` throws what `Refusing` throws, which cannot be reported. */
public final class Hooked implements MailboxType {
  private final int nth;
  private final String then;

  public Hooked(ActorSystem.Settings settings, Config config) {
    this.nth = config.getInt("nth");
    this.then = config.getString("then");
  }

  static String hocon() {
    StringBuilder all = new StringBuilder();
    for (String then : new String[] {"select", "refuse"})
      for (int nth = 1; nth <= 2; nth++)
        all.append("pilot-hooked-" + then + "-" + nth + " { mailbox-type = \"pilot.Hooked\", nth = " + nth + ", then = " + then + " }\n");
    return all.toString();
  }

  @Override public MessageQueue create(Option<ActorRef> owner, Option<ActorSystem> system) {
    ConcurrentLinkedQueue<Envelope> queue = new ConcurrentLinkedQueue<>();
    AtomicInteger seen = new AtomicInteger();
    return new MessageQueue() {
      @Override public void enqueue(ActorRef receiver, Envelope envelope) {
        if (envelope.message() instanceof DeadLetter dead && dead.recipient().path().name().equals("a")
            && seen.incrementAndGet() == nth) {
          if (then.equals("refuse")) throw new Refusing.Unreadable(2);
          system.get().actorSelection("/user/top/g/p/b").tell("from-queue", ActorRef.noSender());
        }
        queue.add(envelope);
      }
      @Override public Envelope dequeue() { return queue.poll(); }
      @Override public int numberOfMessages() { return queue.size(); }
      @Override public boolean hasMessages() { return !queue.isEmpty(); }
      @Override public void cleanUp(ActorRef owned, MessageQueue deadLetters) {}
    };
  }
}
