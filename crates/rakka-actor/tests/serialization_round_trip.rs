// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/serialization/SerializationSetupSpec.scala (Apache-2.0).
//! A user type bound in the configuration goes to bytes and back through the public API.

use std::any::Any;
use std::sync::Arc;

use bytes::Bytes;
use rakka_actor::actor::props::AnyMessage;
use rakka_actor::config::{ActorSystemSetup, Config};
use rakka_actor::serialization::{
    MessageTypes, Serialization, SerializationError, Serializer, SerializerWithStringManifest,
    StringManifest, manifest_for, serializer_factories,
};

#[derive(Debug, PartialEq)]
struct Order(String);

struct OrderSerializer;

impl SerializerWithStringManifest for OrderSerializer {
    fn identifier(&self) -> i32 {
        4711
    }
    fn manifest(&self, _message: &dyn Any) -> Result<String, SerializationError> {
        Ok("order-v1".to_owned())
    }
    fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError> {
        let order = message
            .downcast_ref::<Order>()
            .ok_or_else(|| SerializationError::illegal_argument("not an order"))?;
        Ok(Bytes::copy_from_slice(order.0.as_bytes()))
    }
    fn from_binary(&self, bytes: Bytes, manifest: &str) -> Result<AnyMessage, SerializationError> {
        if manifest != "order-v1" {
            return Err(SerializationError::not_serializable(manifest));
        }
        Ok(Arc::new(Order(
            String::from_utf8_lossy(&bytes).into_owned(),
        )))
    }
}

#[test]
fn a_bound_user_type_survives_a_round_trip() {
    let config = Config::parse_string(
        "pekko.actor {
           serializers { orders = \"com.acme.OrderSerializer\" }
           serialization-bindings { \"com.acme.Command\" = orders }
         }",
    )
    .unwrap()
    .with_fallback(&Config::default_reference());
    let mut types = MessageTypes::new();
    types.declare("com.acme.Command", &[]).unwrap();
    types
        .register::<Order>("com.acme.Order", &["com.acme.Command"])
        .unwrap();
    let mut factories = serializer_factories();
    factories.register(
        "com.acme.OrderSerializer",
        Box::new(|_| Ok(Arc::new(StringManifest(OrderSerializer)) as Arc<dyn Serializer>)),
    );
    let serialization =
        Serialization::new(&config, &ActorSystemSetup::empty(), types, &factories).unwrap();

    let order = Order("two coffees".to_owned());
    let serializer = serialization.find_serializer_for(Some(&order)).unwrap();
    let manifest = manifest_for(serializer.as_ref(), &order, serialization.types()).unwrap();
    let bytes = serialization.serialize(&order).unwrap();
    let read = serialization.deserialize(bytes, serializer.identifier(), &manifest);

    assert_eq!(manifest, "order-v1");
    assert_eq!(read.unwrap().downcast_ref::<Order>(), Some(&order));
}
