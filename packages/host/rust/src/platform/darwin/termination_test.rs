use std::sync::mpsc;

use super::termination::on_termination;

// The function of the termination receives the first termination signal with the pid of its sender, here the process itself.
// contract: platform.darwin.termination-signal-names-its-sender
#[test]
fn the_termination_function_receives_the_signal_with_its_sender() {
    let (sent, received) = mpsc::channel();
    on_termination(Box::new(move |signal, sender| {
        // The test waits for the request on the receiver, which lives until it received it.
        sent.send((signal, sender))
            .expect("the receiver of the termination request ended");
    }))
    .expect("the termination function");
    // SAFETY: kill(2) sends SIGTERM to this process, whose handler of signal-hook receives it.
    let sent = unsafe { libc::kill(std::process::id() as i32, libc::SIGTERM) };
    assert_eq!(
        sent,
        0,
        "kill(2) did not send SIGTERM: {}",
        std::io::Error::last_os_error()
    );
    assert_eq!(
        received.recv(),
        Ok((libc::SIGTERM, std::process::id() as i32)),
        "the termination request"
    );
}
