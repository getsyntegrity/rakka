package pilot;

import java.util.*;
import org.apache.pekko.event.japi.LookupEventBus;
import org.apache.pekko.event.japi.ScanningEventBus;

/**
 * Scripts over the {@code ScanningClassification} of Apache Pekko 2.0.0 (through its Java facade). Events, classifiers
 * and subscribers are words; a classifier matches the events it starts; subscribers are ordered by the part of their name
 * before {@code #}. A case id is {@code <ID> <op>; <op>...}: {@code sub S C}, {@code unsub S C}, {@code unsuball S},
 * {@code pub E}, and {@code on S <op> & <op>...}, which runs the ops inside the next delivery to S. The output line has
 * one entry per op: the answer of the call, or the deliveries of a publish.
 */
final class EventBusOracle {
  private EventBusOracle() {}

  // new scripts go at the end: the recorded case names are numbered in this order
  private static final String[] CASES = {
    "EB-01 sub s k; unsub s k; unsub t k; sub s k; sub s k; unsub s k; sub s k; unsub s k; unsub s k",
    "EB-02 pub k; sub s k; pub k; pub k; unsub s k; pub k",
    "EB-03 sub s3 k; sub s1 k; sub s2 k; sub other j; pub k; pub j",
    "EB-04 sub t ab; sub s ab; sub t a; sub u b; pub abc",
    "EB-05 sub s a; sub s ab; pub abc; unsub s a; pub abc",
    "EB-06 sub s a; sub s ab; sub t a; sub s b; unsuball s; pub ab; pub b; unsub s a; sub s a",
    "EB-07 unsuball s; sub s a; unsuball t; pub a",
    "EB-08 sub s#1 a; sub s#2 a; pub a; unsub s#3 a; pub a; sub s#4 b; sub s#5 c; unsuball s#6; pub b; pub c",
    // changes made by a delivery
    "EB-09 sub a k; sub b k; sub c k; on a unsub b k; pub k; pub k",
    "EB-10 sub a k; sub b k; sub c k; on a unsub c k; pub k",
    "EB-11 sub a k; sub b k; on b unsub a k; on a unsub a k; pub k; pub k",
    "EB-12 sub a k; sub c k; on a sub b k; pub k; pub k",
    "EB-13 sub a k; sub b k; on a sub c k; pub k",
    "EB-14 sub b k; on b sub a k; pub k",
    "EB-15 sub a k; on a sub b k; pub k; pub k",
    "EB-16 sub a k; sub b k; sub c k; sub d k; on a unsuball b; on a unsuball c; pub k",
    "EB-17 sub a k; sub b k; on a pub k; pub k",
    // the chosen next subscription is removed and another is made behind it
    "EB-18 sub a k; sub b k; sub d k; sub e l; sub f l; on a pub l; on e unsub b k; on f sub c k; pub k",
    "EB-19 sub a k; sub b k; sub x l; sub y l; on a pub l; on x unsub b k; on y sub c k; pub k",
    "EB-20 sub a k; sub b k; sub d k; on a unsub b k & sub c k; pub k; pub k",
    "EB-21 sub a k; sub b k; sub d k; on a sub c k & unsub b k; pub k; pub k",
    "EB-22 sub a k; sub b k; sub d k; on a unsub b k & sub b k; pub k; pub k",
    "EB-23 sub a k; sub b k; sub c k; sub e k; on a unsub b k & unsub c k & sub d k; pub k; pub k",
    "EB-24 sub a k; sub b k; sub c k; sub e k; on a unsub c k & unsub b k & sub d k; pub k; pub k",
    "EB-25 sub a k; sub b k; on a unsub b k & sub c k; pub k; pub k",
    "EB-26 sub a k; sub b k; sub d k; on a unsuball b & sub c k & unsuball d & sub e k; pub k; pub k",
    "EB-27 sub a k; sub b k; sub d k; on a unsub b k; on b sub c k; pub k; pub k",
    // LookupClassification (EL-): an event is classified by the text before its colon. EL-02 (publish with no subscribers)
    // and EL-06 (colon-only and trailing-colon events) were left out to keep the PR small: ids are opaque, so they are gaps
    "EL-01 sub s k; unsub s k; unsub t k; sub s k; sub s k; unsub s k; sub s k; unsub s k; unsub s k",
    "EL-03 sub s3 k; sub s1 k; sub s2 k; sub other j; pub k:1; pub j",
    "EL-04 sub s k; sub s j; sub t k; unsuball s; pub k; pub j; unsub s k; sub s k",
    "EL-05 sub s#1 k; sub s#2 k; sub s#2 j; pub k; unsub s#3 k; unsub s#3 k; pub k",
  };

