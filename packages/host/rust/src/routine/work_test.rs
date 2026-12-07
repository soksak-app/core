use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use super::{Wake, WorkTotals, count_work, take_work, work};

/// Serializes the tests of the counting, which is one per process.
static COUNTING_TESTS: Mutex<()> = Mutex::new(());

/// The routines that the tests name; another test of the process may count a wake of its own routines meanwhile.
const NAMES: [&str; 3] = ["line", "reader", "writer"];

/// Returns the totals of the routines of the tests without the time that the wakes took, which the test does not control.
fn without_time(totals: Vec<WorkTotals>) -> Vec<WorkTotals> {
    totals
        .into_iter()
        .filter(|totals| NAMES.contains(&totals.name.as_str()))
        .map(|totals| {
            assert!(totals.micros >= 0, "a routine worked for a negative time");
            WorkTotals {
                micros: 0,
                ..totals
            }
        })
        .collect()
}

fn totals(name: &str, wakes: i64, bytes: i64) -> WorkTotals {
    WorkTotals {
        name: name.to_string(),
        wakes,
        micros: 0,
        bytes,
    }
}

// While the counting is on, each wake of a routine adds to its totals, and a take returns the totals of every routine in the
// order of the names and starts them from zero (docs/spec/performance-trace.md).
// contract: performance.routine-work.counted-and-taken-in-the-order-of-the-names
#[test]
fn the_work_of_each_routine_is_counted_and_taken_in_the_order_of_the_names() {
    let _counting = COUNTING_TESTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    count_work(true);
    let started = Instant::now();
    work("writer", started, 3);
    work("reader", started, 10);
    work("writer", started, 4);
    let taken = without_time(take_work());
    let second = without_time(take_work());
    count_work(false);
    assert_eq!(taken, [totals("reader", 1, 10), totals("writer", 2, 7)]);
    assert!(second.is_empty(), "a second take returned {second:?}");
}

// While the counting is off a wake counts nothing, and turning the counting on starts the totals from zero.
// contract: performance.routine-work.counted-only-while-the-counting-is-on
#[test]
fn the_work_is_counted_only_while_the_counting_is_on() {
    let _counting = COUNTING_TESTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    count_work(true);
    work("writer", Instant::now(), 3);
    count_work(true);
    let kept = without_time(take_work());
    count_work(false);
    work("writer", Instant::now(), 3);
    let counted = without_time(take_work());
    assert!(kept.is_empty(), "turning the counting on kept {kept:?}");
    assert!(
        counted.is_empty(),
        "a wake while the counting is off counted {counted:?}"
    );
}

// The end of a wake counts it under its routine and, when the wake names a kind, under that kind as well.
// contract: performance.routine-work.wake-counts-under-its-kind
#[test]
fn the_end_of_a_wake_counts_it_under_its_routine_and_its_kind() {
    let _counting = COUNTING_TESTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    count_work(true);
    drop(Wake::start("reader", 5));
    let mut kind = Wake::start("reader", 2);
    kind.count_as("line");
    drop(kind);
    let taken = without_time(take_work());
    count_work(false);
    assert_eq!(taken, [totals("line", 1, 2), totals("reader", 2, 7)]);
}
