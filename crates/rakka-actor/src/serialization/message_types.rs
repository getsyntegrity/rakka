// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serialization.scala and actor/src/main/resources/reference.conf (Apache-2.0).
//! The class names of messages and their supertypes: what Pekko reads from the JVM (`getClass.getName`,
//! `isAssignableFrom`, `Class.forName`) is declared here (Q-SER-1 (a)+(c)).

use std::any::{Any, TypeId};
use std::collections::HashMap;

use bytes::Bytes;

use super::SerializationError;
use crate::util::byte_string::ByteString;

/// Declared class names. A name stands for a class or an interface; a Rust type may carry one name.
#[derive(Clone, Debug)]
pub struct MessageTypes {
    supertypes: HashMap<String, Vec<String>>,
    names: HashMap<TypeId, String>,
}

impl Default for MessageTypes {
    fn default() -> Self {
        Self::new()
    }
}

impl MessageTypes {
    /// The classes `reference.conf` binds: `[B` is [`Bytes`], `java.lang.String` is `String`, `java.lang.Long` is `i64`,
    /// `java.lang.Integer` is `i32`, `java.lang.Boolean` is `bool` and [`ByteString`] is its compact class.
    pub fn new() -> Self {
        let mut types = Self {
            supertypes: HashMap::new(),
            names: HashMap::new(),
        };
        types
            .declare_reference_classes()
            .expect("the classes of reference.conf are declared once");
        types
    }

    fn declare_reference_classes(&mut self) -> Result<(), SerializationError> {
        const SERIALIZABLE: &[&str] = &["java.io.Serializable"];
        const BYTE_STRING: &str = "org.apache.pekko.util.ByteString";
        self.declare(SERIALIZABLE[0], &[])?;
        for name in ["scala.Long", "scala.Int", "scala.Boolean"] {
            self.declare(name, &[])?;
        }
        self.register::<Bytes>("[B", SERIALIZABLE)?;
        self.register::<String>("java.lang.String", SERIALIZABLE)?;
        self.register::<i64>("java.lang.Long", SERIALIZABLE)?;
        self.register::<i32>("java.lang.Integer", SERIALIZABLE)?;
        self.register::<bool>("java.lang.Boolean", SERIALIZABLE)?;
        self.declare(BYTE_STRING, SERIALIZABLE)?;
        // Q-UTIL-12: the representations are not observable; a value is the compact one.
        for representation in ["ByteString1", "ByteString2", "ByteStrings"] {
            self.declare(&format!("{BYTE_STRING}${representation}"), &[BYTE_STRING])?;
        }
        self.register::<ByteString>(&format!("{BYTE_STRING}$ByteString1C"), &[BYTE_STRING])
    }

    /// Declares an interface or a class without values of its own. The supertypes must be declared already.
    pub fn declare(&mut self, name: &str, supertypes: &[&str]) -> Result<(), SerializationError> {
        if self.contains(name) {
            return Err(SerializationError::illegal_argument(format!(
                "class [{name}] is already declared"
            )));
        }
        if let Some(missing) = supertypes
            .iter()
            .find(|supertype| !self.contains(supertype))
        {
            return Err(SerializationError::class_not_found(*missing));
        }
        let supertypes = supertypes.iter().map(|&supertype| supertype.to_owned());
        self.supertypes
            .insert(name.to_owned(), supertypes.collect());
        Ok(())
    }

    /// Declares the class of the values of `T`.
    pub fn register<T: Any>(
        &mut self,
        name: &str,
        supertypes: &[&str],
    ) -> Result<(), SerializationError> {
        if let Some(earlier) = self.name_of_type::<T>() {
            return Err(SerializationError::illegal_argument(format!(
                "the type of [{name}] is already declared as [{earlier}]"
            )));
        }
        self.declare(name, supertypes)?;
        self.names.insert(TypeId::of::<T>(), name.to_owned());
        Ok(())
    }

    /// Whether `name` is declared (`Class.forName` succeeds).
    pub fn contains(&self, name: &str) -> bool {
        self.supertypes.contains_key(name)
    }

    /// `getClass.getName` of `message`, `None` for an undeclared type.
    pub fn name_of(&self, message: &dyn Any) -> Option<&str> {
        self.names.get(&message.type_id()).map(String::as_str)
    }

    /// `classOf[T].getName`, `None` for an undeclared type.
    pub fn name_of_type<T: Any>(&self) -> Option<&str> {
        self.names.get(&TypeId::of::<T>()).map(String::as_str)
    }

    /// `supertype.isAssignableFrom(subtype)`.
    pub fn is_assignable(&self, supertype: &str, subtype: &str) -> bool {
        supertype == subtype
            || self.supertypes.get(subtype).is_some_and(|parents| {
                parents
                    .iter()
                    .any(|parent| self.is_assignable(supertype, parent))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Order;

    #[test]
    fn the_classes_of_reference_conf_are_declared() {
        let types = MessageTypes::new();
        assert_eq!(types.name_of(&Bytes::new()), Some("[B"));
        assert_eq!(types.name_of(&String::new()), Some("java.lang.String"));
        assert_eq!(types.name_of(&1_i64), Some("java.lang.Long"));
        assert_eq!(types.name_of(&1_i32), Some("java.lang.Integer"));
        assert_eq!(types.name_of(&true), Some("java.lang.Boolean"));
        assert_eq!(
            types.name_of(&ByteString::empty()),
            Some("org.apache.pekko.util.ByteString$ByteString1C")
        );
        for name in [
            "scala.Long",
            "scala.Int",
            "scala.Boolean",
            "java.io.Serializable",
        ] {
            assert!(types.contains(name), "{name}");
        }
        assert!(types.is_assignable(
            "org.apache.pekko.util.ByteString",
            "org.apache.pekko.util.ByteString$ByteString1C"
        ));
        assert!(types.is_assignable("java.io.Serializable", "java.lang.String"));
    }

    #[test]
    fn assignability_follows_the_declared_supertypes_transitively() {
        let mut types = MessageTypes::new();
        types.declare("Marker", &[]).unwrap();
        types.declare("Command", &["Marker"]).unwrap();
        types.register::<Order>("Order", &["Command"]).unwrap();
        assert!(types.is_assignable("Marker", "Order"));
        assert!(types.is_assignable("Order", "Order"));
        assert!(!types.is_assignable("Order", "Marker"));
        assert_eq!(types.name_of_type::<Order>(), Some("Order"));
        assert_eq!(types.name_of(&Order), Some("Order"));
    }

    #[test]
    fn an_undeclared_type_has_no_class_name() {
        let types = MessageTypes::new();
        assert_eq!(types.name_of(&Order), None);
        assert!(!types.contains("Order"));
    }

    #[test]
    fn a_name_is_declared_once_and_after_its_supertypes() {
        let mut types = MessageTypes::new();
        let missing = types.declare("Command", &["Marker"]).unwrap_err();
        assert_eq!(missing.java_class(), "java.lang.ClassNotFoundException");
        assert_eq!(missing.message(), "Marker");
        types.declare("Marker", &[]).unwrap();
        let twice = types.register::<Order>("Marker", &[]).unwrap_err();
        assert_eq!(twice.message(), "class [Marker] is already declared");
        types.register::<Order>("Order", &[]).unwrap();
        let again = types.register::<Order>("Other", &[]).unwrap_err();
        assert_eq!(
            again.message(),
            "the type of [Other] is already declared as [Order]"
        );
        assert!(!types.contains("Other"));
    }
}
