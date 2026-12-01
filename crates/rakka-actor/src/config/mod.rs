// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/Helpers.scala and actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
// Original implementation: the HOCON behaviour was measured against Typesafe Config 1.4.9 (Apache-2.0, the library Pekko uses) with the oracle; none of its code was copied.
//! HOCON configuration (Q-X-1 (A): an own parser): `Config` with `withFallback`, late-bound substitutions, typed getters, durations and memory sizes.

mod double_text;
mod dynamic_access;
mod error;
mod exact_decimal;
mod model;
mod origin;
mod parse;
mod provider_selection;
mod reference;
mod resolve;
mod settings;
mod setup;
mod units;
mod validate;

#[cfg(test)]
mod tests;

use std::path::Path;

pub use dynamic_access::{ClassNotFoundError, CreateError, FactoryRegistry};
pub use error::{ConfigError, ConfigErrorKind};
pub use model::Number;
pub use parse::Resources;
pub use provider_selection::{
    CLUSTER_ACTOR_REF_PROVIDER, LOCAL_ACTOR_REF_PROVIDER, ProviderSelection,
    REMOTE_ACTOR_REF_PROVIDER,
};
pub use reference::{ACTOR_REFERENCE_CONF, TYPED_REFERENCE_CONF};
pub use settings::{
    DEFAULT_LOGGER, DEFAULT_LOGGING_FILTER, SLF4J_LOGGER, SLF4J_LOGGING_FILTER, Settings,
    SettingsError, SuspendDuration, amend_slf4j_config, normalize_extension_name,
};
pub use setup::{ActorSystemSetup, BootstrapSetup, Setup};

use crate::actor::jstring::decimal_digit_value;
use model::{Kind, NumRepr, Obj, Piece, Val, join_path, merge_obj, quote};

use crate::ConfigurationException;
use crate::util::{TimeUnit, Timeout};

/// `ConfigValueType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueType {
    Object,
    List,
    Number,
    Boolean,
    Null,
    String,
}

impl ValueType {
    /// The name of the Java enum constant.
    pub fn name(self) -> &'static str {
        match self {
            ValueType::Object => "OBJECT",
            ValueType::List => "LIST",
            ValueType::Number => "NUMBER",
            ValueType::Boolean => "BOOLEAN",
            ValueType::Null => "NULL",
            ValueType::String => "STRING",
        }
    }
}

fn type_of(v: &Val) -> &'static str {
    match v.kind {
        Kind::Null => "NULL",
        Kind::Bool(_) => "BOOLEAN",
        Kind::Num(_) => "NUMBER",
        Kind::Str(_) => "STRING",
        Kind::List(_) => "LIST",
        Kind::Obj(_) => "OBJECT",
        Kind::Concat(_) | Kind::Subst(_) => "UNRESOLVED",
    }
}

/// A value of a [`Config`].
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigValue(Val);

impl ConfigValue {
    /// `valueType`.
    pub fn value_type(&self) -> ValueType {
        match self.0.kind {
            Kind::Null => ValueType::Null,
            Kind::Bool(_) => ValueType::Boolean,
            Kind::Num(_) => ValueType::Number,
            Kind::List(_) => ValueType::List,
            Kind::Obj(_) => ValueType::Object,
            _ => ValueType::String,
        }
    }

    /// `render(ConfigRenderOptions.concise())`: compact JSON-like text.
    pub fn render_concise(&self) -> String {
        render_concise(&self.0)
    }
}

pub(crate) fn render_concise(v: &Val) -> String {
    render_compact(v, false)
}

/// What a redacting render prints instead of a text that holds an environment variable (Q-CFG-37, Q-CFG-39).
pub(crate) const HIDDEN_ENV: &str = "<env variable>";

