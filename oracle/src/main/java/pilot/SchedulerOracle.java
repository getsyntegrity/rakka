package pilot;

import com.typesafe.config.ConfigFactory;
import java.util.*;
import java.util.concurrent.*;
import org.apache.pekko.actor.*;
import scala.concurrent.duration.Duration;

/**
 * Oracle for {@code scheduleOnce} and {@code scheduleWithFixedDelay} of a message in the Scheduler of Apache Pekko 2.0.0
 * ({@code LightArrayRevolverScheduler} with its default settings) and for {@code Cancellable}. Output: one line per case, {@code <ID> -> <observations>}. No observation depends
 * on a race: presence is awaited, and absence is shown by a later marker that arrives first, with a margin of at least 500 ms for
 * the cancel or the termination that has to happen before the message that must not arrive.
 */
final class SchedulerOracle {
  private SchedulerOracle() {}

  static final Map<String, Callable<String>> CASES = new LinkedHashMap<>();
  private static void run(String id, Callable<String> f) { if (CASES.put(id, f) != null) throw new IllegalStateException("dup " + id); }
  static List<String> ids() { register(); return new ArrayList<>(CASES.keySet()); }

  static String line(String id) {
    register();
    Callable<String> f = CASES.get(id);
    if (f == null) throw new IllegalArgumentException("unknown case id " + id);
    String r;
    try { r = f.call(); } catch (Throwable t) { r = err(t); }
    return id + " -> " + r;
  }

  static String err(Throwable t) { return "ERR " + t.getClass().getSimpleName() + " [" + t.getMessage() + "]"; }

  /**
   * The scheduler on a manual clock, as {@code SchedulerSpec.withScheduler} makes it ({@code SchedulerSpec.scala:795-862}): each
   * wake-up advances the clock and returns once the timer waits again. Tasks run on the timer thread (the spec's {@code localEC}).
   * Answers the sends made during each wake-up of a repetition with an initial delay of 3 ticks and a period of 2: four wake-ups
   * of one tick, one of ten ticks, six of one tick.
   */
  static String sendsPerWake(boolean fixedRate) throws Exception {
    final long tick = 10 * MS;
    final long[] time = {0L};
    final BlockingQueue<Long> waits = new LinkedBlockingQueue<>(), wakes = new LinkedBlockingQueue<>();
    ActorSystem sys = ActorSystem.create("manual", ConfigFactory.parseString("pekko.loglevel = OFF\npekko.stdout-loglevel = OFF"));
    try {
      LightArrayRevolverScheduler scheduler = new LightArrayRevolverScheduler(sys.settings().config(), sys.log(), Executors.defaultThreadFactory()) {
        @Override public long clock() { synchronized (time) { return time[0]; } }
        @Override public void waitNanos(long nanos) {
          waits.add(nanos);
          try {
            long passed = wakes.take();
            synchronized (time) { time[0] += passed; }
          } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
        }
      };
      if (waits.poll(10, TimeUnit.SECONDS) == null) throw new IllegalStateException("the timer did not start");
      scala.concurrent.ExecutionContext onTheTimer = scala.concurrent.ExecutionContext$.MODULE$.fromExecutor((java.util.concurrent.Executor) Runnable::run);
      java.util.concurrent.atomic.AtomicInteger sends = new java.util.concurrent.atomic.AtomicInteger();
      Runnable send = sends::incrementAndGet;
      java.time.Duration initial = java.time.Duration.ofNanos(3 * tick), period = java.time.Duration.ofNanos(2 * tick);
      if (fixedRate) scheduler.scheduleAtFixedRate(initial, period, send, onTheTimer);
      else scheduler.scheduleWithFixedDelay(initial, period, send, onTheTimer);
      List<Integer> perWake = new ArrayList<>();
      for (long ticks : new long[] {1, 1, 1, 1, 10, 1, 1, 1, 1, 1, 1}) {
        wakes.add(ticks * tick);
        if (waits.poll(10, TimeUnit.SECONDS) == null) throw new IllegalStateException("the timer did not wait again");
        perWake.add(sends.getAndSet(0));
      }
      wakes.add(tick);
      scheduler.close();
      return perWake.toString();
    } finally {
      sys.terminate();
    }
  }

  /** Whether {@code Env.repeat} schedules at a fixed rate: the SCH-FR cases run the fixed-delay scripts again, as the two adapters of SchedulerSpec do. */
  static boolean atRate;

  private static void runAtRate(String id, Callable<String> script) {
    run(id, () -> {
      atRate = true;
      try { return script.call(); } finally { atRate = false; }
    });
  }

  /** One system with an actor {@code target} that queues what it receives, and an idle actor {@code asker}. */
  static final class Env implements AutoCloseable {
    final ActorSystem sys;
    final BlockingQueue<String> seen = new LinkedBlockingQueue<>();
    final ActorRef target, asker;

    Env(String name) {
      sys = ActorSystem.create(name, ConfigFactory.parseString("pekko.loglevel = OFF\npekko.stdout-loglevel = OFF\npekko.log-dead-letters = off"));
      target = sys.actorOf(Props.create(Recorder.class, () -> new Recorder(seen)), "target");
      asker = sys.actorOf(Props.create(Recorder.class, () -> new Recorder(new LinkedBlockingQueue<>())), "asker");
    }

    Cancellable once(long nanos, ActorRef to, Object message, ActorRef sender) {
      return sys.scheduler().scheduleOnce(Duration.fromNanos(nanos), to, message, sys.dispatcher(), sender);
    }

    Cancellable repeat(long initialNanos, long nanos, ActorRef to, Object message, ActorRef sender) {
      if (atRate)
        return sys.scheduler().scheduleAtFixedRate(Duration.fromNanos(initialNanos), Duration.fromNanos(nanos), to, message, sys.dispatcher(), sender);
      return sys.scheduler().scheduleWithFixedDelay(Duration.fromNanos(initialNanos), Duration.fromNanos(nanos), to, message, sys.dispatcher(), sender);
    }

    String next() throws InterruptedException {
      String s = seen.poll(10, TimeUnit.SECONDS);
      return s == null ? "nothing" : s;
    }

