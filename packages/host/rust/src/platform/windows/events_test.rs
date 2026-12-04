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