/// The compact render; with `hide_env` every text that holds an environment variable is [`HIDDEN_ENV`].
fn render_compact(v: &Val, hide_env: bool) -> String {
    let render_item = |item: &Val| render_compact(item, hide_env);
    match &v.kind {
        Kind::Null => "null".to_owned(),
        Kind::Bool(b) => b.to_string(),
        Kind::Num(n) => n.render(),
        Kind::Str(_) if hide_env && v.holds_env => quote(HIDDEN_ENV),
        Kind::Str(s) => quote(s),
        Kind::List(l) => format!(
            "[{}]",
            l.iter().map(render_item).collect::<Vec<_>>().join(",")
        ),
        Kind::Obj(m) => {
            // an unresolved key keeps every layer of its stack, the lowest priority first
            let mut entries: Vec<(&String, &Val)> = m
                .iter()
                .flat_map(|(k, stack)| stack.iter().rev().map(move |layer| (k, layer)))
                .collect();
            entries.sort_by(|a, b| compare_render_keys(a.0, b.0));
            let fields: Vec<String> = entries
                .into_iter()
                .map(|(k, x)| format!("{}:{}", quote(k), render_item(x)))
                .collect();
            format!("{{{}}}", fields.join(","))
        }
        Kind::Subst(s) => s.display(),
        Kind::Concat(pieces) => render_concatenation(pieces),
    }
}

/// The order in which a rendered object lists its keys: keys made only of digits first, by numeric value, then the
/// others like `String.compareTo`.
fn compare_render_keys(a: &str, b: &str) -> std::cmp::Ordering {
    // `Character.isDigit` over UTF-16 units, so Unicode decimal digits count and astral ones do not
    let value = |key: &str| -> Option<Vec<i32>> {
        let units: Vec<u16> = key.encode_utf16().collect();
        let digits: Option<Vec<i32>> = units.iter().map(|&u| decimal_digit_value(u)).collect();
        digits.filter(|d| !d.is_empty())
    };
    match (value(a), value(b)) {
        (Some(a), Some(b)) => {
            let significant = |d: &[i32]| {
                d.iter()
                    .skip_while(|&&x| x == 0)
                    .copied()
                    .collect::<Vec<_>>()
            };
            let (a, b) = (significant(&a), significant(&b));
            a.len().cmp(&b.len()).then_with(|| a.cmp(&b))
        }
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => crate::actor::jstring::compare_utf16(a, b),
    }
}

/// An unresolved concatenation as Typesafe Config prints it: white space next to a list or an object is dropped, adjacent
/// lists and adjacent objects are fused, and a run of two or more plain values and white space becomes one string made of
/// their original texts (a number keeps its digits, `true` and `null` their names); a lone plain value keeps its type.
fn render_concatenation(pieces: &[Piece]) -> String {
    let is_container = |piece: &Piece| {
        matches!(
            piece,
            Piece::V(Val {
                kind: Kind::List(_) | Kind::Obj(_),
                ..
            })
        )
    };
    let mut kept: Vec<&Piece> = Vec::new();
    for (position, piece) in pieces.iter().enumerate() {
        let touches_container = matches!(piece, Piece::Ws(_))
            && (position
                .checked_sub(1)
                .is_some_and(|before| is_container(&pieces[before]))
                || pieces.get(position + 1).is_some_and(is_container));
        if !touches_container {
            kept.push(piece);
        }
    }
    let mut out = String::new();
    let mut position = 0;
    while position < kept.len() {
        match kept[position] {
            Piece::V(Val {
                kind: Kind::List(first),
                ..
            }) => {
                let mut items: Vec<&Val> = first.iter().collect();
                while let Some(Piece::V(Val {
                    kind: Kind::List(next),
                    ..
                })) = kept.get(position + 1)
                {
                    items.extend(next.iter());
                    position += 1;
                }
                let rendered: Vec<String> = items.into_iter().map(render_concise).collect();
                out.push_str(&format!("[{}]", rendered.join(",")));
            }
            Piece::V(Val {
                kind: Kind::Obj(first),
                ..
            }) => {
                let mut fused = first.clone();
                while let Some(Piece::V(Val {
                    kind: Kind::Obj(next),
                    ..
                })) = kept.get(position + 1)
                {
                    fused = merge_obj(next, &fused);
                    position += 1;
                }
                out.push_str(&render_concise(&Val::new(1, Kind::Obj(fused))));
            }
            Piece::V(
                value @ Val {
                    kind: Kind::Subst(_),
                    ..
                },
            ) => out.push_str(&render_concise(value)),
            _ => {
                let start = position;
                while kept
                    .get(position + 1)
                    .is_some_and(|next| plain_text(next).is_some())
                {
                    position += 1;
                }
                if position == start {
                    if let Piece::V(value) = kept[start] {
                        out.push_str(&render_concise(value));
                    } else {
                        out.push_str(&quote(&plain_text(kept[start]).unwrap_or_default()));
                    }
                } else {
                    let text: String = kept[start..=position]
                        .iter()
                        .filter_map(|piece| plain_text(piece))
                        .collect();
                    out.push_str(&quote(&text));
                }
            }
        }
        position += 1;
    }
    out
}