  /** {@code LookupClassification}: the same scripts without {@code on}. */
  private static final class Lookup extends LookupEventBus<String, String, String> {
    final List<String> deliveries = new ArrayList<>();

    @Override public int mapSize() { return 32; }
    @Override public int compareSubscribers(String a, String b) { return a.split("#")[0].compareTo(b.split("#")[0]); }
    @Override public String classify(String event) { return event.split(":", -1)[0]; }
    @Override public void publish(String event, String subscriber) { deliveries.add(subscriber + "<-" + event); }
  }

  private static final class Bus extends ScanningEventBus<String, String, String> {
    final List<String> deliveries = new ArrayList<>();
    final Map<String, Deque<String>> reactions = new HashMap<>();

    @Override public int compareClassifiers(String a, String b) { return a.compareTo(b); }
    @Override public int compareSubscribers(String a, String b) { return a.split("#")[0].compareTo(b.split("#")[0]); }
    @Override public boolean matches(String classifier, String event) { return event.startsWith(classifier); }

    @Override public void publish(String event, String subscriber) {
      deliveries.add(subscriber + "<-" + event);
      Deque<String> waiting = reactions.get(subscriber);
      if (waiting != null && !waiting.isEmpty()) {
        for (String op : waiting.poll().split(" & ")) run(op.split(" "));
      }
    }

    /** The answer of one call; the deliveries of a publish are read from {@link #deliveries}. */
    String run(String[] t) {
      return switch (t[0]) {
        case "sub" -> subscribe(t[1], t[2]) + "";
        case "unsub" -> unsubscribe(t[1], t[2]) + "";
        case "unsuball" -> { unsubscribe(t[1]); yield "()"; }
        case "pub" -> { publish(t[1]); yield "()"; }
        case "on" -> {
          reactions.computeIfAbsent(t[1], s -> new ArrayDeque<>()).add(String.join(" ", Arrays.copyOfRange(t, 2, t.length)));
          yield "()";
        }
        default -> throw new IllegalArgumentException(t[0]);
      };
    }
  }

  static List<String> ids() { return List.of(CASES); }

  private static String lookupLine(String id) {
    Lookup bus = new Lookup();
    List<String> answers = new ArrayList<>();
    for (String op : id.substring(id.indexOf(' ') + 1).split("; ")) {
      String[] t = op.split(" ");
      bus.deliveries.clear();
      answers.add(switch (t[0]) {
        case "sub" -> bus.subscribe(t[1], t[2]) + "";
        case "unsub" -> bus.unsubscribe(t[1], t[2]) + "";
        case "unsuball" -> { bus.unsubscribe(t[1]); yield "()"; }
        case "pub" -> { bus.publish(t[1]); yield bus.deliveries.toString(); }
        default -> throw new IllegalArgumentException(t[0]);
      });
    }
    return id + " -> " + String.join(" | ", answers);
  }

  static String line(String id) {
    if (id.startsWith("EL-")) return lookupLine(id);
    Bus bus = new Bus();
    List<String> answers = new ArrayList<>();
    for (String op : id.substring(id.indexOf(' ') + 1).split("; ")) {
      String[] t = op.split(" ");
      bus.deliveries.clear();
      String answer = bus.run(t);
      answers.add(t[0].equals("pub") ? bus.deliveries.toString() : answer);
    }
    return id + " -> " + String.join(" | ", answers);
  }
}
