use std::cell::RefCell;
use std::rc::Rc;

use super::{Source, memory_level, memory_waits, open_notifications};

// contract: platform.windows.memory-pressure.notifications-become-levels
#[test]
fn the_memory_notifications_become_the_levels() {
    assert_eq!(memory_level(false, true), "normal");
    assert_eq!(memory_level(false, false), "warn");
    assert_eq!(memory_level(true, false), "critical");
}

// contract: platform.windows.memory-pressure.notifications-become-levels
#[test]
fn the_memory_watch_waits_for_the_notifications_that_are_not_signaled() {
    assert_eq!(memory_waits("normal"), (true, false));
    assert_eq!(memory_waits("warn"), (true, true));
    assert_eq!(memory_waits("critical"), (false, true));
}

// contract: platform.windows.memory-pressure.notifications-become-levels
#[test]
fn the_memory_notifications_of_the_system_name_a_level() {
    let (notifications, level) = open_notifications().expect("the notifications");
    assert!(["normal", "warn", "critical"].contains(&level), "{level}");
    drop(notifications);
}

// contract: platform.windows.memory-pressure.reports-changes-with-seq
#[test]
fn the_memory_pressure_reports_each_change_with_the_next_seq() {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let mut source = Source::default();
    assert_eq!(
        source.inject("warn"),
        Err("the memory pressure source did not accept the level warn".to_string())
    );
    let into = reports.clone();
    source
        .start(Box::new(move |level, seq| {
            into.borrow_mut().push((level.to_string(), seq))
        }))
        .expect("the start");
    source.receive("normal");
    source.receive("critical");
    for level in ["critical", "warn", "warn", "normal"] {
        source.inject(level).expect("the injection");
    }
    assert_eq!(
        source.inject("high"),
        Err("the memory pressure source did not accept the level high".to_string())
    );
    assert_eq!(
        *reports.borrow(),
        [
            ("critical".to_string(), 1),
            ("warn".to_string(), 2),
            ("normal".to_string(), 3)
        ]
    );
}

// contract: platform.windows.memory-pressure.reports-changes-with-seq
#[test]
fn a_second_memory_pressure_source_is_refused() {
    let mut source = Source::default();
    source.start(Box::new(|_, _| {})).expect("the first start");
    assert_eq!(
        source.start(Box::new(|_, _| {})),
        Err("the memory pressure source is already started".to_string())
    );
}
