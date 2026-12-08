use super::*;

// contract: platform.windows.clock.monotonic-reads-unbiased-interrupt-time
#[test]
fn the_monotonic_clock_advances_in_nanoseconds() {
    let first = monotonic_ns().unwrap();
    assert_ne!(first, 0, "the monotonic clock read 0");
    std::thread::sleep(std::time::Duration::from_millis(20));
    let second = monotonic_ns().unwrap();
    let elapsed = second.checked_sub(first).expect("the clock moved backward");
    assert!(
        (15_000_000..1_000_000_000).contains(&elapsed),
        "the clock moved from {first} to {second} over a sleep of 20 ms"
    );
}

// contract: platform.windows.events.native-ring-is-empty
#[test]
fn the_native_ring_holds_nothing_and_loses_nothing() {
    assert_eq!(pull(&mut [0u8; 16]), Ok(0));
    assert!(pull(&mut []).is_err(), "an empty buffer is refused");
    assert_eq!(take_loss(0), Ok((0, 0)));
    assert_eq!(take_loss(1), Ok((0, 0)));
}

// contract: platform.windows.events.native-ring-is-empty
#[test]
fn the_boot_and_the_policy_are_checked_as_the_native_layer_checks_them() {
    assert_eq!(set_boot("1791500000-4242_a"), Ok(()));
    for refused in ["", "a b", "a\"b", &"a".repeat(65)] {
        assert!(set_boot(refused).is_err(), "boot {refused:?} is refused");
    }
    assert_eq!(set_policy([-1, 0, 2, 3, 4]), Ok(()));
    assert!(set_policy([0, 0, 0, 0, 5]).is_err());
    assert!(set_policy([-2, 0, 0, 0, 0]).is_err());
}

// The wake of the native ring is one auto-reset event object of the process, which every writer of the process shares, and the
// waiter of the platform returns once for each set of the event: its wait takes the set, so the event is not set after it.
// contract: log.native.wake-stores-a-record-at-once
#[test]
fn the_wake_is_one_auto_reset_event_of_the_process() {
    use ::windows::Win32::Foundation::WAIT_TIMEOUT;
    use ::windows::Win32::System::Threading::{SetEvent, WaitForSingleObject};
    let event = wake_event().unwrap();
    assert_eq!(
        wake_event().unwrap(),
        event,
        "a second writer has another wake"
    );
    let mut wait = wake().unwrap();
    for round in 0..2 {
        // SAFETY: the process holds the event for its whole life.
        unsafe { SetEvent(event) }.unwrap();
        assert_eq!(wait(), Ok(()), "round {round}");
        // SAFETY: the process holds the event for its whole life, and the wait of 0 ms only reads its state.
        let state = unsafe { WaitForSingleObject(event, 0) };
        assert_eq!(
            state, WAIT_TIMEOUT,
            "round {round}: the event is set after the wait"
        );
    }
}
