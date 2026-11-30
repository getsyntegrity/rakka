package pilot;

import com.typesafe.config.*;
import java.util.*;
import java.util.concurrent.TimeUnit;

/**
 * The origin Typesafe Config 1.4.9 gives to a value in error messages and renders (Q-CFG-15 (a)), for values taken from
 * environment variables, plus the getter clauses found open while measuring it. A case id is {@code <getter> | <hocon>};
 * the output line is that of {@link ConfigHoconOracle}.
 *
 * The variables RAKKA_ENV_* must hold the values of {@link #ENVIRONMENT}: each recorded case sets them
 * (tools/parity/make_oracle_cases.py), and a run without them is refused.
 */
final class ConfigOriginOracle {
  private ConfigOriginOracle() {}

  static final Map<String, String> ENVIRONMENT = Map.of(
      "RAKKA_ENV_TEXT", "abc", "RAKKA_ENV_EMPTY", "", "RAKKA_ENV_BIG", "3000000000", "RAKKA_ENV_NEG", "-1",
      "RAKKA_ENV_INFINITE", "infinite", "RAKKA_ENV_UNLIMITED", "unlimited");

  // new cases go at the end: the recorded case names are numbered in this order
  private static final String[][] CASES = {
    {"dur", "x = ${RAKKA_ENV_TEXT}"}, {"dur", "x = ${RAKKA_ENV_EMPTY}"}, {"dur", "x = ${RAKKA_ENV_INFINITE}"},
    {"dur", "x = ${RAKKA_ENV_NEG}"}, {"dur", "x = null"},
    {"bytes", "x = ${RAKKA_ENV_TEXT}"}, {"bytes", "x = ${RAKKA_ENV_NEG}"}, {"bytes", "x = ${RAKKA_ENV_UNLIMITED}"},
    {"bytes", "x = null"}, {"memory", "x = ${RAKKA_ENV_TEXT}"},
    {"bool", "x = ${RAKKA_ENV_TEXT}"}, {"bool", "x = ${RAKKA_ENV_EMPTY}"}, {"bool", "x = ${RAKKA_ENV_BIG}"},
    {"int", "x = ${RAKKA_ENV_TEXT}"}, {"int", "x = ${RAKKA_ENV_BIG}"}, {"long", "x = ${RAKKA_ENV_TEXT}"},
    {"double", "x = ${RAKKA_ENV_TEXT}"}, {"str", "x = ${RAKKA_ENV_TEXT}"}, {"obj", "x = ${RAKKA_ENV_TEXT}"},
    {"slist", "x = ${RAKKA_ENV_TEXT}"}, {"clist", "x = ${RAKKA_ENV_TEXT}"},
    {"int", "y = ${RAKKA_ENV_TEXT}\nx = ${y}"}, {"int", "x = 1\nx = ${?RAKKA_ENV_TEXT}"},
    {"int", "x { y = ${RAKKA_ENV_TEXT} }"}, {"nested", "x { y = ${RAKKA_ENV_TEXT} }"}, {"subint", "x { y = ${RAKKA_ENV_TEXT} }"},
    {"ilist", "x = [${RAKKA_ENV_TEXT}]"}, {"ilist", "x = [1, ${RAKKA_ENV_BIG}]"}, {"ilist", "x = [3000000000]"},
    {"clist", "x = [${RAKKA_ENV_TEXT}]"}, {"render", "x = ${RAKKA_ENV_TEXT}"}, {"valid", "x = ${RAKKA_ENV_TEXT}"},
    // concatenations
    {"dur", "x = ${RAKKA_ENV_TEXT}s"}, {"dur", "x = 5${RAKKA_ENV_TEXT}"},
    {"bytes", "x = ${RAKKA_ENV_TEXT} ${RAKKA_ENV_TEXT}"}, {"bool", "x = s${RAKKA_ENV_TEXT}"},
    {"int", "x = ${RAKKA_ENV_TEXT}${?RAKKA_ENV_UNSET}"}, {"int", "x = ${RAKKA_ENV_EMPTY}${RAKKA_ENV_TEXT}"},
    {"int", "x = ${?RAKKA_ENV_UNSET} ${RAKKA_ENV_TEXT}"}, {"int", "x = ${RAKKA_ENV_TEXT} \"\""},
    {"int", "x = ${RAKKA_ENV_TEXT} a ${?RAKKA_ENV_UNSET} b"}, {"int", "x = a ${RAKKA_ENV_TEXT} b ${RAKKA_ENV_TEXT}"},
    {"int", "y = q\nx = ${RAKKA_ENV_TEXT}${y} z"}, {"int", "y = ${RAKKA_ENV_TEXT}s\nx = ${y}${y}"},
    {"int", "\ny = ${RAKKA_ENV_TEXT}s\n\nx = t${y}"}, {"int", "x = ${RAKKA_ENV_TEXT}\nx = ${x}s"},
    {"int", "y = a\nz = b\n\nx = ${y}${z}${RAKKA_ENV_TEXT}"}, {"int", "y = a\n\nx = b${y}"},
    {"int", "y = ${RAKKA_ENV_TEXT}s\nz = ${y}${y}\nx = ${z}${y}"}, {"ilist", "x = [a${RAKKA_ENV_TEXT}]"},
    {"render", "x = ${RAKKA_ENV_TEXT}s"}, {"render", "y = ${RAKKA_ENV_TEXT}\nx = ${y}${y}"},
    {"render", "y = ${RAKKA_ENV_TEXT}s\nx = ${y}${y}"}, {"render", "x = [q${RAKKA_ENV_TEXT}, ${RAKKA_ENV_TEXT}]"},
    // the two quoted boolean literals the BOOL-* cases of ConfigHoconOracle lack
    {"bool", "x = \"no\""}, {"bool", "x = \"false\""},
    // the duration unit `m` and the long unit names the DUR-* cases of ConfigHoconOracle lack, through getDuration
    {"dur", "x = 5 m"}, {"dur", "x = 5m"}, {"dur", "x = 6000000 nanos"}, {"dur", "x = 7000000 nanoseconds"},
    {"dur", "x = 8000 micros"}, {"dur", "x = 9000 microseconds"}, {"dur", "x = 2 seconds"},
    // toString of a Deploy whose strings are read from its configuration (Q-CFG-39): environment value alone, partial
    // and nested, and none
    {"deploy", "dispatcher = ${RAKKA_ENV_TEXT}\nmailbox = plain"},
    {"deploy", "dispatcher = d\nmailbox = p-${RAKKA_ENV_TEXT}\no { l = [v, [q${RAKKA_ENV_TEXT}]] }"},
    {"deploy", "dispatcher = d\nmailbox = m\no { l = [v] }"},
    // getBytes and getMemorySize of numbers and of strings that hold one, at and beyond the limits of a long (AC-CFG-017.3)
    {"bytes", "x = 9223372036854775807"}, {"bytes", "x = 9223372036854775808"}, {"bytes", "x = -9223372036854775809"},
    {"bytes", "x = 100000000000000000000"}, {"bytes", "x = \"9223372036854775808\""}, {"bytes", "x = 1e19"},
    {"bytes", "x = -1"}, {"bytes", "x = \"-1\""}, {"bytes", "x = -1.5"}, {"bytes", "x = 1.9"}, {"bytes", "x = \"1.9\""},
    {"bytes", "x = \"1e3\""}, {"bytes", "x = \"NaN\""}, {"bytes", "x = \" 12 \""}, {"bytes", "x = \"0x1p4\""},
    {"bytes", "x = \"12d\""}, {"bytes", "x = true"}, {"bytes", "x = [1]"}, {"bytes", "x = {a:1}"}, {"bytes", "x = \"\""},
    {"bytes", "x = 9223372036854775808 B"}, {"bytes", "x = -9223372036854775809 B"},
    {"memory", "x = 9223372036854775808"}, {"memory", "x = -1"}, {"memory", "x = \"-1\""}, {"memory", "x = -1.5"},
    {"memory", "x = 1.9"}, {"memory", "x = -0.5"}, {"memory", "x = true"},
    // the neighbouring number getters
    {"long", "x = 9223372036854775808"}, {"long", "x = \"-9223372036854775809\""}, {"int", "x = 9223372036854775808"},
    {"ilist", "x = [9223372036854775808]"}, {"double", "x = 9223372036854775808"},
    {"dur", "x = 9223372036854775807"}, {"dur", "x = 9223372036854775808"}, {"dur", "x = \"9223372036854775808\""},
    {"dur", "x = -9223372036854775809"}, {"dur", "x = 9223372036854775808 ms"}, {"dur", "x = 1e19"},
    {"dur", "x = true"},
    // numbers as Java reads them from a string (AC-CFG-017.3, independent review)
    {"long", "x = \"\u0661\u0662\""}, {"long", "x = \u0661"}, {"int", "x = \"\uff19\""}, {"long", "x = \"+\u096b\""},
    {"double", "x = \"\uff19\""}, {"double", "x = \"\uff19.5\""}, {"bytes", "x = \"\uff19\""}, {"bytes", "x = \"\uff19 KiB\""},
    {"bytes", "x = \"1.\uff19 KiB\""}, {"bytes", "x = \"1e\uff12 B\""}, {"memory", "x = \"\uff19\""}, {"dur", "x = \"\uff19 s\""},
    {"long", "x = 0x1p9223372036854775808"}, {"long", "x = \"-0x1p9223372036854775808\""}, {"long", "x = \"0x1p-9223372036854775808\""},
    {"double", "x = \"0x0p99999999999999999999\""}, {"double", "x = \"0xc5c484ddcee511p-1079\""},
    {"double", "x = \"0x100000000000000000000000000000000000000p-150\""},
    {"double", "x = \"0x1.00000000000008000000000000000000000001p0\""}, {"double", "x = \"0x1.00000000000008p0\""},
    {"double", "x = \"0x1.00000000000018p0\""}, {"double", "x = \"0x1.fffffffffffff8p1023\""},
    {"long", "x = \"0x1.fffffffffffff7ffffffffffffffffffffp62\""}, {"double", "x = \"1e99999999999999999999\""},
    // durations, units, exponents and doubles (AC-CFG-017.2 and .3, independent review)
    {"dur", "x = \"-0x0p0\""}, {"dur", "x = 0x1p-1074"}, {"dur", "x = \"0x1p4 s\""}, {"dur", "x = \"\\u000112\""},
    {"dur", "x = \"12\\u0001\""}, {"dur", "x = \"12 \\u0001s\""}, {"dur", "x = \"\\u000112 s\""}, {"dur", "x = \"\\u001c12\""},
    {"dur", "x = \"\\u008512\""}, {"dur", "x = \"\\ufeff12\""}, {"bytes", "x = \"\\u001c12 B\""}, {"bytes", "x = \"\\u008512 B\""},
    {"bytes", "x = \"\\ufeff12 B\""}, {"bytes", "x = \"5 \u00b5s\""}, {"dur", "x = \"5 \u00b5s\""}, {"bytes", "x = \"1 \u6f22\""},
    {"bytes", "x = \"1 \u0345\""}, {"bytes", "x = \"1 \u2160\""}, {"bytes", "x = \"\uff4b\""}, {"dur", "x = \"5 \uff53\""},
    {"bytes", "x = \"189985e-1000000000000 B\""}, {"memory", "x = \"189985e-1000000000000 B\""}, {"bytes", "x = \"1e-2147483648 B\""},
    {"bytes", "x = \"0.0e2147483648 B\""}, {"bytes", "x = \"1.5e-2147483647 B\""}, {"bytes", "x = \"0e-2147483647 B\""},
    {"bytes", "x = \"1e10001 B\""}, {"memory", "x = 46E"}, {"memory", "x = 8E"}, {"memory", "x = \"8 EiB\""}, {"memory", "x = \"-46E\""},
    {"memory", "x = 7E"}, {"double", "x = -0.0"}, {"double", "x = -0.0e0"}, {"double", "x = \"-0.0\""}, {"double", "x = 5e18"},
    {"long", "x = -0.0"}, {"str", "x = -0.0"},
    // the raw white space around unquoted tokens and path expressions (AC-CFG-017.2, .4, .5 and AC-UTIL-002.4): U+001C to
    // U+001F and U+FEFF are white space, U+0085 is not
    {"bool", "x = on\u001c"}, {"bool", "x = true\u001f"}, {"bool", "x = \u001con"}, {"bool", "x = on\u0085"},
    {"bool", "x = \u0085on"}, {"bool", "x = off﻿"}, {"str", "x = infinite\u001c"}, {"str", "x = infinite\u0085"},
    {"str", "x = unlimited\u001f"}, {"str", "x = \u001eoff"}, {"dur", "x = 12\u0085"}, {"dur", "x = 12\u001c"},
    {"dur", "x = 5s\u001f"}, {"dur", "x = \u001d5 s"}, {"dur", "x = \u00855s"}, {"int", "y = 1\nx = ${\u001cy}"},
    {"int", "y = 1\nx = ${y\u001f}"}, {"int", "y = 1\nx = ${y\u0085}"}, {"str", "x = a﻿"}, {"str", "x = a\u001cb"},
    {"int", "x\u001c = 7"}, {"str", "x = \"a\"\u001c\"b\""},
  };

