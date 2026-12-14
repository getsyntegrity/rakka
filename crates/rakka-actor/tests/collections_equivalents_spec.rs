// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/Collections.scala (Apache-2.0).
//! AC-UTIL-016.3. rakka has no `Collections` type: the std library is its equivalent (Q-UTIL-20), so these are
//! characterisation tests, not RED ones. Pekko 2.0.0 has no spec for this file.

use std::cell::RefCell;

use rakka_actor::util::byte_string::{ByteString, ByteStringError};

/// The partial function of the view: defined on even numbers only.
fn tenfold_if_even(value: &u32) -> Option<u32> {
    value.is_multiple_of(2).then(|| value * 10)
}

const SOURCE: [u32; 6] = [1, 2, 3, 4, 6, 7];

#[test]
fn an_empty_vec_stands_for_the_empty_immutable_seq() {
    let empty: Vec<u32> = Vec::new();

    assert_eq!(empty.len(), 0);
    assert_eq!(empty.get(3), None);
    assert_eq!(empty.into_iter().next(), None);
}

#[test]
fn a_byte_iterator_over_no_bytes_fails_like_the_end_of_the_empty_iterator() {
    let error = ByteString::empty().iterator().next_byte().unwrap_err();

    assert_eq!(
        error,
        ByteStringError::NoSuchElement("next on empty iterator".to_owned())
    );
}

#[test]
fn the_view_gives_only_the_defined_values_in_source_order() {
    let values: Vec<u32> = SOURCE.iter().filter_map(tenfold_if_even).collect();

    assert_eq!(values, [20, 40, 60]);
}

#[test]
fn the_view_examines_the_source_only_up_to_the_next_defined_value() {
    let examined = RefCell::new(Vec::new());
    let mut view = SOURCE
        .iter()
        .filter_map(|value| {
            examined.borrow_mut().push(*value);
            tenfold_if_even(value)
        })
        .peekable();
    assert!(examined.borrow().is_empty());

    assert_eq!(view.peek(), Some(&20));
    assert_eq!(view.peek(), Some(&20));
    assert_eq!(*examined.borrow(), [1, 2]);

    assert_eq!(view.next(), Some(20));
    assert_eq!(*examined.borrow(), [1, 2]);

    assert_eq!(view.next(), Some(40));
    assert_eq!(*examined.borrow(), [1, 2, 3, 4]);
}

#[test]
fn an_exhausted_view_iterator_stays_exhausted() {
    let mut view = SOURCE.iter().filter_map(tenfold_if_even);
    assert_eq!(view.by_ref().count(), 3);

    assert_eq!(view.next(), None);
    assert_eq!(view.next(), None);
}

#[test]
fn each_iterator_of_the_view_is_its_own_cursor() {
    let view = || SOURCE.iter().filter_map(tenfold_if_even);
    let (mut first, mut second) = (view(), view());

    assert_eq!(first.next(), Some(20));
    assert_eq!(first.next(), Some(40));
    assert_eq!(second.next(), Some(20));
}

#[test]
fn size_and_foreach_of_the_view_cover_the_defined_values() {
    let mut visited = Vec::new();
    SOURCE
        .iter()
        .filter_map(tenfold_if_even)
        .for_each(|value| visited.push(value));

    assert_eq!(SOURCE.iter().filter_map(tenfold_if_even).count(), 3);
    assert_eq!(visited, [20, 40, 60]);
}

#[test]
fn collecting_applies_the_partial_function_once_per_element_and_keeps_the_order() {
    let mut applied = Vec::new();

    let collected = SOURCE
        .iter()
        .filter_map(|value| {
            applied.push(*value);
            tenfold_if_even(value)
        })
        .collect::<Vec<_>>();

    assert_eq!(collected, [20, 40, 60]);
    assert_eq!(applied, SOURCE);
}
