// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serialization.scala (Apache-2.0).
//! Which serializer a class has: `findSerializerFor` and `serializerFor`.

use std::any::Any;
use std::sync::Arc;

use super::registry::Binding;
use super::serializer::message_of;
use super::{NullSerializer, Serialization, SerializationError, Serializer};

impl Serialization {
    /// The serializer of `message`; `None` is `null`, which has the `NullSerializer`. An `AnyMessage` counts as the
    /// message it holds.
    pub fn find_serializer_for(
        &self,
        message: Option<&dyn Any>,
    ) -> Result<Arc<dyn Serializer>, SerializationError> {
        match message {
            None => Ok(Arc::new(NullSerializer)),
            Some(message) => match self.types().name_of(message_of(message)) {
                Some(class) => self.serializer_for(class),
                None => Err(no_binding("an undeclared class")),
            },
        }
    }

    /// The serializer of the class `T`.
    pub fn serializer_for_type<T: Any>(&self) -> Result<Arc<dyn Serializer>, SerializationError> {
        match self.types().name_of_type::<T>() {
            Some(class) => self.serializer_for(class),
            None => Err(no_binding(std::any::type_name::<T>())),
        }
    }

    /// The serializer of the declared class `class`: that of the most specific binding assignable from it. The
    /// answer does not change for a class.
    pub fn serializer_for(&self, class: &str) -> Result<Arc<dyn Serializer>, SerializationError> {
        if let Some(known) = self.by_class.lock().unwrap().get(class) {
            return Ok(known.clone());
        }
        let candidates: Vec<&Binding> = self
            .bindings
            .iter()
            .filter(|(bound, _)| self.types().is_assignable(bound, class))
            .collect();
        let Some((_, chosen)) = candidates.first().copied() else {
            return Err(no_binding(class));
        };
        let mut by_class = self.by_class.lock().unwrap();
        // Of two threads that resolve a class, the first to insert warns and both return its choice.
        if let Some(known) = by_class.get(class) {
            return Ok(known.clone());
        }
        by_class.insert(class.to_owned(), chosen.clone());
        drop(by_class);
        if !self.is_unambiguous(&candidates) {
            let names: Vec<&str> = candidates
                .iter()
                .map(|(_, serializer)| serializer.class_name())
                .collect();
            self.warn(&format!(
                "Multiple serializers found for [{class}], choosing first of: [{}]",
                names.join(", ")
            ));
        }
        Ok(chosen.clone())
    }

    /// One candidate, or the first is a subclass of all of them, or they share one serializer.
    fn is_unambiguous(&self, candidates: &[&Binding]) -> bool {
        let Some(((first_class, first), others)) = candidates.split_first().map(|(f, o)| (*f, o))
        else {
            return true;
        };
        others
            .iter()
            .all(|(class, _)| self.types().is_assignable(class, first_class))
            || others
                .iter()
                .all(|(_, serializer)| Arc::ptr_eq(serializer, first))
    }

    fn warn(&self, warning: &str) {
        if let Some(listener) = &self.warning_listener {
            listener(warning);
        }
    }
}

