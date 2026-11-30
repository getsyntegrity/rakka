package pilot;

import com.typesafe.config.ConfigFactory;
import java.nio.ByteBuffer;
import java.util.*;
import java.util.concurrent.Callable;
import org.apache.pekko.actor.ActorSystem;
import org.apache.pekko.actor.ExtendedActorSystem;
import org.apache.pekko.serialization.*;
import org.apache.pekko.util.ByteString;

/**
 * Oracle for rows AC-SER-001..003 and AC-SER-009: what Apache Pekko 2.0.0 observably does with the serializers of
 * reference.conf, the resolution of a class, deserialization by identifier and manifest, and loading failures.
 *
 * <p>Output contract: {@code <CASE-ID> -> ok <result>} or {@code <CASE-ID> -> ERR <ExceptionSimpleName> [<message>]}.
 */
final class SerializationOracle {
  private SerializationOracle() {}

  static final Map<String, Callable<String>> CASES = new LinkedHashMap<>();

  public interface Marker {}
  public static class Simple implements Marker {}
  public static class A {}
  public static class D extends A {}
  public static class E extends D {}
  public static class Unbound {}

  /** Serializer {@code name} with a fixed identifier; its bytes are empty and it reads back the manifest it got. */
  public abstract static class Fixed extends JSerializer {
    private final int id;
    Fixed(int id) { this.id = id; }
    @Override public int identifier() { return id; }
    @Override public boolean includeManifest() { return false; }
    @Override public byte[] toBinary(Object o) { return new byte[0]; }
    @Override public Object fromBinaryJava(byte[] bytes, Class<?> manifest) {
      return manifest == null ? "none" : manifest.getName();
    }
  }

  public static class Noop extends Fixed { public Noop() { super(9001); } }
  public static class Other extends Fixed { public Other() { super(9002); } }
  public static class Same extends Fixed { public Same() { super(9999); } }
  public static class SameToo extends Fixed { public SameToo() { super(9999); } }
  public static class Manifested extends Fixed {
    public Manifested() { super(9003); }
    @Override public boolean includeManifest() { return true; }
  }

  /** Its payload holds the number of payloads it still encloses. */
  public static class Nesting extends Fixed {
    private final ExtendedActorSystem system;
    public Nesting(ExtendedActorSystem system) { super(9004); this.system = system; }
    @Override public Object fromBinaryJava(byte[] bytes, Class<?> manifest) {
      if (bytes[0] > 0) {
        SerializationExtension.get(system).deserialize(new byte[] {(byte) (bytes[0] - 1)}, 9004, "").get();
      }
      return "read";
    }
  }

  private static final String BASE = "pekko.loglevel = OFF\npekko.stdout-loglevel = OFF\n";
  private static final String P = "pilot.SerializationOracle$";
  private static final String USER = "pekko.actor.serialization-max-nesting-depth = 2\n"
      + "pekko.actor.serializers { noop = \"" + P + "Noop\", other = \"" + P + "Other\", manifested = \"" + P
      + "Manifested\", nesting = \"" + P + "Nesting\" }\n"
      + "pekko.actor.serialization-bindings { \"" + P + "Marker\" = noop, \"" + P + "A\" = other, \"" + P
      + "D\" = noop }\n";

  private static ActorSystem shared;

  private static ActorSystem system(String overrides) {
    return ActorSystem.create("serialization", ConfigFactory.parseString(BASE + overrides).withFallback(ConfigFactory.load()));
  }

  private static Serialization ser() {
    if (shared == null) shared = system(USER);
    return SerializationExtension.get(shared);
  }

  private static String hex(byte[] bytes) {
    StringBuilder out = new StringBuilder();
    for (byte b : bytes) out.append(String.format("%02x", b & 0xff));
    return out.toString();
  }

  private static byte[] unhex(String text) {
    byte[] out = new byte[text.length() / 2];
    for (int i = 0; i < out.length; i++) out[i] = (byte) Integer.parseInt(text.substring(2 * i, 2 * i + 2), 16);
    return out;
  }

  private static String written(Object o) {
    org.apache.pekko.serialization.Serializer s = ser().findSerializerFor(o);
    return "id=" + s.identifier() + " manifest=" + Serializers.manifestFor(s, o) + " bytes=" + hex(ser().serialize(o).get());
  }

  private static String read(int id, String bytes) {
    Object o = ser().deserialize(unhex(bytes), id, "").get();
    return o instanceof ByteString b ? "bytestring " + hex(b.toArray()) : String.valueOf(o);
  }

  private static String chosen(Class<?> c) throws java.io.NotSerializableException {
    org.apache.pekko.serialization.Serializer s = ser().serializerFor(c);
    return s.identifier() + " " + s.getClass().getName();
  }

  /** Writes into a buffer of {@code room} bytes in the default (big-endian) order; shows what is left in it. */
  private static String buffered(Object o, int room) {
    ByteBuffer buffer = ByteBuffer.allocate(room);
    try {
      ((ByteBufferSerializer) ser().findSerializerFor(o)).toBinary(o, buffer);
    } catch (RuntimeException e) {
      return e.getClass().getSimpleName() + " " + hex(buffer.array());
    }
    return "ok " + hex(buffer.array());
  }

  private static String loaded(String overrides) {
    ActorSystem system = system(overrides);
    system.terminate();
    return "created";
  }

  private static void run(String id, Callable<String> f) {
    if (CASES.put(UtilCoreOracle.esc(id), f) != null) throw new IllegalStateException("duplicate case id " + id);
  }