/// The original text of a white space or plain-value piece, `None` for lists, objects and substitutions.
fn plain_text(piece: &Piece) -> Option<String> {
    match piece {
        Piece::Ws(white) => Some(white.clone()),
        Piece::V(Val {
            kind: Kind::Str(text),
            ..
        }) => Some(text.clone()),
        Piece::V(Val {
            kind: Kind::Num(number),
            ..
        }) => Some(number.text().to_owned()),
        Piece::V(Val {
            kind: Kind::Bool(flag),
            ..
        }) => Some(flag.to_string()),
        Piece::V(Val {
            kind: Kind::Null, ..
        }) => Some("null".to_owned()),
        Piece::V(_) => None,
    }
}

/// An immutable HOCON configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    root: Obj,
    origin: String,
}

fn wrong_type(v: &Val, path: &str, expected: &str) -> ConfigError {
    ConfigError::new(
        ConfigErrorKind::WrongType,
        format!(
            "{}: {path} has type {} rather than {expected}",
            v.origin,
            type_of(v)
        ),
    )
}

fn null_error(v: &Val, path: &str, expected: &str) -> ConfigError {
    ConfigError::new(
        ConfigErrorKind::Null,
        format!(
            "{}: Configuration key '{path}' is set to null but expected {expected}",
            v.origin
        ),
    )
}

fn bad_value(v: &Val, path: &str, msg: &str) -> ConfigError {
    ConfigError::new(
        ConfigErrorKind::BadValue,
        format!("{}: Invalid value at '{path}': {msg}", v.origin),
    )
}

/// The number a getter reads from `v`: a number of the document, or a string that holds one.
fn number_value(v: &Val) -> Option<model::NumRepr> {
    match &v.kind {
        // a whole number written with a fraction or an exponent is a `long` (`-0.0` is `0`)
        Kind::Num(n) => Some(match n.repr {
            model::NumRepr::Float(f) if (f as i64) as f64 == f => model::NumRepr::Int(f as i64),
            repr => repr,
        }),
        Kind::Str(s) => units::number_from_text(s),
        _ => None,
    }
}

/// `longValue`: a double is truncated and saturates, and NaN is 0.
fn long_value(number: model::NumRepr) -> i64 {
    match number {
        model::NumRepr::Int(i) => i,
        model::NumRepr::Float(f) => f as i64,
    }
}

/// A number that does not fit the `int` of `getInt` and `getIntList`.
fn out_of_int_range(v: &Val, path: &str, number: i64) -> ConfigError {
    ConfigError::new(
        ConfigErrorKind::WrongType,
        format!(
            "{}: {path} has type out-of-range value {} rather than 32-bit integer",
            v.origin, number
        ),
    )
}

impl Config {
    /// An empty configuration.
    pub fn empty() -> Config {
        Config {
            root: Obj::new(),
            origin: "String".to_owned(),
        }
    }

    /// `ConfigFactory.parseString`: no `include` resolves (a plain include is ignored, a `required` one fails).
    pub fn parse_string(text: &str) -> Result<Config, ConfigError> {
        Config::parse_string_with(text, &[])
    }

    /// `parseString` where `include "name"` finds the given resources.
    pub fn parse_string_with(text: &str, resources: Resources<'_>) -> Result<Config, ConfigError> {
        let root = parse::parse(text, resources)?;
        let lines = text.matches('\n').count() + 1;
        let origin = if lines > 1 {
            format!("String: 1-{lines}")
        } else {
            "String: 1".to_owned()
        };
        Ok(Config { root, origin })
    }