    @Override public void close() throws Exception {
      sys.terminate();
      sys.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS);
    }
  }

  static final class Recorder extends AbstractActor {
    private final BlockingQueue<String> seen;
    Recorder(BlockingQueue<String> seen) { this.seen = seen; }
    @Override public Receive createReceive() {
      return receiveBuilder().matchAny(m -> {
        if (m instanceof DeadLetter d) seen.add("dead " + d.message() + " sender=" + d.sender().path().name() + " recipient=" + d.recipient().path().name());
        else seen.add(m + " from " + getSender().path().name());
      }).build();
    }
  }

  /**
   * A {@code LightArrayRevolverScheduler} built from the given overrides of {@code pekko.scheduler}: its {@code maxFrequency}
   * and the outcome of a delay of 2147484 seconds (too far for a tick of 1 ms, within reach of any longer tick), or the
   * exception of the constructor.
   */
  static String wheelFrom(ActorSystem sys, String overrides) {
    try {
      com.typesafe.config.Config config = ConfigFactory.parseString(overrides).withFallback(sys.settings().config());
      LightArrayRevolverScheduler scheduler = new LightArrayRevolverScheduler(config, sys.log(), Executors.defaultThreadFactory());
      try {
        String far;
        try {
          far = scheduler.scheduleOnce(Duration.create(2147484, TimeUnit.SECONDS), () -> {}, sys.dispatcher()).cancel() ? "ok" : "not cancelled";
        } catch (Throwable t) { far = err(t); }
        return "maxFrequency=" + scheduler.maxFrequency() + " far=" + far;
      } finally { scheduler.close(); }
    } catch (Throwable t) { return err(t); }
  }

  static String wheelTable(String... labelsAndOverrides) throws Exception {
    ActorSystem sys = ActorSystem.create("wheel", ConfigFactory.parseString("pekko.loglevel = OFF\npekko.stdout-loglevel = OFF"));
    try {
      StringBuilder sb = new StringBuilder();
      for (int i = 0; i < labelsAndOverrides.length; i += 2) {
        if (i > 0) sb.append(" | ");
        sb.append(labelsAndOverrides[i]).append(" => ").append(wheelFrom(sys, labelsAndOverrides[i + 1]));
      }
      return sb.toString();
    } finally {
      sys.terminate();
      sys.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS);
    }
  }

  /**
   * What a scheduler and a system do with a setting {@code LightArrayRevolverScheduler} accepts but cannot run with: whether the
   * scheduler can be built, whether a system can start, whether a task with no delay and a task of 50 ms run, how many timer
   * threads were created in the second after, and how {@code close()} ends.
   */
  static String brokenWheel(String overrides) throws Exception {
    final String quiet = "pekko.loglevel = OFF\npekko.stdout-loglevel = OFF\n";
    StringBuilder sb = new StringBuilder();
    ActorSystem host = ActorSystem.create("host", ConfigFactory.parseString(quiet));
    try {
      com.typesafe.config.Config config = ConfigFactory.parseString(quiet + overrides).withFallback(host.settings().config());
      java.util.concurrent.atomic.AtomicInteger threads = new java.util.concurrent.atomic.AtomicInteger();
      ThreadFactory counting = r -> { threads.incrementAndGet(); Thread t = Executors.defaultThreadFactory().newThread(r); t.setDaemon(true); t.setUncaughtExceptionHandler((thread, failure) -> { }); return t; };
      LightArrayRevolverScheduler scheduler = null;
      try {
        scheduler = new LightArrayRevolverScheduler(config, host.log(), counting);
        sb.append("scheduler=built");
      } catch (Throwable t) { sb.append("scheduler=").append(err(t)); }
      if (scheduler != null) {
        scala.concurrent.ExecutionContext here = scala.concurrent.ExecutionContext$.MODULE$.fromExecutor((java.util.concurrent.Executor) Runnable::run);
        CountDownLatch zero = new CountDownLatch(1), delayed = new CountDownLatch(1);
        try { scheduler.scheduleOnce(Duration.Zero(), zero::countDown, here); sb.append(" | zero=").append(zero.await(1, TimeUnit.SECONDS) ? "ran" : "never"); }
        catch (Throwable t) { sb.append(" | zero=").append(err(t)); }
        try { scheduler.scheduleOnce(Duration.create(50, TimeUnit.MILLISECONDS), delayed::countDown, here); sb.append(" | delayed=").append(delayed.await(1, TimeUnit.SECONDS) ? "ran" : "never"); }
        catch (Throwable t) { sb.append(" | delayed=").append(err(t)); }
        Thread.sleep(1000);
        sb.append(" | timerThreadsStarted>1=").append(threads.get() > 1);
        long began = System.nanoTime();
        try { scheduler.close(); sb.append(" | close=ok"); } catch (Throwable t) { sb.append(" | close=").append(err(t)); }
      }
      try {
        ActorSystem sys = ActorSystem.create("broken", ConfigFactory.parseString(quiet + overrides));
        sb.append(" | system=started");
        CountDownLatch ran = new CountDownLatch(1);
        try {
          sys.scheduler().scheduleOnce(Duration.create(50, TimeUnit.MILLISECONDS), ran::countDown, sys.dispatcher());
          sb.append(" | systemTask=").append(ran.await(1, TimeUnit.SECONDS) ? "ran" : "never");
        } catch (Throwable t) { sb.append(" | systemTask=").append(err(t)); }
        sys.terminate();
        try { sys.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS); sb.append(" | terminate=ok"); }
        catch (Throwable t) { sb.append(" | terminate=").append(err(t)); }
      } catch (Throwable t) { sb.append(" | system=").append(err(t)); }
    } finally {
      host.terminate();
      host.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS);
    }
    return sb.toString();
  }

  /**
   * A system with {@code shutdown-timeout = timeout}, terminated while a task holds its timer thread and another task is pending
   * ({@code LightArrayRevolverScheduler.scala:199}, {@code ActorSystem.scala:1093,1354}). The failure of {@code stopScheduler}
   * goes to {@code reportFailure} of the default dispatcher once the loggers stopped, so only the stdout logger prints it: standard
   * output is read, with whether {@code whenTerminated} had completed when each line began. The timer is released only after
   * {@code whenTerminated} completed and the timer thread is joined before {@code pendingRan} is read, so nothing is a race.
   */
  static String closeTimesOut(String timeout) throws Exception {
    final java.io.PrintStream real = System.out;
    final java.io.ByteArrayOutputStream printed = new java.io.ByteArrayOutputStream();
    final List<Boolean> completedAtLine = new ArrayList<>();
    final java.util.concurrent.atomic.AtomicReference<ActorSystem> closing = new java.util.concurrent.atomic.AtomicReference<>();
    System.setOut(new java.io.PrintStream(new java.io.OutputStream() {
      int last = '\n';
      @Override public synchronized void write(int b) {
        if (last == '\n') completedAtLine.add(closing.get() != null && closing.get().whenTerminated().isCompleted());
        printed.write(b);
        last = b;
      }
    }, true));
    CountDownLatch entered = new CountDownLatch(1), hold = new CountDownLatch(1);
    java.util.concurrent.atomic.AtomicReference<Thread> timer = new java.util.concurrent.atomic.AtomicReference<>();
    java.util.concurrent.atomic.AtomicBoolean pendingRan = new java.util.concurrent.atomic.AtomicBoolean();
    try {
      ActorSystem sys = ActorSystem.create("closing", ConfigFactory.parseString(
          "pekko.loglevel = OFF\npekko.stdout-loglevel = ERROR\npekko.log-dead-letters = off\npekko.scheduler.shutdown-timeout = " + timeout));
      closing.set(sys);
      scala.concurrent.ExecutionContext onTheTimer = scala.concurrent.ExecutionContext$.MODULE$.fromExecutor((java.util.concurrent.Executor) Runnable::run);
      sys.scheduler().scheduleOnce(Duration.create(10, TimeUnit.MILLISECONDS), () -> {
        timer.set(Thread.currentThread());
        entered.countDown();
        try { hold.await(10, TimeUnit.SECONDS); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
      }, onTheTimer);
      if (!entered.await(10, TimeUnit.SECONDS)) throw new IllegalStateException("the timer did not run the holding task");
      sys.scheduler().scheduleOnce(Duration.create(10, TimeUnit.MILLISECONDS), () -> pendingRan.set(true), onTheTimer);
      sys.terminate();
      boolean terminated;
      try { sys.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS); terminated = true; }
      catch (TimeoutException e) { terminated = false; }
      hold.countDown();
      timer.get().join(10_000);
      if (timer.get().isAlive()) throw new IllegalStateException("the timer thread did not end");
      String[] lines = printed.toString(java.nio.charset.StandardCharsets.UTF_8).split("\n", -1);
      java.util.regex.Pattern error = java.util.regex.Pattern.compile("\\[ERROR\\] \\[[^\\]]*\\] \\[[^\\]]*\\] \\[([^\\]]*)\\] (.*)");
      List<String> reports = new ArrayList<>();
      for (int i = 0; i < lines.length; i++) {
        java.util.regex.Matcher m = error.matcher(lines[i]);
        if (m.matches()) reports.add("source=" + m.group(1) + " message=" + m.group(2) + " cause=" + (i + 1 < lines.length ? lines[i + 1] : "none")
            + " terminatedWhenReported=" + completedAtLine.get(i));
      }
      return "reports=" + reports.size() + " " + String.join(" ; ", reports) + " terminated=" + terminated + " pendingRan=" + pendingRan.get();
    } finally {
      hold.countDown();
      System.setOut(real);
    }
  }

  @SuppressWarnings("unchecked")
  static <T extends Throwable> void thrown(Throwable t) throws T { throw (T) t; }

  /**
   * {@code SCH-RC-*}: a system with run-on-close tasks pending (an hour away) is terminated, so {@code close()} runs them in its
   * {@code runTask} ({@code LightArrayRevolverScheduler.scala:188-197}). {@code thrown[i]} is what task {@code names[i]} throws;
   * an ordinary {@code Runnable} (not a {@code TaskRunOnClose}) is never run. Pekko does not order the tasks, so the outcome is
   * the sorted names that ran, or, with an interruption, how many of the tasks ran: every task throws it, so whichever runs first
   * ends {@code close()} and the others were pending and did not run, whatever the order. Reports are the stdout logger's, as in
   * {@code closeTimesOut}, without their source (the {@code SCH-ST-*} cases pin it), sorted.
   */
  static String closeClassifies(String[] names, Throwable[] thrown, boolean[] onClose, boolean interruption) throws Exception {
    final java.io.PrintStream real = System.out;
    final java.io.ByteArrayOutputStream printed = new java.io.ByteArrayOutputStream();
    final List<Boolean> completedAtLine = new ArrayList<>();
    final java.util.concurrent.atomic.AtomicReference<ActorSystem> closing = new java.util.concurrent.atomic.AtomicReference<>();
    final List<Integer> levelsAtClose = Collections.synchronizedList(new ArrayList<>());
    final List<String> ran = Collections.synchronizedList(new ArrayList<>());
    System.setOut(new java.io.PrintStream(new java.io.OutputStream() {
      int last = '\n';
      @Override public synchronized void write(int b) {
        if (last == '\n') completedAtLine.add(closing.get() != null && closing.get().whenTerminated().isCompleted());
        printed.write(b);
        last = b;
      }
    }, true));
    try {
      ActorSystem sys = ActorSystem.create("closing", ConfigFactory.parseString(
          "pekko.loglevel = OFF\npekko.stdout-loglevel = ERROR\npekko.log-dead-letters = off"));
      closing.set(sys);
      scala.concurrent.ExecutionContext onTheCaller = scala.concurrent.ExecutionContext$.MODULE$.fromExecutor((java.util.concurrent.Executor) Runnable::run);
      for (int i = 0; i < names.length; i++) {
        final String name = names[i];
        final Throwable fails = thrown[i];
        Runnable body = () -> { levelsAtClose.add(sys.eventStream().logLevel()); ran.add(name); if (fails != null) SchedulerOracle.<RuntimeException>thrown(fails); };
        Runnable task = onClose[i] ? new Scheduler.TaskRunOnClose() { public void run() { body.run(); } } : body;
        sys.scheduler().scheduleOnce(Duration.create(1, TimeUnit.HOURS), task, onTheCaller);
      }
      sys.terminate();
      // The outcome of whenTerminated is the result, not an oracle error (D4): a failed future is the chain of its causes.
      String terminated;
      try { sys.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS); terminated = "true"; }
      catch (ExecutionException e) {
        StringBuilder chain = new StringBuilder("failed");
        for (Throwable t = e; t != null; t = t.getCause()) chain.append(" <- ").append(t.getClass().getSimpleName()).append('[').append(t.getMessage()).append(']');
        terminated = chain.toString();
      }
      String[] lines = printed.toString(java.nio.charset.StandardCharsets.UTF_8).split("\n", -1);
      // D4 diagnostics on stderr, off the golden line: log level seen by each task (OFF is Int.MinValue, ERROR is 1), every
      // "[ERROR]" line whether or not the pattern below matches it, and whether the provider's own termination completed.
      System.err.println("DIAG levelsAtClose=" + levelsAtClose + " rawErrorLines=" + Arrays.stream(lines).filter(l -> l.contains("[ERROR]")).count()
          + " providerTerminated=" + ((ExtendedActorSystem) sys).provider().terminationFuture().isCompleted()
          + " whenTerminatedCompleted=" + sys.whenTerminated().isCompleted() + " stdoutBytes=" + printed.size());
      java.util.regex.Pattern error = java.util.regex.Pattern.compile("\\[ERROR\\] \\[[^\\]]*\\] \\[[^\\]]*\\] \\[[^\\]]*\\] (.*)");
      List<String> reports = new ArrayList<>();
      for (int i = 0; i < lines.length; i++) {
        java.util.regex.Matcher m = error.matcher(lines[i]);
        if (m.matches()) reports.add("message=" + m.group(1) + " cause=" + (i + 1 < lines.length ? lines[i + 1] : "none")
            + " terminatedWhenReported=" + completedAtLine.get(i));
      }
      Collections.sort(reports);
      List<String> sorted = new ArrayList<>(ran);
      Collections.sort(sorted);
      String outcome = interruption ? "ranOfTasks=" + ran.size() + "/" + names.length : "ran=" + sorted + " ordinaryRan=" + ran.contains("E");
      return outcome + " reports=" + reports.size() + " " + String.join(" ; ", reports) + " terminated=" + terminated;
    } finally {
      System.setOut(real);
    }
  }

  /** Collects the {@code Logging.Error} events of the system's event stream; each one counts down the latch of its source, if any. */
  static final class ErrorObserver extends AbstractActor {
    private final List<org.apache.pekko.event.Logging.Error> seen;
    private final Map<String, CountDownLatch> latches;
    ErrorObserver(List<org.apache.pekko.event.Logging.Error> seen, Map<String, CountDownLatch> latches) { this.seen = seen; this.latches = latches; }
    @Override public Receive createReceive() {
      return receiveBuilder().match(org.apache.pekko.event.Logging.Error.class, e -> {
        seen.add(e);
        CountDownLatch latch = latches.get(e.logSource());
        if (latch != null) latch.countDown();
      }).build();
    }
  }

  /**
   * {@code SCH-RC-03}: the {@code runTask} of {@code close()} ({@code LightArrayRevolverScheduler.scala:188-197}) on a scheduler
   * built directly over a live system, whose {@code log} publishes {@code Logging.Error} to the event stream. An observer actor
   * subscribed to {@code Logging.Error} sees what {@code log.error} published. Two independent synchronisations, both bounded:
   * A) the subscription is established before {@code close()}: a probe error is published and awaited before any task is
   * scheduled. B) every error published by {@code close()} was processed before the result is read: {@code close()} runs the
   * tasks on the calling thread, so {@code log.error} enqueues into the observer's mailbox on that thread before it returns; a
   * sentinel error published afterwards by the same thread is enqueued behind them (one producer, one FIFO mailbox) and one
   * consumer processes in that order, so the observer having seen the sentinel implies it saw them all. An empty list proves
   * nothing: only the sentinel does. Reports class, message and cause of each error and whether the cause is the thrown instance.
   */
  static String closeObserved() throws Exception {
    final java.io.PrintStream real = System.out;
    System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
    ActorSystem sys = null;
    LightArrayRevolverScheduler scheduler = null;
    boolean closed = false;
    try {
      sys = ActorSystem.create("observed", ConfigFactory.parseString("pekko.loglevel = ERROR\npekko.stdout-loglevel = OFF\npekko.log-dead-letters = off"));
      final List<org.apache.pekko.event.Logging.Error> seen = Collections.synchronizedList(new ArrayList<>());
      final CountDownLatch probe = new CountDownLatch(1), sentinel = new CountDownLatch(1);
      final Map<String, CountDownLatch> latches = Map.of("SCH-RC-03-probe", probe, "SCH-RC-03-sentinel", sentinel);
      ActorRef observer = sys.actorOf(Props.create(ErrorObserver.class, () -> new ErrorObserver(seen, latches)), "observer");
      if (!sys.eventStream().subscribe(observer, org.apache.pekko.event.Logging.Error.class)) throw new IllegalStateException("not subscribed");
      org.apache.pekko.event.Logging.getLogger(sys.eventStream(), "SCH-RC-03-probe").error("probe");
      if (!probe.await(10, TimeUnit.SECONDS)) throw new IllegalStateException("synchronisation A: the observer did not receive the probe");
      seen.clear();
      scheduler = new LightArrayRevolverScheduler(sys.settings().config(), org.apache.pekko.event.Logging.getLogger(sys.eventStream(), "SCH-RC-03"),
          Executors.defaultThreadFactory());
      final Throwable root = new RuntimeException("root"), boom = new IllegalStateException("boom", root);
      final List<String> ran = Collections.synchronizedList(new ArrayList<>());
      scala.concurrent.ExecutionContext onTheCaller = scala.concurrent.ExecutionContext$.MODULE$.fromExecutor((java.util.concurrent.Executor) Runnable::run);
      String[] names = {"A", "B", "C", "D", "E"};
      Throwable[] thrown = {null, boom, new SchedulerException("terminated"), null, null};
      for (int i = 0; i < names.length; i++) {
        final String name = names[i];
        final Throwable fails = thrown[i];
        Runnable body = () -> { ran.add(name); if (fails != null) SchedulerOracle.<RuntimeException>thrown(fails); };
        Runnable task = i < 4 ? new Scheduler.TaskRunOnClose() { public void run() { body.run(); } } : body;
        scheduler.scheduleOnce(Duration.create(1, TimeUnit.HOURS), task, onTheCaller);
      }
      closed = true;
      scheduler.close();
      org.apache.pekko.event.Logging.getLogger(sys.eventStream(), "SCH-RC-03-sentinel").error("sentinel");
      if (!sentinel.await(10, TimeUnit.SECONDS)) throw new IllegalStateException("synchronisation B: the observer did not receive the sentinel");
      List<String> sorted = new ArrayList<>(ran);
      Collections.sort(sorted);
      List<String> reports = new ArrayList<>();
      int forSchedulerException = 0;
      synchronized (seen) {
        for (org.apache.pekko.event.Logging.Error e : seen) {
          if (!"SCH-RC-03".equals(e.logSource())) continue;
          if (e.cause() instanceof SchedulerException) forSchedulerException++;
          reports.add("source=" + e.logSource() + " message=" + e.message() + " cause=" + e.cause().getClass().getName() + ": " + e.cause().getMessage()
              + " causeOfCause=" + e.cause().getCause().getClass().getName() + ": " + e.cause().getCause().getMessage() + " sameInstance=" + (e.cause() == boom));
        }
      }
      return "ran=" + sorted + " ordinaryRan=" + ran.contains("E") + " errors=" + reports.size() + " forSchedulerException=" + forSchedulerException
          + " " + String.join(" ; ", reports);
    } finally {
      try {
        if (scheduler != null && !closed) scheduler.close();
        if (sys != null) { sys.terminate(); sys.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS); }
      } finally { System.setOut(real); } // also when close() or the 10 s get fails
    }
  }

  /**
   * {@code SCH-TR-*}: what the scheduler does when its timer thread fails ({@code LightArrayRevolverScheduler.scala:307-329}).
   * A wheel of 4 ticks of 10 ms on a manual clock, logging to {@code sys.log()}. Threads are numbered from 1; an ordinary
   * task records {@code name@thread}, a run-on-close task its name, a killer task nothing. Every wait is bounded by 10 s.
   */
  static final class Recovery {
    static final long TICK = 10 * MS;
    final long[] time = {0L};
    final BlockingQueue<Long> waits = new LinkedBlockingQueue<>(), wakes = new LinkedBlockingQueue<>();
    final List<Thread> threads = Collections.synchronizedList(new ArrayList<>());
    final Map<Integer, String> uncaught = new ConcurrentSkipListMap<>();
    final List<Throwable> thrown = Collections.synchronizedList(new ArrayList<>());
    final List<String> ran = Collections.synchronizedList(new ArrayList<>());
    final Set<Thread> ranOn = ConcurrentHashMap.newKeySet();
    final List<org.apache.pekko.event.Logging.Error> errors = Collections.synchronizedList(new ArrayList<>());
    final java.util.concurrent.atomic.AtomicInteger infos = new java.util.concurrent.atomic.AtomicInteger();
    final CountDownLatch closing = new CountDownLatch(1), startEntered = new CountDownLatch(1), sentinel = new CountDownLatch(1);
    final List<String> expired = Collections.synchronizedList(new ArrayList<>());
    LightArrayRevolverScheduler scheduler;
    boolean closed;
    ActorSystem sys;
    ActorRef observer;
    boolean throwing;
    final java.util.concurrent.atomic.AtomicInteger received = new java.util.concurrent.atomic.AtomicInteger();

    /**
     * Replaces the observer of {@code Logging.Error} by a subscriber with no cell ({@code MailboxOracle.java:2217-2229}) that
     * records what the observer would and throws {@code failure} on the report of the failed timer thread only.
     */
    void subscribeThrower(Throwable failure) throws Exception {
      throwing = true;
      sys.eventStream().unsubscribe(observer, org.apache.pekko.event.Logging.Error.class);
      ActorRef host = ((ExtendedActorSystem) sys).systemActorOf(Props.create(Recorder.class, () -> new Recorder(new LinkedBlockingQueue<>())), "thrower-host");
      org.apache.pekko.pattern.Patterns.ask(host, new Identify(1), java.time.Duration.ofSeconds(10)).toCompletableFuture().get(); // until then its cell is unstarted
      FunctionRef thrower = ((ActorCell) ((ActorRefWithCell) host).underlying()).addFunctionRef((sender, message) -> {
        org.apache.pekko.event.Logging.Error e = (org.apache.pekko.event.Logging.Error) message;
        if (e.logSource().startsWith("org.apache.pekko.actor.ActorSystemImpl")) {
          errors.add(e);
          if (("exception on LARS" + (char) 0x2019 + " timer thread").equals(e.message())) {
            received.incrementAndGet();
            SchedulerOracle.<RuntimeException>thrown(failure);
          }
        }
        return scala.runtime.BoxedUnit.UNIT;
      }, "");
      sys.eventStream().subscribe(thrower, org.apache.pekko.event.Logging.Error.class);
    }

    /** What the queue of {@code thrower} throws when handed the timer failure; {@code null} without a {@code thrower}. */
    Throwable enqueueFails;
    final java.util.concurrent.atomic.AtomicInteger failedEnqueues = new java.util.concurrent.atomic.AtomicInteger();
    final List<org.apache.pekko.event.Logging.Error> dispatch = Collections.synchronizedList(new ArrayList<>());

    void subscribeThrowerActor(Throwable fails) throws Exception {
      enqueueFails = fails;
      throwerOf = this;
      ActorRef thrower = sys.actorOf(Props.create(Thrower.class, Thrower::new).withMailbox("thrower-mailbox"), "thrower");
      // answered once the actor runs: Identify goes through the queue, which takes it
      org.apache.pekko.pattern.Patterns.ask(thrower, new Identify(1), java.time.Duration.ofSeconds(10))
          .toCompletableFuture().get(10, TimeUnit.SECONDS);
      sys.eventStream().subscribe(thrower, org.apache.pekko.event.Logging.Error.class);
    }

    void await(CountDownLatch latch, String what) {
      try { if (latch.await(10, TimeUnit.SECONDS)) return; } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
      expired.add(what);
      throw new IllegalStateException("timed out: " + what);
    }

    void awaitWait() throws InterruptedException {
      if (waits.poll(10, TimeUnit.SECONDS) == null) throw new IllegalStateException("the timer did not wait");
    }

    /** With {@code beforeRefusing}, the second thread runs it in {@code start()} and then fails to start. */
    void start(ActorSystem sys, String overrides, java.util.function.Consumer<Recovery> beforeRefusing) throws InterruptedException {
      ThreadFactory numbered = body -> {
        int number = threads.size() + 1;
        Thread thread = new Thread(body, String.valueOf(number)) {
          @Override public void start() {
            if (number != 2 || beforeRefusing == null) { super.start(); return; }
            beforeRefusing.accept(Recovery.this);
            Error refused = new Error("refused");
            thrown.add(refused);
            throw refused;
          }
        };
        thread.setDaemon(true);
        thread.setUncaughtExceptionHandler((failed, failure) -> uncaught.put(number, describe(failure)));
        threads.add(thread);
        return thread;
      };
      com.typesafe.config.Config config = ConfigFactory.parseString("pekko.scheduler.ticks-per-wheel = 4\npekko.scheduler.tick-duration = 10ms\n" + overrides)
          .withFallback(sys.settings().config());
      scheduler = new LightArrayRevolverScheduler(config, sys.log(), numbered) {
        @Override public long clock() { synchronized (time) { return time[0]; } }
        @Override public void waitNanos(long nanos) {
          waits.add(nanos);
          try {
            Long passed = wakes.poll(10, TimeUnit.SECONDS);
            if (passed == null) expired.add("wake-up");
            else synchronized (time) { time[0] += passed; }
          } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
        }
        // Read by close() right after stop() set its flag: an exact signal that the close has begun.
        @Override public scala.concurrent.duration.FiniteDuration getShutdownTimeout() {
          closing.countDown();
          wakes.add(TICK);
          return super.getShutdownTimeout();
        }
      };
      awaitWait();
    }

    Cancellable schedule(long ticks, Runnable task, scala.concurrent.ExecutionContext on) {
      return scheduler.scheduleOnce(Duration.fromNanos(ticks * TICK), task, on);
    }

    static scala.concurrent.ExecutionContext onTheCaller() {
      return scala.concurrent.ExecutionContext$.MODULE$.fromExecutor((java.util.concurrent.Executor) Runnable::run);
    }

    Cancellable ordinary(String name, long ticks) {
      return schedule(ticks, () -> ran.add(name + "@" + Thread.currentThread().getName()), onTheCaller());
    }

    Cancellable onClose(String name, long ticks) {
      return schedule(ticks, new Scheduler.TaskRunOnClose() { public void run() { ran.add(name); ranOn.add(Thread.currentThread()); } }, onTheCaller());
    }

    /** A task whose context fails in {@code execute} and again in {@code reportFailure}, so the failure escapes the timer. */
    void killer(int number, long ticks, Runnable body) {
      schedule(ticks, body, new scala.concurrent.ExecutionContext() {
        @Override public void execute(Runnable task) {
          task.run();
          throw new RuntimeException("root-" + number);
        }
        @Override public void reportFailure(Throwable failure) {
          IllegalStateException killer = new IllegalStateException("killer-" + number, failure);
          thrown.add(killer);
          throw killer;
        }
      });
    }

    String attempt(long ticks) {
      try { ordinary("late", ticks); return "accepted"; } catch (Throwable t) { return err(t); }
    }

    String closeScheduler() {
      closed = true;
      try { scheduler.close(); return "ok"; } catch (Throwable t) { return err(t); }
    }

    List<String> drain() {
      synchronized (ran) {
        List<String> drained = new ArrayList<>(ran);
        ran.clear();
        return drained;
      }
    }

    void joinThreads() {
      for (Thread thread : new ArrayList<>(threads)) {
        try { thread.join(10_000); } catch (InterruptedException e) { Thread.currentThread().interrupt(); }
        if (thread.isAlive()) throw new IllegalStateException("thread " + thread.getName() + " did not end");
      }
    }

    static String describe(Throwable t) { return t == null ? "none" : t.getClass().getName() + ": " + t.getMessage(); }

    static String handle(String name, Cancellable c) { return name + " isCancelled=" + c.isCancelled() + " " + state(c); }

    /** The errors the timer published, then the evidence that Rakka does not compare. */
    String report(ActorSystem sys) {
      joinThreads();
      var log = org.apache.pekko.event.Logging.getLogger(sys.eventStream(), "recovery-sentinel");
      if (throwing) log.info("sentinel"); else log.error("sentinel"); // the observer no longer gets errors once it throws
      await(sentinel, "sentinel");
      if (!expired.isEmpty()) throw new IllegalStateException("timed out: " + expired);
      StringBuilder sb = new StringBuilder("errors=" + errors.size());
      synchronized (errors) {
        for (org.apache.pekko.event.Logging.Error e : errors) {
          // U+2019 is spelled out: JDK 17 encodes standard output by locale.
          String message = String.valueOf(e.message()).replace(String.valueOf((char) 0x2019), "\\u2019");
          sb.append(" [source=").append(e.logSource()).append(" class=").append(e.logClass().getName()).append(" message=").append(message)
              .append(" cause=").append(describe(e.cause())).append(" causeOfCause=").append(describe(e.cause().getCause()))
              .append(" sameInstance=").append(thrown.contains(e.cause())).append(']');
        }
      }
      if (enqueueFails != null) {
        synchronized (dispatch) {
          sb.append(" | dispatch=").append(dispatch.size());
          for (org.apache.pekko.event.Logging.Error e : dispatch) {
            sb.append(" [source=").append(e.logSource()).append(" message=").append(e.message())
                .append(" cause=").append(describe(e.cause())).append(" causeOfCause=").append(describe(e.cause().getCause())).append(']');
          }
        }
      }
      return sb.append(" | evidence: infos=").append(infos.get()).append(" threads=").append(threads.size())
          .append(" uncaught=").append(uncaught.values()).toString();
    }
  }

  /** The case whose {@code thrower} is being created. The cases run one after another. */
  static volatile Recovery throwerOf;

  /** A FIFO queue that throws only when handed the timer failure, and counts those attempts. */
  static final class ThrowerQueue implements org.apache.pekko.dispatch.MessageQueue {
    final ConcurrentLinkedQueue<org.apache.pekko.dispatch.Envelope> queued = new ConcurrentLinkedQueue<>();
    final Recovery recovery = throwerOf;
    @Override public void enqueue(ActorRef receiver, org.apache.pekko.dispatch.Envelope envelope) {
      if (envelope.message() instanceof org.apache.pekko.event.Logging.Error e
          && e.logSource().startsWith("org.apache.pekko.actor.ActorSystemImpl")
          && ("exception on LARS" + (char) 0x2019 + " timer thread").equals(e.message())) {
        recovery.failedEnqueues.incrementAndGet();
        SchedulerOracle.<RuntimeException>thrown(recovery.enqueueFails);
      }
      queued.add(envelope);
    }
    @Override public org.apache.pekko.dispatch.Envelope dequeue() { return queued.poll(); }
    @Override public int numberOfMessages() { return queued.size(); }
    @Override public boolean hasMessages() { return !queued.isEmpty(); }
    @Override public void cleanUp(ActorRef owner, org.apache.pekko.dispatch.MessageQueue deadLetters) {
      for (org.apache.pekko.dispatch.Envelope e; (e = queued.poll()) != null; ) deadLetters.enqueue(owner, e);
    }
  }

  public static final class ThrowerType implements org.apache.pekko.dispatch.MailboxType {
    public ThrowerType(ActorSystem.Settings settings, com.typesafe.config.Config config) {}
    @Override public org.apache.pekko.dispatch.MessageQueue create(scala.Option<ActorRef> owner, scala.Option<ActorSystem> system) {
      return new ThrowerQueue();
    }
  }

  static final class Thrower extends AbstractActor {
    @Override public Receive createReceive() { return receiveBuilder().matchAny(m -> {}).build(); }
  }

  static final class RecoveryObserver extends AbstractActor {
    private final Recovery recovery;
    RecoveryObserver(Recovery recovery) { this.recovery = recovery; }
    @Override public Receive createReceive() {
      return receiveBuilder().match(org.apache.pekko.event.Logging.Error.class, e -> {
        if (e.logSource().startsWith("org.apache.pekko.actor.ActorSystemImpl")) recovery.errors.add(e);
        else if ("recovery-sentinel".equals(e.logSource())) recovery.sentinel.countDown();
        else if (e.logSource().endsWith("/user/thrower")) recovery.dispatch.add(e);
      }).match(org.apache.pekko.event.Logging.Info.class, e -> {
        if ("starting new LARS thread".equals(e.message())) recovery.infos.incrementAndGet();
        else if ("recovery-sentinel".equals(e.logSource())) recovery.sentinel.countDown();
      }).build();
    }
  }

  interface RecoveryScript { String play(Recovery recovery) throws Exception; }

  static String recover(String overrides, java.util.function.Consumer<Recovery> beforeRefusing, RecoveryScript script) throws Exception {
    final java.io.PrintStream real = System.out;
    System.setOut(new java.io.PrintStream(java.io.OutputStream.nullOutputStream()));
    ActorSystem sys = null;
    Recovery recovery = new Recovery();
    try {
      sys = ActorSystem.create("recovery", ConfigFactory.parseString("pekko.loglevel = INFO\npekko.stdout-loglevel = OFF\npekko.log-dead-letters = off\npekko.use-slf4j = off"
          + "\nthrower-mailbox.mailbox-type = \"pilot.SchedulerOracle$ThrowerType\""));
      ActorRef observer = sys.actorOf(Props.create(RecoveryObserver.class, () -> new RecoveryObserver(recovery)), "observer");
      sys.eventStream().subscribe(observer, org.apache.pekko.event.Logging.Error.class);
      sys.eventStream().subscribe(observer, org.apache.pekko.event.Logging.Info.class);
      recovery.sys = sys;
      recovery.observer = observer;
      recovery.start(sys, overrides, beforeRefusing);
      String contract = script.play(recovery);
      return contract + recovery.report(sys);
    } finally {
      try {
        if (recovery.scheduler != null && !recovery.closed) recovery.scheduler.close();
        if (sys != null) { sys.terminate(); sys.getWhenTerminated().toCompletableFuture().get(10, TimeUnit.SECONDS); }
      } finally { System.setOut(real); }
    }
  }

  static String restartsOnTheSameWheel(Recovery r) throws Exception {
    r.ordinary("P", 9);
    r.ordinary("A", 1);
    r.killer(1, 1, () -> {});
    r.ordinary("B", 1);
    r.ordinary("C", 2);
    r.killer(2, 3, () -> {});
    List<List<String>> perWake = new ArrayList<>();
    for (int i = 0; i < 10; i++) {
      r.wakes.add(Recovery.TICK);
      r.awaitWait();
      perWake.add(r.drain());
    }
    return "perWake=" + perWake + " close=" + r.closeScheduler() + " ";
  }

  record Closing(Cancellable p, Cancellable o, String close) {}

  /** {@code SCH-TR-02, 06, 07}: a killer ends the timer thread once {@code close()} has begun. */
  static Closing closeWhileKillerRuns(Recovery r) throws Exception {
    CountDownLatch inKiller = new CountDownLatch(1);
    Cancellable p = r.onClose("P", 5);
    r.killer(1, 1, () -> {
      r.onClose("Q", 1);
      inKiller.countDown();
      r.await(r.closing, "close");
    });
    r.onClose("R", 1);
    r.onClose("F", 2);
    Cancellable o = r.ordinary("O", 2);
    r.wakes.add(Recovery.TICK);
    r.awaitWait();
    r.wakes.add(Recovery.TICK);
    r.await(inKiller, "K1");
    return new Closing(p, o, r.closeScheduler());
  }

  static String failsOnceClosing(Recovery r) throws Exception {
    Closing c = closeWhileKillerRuns(r);
    List<String> ranOnClose = r.drain();
    System.err.println("DIAG ranOnClose in order=" + ranOnClose);
    Collections.sort(ranOnClose);
    return "ranOnClose=" + ranOnClose + " onTheCaller=" + r.ranOn.equals(Set.of(Thread.currentThread())) + " close=" + c.close()
        + " | " + Recovery.handle("P", c.p()) + " | " + Recovery.handle("O", c.o()) + " | ";
  }

  static String failsBeforeAnyClose(Recovery r) throws Exception {
    r.subscribeThrower(new RuntimeException("plain"));
    r.killer(1, 1, () -> {});
    Cancellable p = r.onClose("P", 5), o = r.ordinary("O", 2);
    r.wakes.add(Recovery.TICK);
    r.awaitWait();
    r.wakes.add(Recovery.TICK);
    r.joinThreads();
    return "timer=ended | late=" + r.attempt(1) + " | first close=" + r.closeScheduler() + " | second close=" + r.closeScheduler()
        + " | L1 received=" + r.received.get() + " | ran=" + r.drain() + " | " + Recovery.handle("P", p) + " | " + Recovery.handle("O", o) + " | ";
  }

  static String timesOutOnceClosing(Recovery r, Throwable failure) throws Exception {
    r.subscribeThrower(failure);
    Closing c = closeWhileKillerRuns(r);
    String second = r.closeScheduler();
    r.joinThreads();
    return "close=" + c.close() + " | second close=" + second + " | L1 received=" + r.received.get() + " | timer=ended | ran=" + r.drain()
        + " | " + Recovery.handle("P", c.p()) + " | " + Recovery.handle("O", c.o()) + " | ";
  }

  /** {@code SCH-TR-10}: what is left of the wheel and of the queue, run by {@code close()} in the order it is handed over. */
  static String handsOverInOrder(Recovery r) throws Exception {
    CountDownLatch inKiller = new CountDownLatch(1);
    r.onClose("F", 2);
    r.onClose("Y", 4);
    r.killer(1, 1, () -> {
      r.onClose("Q1", 1);
      r.onClose("Q2", 1);
      inKiller.countDown();
      r.await(r.closing, "close");
    });
    r.onClose("R1", 1);
    r.onClose("W", 3);
    r.onClose("R2", 1);
    r.wakes.add(Recovery.TICK);
    r.awaitWait();
    r.wakes.add(Recovery.TICK);
    r.await(inKiller, "K1");
    String close = r.closeScheduler();
    return "ran=" + r.drain() + " onTheCaller=" + r.ranOn.equals(Set.of(Thread.currentThread())) + " close=" + close + " | ";
  }

  static String failsOnceClosingWithAThrower(Recovery r, Throwable fails) throws Exception {
    r.subscribeThrowerActor(fails);
    String pending = failsOnceClosing(r);
    return pending + "enqueued L1=" + r.failedEnqueues.get() + " | ";
  }

  static String replacementRefused(Recovery r) throws Exception {
    var q = new java.util.concurrent.atomic.AtomicReference<Cancellable>();
    Cancellable s = r.onClose("S", 5);
    r.killer(1, 1, () -> q.set(r.onClose("Q", 1)));
    Cancellable inBucket = r.onClose("R", 1), l = r.onClose("L", 2), o = r.ordinary("O", 2);
    r.wakes.add(Recovery.TICK);
    r.awaitWait();
    r.wakes.add(Recovery.TICK);
    r.joinThreads();
    return "zero => " + r.attempt(0) + " | one tick => " + r.attempt(1) + " | close=" + r.closeScheduler() + " | ran=" + r.drain()
        + " | " + Recovery.handle("S", s) + " | " + Recovery.handle("R", inBucket) + " | " + Recovery.handle("L", l)
        + " | " + Recovery.handle("O", o) + " | " + Recovery.handle("Q", q.get()) + " | ";
  }

  static String closesWhileRefused(Recovery r) throws Exception {
    r.killer(1, 1, () -> {});
    Cancellable inBucket = r.onClose("R", 1), l = r.onClose("L", 2);
    r.wakes.add(Recovery.TICK);
    r.awaitWait();
    r.wakes.add(Recovery.TICK);
    r.await(r.startEntered, "start");
    long began = System.nanoTime();
    String close = r.closeScheduler();
    boolean early = System.nanoTime() - began < 250 * MS;
    r.joinThreads();
    return "close=" + close + " early=" + early + " | second close=" + r.closeScheduler() + " | one tick => " + r.attempt(1)
        + " | ran=" + r.drain() + " | " + Recovery.handle("R", inBucket) + " | " + Recovery.handle("L", l) + " | ";
  }

  static String state(Cancellable c) {
    boolean first = c.cancel(), after = c.isCancelled(), second = c.cancel();
    return "cancel=" + first + " isCancelled=" + after + " cancel=" + second + " isCancelled=" + c.isCancelled();
  }

  static final long MS = 1_000_000L;
  /** {@code Int.MaxValue} ticks of 10 ms. */
  static final long LARGEST = Integer.MAX_VALUE * 10L * MS;

  static String attempt(Env e, long nanos) {
    try { return state(e.once(nanos, e.target, "far", ActorRef.noSender())); } catch (Throwable t) { return err(t); }
  }

  static String attemptRepeat(Env e, long initialNanos, long nanos) {
    try { return state(e.repeat(initialNanos, nanos, e.target, "far", ActorRef.noSender())); } catch (Throwable t) { return err(t); }
  }

  static boolean awaitTerminated(ActorRef ref) throws InterruptedException {
    long deadline = System.nanoTime() + 5_000 * MS;
    while (!((InternalActorRef) ref).isTerminated()) {
      if (System.nanoTime() > deadline) return false;
      Thread.sleep(2);
    }
    return true;
  }

  private static void registerFixedDelay() {
    run("SCH-FD-01 the message repeats with the given sender, never before the initial delay and the delays; cancel stops it", () -> {
      try (Env e = new Env("sch")) {
        long start = System.nanoTime();
        Cancellable c = e.repeat(50 * MS, 600 * MS, e.target, "tick", e.asker);
        String seen = e.next() + " | " + e.next() + " | " + e.next();
        boolean early = System.nanoTime() - start < 1250 * MS;
        String state = state(c);
        e.once(900 * MS, e.target, "marker", ActorRef.noSender());
        return seen + " | early=" + early + " | " + state + " | next=" + e.next();
      }
    });
    run("SCH-FD-02 a repetition cancelled during the initial delay sends nothing", () -> {
      try (Env e = new Env("sch")) {
        Cancellable c = e.repeat(1000 * MS, 100 * MS, e.target, "cancelled", ActorRef.noSender());
        String before = "isCancelled=" + c.isCancelled() + " " + state(c);
        e.once(1500 * MS, e.target, "marker", ActorRef.noSender());
        return before + " | next=" + e.next();
      }
    });
    run("SCH-FD-03 an initial delay of zero sends at once, and the repetition can still be cancelled", () -> {
      try (Env e = new Env("sch")) {
        Cancellable c = e.repeat(0, 1000 * MS, e.target, "now", ActorRef.noSender());
        String first = e.next(), state = state(c);
        e.once(1500 * MS, e.target, "marker", ActorRef.noSender());
        return first + " | " + state + " | next=" + e.next();
      }
    });
    run("SCH-FD-04 the delay must be positive and within the reach of the wheel, and is checked before the initial delay", () -> {
      try (Env e = new Env("sch")) {
        StringBuilder sb = new StringBuilder("zero => " + attemptRepeat(e, 0, 0));
        sb.append(" | zero, initial too far => ").append(attemptRepeat(e, LARGEST + 1, 0));
        sb.append(" | delay too far => ").append(attemptRepeat(e, 0, LARGEST + 1));
        sb.append(" | initial too far => ").append(attemptRepeat(e, LARGEST + 1, 1000 * MS));
        sb.append(" | largest => ").append(attemptRepeat(e, LARGEST, LARGEST));
        e.once(0, e.target, "marker", ActorRef.noSender());
        return sb.append(" | next=").append(e.next()).toString();
      }
    });
    run("SCH-FD-05 a negative delay is rejected like zero", () -> {
      try (Env e = new Env("sch")) {
        return attemptRepeat(e, 0, -5000 * MS);
      }
    });
    run("SCH-FD-06 a target that stops between two sends gets one more, a dead letter, and the repetition ends uncancelled", () -> {
      try (Env e = new Env("sch")) {
        BlockingQueue<String> letters = new LinkedBlockingQueue<>();
        ActorRef listener = e.sys.actorOf(Props.create(Recorder.class, () -> new Recorder(letters)), "listener");
        e.sys.eventStream().subscribe(listener, DeadLetter.class);
        Cancellable c = e.repeat(0, 600 * MS, e.target, "late", e.asker);
        String first = e.next();
        e.sys.stop(e.target);
        if (!awaitTerminated(e.target)) return "target did not stop";
        String letter = String.valueOf(letters.poll(10, TimeUnit.SECONDS));
        e.once(1500 * MS, listener, "marker", ActorRef.noSender());
        return first + " | " + letter + " | next=" + letters.poll(10, TimeUnit.SECONDS) + " | isCancelled=" + c.isCancelled() + " " + state(c);
      }
    });
    run("SCH-FD-07 deadLetters counts as terminated: it gets the message once and the repetition ends", () -> {
      try (Env e = new Env("sch")) {
        BlockingQueue<String> letters = new LinkedBlockingQueue<>();
        ActorRef listener = e.sys.actorOf(Props.create(Recorder.class, () -> new Recorder(letters)), "listener");
        e.sys.eventStream().subscribe(listener, DeadLetter.class);
        boolean terminated = ((InternalActorRef) e.sys.deadLetters()).isTerminated();
        Cancellable c = e.repeat(100 * MS, 100 * MS, e.sys.deadLetters(), "gone", e.asker);
        String letter = String.valueOf(letters.poll(10, TimeUnit.SECONDS));
        e.once(600 * MS, listener, "marker", ActorRef.noSender());
        return "isTerminated=" + terminated + " | " + letter + " | next=" + letters.poll(10, TimeUnit.SECONDS) + " | isCancelled=" + c.isCancelled() + " " + state(c);
      }
    });
    run("SCH-FD-08 termination discards a pending repetition, and the scheduler then rejects new ones", () -> {
      try (Env other = new Env("other")) {
        Env closing = new Env("closing");
        Cancellable pending = closing.repeat(1000 * MS, 1000 * MS, other.target, "pending", ActorRef.noSender());
        closing.close();
        other.once(1500 * MS, other.target, "marker", ActorRef.noSender());
        StringBuilder sb = new StringBuilder("next=" + other.next() + " | pending: isCancelled=" + pending.isCancelled() + " " + state(pending));
        sb.append(" | initial zero => ").append(attemptRepeat(closing, 0, 1000 * MS));
        sb.append(" | initial 1s => ").append(attemptRepeat(closing, 1000 * MS, 1000 * MS));
        sb.append(" | initial too far => ").append(attemptRepeat(closing, LARGEST + 1, 1000 * MS));
        sb.append(" | delay zero => ").append(attemptRepeat(closing, 1000 * MS, 0));
        return sb.toString();
      }
    });
  }

  private static synchronized void register() {
    if (!CASES.isEmpty()) return;

    run("SCH-SO-01 the message arrives once, not before the delay, with the given sender; it cannot be cancelled afterwards", () -> {
      try (Env e = new Env("sch")) {
        long start = System.nanoTime();
        Cancellable c = e.once(50 * MS, e.target, "tick", e.asker);
        String first = e.next();
        boolean early = System.nanoTime() - start < 50 * MS;
        e.once(50 * MS, e.target, "marker", ActorRef.noSender());
        return first + " | early=" + early + " | " + state(c) + " | next=" + e.next();
      }
    });
    run("SCH-SO-02 a message cancelled before the delay is never sent; only the first cancel succeeds", () -> {
      try (Env e = new Env("sch")) {
        Cancellable c = e.once(1000 * MS, e.target, "cancelled", ActorRef.noSender());
        String before = "isCancelled=" + c.isCancelled() + " " + state(c);
        e.once(1500 * MS, e.target, "marker", ActorRef.noSender());
        return before + " | next=" + e.next();
      }
    });
    run("SCH-SO-03 a delay of zero sends at once and gives a task that is not cancellable", () -> {
      try (Env e = new Env("sch")) {
        Cancellable c = e.once(0, e.target, "now", ActorRef.noSender());
        return e.next() + " | " + state(c);
      }
    });
    run("SCH-SO-04 a negative delay behaves like zero", () -> {
      try (Env e = new Env("sch")) {
        Cancellable c = e.once(-5000 * MS, e.target, "now", ActorRef.noSender());
        return e.next() + " | " + state(c);
      }
    });
    run("SCH-SO-05 the largest delay is Int.MaxValue ticks; the delay is rounded up to the tick before the check", () -> {
      try (Env e = new Env("sch")) {
        return "largest => " + attempt(e, LARGEST) + " | largest+1ns => " + attempt(e, LARGEST + 1);
      }
    });
    run("SCH-SO-06 a target that stopped before the delay elapsed gets nothing: the message is a dead letter", () -> {
      try (Env e = new Env("sch")) {
        BlockingQueue<String> letters = new LinkedBlockingQueue<>();
        ActorRef listener = e.sys.actorOf(Props.create(Recorder.class, () -> new Recorder(letters)), "listener");
        e.sys.eventStream().subscribe(listener, DeadLetter.class);
        e.once(1000 * MS, e.target, "late", e.asker);
        e.sys.stop(e.target);
        long deadline = System.nanoTime() + 5_000 * MS;
        while (!((InternalActorRef) e.target).isTerminated()) {
          if (System.nanoTime() > deadline) return "target did not stop";
          Thread.sleep(2);
        }
        return String.valueOf(letters.poll(10, TimeUnit.SECONDS));
      }
    });
    run("SCH-TE-01 termination discards what is pending without sending it, and the scheduler then rejects every delay", () -> {
      try (Env other = new Env("other")) {
        Env closing = new Env("closing");
        Cancellable pending = closing.once(1000 * MS, other.target, "pending", ActorRef.noSender());
        closing.close();
        other.once(1500 * MS, other.target, "marker", ActorRef.noSender());
        StringBuilder sb = new StringBuilder("next=" + other.next() + " | pending: " + state(pending));
        sb.append(" | zero => ").append(attempt(closing, 0));
        sb.append(" | 1s => ").append(attempt(closing, 1000 * MS));
        sb.append(" | too far => ").append(attempt(closing, LARGEST + 1));
        return sb.toString();
      }
    });
    registerFixedDelay();
    run("SCH-MC-01 manual clock: the sends of each tick of a fixed rate and a fixed delay around a timer that oversleeps",
        () -> "fixed rate " + sendsPerWake(true) + " | fixed delay " + sendsPerWake(false));
    runAtRate("SCH-FR-02 at a fixed rate: a repetition cancelled during the initial delay sends nothing",
        CASES.get("SCH-FD-02 a repetition cancelled during the initial delay sends nothing"));
    runAtRate("SCH-FR-03 at a fixed rate: an initial delay of zero sends at once, and the repetition can still be cancelled",
        CASES.get("SCH-FD-03 an initial delay of zero sends at once, and the repetition can still be cancelled"));
    runAtRate("SCH-FR-04 at a fixed rate: the interval is checked as the delay of a fixed-delay repetition",
        CASES.get("SCH-FD-04 the delay must be positive and within the reach of the wheel, and is checked before the initial delay"));
    runAtRate("SCH-FR-05 at a fixed rate: a repetition cancelled after the initial delay has sent once and sends no more", () -> {
      try (Env e = new Env("sch")) {
        Cancellable c = e.repeat(90 * MS, 1000 * MS, e.target, "tick", ActorRef.noSender());
        String first = e.next(), state = state(c);
        e.once(1500 * MS, e.target, "marker", ActorRef.noSender());
        return first + " | " + state + " | next=" + e.next();
      }
    });
    runAtRate("SCH-FR-06 at a fixed rate: a target that stops between two sends gets one more and the repetition ends uncancelled",
        CASES.get("SCH-FD-06 a target that stops between two sends gets one more, a dead letter, and the repetition ends uncancelled"));
    run("SCH-CF-01 ticks-per-wheel must be a power of two", () -> wheelTable(
        "default", "", "3", "pekko.scheduler.ticks-per-wheel = 3", "1024", "pekko.scheduler.ticks-per-wheel = 1024",
        "6", "pekko.scheduler.ticks-per-wheel = 6", "-3", "pekko.scheduler.ticks-per-wheel = -3"));
    run("SCH-CF-02 tick-duration is read in whole milliseconds, with a minimum of 1 ms that is an error or is adjusted", () -> wheelTable(
        "1ms", "pekko.scheduler.tick-duration = 1ms", "20ms", "pekko.scheduler.tick-duration = 20ms",
        "1500us", "pekko.scheduler.tick-duration = 1500us",
        "1ns on", "pekko.scheduler.tick-duration = 1ns",
        "1ns off", "pekko.scheduler.tick-duration = 1ns\npekko.scheduler.error-on-tick-duration-verification-failed = off",
        "999us on", "pekko.scheduler.tick-duration = 999us"));
    run("SCH-CF-03 ticks-per-wheel of 0", () -> brokenWheel("pekko.scheduler.ticks-per-wheel = 0"));
    run("SCH-CF-04 ticks-per-wheel of Int.MinValue", () -> brokenWheel("pekko.scheduler.ticks-per-wheel = -2147483648"));
    run("SCH-CF-05 a negative shutdown-timeout", () -> brokenWheel("pekko.scheduler.shutdown-timeout = -1s"));
    run("SCH-ST-01 a close past a shutdown-timeout of 250 ms is reported before whenTerminated and runs nothing pending", () -> closeTimesOut("250ms"));
    run("SCH-ST-02 a close past a shutdown-timeout of 1 ms is reported before whenTerminated and runs nothing pending", () -> closeTimesOut("1ms"));
    run("SCH-ST-03 a close past a shutdown-timeout of 0 s is reported before whenTerminated and runs nothing pending", () -> closeTimesOut("0s"));
    Throwable boom = new IllegalStateException("boom"), stop = new InterruptedException("stop");
    run("SCH-RC-01 close runs the run-on-close tasks: neither a non-fatal failure nor a SchedulerException stops it, and an ordinary task is not run",
        () -> closeClassifies(new String[] {"A", "B", "C", "D", "E"}, new Throwable[] {null, boom, new SchedulerException("terminated"), null, null},
            new boolean[] {true, true, true, true, false}, false));
    run("SCH-RC-02 an InterruptedException of a run-on-close task ends close: of three tasks that all throw it, only the first to run does",
        () -> closeClassifies(new String[] {"I1", "I2", "I3"}, new Throwable[] {stop, stop, stop}, new boolean[] {true, true, true}, true));
    run("SCH-RC-03 close on a scheduler over a live system publishes one Logging.Error per non-fatal failure with its original cause, none for a SchedulerException",
        SchedulerOracle::closeObserved);
    run("SCH-TR-01 a failed timer thread is replaced by one that goes on with the same wheel",
        () -> recover("", null, SchedulerOracle::restartsOnTheSameWheel));
    run("SCH-TR-02 a timer thread that fails once close has begun hands over what is pending and is not replaced",
        () -> recover("", null, SchedulerOracle::failsOnceClosing));
    run("SCH-TR-03 a replacement thread that cannot start shuts the scheduler down and nothing pending runs",
        () -> recover("", r -> {}, SchedulerOracle::replacementRefused));
    run("SCH-TR-04 a close that begins while the replacement thread is refused times out",
        () -> recover("pekko.scheduler.shutdown-timeout = 250ms", r -> { r.startEntered.countDown(); r.await(r.closing, "close"); },
            SchedulerOracle::closesWhileRefused));
    run("SCH-TR-05 a failure that leaves the publication before any close is asked times out the first close only",
        () -> recover("pekko.scheduler.shutdown-timeout = 250ms", null, SchedulerOracle::failsBeforeAnyClose));
    run("SCH-TR-06 a non-fatal failure that leaves the publication once close has begun leaves close waiting until it times out",
        () -> recover("pekko.scheduler.shutdown-timeout = 250ms", null, r -> timesOutOnceClosing(r, new RuntimeException("plain"))));
    run("SCH-TR-07 a fatal failure that leaves the publication once close has begun leaves close waiting until it times out",
        () -> recover("pekko.scheduler.shutdown-timeout = 250ms", null, r -> timesOutOnceClosing(r, new OutOfMemoryError("fatal"))));
    run("SCH-TR-10 close hands over what is left in the wheel and then what is queued, each in its order",
        () -> recover("", null, SchedulerOracle::handsOverInOrder));
    run("SCH-CA-01 Cancellable.alreadyCancelled is cancelled, and cancelling it never succeeds", () -> {
      Cancellable c = Cancellable$.MODULE$.alreadyCancelled();
      return "isCancelled=" + c.isCancelled() + " " + state(c);
    });
    run("SCH-TR-08 a subscriber whose queue fails to take the timer failure does not change the hand-over",
        () -> recover("", null, r -> failsOnceClosingWithAThrower(r, new RuntimeException("enqueue fails"))));
    run("SCH-TR-09 a subscriber whose queue is interrupted taking the timer failure does not change the hand-over",
        () -> recover("", null, r -> failsOnceClosingWithAThrower(r, new InterruptedException("stop"))));
  }
}