  static List<String> ids() {
    register();
    return new ArrayList<>(CASES.keySet());
  }

  static String line(String escapedId) {
    register();
    Callable<String> f = CASES.get(escapedId);
    if (f == null) throw new IllegalArgumentException("unknown case id " + escapedId);
    String r;
    try {
      r = "ok " + f.call();
    } catch (Throwable t) {
      r = "ERR " + t.getClass().getSimpleName() + " [" + t.getMessage() + "]";
    }
    return UtilCoreOracle.esc(UtilCoreOracle.unesc(escapedId) + " -> " + r);
  }

  private static void register() {
    if (!CASES.isEmpty()) return;
    for (long v : new long[] {0, 1, -1, 258, Long.MIN_VALUE, Long.MAX_VALUE}) run("LONG-" + v, () -> written(v));
    for (int v : new int[] {0, 1, -1, 258, Integer.MIN_VALUE, Integer.MAX_VALUE}) run("INT-" + v, () -> written(v));
    for (String v : new String[] {"", "hello", "árvíz"}) run("STR-[" + v + "]", () -> written(v));
    run("BOOL-true", () -> written(true));
    run("BOOL-false", () -> written(false));
    run("BYTESTRING-abc", () -> written(ByteString.fromString("abc")));
    run("BYTES-abc", () -> written(new byte[] {97, 98, 99}));
    run("NULL", () -> "id=" + ser().findSerializerFor(null).identifier() + " bytes=" + hex(ser().findSerializerFor(null).toBinary(null)));
    // A null message into the integer serializers (Q-SER-7; Rust has no such input).
    for (Class<?> c : new Class<?>[] {Long.class, Integer.class}) {
      String name = c == Long.class ? "long" : "int";
      run("NULL-" + name, () -> hex(ser().serializerFor(c).toBinary(null)));
      run("NULL-" + name + "-buffer", () -> {
        ByteBuffer buffer = ByteBuffer.allocate(16);
        ((ByteBufferSerializer) ser().serializerFor(c)).toBinary(null, buffer);
        return hex(Arrays.copyOf(buffer.array(), buffer.position()));
      });
    }
    // Malformed UTF-8: what the JVM puts in place of it.
    for (String v : new String[] {"61ff", "c3", "e282", "e28261", "eda080", "f0808080", "c0af", "f4908080", "80bf"}) {
      run("UTF8-" + v, () -> hex(((String) ser().deserialize(unhex(v), 20, "").get()).getBytes(java.nio.charset.StandardCharsets.UTF_8)));
    }
    run("READ-long-short", () -> read(18, "010203"));
    run("READ-long-extra", () -> read(18, "010000000000000009"));
    run("READ-int-short", () -> read(19, ""));
    run("READ-int-extra", () -> read(19, "0201000009"));
    run("READ-bool-ff", () -> read(35, "ff"));
    run("READ-bool-empty", () -> read(35, ""));
    run("READ-bool-extra", () -> read(35, "0100"));
    run("WRITE-bool-string", () -> hex(ser().serializerFor(Boolean.class).toBinary("hello")));
    run("BUFFER-long", () -> buffered(258L, 8));
    run("BUFFER-long-overflow", () -> buffered(258L, 4));
    run("BUFFER-int", () -> buffered(258, 4));
    run("BUFFER-string-overflow", () -> buffered("abc", 2));
    run("BUFFER-bytestring-overflow", () -> buffered(ByteString.fromString("abc"), 2));
    run("RESOLVE-marker-class", () -> chosen(Simple.class));
    run("RESOLVE-superclass", () -> chosen(A.class));
    run("RESOLVE-subclass", () -> chosen(D.class));
    run("RESOLVE-sub-subclass", () -> chosen(E.class));
    run("RESOLVE-unbound", () -> chosen(Unbound.class));
    run("MANIFEST-included", () -> String.valueOf(ser().deserialize(new byte[0], 9003, P + "Simple").get()));
    run("MANIFEST-empty", () -> String.valueOf(ser().deserialize(new byte[0], 9003, "").get()));
    run("MANIFEST-unused", () -> String.valueOf(ser().deserialize(new byte[0], 9001, "no.such.Class").get()));
    run("MANIFEST-unknown", () -> String.valueOf(ser().deserialize(new byte[0], 9003, "no.such.Class").get()));
    run("ID-unknown", () -> String.valueOf(ser().deserialize(new byte[0], 999, "m").get()));
    run("ID-unknown-buffer", () -> String.valueOf(ser().deserializeByteBuffer(ByteBuffer.allocate(0), -1, "")));
    run("NEST-at-limit", () -> read(9004, "01"));
    run("NEST-beyond-limit", () -> read(9004, "02"));
    run("NEST-after-failure", () -> read(9004, "01"));
    run("LOAD-unknown-serializer", () -> loaded("pekko.actor.serializers.doe = \"john.is.not.here\""));
    run("LOAD-unknown-class", () -> loaded("pekko.actor.serialization-bindings { \"com.acme.Nope\" = bytes }"));
    run("LOAD-unknown-alias", () -> loaded("pekko.actor.serialization-bindings { \"java.lang.String\" = nope }"));
    run("LOAD-duplicate-identifier", () -> loaded("pekko.actor.serializers { one = \"" + P + "Same\", two = \"" + P + "SameToo\" }"));
    run("LOAD-identifier-zero", () -> loaded("pekko.actor.serialization-identifiers.primitive-long = 0"));
  }
}
