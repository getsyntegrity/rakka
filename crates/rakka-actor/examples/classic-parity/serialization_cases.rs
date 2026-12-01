// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serialization.scala and actor/src/main/scala/org/apache/pekko/serialization/PrimitiveSerializers.scala (Apache-2.0).
//! The Rust twin of `SerializationOracle.java`: the same classes, serializers and configuration.

use std::any::Any;
use std::sync::{Arc, OnceLock, Weak};

use bytes::Bytes;
use rakka_actor::actor::props::AnyMessage;
use rakka_actor::config::{ActorSystemSetup, Config};
use rakka_actor::serialization::{
    ByteOrder, MessageTypes, Serialization, SerializationError, Serializer, manifest_for,
    serializer_factories,
};
use rakka_actor::util::byte_string::ByteString;

use crate::text_escape::escape_non_ascii_units;

const P: &str = "pilot.SerializationOracle$";

/// Cases Rust cannot produce, with the open question: a `null` message has no Rust input.
#[allow(dead_code)] // the reason is for the reader
pub const PENDING: &[(&str, &str)] = &[
    ("NULL-long", "Q-SER-7"),
    ("NULL-long-buffer", "Q-SER-7"),
    ("NULL-int", "Q-SER-7"),
    ("NULL-int-buffer", "Q-SER-7"),
];

/// `SerializationOracle.Fixed`: empty bytes; reading gives the manifest. `Nesting` first reads what it encloses.
struct Fixed {
    identifier: i32,
    class: String,
    system: Arc<OnceLock<Weak<Serialization>>>,
}

impl Serializer for Fixed {
    fn identifier(&self) -> i32 {
        self.identifier
    }
    fn include_manifest(&self) -> bool {
        self.identifier == 9003
    }
    fn to_binary(&self, _message: &dyn Any) -> Result<Bytes, SerializationError> {
        Ok(Bytes::new())
    }
    fn from_binary(
        &self,
        bytes: Bytes,
        manifest: Option<&str>,
    ) -> Result<AnyMessage, SerializationError> {
        if self.identifier != 9004 {
            return Ok(Arc::new(manifest.unwrap_or("none").to_owned()));
        }
        if bytes[0] > 0 {
            let system = self.system.get().and_then(Weak::upgrade);
            let enclosed = Bytes::copy_from_slice(&[bytes[0] - 1]);
            system
                .expect("the system is set")
                .deserialize(enclosed, 9004, "")?;
        }
        Ok(Arc::new("read".to_owned()))
    }
    fn class_name(&self) -> &str {
        &self.class
    }
}

fn load(overrides: &str) -> Result<Arc<Serialization>, SerializationError> {
    let config = Config::parse_string(overrides)
        .expect("the case configuration parses")
        .with_fallback(&Config::default_reference());
    let mut types = MessageTypes::new();
    let classes: [(&str, &[&str]); 6] = [
        ("Marker", &[]),
        ("Simple", &["Marker"]),
        ("A", &[]),
        ("D", &["A"]),
        ("E", &["D"]),
        ("Unbound", &[]),
    ];
    for (name, supertypes) in classes {
        let supertypes: Vec<String> = supertypes.iter().map(|s| format!("{P}{s}")).collect();
        let supertypes: Vec<&str> = supertypes.iter().map(String::as_str).collect();
        types.declare(&format!("{P}{name}"), &supertypes)?;
    }
    let system = Arc::new(OnceLock::new());
    let mut factories = serializer_factories();
    for (name, identifier) in [
        ("Noop", 9001),
        ("Other", 9002),
        ("Manifested", 9003),
        ("Nesting", 9004),
        ("Same", 9999),
        ("SameToo", 9999),
    ] {
        let system = system.clone();
        factories.register(
            format!("{P}{name}"),
            Box::new(move |_| {
                Ok(Arc::new(Fixed {
                    identifier,
                    class: format!("{P}{name}"),
                    system: system.clone(),
                }) as Arc<dyn Serializer>)
            }),
        );
    }
    let setup = ActorSystemSetup::empty();
    let serialization = Arc::new(Serialization::new(&config, &setup, types, &factories)?);
    system
        .set(Arc::downgrade(&serialization))
        .expect("the system is set once");
    Ok(serialization)
}