    /// `this.withFallback(other)`: this configuration wins, objects merge key by key.
    #[must_use]
    pub fn with_fallback(&self, other: &Config) -> Config {
        Config {
            root: merge_obj(&self.root, &other.root),
            origin: self.origin.clone(),
        }
    }

    /// `root.render(ConfigRenderOptions.concise())`: the whole configuration as compact JSON-like text. A value that is
    /// not resolved yet (a substitution) is shown as `"<unresolved>"`, where Pekko shows the substitution (`${y}`).
    pub fn render_concise(&self) -> String {
        render_concise(&Val::new(1, Kind::Obj(self.root.clone())))
    }

    /// `equals`: the two configurations hold the same values, whatever text they were read from (the origin of a value is
    /// not part of its identity, and a whole number equals the same number written as a decimal). Meant for resolved
    /// configurations. An unresolved value (a substitution, or a concatenation that holds one) is compared structurally
    /// and exactly: a substitution by path and optionality, a concatenation piece by piece, where a piece that is a
    /// value also counts its line and a number its text. The line of the unresolved value itself is not compared.
    pub fn same_value(&self, other: &Config) -> bool {
        same_object(&self.root, &other.root)
    }

    /// `resolve()`: substitutions are replaced by the values they point to.
    pub fn resolve(&self) -> Result<Config, ConfigError> {
        Ok(Config {
            root: resolve::resolve_root(&self.root)?,
            origin: self.origin.clone(),
        })
    }

    /// The Pekko reference configuration (`pekko-actor` `reference.conf`, resolved), with `pekko.version` = 2.0.0 (Q-CFG-5).
    pub fn default_reference() -> Config {
        Config::parse_string_with(
            ACTOR_REFERENCE_CONF,
            &[("version", reference::VERSION_CONF)],
        )
        .and_then(|c| c.resolve())
        .expect("the embedded reference.conf is valid")
    }

    /// What `ConfigFactory.defaultReference()` gives when `pekko-actor-typed` is on the classpath: its `reference.conf`
    /// over the one of `pekko-actor`, resolved.
    #[doc(hidden)]
    pub fn default_reference_with_typed() -> Config {
        let actor = Config::parse_string_with(
            ACTOR_REFERENCE_CONF,
            &[("version", reference::VERSION_CONF)],
        )
        .expect("the embedded reference.conf is valid");
        Config::parse_string(TYPED_REFERENCE_CONF)
            .expect("the embedded typed reference.conf is valid")
            .with_fallback(&actor)
            .resolve()
            .expect("the embedded reference.conf files resolve")
    }