fn no_binding(class: &str) -> SerializationError {
    SerializationError::not_serializable(format!(
        "No configured serialization-bindings for class [{class}]"
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::config::ActorSystemSetup;
    use crate::serialization::registry::tests::load;
    use crate::serialization::{MessageTypes, SerializationSetup, SerializerDetails};
    use crate::util::byte_string::ByteString;

    /// The classes of `SerializeSpec.SerializationTests`, plus two unrelated markers.
    fn types() -> MessageTypes {
        let mut types = MessageTypes::new();
        let classes: [(&str, &[&str]); 13] = [
            ("Marker", &[]),
            ("MarkerTwo", &["Marker"]),
            ("Simple", &["Marker"]),
            ("ExtendedSimple", &["Simple"]),
            ("Plain", &[]),
            ("ExtendedPlain", &["Plain"]),
            ("A", &[]),
            ("D", &["A"]),
            ("E", &["D"]),
            ("Left", &[]),
            ("Right", &[]),
            ("Both", &["Left", "Right"]),
            ("Unbound", &[]),
        ];
        for (name, supertypes) in classes {
            types.declare(name, supertypes).unwrap();
        }
        types
    }

    const BINDINGS: &str = "pekko.actor {
      serializers { noop = Noop, other = Other }
      serialization-bindings {
        Marker = noop, Plain = noop, A = other, D = noop, Left = noop, Right = other
      }
    }";

    fn serialization() -> Serialization {
        let classes = [("Noop", 100), ("Other", 101)];
        load(BINDINGS, &ActorSystemSetup::empty(), types(), &classes).unwrap()
    }

    fn serializer_name(serialization: &Serialization, class: &str) -> String {
        let serializer = serialization.serializer_for(class).unwrap();
        serializer.class_name().to_owned()
    }

    #[test]
    fn a_setup_binding_of_an_undeclared_class_fails() {
        let setup = ActorSystemSetup::empty().with_setup(SerializationSetup::new(|_| {
            let serializer: Arc<dyn Serializer> = Arc::new(NullSerializer);
            vec![SerializerDetails::new("test", serializer, &["Nope"])]
        }));
        let error = load("", &setup, MessageTypes::new(), &[]).err();
        assert_eq!(error, Some(SerializationError::class_not_found("Nope")));
    }

    // SerializeSpec.scala:191-213 and :233-237
    #[test]
    fn the_most_specific_binding_assignable_from_the_class_wins() {
        let serialization = serialization();
        let expected = [
            ("Simple", "Noop"),
            ("ExtendedSimple", "Noop"),
            ("MarkerTwo", "Noop"),
            ("Plain", "Noop"),
            ("ExtendedPlain", "Noop"),
            ("A", "Other"),
            ("D", "Noop"),
            ("E", "Noop"),
        ];
        for (class, serializer) in expected {
            assert_eq!(
                serializer_name(&serialization, class),
                serializer,
                "{class}"
            );
        }
        let first = serialization.serializer_for("E").unwrap();
        let again = serialization.serializer_for("E").unwrap();
        assert!(Arc::ptr_eq(&first, &again));
    }

    // Characterization. SerializeSpec.scala:376-388 and PrimitivesSerializationSpec.scala:157-178.
    #[test]
    fn the_classes_of_reference_conf_have_their_serializers() {
        let serialization = serialization();
        let byte_string = "org.apache.pekko.util.ByteString";
        let expected = [
            ("[B".to_owned(), 4),
            ("java.lang.Long".to_owned(), 18),
            ("java.lang.Integer".to_owned(), 19),
            ("java.lang.String".to_owned(), 20),
            (format!("{byte_string}$ByteString1C"), 21),
            (format!("{byte_string}$ByteString1"), 21),
            (format!("{byte_string}$ByteString2"), 21),
            (format!("{byte_string}$ByteStrings"), 21),
            ("java.lang.Boolean".to_owned(), 35),
        ];
        for (class, identifier) in expected {
            let serializer = serialization.serializer_for(&class).unwrap();
            assert_eq!(serializer.identifier(), identifier, "{class}");
        }
        let slice = ByteString::from_string("slice").drop(1).take(3);
        let bytes = serialization.serialize(&slice).unwrap();
        assert_eq!(bytes, "lic");
        let read = serialization.deserialize(bytes, 21, "").unwrap();
        assert_eq!(read.downcast_ref(), Some(&slice));
    }

    // SerializeSpec.scala:219-224; Serialization.scala:344-390
    #[test]
    fn unrelated_candidates_warn_once() {
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let seen = warnings.clone();
        let serialization = serialization().with_warning_listener(move |warning| {
            seen.lock().unwrap().push(warning.to_owned());
        });
        let chosen = serializer_name(&serialization, "Both");
        assert_eq!(serializer_name(&serialization, "Both"), chosen);
        assert_eq!(serializer_name(&serialization, "Simple"), "Noop");
        let order = if chosen == "Noop" {
            "Noop, Other"
        } else {
            "Other, Noop"
        };
        assert_eq!(
            *warnings.lock().unwrap(),
            [format!(
                "Multiple serializers found for [Both], choosing first of: [{order}]"
            )]
        );
    }

    // SerializeSpec.scala:239-243; Serialization.scala:314-315 and :342
    #[test]
    fn an_unbound_class_is_not_serializable_and_null_has_the_null_serializer() {
        let serialization = serialization();
        let error = serialization.serializer_for("Unbound").err().unwrap();
        assert_eq!(
            error,
            SerializationError::not_serializable(
                "No configured serialization-bindings for class [Unbound]"
            )
        );
        let null = serialization.find_serializer_for(None).unwrap();
        assert_eq!(null.identifier(), 0);
        struct Undeclared;
        let undeclared = serialization.find_serializer_for(Some(&Undeclared));
        assert_eq!(
            undeclared.err().unwrap().java_class(),
            "java.io.NotSerializableException"
        );
        assert!(serialization.serializer_for_type::<Undeclared>().is_err());
        let text = serialization.find_serializer_for(Some(&String::new()));
        assert_eq!(text.unwrap().identifier(), 20);
        assert_eq!(
            serialization
                .serializer_for_type::<i64>()
                .unwrap()
                .identifier(),
            18
        );
    }
}
