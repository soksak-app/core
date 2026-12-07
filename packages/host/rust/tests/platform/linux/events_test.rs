//! The event ring, its clock and its policy of the Linux module (src/platform/linux/events.rs) against the native library.

// The ring refuses an empty buffer, a policy level outside -1 to 4 and a boot identifier outside its form, accepts the values of
// their forms, gives the wait of its wake pipe, and a take of the loss of a channel empties it.
// contract: platform.linux.event-ring-refuses-values-outside-their-forms
pub fn the_event_ring_refuses_values_outside_their_forms() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    match platform.pull_native_events(&mut []) {
        Err(error) if error == "pull native events: the buffer is empty" => {}
        other => return Err(format!("a pull into an empty buffer answered {other:?}")),
    }
    platform.pull_native_events(&mut [0; 4096])?;
    match platform.set_native_event_policy([5, 0, 0, 0, 0]) {
        Err(error) if error.contains("a level is -1 to 4") => {}
        other => return Err(format!("the policy level 5 answered {other:?}")),
    }
    platform.set_native_event_policy([-1, 0, 1, 2, 4])?;
    match platform.set_event_boot("a boot") {
        Err(error) if error.contains("\"a boot\"") => {}
        other => {
            return Err(format!(
                "the boot identifier with a space answered {other:?}"
            ));
        }
    }
    platform.set_event_boot("boot-1_A")?;
    let _wait = platform.native_event_wake()?;
    platform.take_native_event_loss(0)?;
    match platform.take_native_event_loss(0)? {
        (0, 0) => Ok(()),
        (events, bytes) => Err(format!(
            "a take after a take answered {events} events and {bytes} bytes"
        )),
    }
}

// The monotonic clock of the ring does not go back.
// contract: platform.linux.event-clock-does-not-go-back
pub fn the_clock_of_the_event_ring_does_not_go_back() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let first = platform.monotonic_ns()?;
    let second = platform.monotonic_ns()?;
    if first == 0 || second < first {
        return Err(format!("the clock read {first} and then {second}"));
    }
    Ok(())
}