    /// `ConfigFactory.load()` with the sources of Q-CFG-6 (a): the application file (default `application.conf` in the
    /// working directory; a missing default is an empty configuration; a missing explicit one, or a file that cannot be
    /// read, is an error) over the embedded reference configuration. There is no classpath scanning.
    pub fn load(application: Option<&Path>) -> Result<Config, ConfigError> {
        let app = match application {
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| {
                    ConfigError::new(ConfigErrorKind::Io, format!("{}: {e}", path.display()))
                })?;
                Config::parse_string(&text)?
            }
            None => match std::fs::read_to_string("application.conf") {
                Ok(text) => Config::parse_string(&text)?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::empty(),
                Err(e) => {
                    let message = format!("application.conf: {e}");
                    return Err(ConfigError::new(ConfigErrorKind::Io, message));
                }
            },
        };
        app.with_fallback(&Config::default_reference()).resolve()
    }

    fn missing(&self, path: &str) -> ConfigError {
        ConfigError::new(
            ConfigErrorKind::Missing,
            format!(
                "{}: No configuration setting found for key '{path}'",
                self.origin
            ),
        )
    }

    /// The effective value at `segments`; `None` if absent.
    fn find(&self, segments: &[String], shown: &str) -> Result<Option<Val>, ConfigError> {
        let not_resolved = || {
            ConfigError::new(
                ConfigErrorKind::NotResolved,
                format!(
                    "{shown} has not been resolved, you need to call Config#resolve(), see API docs for Config#resolve()"
                ),
            )
        };
        let mut cur: Vec<Val> = vec![Val::new(1, Kind::Obj(self.root.clone()))];
        for key in segments {
            let mut next: Vec<Val> = Vec::new();
            for it in &cur {
                match &it.kind {
                    Kind::Obj(m) => {
                        if let Some(st) = m.get(key) {
                            next.extend(st.iter().cloned());
                        }
                    }
                    Kind::Concat(_) | Kind::Subst(_) => return Err(not_resolved()),
                    _ => break,
                }
            }
            if next.is_empty() {
                return Ok(None);
            }
            cur = next;
        }
        match cur.first() {
            None => Ok(None),
            Some(top) => match (&top.kind, cur.get(1).map(|v| &v.kind)) {
                (Kind::Concat(_) | Kind::Subst(_), _) => Err(not_resolved()),
                (Kind::Obj(_), Some(Kind::Concat(_) | Kind::Subst(_))) => Err(not_resolved()),
                _ => Ok(Some(top.clone())),
            },
        }
    }

    fn segments(path: &str) -> Result<Vec<String>, ConfigError> {
        parse::parse_path(path).map_err(|m| ConfigError::new(ConfigErrorKind::BadPath, m))
    }

    /// The value at `path`, failing with `Missing` or `Null` like the typed getters do.
    fn get_val(&self, path: &str, expected: &str) -> Result<Val, ConfigError> {
        let segs = Config::segments(path)?;
        match self.find(&segs, path)? {
            None => Err(self.missing(path)),
            Some(v) if v.kind == Kind::Null => Err(null_error(&v, path, expected)),
            Some(v) => Ok(v),
        }
    }

    /// `hasPath`: the path is set to a value that is not null.
    pub fn has_path(&self, path: &str) -> Result<bool, ConfigError> {
        let segs = Config::segments(path)?;
        Ok(matches!(self.find(&segs, path)?, Some(v) if v.kind != Kind::Null))
    }

    /// `hasPathOrNull`.
    pub fn has_path_or_null(&self, path: &str) -> Result<bool, ConfigError> {
        let segs = Config::segments(path)?;
        Ok(self.find(&segs, path)?.is_some())
    }

    /// `getValue`.
    pub fn get_value(&self, path: &str) -> Result<ConfigValue, ConfigError> {
        let segs = Config::segments(path)?;
        self.find(&segs, path)?
            .map(ConfigValue)
            .ok_or_else(|| self.missing(path))
    }

    /// The entries of the root object whose value is an object (a scalar or a null entry is skipped), sorted by key: what
    /// `config.root.asScala` gives for `case (key, value: ConfigObject)`.
    pub(crate) fn object_entries(&self) -> Vec<(String, Config)> {
        self.root
            .iter()
            .filter_map(|(key, stack)| match stack.first() {
                Some(Val {
                    origin,
                    kind: Kind::Obj(entries),
                    ..
                }) => Some((
                    key.clone(),
                    Config {
                        root: entries.clone(),
                        origin: origin.to_string(),
                    },
                )),
                _ => None,
            })
            .collect()
    }

    /// The keys of the root object, sorted.
    pub fn root_keys(&self) -> Vec<String> {
        self.root.keys().cloned().collect()
    }

    /// Every leaf (a value that is not an object) with its path expression, sorted by path: what `entrySet` lists plus nulls.
    pub fn leaves(&self) -> Vec<(String, ConfigValue)> {
        fn walk(
            o: &Obj,
            prefix: &mut Vec<String>,
            out: &mut std::collections::BTreeMap<String, ConfigValue>,
        ) {
            for (k, st) in o {
                let Some(v) = st.first() else { continue };
                prefix.push(k.clone());
                match &v.kind {
                    Kind::Obj(m) => walk(m, prefix, out),
                    _ => {
                        out.insert(join_path(prefix), ConfigValue(v.clone()));
                    }
                }
                prefix.pop();
            }
        }
        let mut out = std::collections::BTreeMap::new();
        walk(&self.root, &mut Vec::new(), &mut out);
        out.into_iter().collect()
    }

    /// `getString`.
    pub fn get_string(&self, path: &str) -> Result<String, ConfigError> {
        let v = self.get_val(path, "STRING")?;
        scalar_text(&v).ok_or_else(|| wrong_type(&v, path, "STRING"))
    }

    /// `getInt`.
    pub fn get_int(&self, path: &str) -> Result<i32, ConfigError> {
        let v = self.get_val(path, "NUMBER")?;
        let long = long_value(self.number_of(&v, path)?);
        i32::try_from(long).map_err(|_| out_of_int_range(&v, path, long))
    }

    /// `getLong`.
    pub fn get_long(&self, path: &str) -> Result<i64, ConfigError> {
        let v = self.get_val(path, "NUMBER")?;
        Ok(long_value(self.number_of(&v, path)?))
    }

    /// `getDouble`.
    pub fn get_double(&self, path: &str) -> Result<f64, ConfigError> {
        let v = self.get_val(path, "NUMBER")?;
        Ok(match self.number_of(&v, path)? {
            model::NumRepr::Int(i) => i as f64,
            model::NumRepr::Float(f) => f,
        })
    }

    fn number_of(&self, v: &Val, path: &str) -> Result<model::NumRepr, ConfigError> {
        number_value(v).ok_or_else(|| wrong_type(v, path, "NUMBER"))
    }

    /// `getBoolean`: `true`/`yes`/`on` and `false`/`no`/`off`, quoted or not.
    pub fn get_boolean(&self, path: &str) -> Result<bool, ConfigError> {
        let v = self.get_val(path, "BOOLEAN")?;
        match &v.kind {
            Kind::Bool(b) => Ok(*b),
            Kind::Str(s) if matches!(s.as_str(), "true" | "yes" | "on") => Ok(true),
            Kind::Str(s) if matches!(s.as_str(), "false" | "no" | "off") => Ok(false),
            _ => Err(wrong_type(&v, path, "BOOLEAN")),
        }
    }

    /// `getDuration(path, unit)`, truncating toward zero; a number without unit is milliseconds.
    pub fn get_duration(&self, path: &str, unit: TimeUnit) -> Result<i64, ConfigError> {
        let v = self.get_val(path, "STRING")?;
        let text = scalar_text(&v).ok_or_else(|| wrong_type(&v, path, "STRING"))?;
        units::parse_duration(&text, unit).map_err(|m| bad_value(&v, path, &m))
    }

    /// `getBytes`: a number, or a string that holds one, is read like `getLong` reads it (truncated and saturated at the
    /// limits of a `long`); any other string is a number with a unit, which must fit a `long` exactly.
    pub fn get_bytes(&self, path: &str) -> Result<i64, ConfigError> {
        let (v, size) = self.size_of(path)?;
        size.map_err(|e| bad_value(&v, path, &e.into_message()))
    }

    /// `getMemorySize(path).toBytes`: `get_bytes`, except that a size beyond a `long` is an
    /// `IllegalArgumentException` without the origin and the path.
    pub fn get_memory_size(&self, path: &str) -> Result<i64, ConfigError> {
        let (v, size) = self.size_of(path)?;
        size.map_err(|e| match e {
            units::SizeError::BeyondLong(message) => {
                ConfigError::new(ConfigErrorKind::IllegalArgument, message)
            }
            other => bad_value(&v, path, &other.into_message()),
        })
    }

    fn size_of(&self, path: &str) -> Result<(Val, Result<i64, units::SizeError>), ConfigError> {
        let v = self.get_val(path, "STRING")?;
        let size = match number_value(&v) {
            Some(number) => units::non_negative_size(long_value(number)),
            None => {
                let text = scalar_text(&v).ok_or_else(|| wrong_type(&v, path, "STRING"))?;
                units::parse_size(&text)
            }
        };
        Ok((v, size))
    }

    /// `ConfigOps.getMillisDuration` (AC-UTIL-002.4): whole milliseconds as a duration.
    pub fn get_millis_duration(&self, path: &str) -> Result<Timeout, ConfigError> {
        let ms = self.get_duration(path, TimeUnit::Milliseconds)?;
        Timeout::of(ms, TimeUnit::Milliseconds)
            .map_err(|e| duration_out_of_range(path, e.message()))
    }

    /// `ConfigOps.getNanosDuration` (AC-UTIL-002.4): whole nanoseconds as a duration.
    pub fn get_nanos_duration(&self, path: &str) -> Result<Timeout, ConfigError> {
        let ns = self.get_duration(path, TimeUnit::Nanoseconds)?;
        Timeout::of(ns, TimeUnit::Nanoseconds).map_err(|e| duration_out_of_range(path, e.message()))
    }

    fn list_vals(&self, path: &str) -> Result<Vec<Val>, ConfigError> {
        let v = self.get_val(path, "LIST")?;
        match &v.kind {
            Kind::List(l) => Ok(l.clone()),
            Kind::Obj(m) => {
                let mut keyed: Vec<(i64, &Val)> = Vec::new();
                for (k, st) in m {
                    match (k.parse::<i64>(), st.first()) {
                        (Ok(n), Some(x)) if n >= 0 => keyed.push((n, x)),
                        _ => {}
                    }
                }
                if keyed.is_empty() {
                    return Err(wrong_type(&v, path, "LIST"));
                }
                keyed.sort_by_key(|(n, _)| *n);
                Ok(keyed.into_iter().map(|(_, x)| x.clone()).collect())
            }
            _ => Err(wrong_type(&v, path, "LIST")),
        }
    }

    fn list_error(v: &Val, path: &str, expected: &str) -> ConfigError {
        ConfigError::new(
            ConfigErrorKind::WrongType,
            format!(
                "{}: {path} has type list of {} rather than list of {expected}",
                v.origin,
                type_of(v)
            ),
        )
    }

    /// `getStringList`.
    pub fn get_string_list(&self, path: &str) -> Result<Vec<String>, ConfigError> {
        self.list_vals(path)?
            .iter()
            .map(|v| {
                scalar_text(v)
                    .filter(|_| v.kind != Kind::Null)
                    .ok_or_else(|| Config::list_error(v, path, "STRING"))
            })
            .collect()
    }

    /// `getIntList`.
    pub fn get_int_list(&self, path: &str) -> Result<Vec<i32>, ConfigError> {
        self.list_vals(path)?
            .iter()
            .map(|v| {
                let number =
                    number_value(v).ok_or_else(|| Config::list_error(v, path, "NUMBER"))?;
                let long = long_value(number);
                i32::try_from(long).map_err(|_| out_of_int_range(v, path, long))
            })
            .collect()
    }

    /// `getConfig`.
    pub fn get_config(&self, path: &str) -> Result<Config, ConfigError> {
        let v = self.get_val(path, "OBJECT")?;
        match v.kind {
            Kind::Obj(root) => Ok(Config {
                root,
                origin: v.origin.to_string(),
            }),
            _ => Err(wrong_type(&v, path, "OBJECT")),
        }
    }

    /// `getConfigList`.
    pub fn get_config_list(&self, path: &str) -> Result<Vec<Config>, ConfigError> {
        self.list_vals(path)?
            .into_iter()
            .map(|v| match v.kind {
                Kind::Obj(root) => Ok(Config {
                    root,
                    origin: v.origin.to_string(),
                }),
                _ => Err(Config::list_error(&v, path, "OBJECT")),
            })
            .collect()
    }

    /// `checkValid(reference, restrictToPaths)` (AC-CFG-019, Q-CFG-3 (a)).
    pub fn check_valid(
        &self,
        reference: &Config,
        restrict_to_paths: &[&str],
    ) -> Result<(), ConfigError> {
        validate::check_valid(self, reference, restrict_to_paths)
    }

    /// `ConfigOps.renderWithRedactions` (AC-UTIL-002.5): the tree as HOCON text, the values of environment variables
    /// hidden and the user name shown as `<username>` (Q-CFG-4 (a): the text is not Typesafe's).
    pub fn render_with_redactions(&self) -> String {
        validate::render_with_redactions(&self.root)
    }

    /// `withoutPath`: the configuration without the key at `path`.
    pub fn without_path(&self, path: &str) -> Result<Config, ConfigError> {
        fn remove(o: &mut Obj, segs: &[String]) {
            let Some((first, rest)) = segs.split_first() else {
                return;
            };
            if rest.is_empty() {
                o.remove(first);
            } else if let Some(stack) = o.get_mut(first) {
                for v in stack.iter_mut() {
                    if let Kind::Obj(m) = &mut v.kind {
                        remove(m, rest);
                    }
                }
            }
        }
        let segs = Config::segments(path)?;
        let mut root = self.root.clone();
        remove(&mut root, &segs);
        Ok(Config {
            root,
            origin: self.origin.clone(),
        })
    }

    /// Appends `items` to the list written at `path`; does nothing when there is no list there.
    fn append_to_list(&mut self, path: &[&str], items: Vec<Val>) {
        let mut fields = &mut self.root;
        let Some((last, parents)) = path.split_last() else {
            return;
        };
        for key in parents {
            match fields
                .get_mut(*key)
                .and_then(|stack| stack.first_mut())
                .map(|value| &mut value.kind)
            {
                Some(Kind::Obj(inner)) => fields = inner,
                _ => return,
            }
        }
        if let Some(Kind::List(list)) = fields
            .get_mut(*last)
            .and_then(|stack| stack.first_mut())
            .map(|value| &mut value.kind)
        {
            list.extend(items);
        }
    }

    /// [`Config::render_concise`] with environment values hidden, for `Display` of `Deploy` (Q-CFG-39).
    pub(crate) fn render_concise_with_redactions(&self) -> String {
        render_compact(&Val::new(1, Kind::Obj(self.root.clone())), true)
    }

    /// True when `text` is the value at `path` and that value holds an environment variable.
    pub(crate) fn is_env_text(&self, path: &str, text: &str) -> bool {
        self.get_val(path, "STRING")
            .is_ok_and(|v| v.holds_env && v.kind == Kind::Str(text.to_owned()))
    }

    /// True when some value of this configuration holds an environment variable.
    pub(crate) fn holds_env(&self) -> bool {
        self.root.values().flatten().any(Val::reaches_env)
    }

    pub(crate) fn root_obj(&self) -> &Obj {
        &self.root
    }

    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }
}