  private static String call(String getter, String hocon) {
    Config c = ConfigFactory.parseString(hocon).resolve();
    return switch (getter) {
      case "dur" -> c.getDuration("x", TimeUnit.MILLISECONDS) + "";
      case "bytes" -> c.getBytes("x") + "";
      case "memory" -> c.getMemorySize("x").toBytes() + "";
      case "bool" -> c.getBoolean("x") + "";
      case "int" -> c.getInt("x") + "";
      case "long" -> c.getLong("x") + "";
      case "double" -> c.getDouble("x") + "";
      case "str" -> c.getString("x");
      case "obj" -> c.getConfig("x").root().render(ConfigRenderOptions.concise());
      case "slist" -> c.getStringList("x") + "";
      case "ilist" -> c.getIntList("x") + "";
      case "clist" -> c.getConfigList("x").size() + "";
      case "nested" -> c.getInt("x.y") + "";
      case "subint" -> c.getConfig("x").getInt("y") + "";
      case "render" -> c.root().render(ConfigRenderOptions.defaults().setShowEnvVariableValues(false));
      case "deploy" -> new org.apache.pekko.actor.Deploy("/a", c, org.apache.pekko.routing.NoRouter$.MODULE$,
          org.apache.pekko.actor.NoScopeGiven$.MODULE$, c.getString("dispatcher"), c.getString("mailbox")).toString();
      case "valid" -> {
        c.checkValid(ConfigFactory.parseString("x { y = 1 }"));
        yield "valid";
      }
      default -> throw new IllegalStateException(getter);
    };
  }

  static List<String> ids() {
    List<String> ids = new ArrayList<>();
    // the backslash of a HOCON escape is itself escaped, so that unesc gives the document back
    for (String[] c : CASES) ids.add(UtilCoreOracle.esc((c[0] + " | " + c[1]).replace("\\u", "\\u005Cu")));
    return ids;
  }

  static String line(String escapedId) {
    ENVIRONMENT.forEach((name, value) -> {
      if (!value.equals(System.getenv(name))) throw new IllegalStateException("variable " + name + " is not set as recorded");
    });
    String id = UtilCoreOracle.unesc(escapedId);
    int bar = id.indexOf(" | ");
    String r;
    try {
      r = "ok " + call(id.substring(0, bar), id.substring(bar + 3));
    } catch (Throwable t) {
      r = "ERR " + t.getClass().getSimpleName() + " [" + t.getMessage() + "]";
    }
    return UtilCoreOracle.esc(id + " -> " + r);
  }
}