/// The system most cases share.
fn user_system() -> Arc<Serialization> {
    load(&format!(
        "pekko.actor.serialization-max-nesting-depth = 2
         pekko.actor.serializers {{ noop = \"{P}Noop\", other = \"{P}Other\", manifested = \"{P}Manifested\",
           nesting = \"{P}Nesting\" }}
         pekko.actor.serialization-bindings {{ \"{P}Marker\" = noop, \"{P}A\" = other, \"{P}D\" = noop }}"
    ))
    .expect("the shared configuration loads")
}

fn failed(error: &SerializationError) -> String {
    let simple = error.java_class().rsplit('.').next().unwrap_or_default();
    format!("ERR {simple} [{}]", error.message())
}

fn outcome(result: Result<String, SerializationError>) -> String {
    match result {
        Ok(value) => format!("ok {value}"),
        Err(error) => failed(&error),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Bytes {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex"))
        .collect::<Vec<_>>()
        .into()
}

fn shown(message: &AnyMessage) -> String {
    if let Some(value) = message.downcast_ref::<i64>() {
        value.to_string()
    } else if let Some(value) = message.downcast_ref::<i32>() {
        value.to_string()
    } else if let Some(value) = message.downcast_ref::<bool>() {
        value.to_string()
    } else {
        message
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_default()
    }
}

fn written(s: &Serialization, message: &dyn Any) -> Result<String, SerializationError> {
    let serializer = s.find_serializer_for(Some(message))?;
    Ok(format!(
        "id={} manifest={} bytes={}",
        serializer.identifier(),
        manifest_for(serializer.as_ref(), message, s.types())?,
        hex(&s.serialize(message)?)
    ))
}

fn buffered(
    s: &Serialization,
    message: &dyn Any,
    room: usize,
) -> Result<String, SerializationError> {
    let serializer = s.find_serializer_for(Some(message))?;
    let writer = serializer.as_byte_buffer().expect("a buffer serializer");
    let mut buffer = vec![0_u8; room];
    let result = writer.to_buffer(message, &mut &mut buffer[..], ByteOrder::BigEndian);
    Ok(match result {
        Ok(()) => format!("ok {}", hex(&buffer)),
        Err(error) => {
            let simple = error.java_class().rsplit('.').next().unwrap_or_default();
            format!("{simple} {}", hex(&buffer))
        }
    })
}

fn chosen(s: &Serialization, class: &str) -> Result<String, SerializationError> {
    let serializer = s.serializer_for(&format!("{P}{class}"))?;
    Ok(format!(
        "{} {}",
        serializer.identifier(),
        serializer.class_name()
    ))
}

/// `(escaped case id, escaped line)` in the registration order of `SerializationOracle`.
pub fn rust_lines() -> Vec<(String, String)> {
    let s = user_system();
    let mut cases: Vec<(String, String)> = Vec::new();
    let mut run = |id: &str, result: Result<String, SerializationError>| {
        cases.push((id.to_owned(), outcome(result)));
    };
    for v in [0, 1, -1, 258, i64::MIN, i64::MAX] {
        run(&format!("LONG-{v}"), written(&s, &v));
    }
    for v in [0, 1, -1, 258, i32::MIN, i32::MAX] {
        run(&format!("INT-{v}"), written(&s, &v));
    }
    for v in ["", "hello", "\u{e1}rv\u{ed}z"] {
        run(&format!("STR-[{v}]"), written(&s, &v.to_owned()));
    }
    run("BOOL-true", written(&s, &true));
    run("BOOL-false", written(&s, &false));
    run(
        "BYTESTRING-abc",
        written(&s, &ByteString::from_string("abc")),
    );
    run("BYTES-abc", written(&s, &Bytes::from_static(b"abc")));
    let null = s.find_serializer_for(None).and_then(|serializer| {
        let bytes = serializer.to_binary(&())?;
        Ok(format!(
            "id={} bytes={}",
            serializer.identifier(),
            hex(&bytes)
        ))
    });
    run("NULL", null);
    for v in [
        "61ff", "c3", "e282", "e28261", "eda080", "f0808080", "c0af", "f4908080", "80bf",
    ] {
        let decoded = s.deserialize(unhex(v), 20, "");
        run(
            &format!("UTF8-{v}"),
            decoded.map(|m| hex(shown(&m).as_bytes())),
        );
    }
    let read = |id: i32, bytes: &str| s.deserialize(unhex(bytes), id, "").map(|m| shown(&m));
    run("READ-long-short", read(18, "010203"));
    run("READ-long-extra", read(18, "010000000000000009"));
    run("READ-int-short", read(19, ""));
    run("READ-int-extra", read(19, "0201000009"));
    run("READ-bool-ff", read(35, "ff"));
    run("READ-bool-empty", read(35, ""));
    run("READ-bool-extra", read(35, "0100"));
    let flag = s
        .serializer_for_type::<bool>()
        .and_then(|serializer| serializer.to_binary(&"hello".to_owned()).map(|b| hex(&b)));
    run("WRITE-bool-string", flag);
    run("BUFFER-long", buffered(&s, &258_i64, 8));
    run("BUFFER-long-overflow", buffered(&s, &258_i64, 4));
    run("BUFFER-int", buffered(&s, &258_i32, 4));
    run("BUFFER-string-overflow", buffered(&s, &"abc".to_owned(), 2));
    run(
        "BUFFER-bytestring-overflow",
        buffered(&s, &ByteString::from_string("abc"), 2),
    );
    run("RESOLVE-marker-class", chosen(&s, "Simple"));
    run("RESOLVE-superclass", chosen(&s, "A"));
    run("RESOLVE-subclass", chosen(&s, "D"));
    run("RESOLVE-sub-subclass", chosen(&s, "E"));
    run("RESOLVE-unbound", chosen(&s, "Unbound"));
    let manifested = |id: i32, manifest: &str| {
        let read = s.deserialize(Bytes::new(), id, manifest);
        read.map(|m| shown(&m))
    };
    run("MANIFEST-included", manifested(9003, &format!("{P}Simple")));
    run("MANIFEST-empty", manifested(9003, ""));
    run("MANIFEST-unused", manifested(9001, "no.such.Class"));
    run("MANIFEST-unknown", manifested(9003, "no.such.Class"));
    run("ID-unknown", manifested(999, "m"));
    let buffer = s.deserialize_buffer(&mut Bytes::new(), ByteOrder::BigEndian, -1, "");
    run("ID-unknown-buffer", buffer.map(|m| shown(&m)));
    run("NEST-at-limit", read(9004, "01"));
    run("NEST-beyond-limit", read(9004, "02"));
    run("NEST-after-failure", read(9004, "01"));
    let loaded = |overrides: &str| load(overrides).map(|_| "created".to_owned());
    run(
        "LOAD-unknown-serializer",
        loaded("pekko.actor.serializers.doe = \"john.is.not.here\""),
    );
    run(
        "LOAD-unknown-class",
        loaded("pekko.actor.serialization-bindings { \"com.acme.Nope\" = bytes }"),
    );
    run(
        "LOAD-unknown-alias",
        loaded("pekko.actor.serialization-bindings { \"java.lang.String\" = nope }"),
    );
    run(
        "LOAD-duplicate-identifier",
        loaded(&format!(
            "pekko.actor.serializers {{ one = \"{P}Same\", two = \"{P}SameToo\" }}"
        )),
    );
    run(
        "LOAD-identifier-zero",
        loaded("pekko.actor.serialization-identifiers.primitive-long = 0"),
    );
    cases
        .into_iter()
        .map(|(id, result)| {
            let line = escape_non_ascii_units(&format!("{id} -> {result}"));
            (escape_non_ascii_units(&id), line)
        })
        .collect()
}
