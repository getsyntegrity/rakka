// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala (Apache-2.0).
//! Cases of the event bus oracle (`EventBusOracle.java`): scripts over a `ScanningBus`. A case id is
//! `<ID> <op>; <op>...`; the ids are the oracle's own list, so that no script is written twice.

use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

use rakka_actor::event::{
    EventBus, LookupBus, LookupClassification, ScanningBus, ScanningClassification,
};

const ORACLE_IDS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../cases/oracle-ids/event-bus.txt"
));

/// A classifier matches the events it starts; subscribers are ordered by their name before `#`.
#[derive(Default)]
struct Words {
    deliveries: Mutex<Vec<String>>,
    /// The ops that wait for the next delivery to a subscriber.
    reactions: Mutex<HashMap<String, VecDeque<String>>>,
    bus: Mutex<Weak<ScanningBus<Words>>>,
}

impl ScanningClassification for Words {
    type Event = String;
    type Classifier = String;
    type Subscriber = String;

    fn compare_classifiers(&self, a: &String, b: &String) -> Ordering {
        a.cmp(b)
    }

    fn compare_subscribers(&self, a: &String, b: &String) -> Ordering {
        a.split('#').next().cmp(&b.split('#').next())
    }

    fn matches(&self, classifier: &String, event: &String) -> bool {
        event.starts_with(classifier.as_str())
    }

    fn publish_to(&self, event: &String, subscriber: &String) {
        let delivery = format!("{subscriber}<-{event}");
        self.deliveries.lock().unwrap().push(delivery);
        let waiting = {
            let mut reactions = self.reactions.lock().unwrap();
            reactions.get_mut(subscriber).and_then(VecDeque::pop_front)
        };
        if let Some(ops) = waiting {
            let bus = self.bus.lock().unwrap().upgrade();
            let bus = bus.expect("the bus is alive");
            for op in ops.split(" & ") {
                run(&bus, self, op);
            }
        }
    }
}

/// The answer of one call. `classification` is that of `bus`, which the bus does not hand out.
fn run(bus: &ScanningBus<Words>, classification: &Words, op: &str) -> String {
    let words: Vec<&str> = op.split(' ').collect();
    let word = |at: usize| words[at].to_owned();
    match words[0] {
        "sub" => bus.subscribe(word(1), word(2)).to_string(),
        "unsub" => bus.unsubscribe(&word(1), &word(2)).to_string(),
        "unsuball" => {
            bus.unsubscribe_all(&word(1));
            "()".to_owned()
        }
        "pub" => {
            bus.publish(&word(1));
            "()".to_owned()
        }
        "on" => {
            let mut reactions = classification.reactions.lock().unwrap();
            let waiting = reactions.entry(word(1)).or_default();
            waiting.push_back(words[2..].join(" "));
            "()".to_owned()
        }
        other => panic!("unknown op {other}"),
    }
}

fn answers(script: &str) -> String {
    let bus = Arc::new(ScanningBus::new(Words::default()));
    let classification = bus.classification();
    *classification.bus.lock().unwrap() = Arc::downgrade(&bus);
    let answers: Vec<String> = script
        .split("; ")
        .map(|op| {
            classification.deliveries.lock().unwrap().clear();
            let answer = run(&bus, classification, op);
            if op.starts_with("pub ") {
                format!("[{}]", classification.deliveries.lock().unwrap().join(", "))
            } else {
                answer
            }
        })
        .collect();
    answers.join(" | ")
}

/// `LookupClassification` (`EL-` ids): an event is classified by the text before its colon.
#[derive(Default)]
struct Colons {
    deliveries: Mutex<Vec<String>>,
}

impl LookupClassification for Colons {
    type Event = String;
    type Classifier = String;
    type Subscriber = String;

    fn map_size(&self) -> usize {
        32
    }

    fn compare_subscribers(&self, a: &String, b: &String) -> Ordering {
        a.split('#').next().cmp(&b.split('#').next())
    }

    fn classify(&self, event: &String) -> String {
        event.split(':').next().unwrap_or_default().to_owned()
    }

    fn publish_to(&self, event: &String, subscriber: &String) {
        let delivery = format!("{subscriber}<-{event}");
        self.deliveries.lock().unwrap().push(delivery);
    }
}

fn lookup_answers(script: &str) -> String {
    let bus = LookupBus::new(Colons::default());
    let deliveries = &bus.classification().deliveries;
    let answers: Vec<String> = script
        .split("; ")
        .map(|op| {
            let word: Vec<String> = op.split(' ').map(str::to_owned).collect();
            deliveries.lock().unwrap().clear();
            match word[0].as_str() {
                "sub" => bus.subscribe(word[1].clone(), word[2].clone()).to_string(),
                "unsub" => bus.unsubscribe(&word[1], &word[2]).to_string(),
                "unsuball" => {
                    bus.unsubscribe_all(&word[1]);
                    "()".to_owned()
                }
                "pub" => {
                    bus.publish(&word[1]);
                    format!("[{}]", deliveries.lock().unwrap().join(", "))
                }
                other => panic!("unknown op {other}"),
            }
        })
        .collect();
    answers.join(" | ")
}

pub fn rust_lines() -> Vec<(String, String)> {
    ORACLE_IDS
        .lines()
        .map(|id| {
            let (_, script) = id.split_once(' ').expect("<ID> <script>");
            let answers = if id.starts_with("EL-") {
                lookup_answers(script)
            } else {
                answers(script)
            };
            (id.to_owned(), format!("{id} -> {answers}"))
        })
        .collect()
}
