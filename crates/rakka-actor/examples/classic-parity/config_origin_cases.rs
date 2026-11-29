// Derived from Apache Pekko 2.0.0 actor/src/main/resources/reference.conf (Apache-2.0).
//! Cases of the configuration origin oracle (`ConfigOriginOracle.java`): the origin of environment values in error
//! messages and renders. A case id is `<getter> | <hocon>`; the ids are the oracle's own list, so that no case table
//! is written twice. The `RAKKA_ENV_*` variables the documents refer to are set by whoever runs the cases.

use crate::text_escape::{escape_non_ascii_units, unescape_units};
use rakka_actor::actor::{Deploy, RouterConfig, Scope};
use rakka_actor::config::{Config, ConfigError};
use rakka_actor::util::TimeUnit;

const ORACLE_IDS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../cases/oracle-ids/config-origin.txt"
));

/// `Double.toString` for the values of these cases.
fn java_double(value: f64) -> String {
    if value.is_infinite() {
        return format!("{value}").replace("inf", "Infinity");
    }
    if value == 0.0 || (1e-3..1e7).contains(&value.abs()) {
        return format!("{value:?}");
    }
    let scientific = format!("{value:e}");
    let (digits, exponent) = scientific.split_once('e').expect("an exponent");
    let fraction = if digits.contains('.') { "" } else { ".0" };
    format!("{digits}{fraction}E{exponent}")
}

fn call(getter: &str, document: &str) -> Result<String, ConfigError> {
    let config = Config::parse_string(document)?.resolve()?;
    Ok(match getter {
        "dur" => {
            let millis = config.get_duration("x", TimeUnit::Milliseconds)?;
            millis.to_string()
        }
        "bytes" => config.get_bytes("x")?.to_string(),
        "memory" => config.get_memory_size("x")?.to_string(),
        "bool" => config.get_boolean("x")?.to_string(),
        "int" => config.get_int("x")?.to_string(),
        "long" => config.get_long("x")?.to_string(),
        "double" => java_double(config.get_double("x")?),
        "str" => config.get_string("x")?,
        "obj" => config.get_config("x")?.render_concise(),
        "slist" => format!("[{}]", config.get_string_list("x")?.join(", ")),
        "ilist" => format!("{:?}", config.get_int_list("x")?),
        "clist" => config.get_config_list("x")?.len().to_string(),
        "nested" => config.get_int("x.y")?.to_string(),
        "subint" => config.get_config("x")?.get_int("y")?.to_string(),
        "render" => config.render_with_redactions(),
        "deploy" => {
            let (dispatcher, mailbox) = (
                config.get_string("dispatcher")?,
                config.get_string("mailbox")?,
            );
            Deploy::new(
                "/a",
                config,
                RouterConfig::NoRouter,
                Scope::NoScopeGiven,
                &dispatcher,
                &mailbox,
            )
            .to_string()
        }
        "valid" => {
            config.check_valid(&Config::parse_string("x { y = 1 }")?, &[])?;
            "valid".to_owned()
        }
        other => panic!("unknown getter {other}"),
    })
}

/// The oracle's output line for the case `id`.
pub fn line(id: &str) -> String {
    let unescaped = unescape_units(id);
    let (getter, document) = unescaped.split_once(" | ").expect("getter | document");
    let line = match call(getter, document) {
        Ok(value) => format!("ok {value}"),
        Err(e) => format!("ERR {} [{}]", e.kind().java_name(), e.message()),
    };
    escape_non_ascii_units(&format!("{unescaped} -> {line}"))
}

pub fn rust_lines() -> Vec<(String, String)> {
    ORACLE_IDS
        .lines()
        .map(|id| (id.to_owned(), line(id)))
        .collect()
}
