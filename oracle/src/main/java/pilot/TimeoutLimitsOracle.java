package pilot;

import java.time.Duration;
import java.util.concurrent.TimeUnit;
import org.apache.pekko.util.Timeout;

/**
 * Oracle cases of the negative side of {@code Timeout} (AC-UTIL-001): the longest negative length of each unit, the
 * length just past it, and {@code Timeout.create} with negative {@code java.time.Duration}s at and beyond the range.
 * Registered at the END of the util-core list by {@link UtilCoreOracle}.
 */
final class TimeoutLimitsOracle {
  private TimeoutLimitsOracle() {}

  private static void run(String id, java.util.concurrent.Callable<String> f) { UtilCoreOracle.run(id, f); }

  private static void created(String id, java.util.function.Supplier<Duration> duration) {
    run(id, () -> UtilCoreOracle.nanos(Timeout.create(duration.get())));
  }

  static void register() {
    for (TimeUnit u : TimeUnit.values()) {
      long max = u.convert(Long.MAX_VALUE, TimeUnit.NANOSECONDS);
      run("TO-NEG-MAX " + u, () -> "length=" + -max + " " + UtilCoreOracle.nanos(Timeout.apply(-max, u)));
      // For NANOSECONDS -max - 1 is Long.MIN_VALUE.
      run("TO-NEG-OVER " + u, () -> UtilCoreOracle.nanos(Timeout.apply(-max - 1, u)));
    }
    // java.time.Duration is signed; std::time::Duration is not.
    created("TO-NEG-CREATE-01 create(ofNanos(-Long.MAX_VALUE))", () -> Duration.ofNanos(-Long.MAX_VALUE));
    created("TO-NEG-CREATE-02 create(ofNanos(Long.MIN_VALUE))", () -> Duration.ofNanos(Long.MIN_VALUE));
    created("TO-NEG-CREATE-03 create(ofSeconds(-9223372036))", () -> Duration.ofSeconds(-9_223_372_036L));
    created("TO-NEG-CREATE-04 create(ofSeconds(-9223372037))", () -> Duration.ofSeconds(-9_223_372_037L));
    created("TO-NEG-CREATE-05 create(ofSeconds(Long.MIN_VALUE))", () -> Duration.ofSeconds(Long.MIN_VALUE));
    created("TO-NEG-CREATE-06 create(ofSeconds(Long.MIN_VALUE, 1))", () -> Duration.ofSeconds(Long.MIN_VALUE, 1));
  }
}
