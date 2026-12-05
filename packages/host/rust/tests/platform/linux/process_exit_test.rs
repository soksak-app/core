//! The wait for the end of a process of the Linux module (src/platform/linux/process_exit.rs) against the library, which answers
//! the wait through the diagnostic callback process_exit_answered on the main thread.

use std::process::{Child, Command};
use std::sync::mpsc;

use super::gtk_window::wait_until;

fn sleep(seconds: &str) -> Result<Child, String> {
    Command::new("/bin/sleep")
        .arg(seconds)
        .spawn()
        .map_err(|error| format!("start /bin/sleep {seconds}: {error}"))
}

// A process that ends answers its wait that it exited, and the end of the wait of a process that runs answers that it did not
// exit; an end after the answer answers nothing.
// contract: platform.linux.process-exit-wait-answers-the-end-or-its-own-end
pub fn a_wait_answers_the_end_of_the_process_or_its_own_end() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let (sender, answers) = mpsc::channel();
    let mut ending = sleep("0.2")?;
    let ended = sender.clone();
    let _ = platform.when_process_exited(
        ending.id() as i32,
        Box::new(move |exited| ended.send(("ending", exited)).expect("the test waits")),
    )?;
    let answer = wait_until(|| answers.try_recv().ok());
    ending
        .wait()
        .map_err(|error| format!("reap /bin/sleep: {error}"))?;
    if answer != ("ending", true) {
        return Err(format!(
            "the wait of a process that ends answered {answer:?}"
        ));
    }
    let mut running = sleep("30")?;
    let end = platform.when_process_exited(
        running.id() as i32,
        Box::new(move |exited| sender.send(("running", exited)).expect("the test waits")),
    )?;
    end();
    let answer = answers.try_recv();
    running
        .kill()
        .map_err(|error| format!("signal /bin/sleep: {error}"))?;
    running
        .wait()
        .map_err(|error| format!("reap /bin/sleep: {error}"))?;
    if answer != Ok(("running", false)) {
        return Err(format!(
            "the end of the wait of a process that runs answered {answer:?}"
        ));
    }
    Ok(())
}
