use std::time::{Duration, Instant};

use super::processor_time::processor_time;

// The processor time of the process grows with the work that the process does and never decreases.
// contract: platform.darwin.processor-time-grows-with-the-work
#[test]
fn the_processor_time_grows_with_the_work_of_the_process() {
    let start = processor_time().expect("the processor time at the start");
    // default: the work of 10 seconds bounds the test, as the Go test bounds it; 10 ms of processor time takes far less.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut sum = 0u64;
    loop {
        for i in 0..1_000_000u64 {
            sum = sum.wrapping_add(std::hint::black_box(i * i));
        }
        let now = processor_time().expect("the processor time after the work");
        assert!(
            now >= start,
            "the processor time decreased from {start:?} to {now:?}"
        );
        if now - start >= Duration::from_millis(10) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the processor time grew by {:?} in 10 seconds of work (sum {sum}), want 10ms",
            now - start
        );
    }
}
