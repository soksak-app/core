//! The termination signals and the quit request of the session of the Linux module (src/platform/linux/termination.rs) against the
//! signal recorder of the native library and the Inhibit portal of the session bus of the display session.

use std::sync::mpsc;

// The function of the termination receives the first termination signal with the pid of its sender, here the process itself.
// contract: platform.linux.termination-signal-names-its-sender
pub fn the_termination_function_receives_the_signal_with_its_sender() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let (sent, received) = mpsc::channel();
    platform.on_termination(Box::new(move |signal, sender| {
        // The test waits for the request on the receiver, which lives until it received it.
        sent.send((signal, sender))
            .expect("the receiver of the termination request ended");
    }))?;
    // SAFETY: kill(2) sends SIGTERM to this process, whose handler of signal-hook receives it.
    if unsafe { libc::kill(std::process::id() as i32, libc::SIGTERM) } != 0 {
        return Err(format!(
            "kill(2) did not send SIGTERM: {}",
            std::io::Error::last_os_error()
        ));
    }
    let got = received
        .recv()
        .map_err(|_| "the termination thread ended without a request".to_string())?;
    let want = (libc::SIGTERM, std::process::id() as i32);
    if got != want {
        return Err(format!("the termination received {got:?}, want {want:?}"));
    }
    Ok(())
}

// The quit request installs once: a second installation is refused and keeps the first one. Outside an event the event type is -1,
// and an answer and a cancel without a held request change nothing.
// contract: platform.linux.quit-request-installs-once
pub fn the_quit_request_installs_once() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let event = platform.quit_event_type();
    if event != -1 {
        return Err(format!(
            "the event type outside an event is {event}, want -1"
        ));
    }
    platform.on_quit_request(Box::new(|_, _| {}))?;
    match platform.on_quit_request(Box::new(|_, _| {})) {
        Err(error) if error == "the quit request handler is already installed" => {}
        other => return Err(format!("a second installation answered {other:?}")),
    }
    platform.cancel_quit_requests();
    platform.answer_quit_requests();
    Ok(())
}
