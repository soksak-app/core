use super::events::{monotonic_ns, pull, set_boot, set_policy, take_loss, wake};

// The ring refuses an empty buffer, a policy level outside -1 to 4 and a boot identifier outside its form, accepts the values of
// their forms, gives its wake, and a take of the loss of a channel empties it.
// contract: platform.darwin.event-ring-refuses-values-outside-their-forms
#[test]
fn the_event_ring_refuses_values_outside_their_forms() {
    assert_eq!(
        pull(&mut []),
        Err("pull native events: the buffer is empty".to_string()),
        "a pull into an empty buffer"
    );
    pull(&mut [0u8; 4096]).expect("a pull into a buffer of 4096 bytes");
    let refused = set_policy([5, 0, 0, 0, 0]).expect_err("the policy level 5 is accepted");
    assert!(
        refused.contains("a level is -1 to 4"),
        "the policy level 5 answered {refused}"
    );
    set_policy([-1, 0, 1, 2, 4]).expect("the policy levels -1 to 4");
    let refused = set_boot("a boot").expect_err("the boot identifier with a space is accepted");
    assert!(
        refused.contains("\"a boot\""),
        "the boot identifier with a space answered {refused}"
    );
    set_boot("boot-1_A").expect("the boot identifier boot-1_A");
    // The wait is not run: a poll of the pipe without a written event would not return.
    let wait = wake().expect("the wake of the ring");
    drop(wait);
    take_loss(0).expect("the first take of the loss of channel 0");
    assert_eq!(
        take_loss(0),
        Ok((0, 0)),
        "a take after a take of the loss of channel 0"
    );
}

// The monotonic clock of the ring does not go back.
// contract: platform.darwin.event-clock-does-not-go-back
#[test]
fn the_clock_of_the_event_ring_does_not_go_back() {
    let first = monotonic_ns().expect("the first read of the clock");
    let second = monotonic_ns().expect("the second read of the clock");
    assert!(
        first != 0 && second >= first,
        "the clock read {first} and then {second}"
    );
}
