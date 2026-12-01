package pilot;

import java.util.*;
import org.apache.pekko.event.Logging;
import org.apache.pekko.event.LoggingAdapter;

/**
 * Oracle for row AC-EVT-013.1: what the methods of a {@code LoggingAdapter} of Apache Pekko 2.0.0 hand to its {@code notify*}
 * methods (Logging.scala:1204-1573). The adapter of a case records those calls; {@code rendered} counts how often an argument
 * was turned into text.
 *
 * Output contract (one line per case): {@code <CASE-ID> -> ok [<call>|<call>] rendered=<n>}.
 */
final class LoggingAdapterOracle {
  private LoggingAdapterOracle() {}

  private static int rendered;

  private static final class Counted {
    private final String text;
    Counted(String text) { this.text = text; }
    @Override public String toString() { rendered++; return text; }
  }

  private static final class Recorder implements LoggingAdapter {
    final List<String> calls = new ArrayList<>();
    final boolean error, warning, info, debug;
    Recorder(boolean error, boolean warning, boolean info, boolean debug) {
      this.error = error; this.warning = warning; this.info = info; this.debug = debug;
    }
    Recorder() { this(true, true, true, true); }
    @Override public boolean isErrorEnabled() { return error; }
    @Override public boolean isWarningEnabled() { return warning; }
    @Override public boolean isInfoEnabled() { return info; }
    @Override public boolean isDebugEnabled() { return debug; }
    @Override public void notifyError(String m) { calls.add("error:" + m); }
    @Override public void notifyError(Throwable c, String m) { calls.add("error(" + c.getClass().getName() + "):" + m); }
    @Override public void notifyWarning(String m) { calls.add("warning:" + m); }
    @Override public void notifyInfo(String m) { calls.add("info:" + m); }
    @Override public void notifyDebug(String m) { calls.add("debug:" + m); }
  }

  private interface Case { void run(Recorder log); }

  private static final Map<String, Case> CASES = new LinkedHashMap<>();
  private static final Set<String> DISABLED = new HashSet<>();

  private static void refused(Recorder log, int level) {
    try {
      log.notifyLog(level, "m");
    } catch (IllegalArgumentException e) {
      log.calls.add("refused:" + e.getMessage());
    }
  }

  private static void everyMethod(Recorder log) {
    Object a = new Counted("a");
    Throwable cause = new IllegalStateException("c");
    log.error("e {}", a);
    log.error(cause, "e {}", a);
    log.warning("w {}", a);
    log.warning(cause, "w {}", a);
    log.info("i {}", a);
    log.debug("d {}", a);
    log.log(Logging.ErrorLevel(), "l {}", a);
    log.log(Logging.DebugLevel(), "l {}", a);
  }

  static {
    CASES.put("LF-ONE", log -> log.error("One arg message: {}", "the arg"));
    CASES.put("LF-CAUSE", log -> log.error(new IllegalStateException("This state is illegal"),
        "Two args message: {}, {}", "an arg", "another arg"));
    CASES.put("LF-PRIMITIVE-ARRAY", log -> log.warning("Args as array of primitives: {}, {}, {}", new int[] {10, 20, 30}));
    CASES.put("LF-OBJECT-ARRAY", log -> log.info("Args as array of objects: {}, {}, {}", new Object[] {"A String", "B", 7}));
    CASES.put("LF-FOUR", log -> log.debug("Four args message: {}, {}, {}, {}", 1, 2, 3, 4));
    CASES.put("LF-LEFT", log -> log.error("a {} b", 1, 2, 3));
    CASES.put("LF-LEFT-NO-PLACEHOLDER", log -> log.info("none", "x"));
    CASES.put("LF-LEFT-ARRAY", log -> log.warning("{}!", new Object[] {1, 2}));
    CASES.put("LF-FEW", log -> log.info("{} and {} and {}", "a"));
    CASES.put("LF-NO-ARGS", log -> log.info("keeps {}"));
    CASES.put("LF-EMPTY-ARRAY", log -> log.info("keeps {}", (Object) new Object[0]));
    CASES.put("LF-NOT-RESCANNED", log -> log.info("{}-{}", "{}", "b"));
    CASES.put("LF-BRACES", log -> log.info("{ } {{}} } {", "x"));
    CASES.put("LF-WARNING-CAUSE", log -> log.warning(new IllegalStateException("c"), "w {}", 1));
    CASES.put("LF-DISABLED", LoggingAdapterOracle::everyMethod);
    DISABLED.add("LF-DISABLED");
    CASES.put("LF-ENABLED", LoggingAdapterOracle::everyMethod);
    CASES.put("LF-LEVELS", log -> {
      int[] levels = {Logging.ErrorLevel(), Logging.WarningLevel(), Logging.InfoLevel(), Logging.DebugLevel(), Integer.MIN_VALUE, 7};
      for (int level : levels) {
        log.calls.add("enabled:" + log.isEnabled(level));
        log.log(level, "level {}", level);
      }
    });
    CASES.put("LF-NOTIFY-UNSUPPORTED", log -> { refused(log, Integer.MIN_VALUE); refused(log, 7); refused(log, 0); });
    CASES.put("LF-NOTIFY-DISABLED", log -> {
      for (int level = 1; level <= 4; level++) log.notifyLog(level, "m");
    });
    DISABLED.add("LF-NOTIFY-DISABLED");
  }

  static List<String> ids() {
    return new ArrayList<>(CASES.keySet());
  }

  static String line(String id) {
    Case body = CASES.get(id);
    if (body == null) throw new IllegalArgumentException("unknown case id " + id);
    Recorder log = DISABLED.contains(id) ? new Recorder(false, false, false, false) : new Recorder();
    rendered = 0;
    body.run(log);
    return id + " -> ok [" + String.join("|", log.calls) + "] rendered=" + rendered;
  }
}