fn duration_out_of_range(path: &str, msg: &str) -> ConfigError {
    ConfigError::new(
        ConfigErrorKind::BadValue,
        format!("Invalid value at '{path}': {msg}"),
    )
}

fn scalar_text(v: &Val) -> Option<String> {
    match &v.kind {
        Kind::Str(s) => Some(s.clone()),
        Kind::Num(n) => Some(n.text().to_owned()),
        Kind::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// `ConfigOps`-style check of `pekko.version` against the version this crate reports (AC-CFG-003, Q-CFG-5 (a)).
#[doc(hidden)]
pub fn check_pekko_version(config: &Config) -> Result<(), ConfigurationException> {
    let config_version = config
        .get_string("pekko.version")
        .map_err(|e| ConfigurationException::new(e.message()))?;
    if config_version == crate::pekko_version::CURRENT {
        Ok(())
    } else {
        Err(ConfigurationException::new(format!(
            "Pekko JAR version [{}] does not match the provided config version [{config_version}]",
            crate::pekko_version::CURRENT
        )))
    }
}

fn same_object(a: &Obj, b: &Obj) -> bool {
    a.len() == b.len()
        && a.iter().all(|(key, stack)| {
            matches!(
                (stack.first(), b.get(key).and_then(|other| other.first())),
                (Some(x), Some(y)) if same_value_of(x, y)
            )
        })
}

fn same_value_of(a: &Val, b: &Val) -> bool {
    match (&a.kind, &b.kind) {
        (Kind::Num(x), Kind::Num(y)) => same_number(x, y),
        (Kind::List(x), Kind::List(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_value_of(p, q))
        }
        (Kind::Obj(x), Kind::Obj(y)) => same_object(x, y),
        (x, y) => x == y,
    }
}

/// A whole number equals another whole number with the same `long` value; any other number equals a number that is not
/// whole with the same `double` value.
fn same_number(a: &Number, b: &Number) -> bool {
    let whole = |f: f64| (f as i64) as f64 == f;
    match (&a.repr, &b.repr) {
        (NumRepr::Int(x), NumRepr::Int(y)) => x == y,
        (NumRepr::Int(x), NumRepr::Float(f)) | (NumRepr::Float(f), NumRepr::Int(x)) => {
            whole(*f) && *f as i64 == *x
        }
        (NumRepr::Float(f), NumRepr::Float(g)) => {
            if whole(*f) {
                whole(*g) && *f as i64 == *g as i64
            } else {
                !whole(*g) && f == g
            }
        }
    }
}
