use super::*;

use std::sync::{OnceLock, mpsc};
use std::time::Duration;

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};

const WAIT: Duration = Duration::from_secs(10);

/// Runs the UI thread of the tasks on a thread of its own with a message loop, as the framework runs it.
fn start_test_ui_thread() {
    static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
    let started = STARTED.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        crate::routine::spawn_named("test-ui-thread", move || {
            let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .map_err(|e| format!("COM: {e}"))
                .and_then(|()| super::super::ui_thread::start_task_window());
            let failed = started.is_err();
            sender
                .send(started)
                .expect("the test waits for the UI thread");
            if failed {
                return;
            }
            let mut message = MSG::default();
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
        });
        receiver.recv().expect("the UI thread answers")
    });
    started.as_ref().expect("the UI thread starts");
}

/// Runs task on the UI thread and returns its result.
fn on_ui<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::channel();
    super::super::ui_thread::post(Box::new(move || {
        sender.send(task()).expect("the test waits for the task");
    }))
    .expect("the UI thread takes the task");
    receiver.recv_timeout(WAIT).expect("the UI task ran")
}

/// Starts a wait for pid on the UI thread that sends its answer.
fn wait_for(pid: i32) -> (mpsc::Receiver<bool>, super::super::super::WaitEnd) {
    let (sender, answers) = mpsc::channel();
    let end = on_ui(move || {
        when_exited(
            pid,
            Box::new(move |exited| sender.send(exited).expect("the test waits for the answer")),
        )
        .expect("the wait starts")
    });
    (answers, end)
}

// contract: platform.windows.process-exit.wait-answers-the-exit-and-its-end
#[test]
fn a_process_exit_wait_answers_the_exit_and_its_end() {
    start_test_ui_thread();
    let mut child = std::process::Command::new("ping.exe")
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id() as i32;
    let (exits, end_exit) = wait_for(pid);
    let (ends, end) = wait_for(pid);
    on_ui(move || {
        end();
    });
    assert!(
        !ends.recv_timeout(WAIT).unwrap(),
        "an ended wait answered that the process exited"
    );
    child.kill().unwrap();
    assert!(
        exits.recv_timeout(WAIT).unwrap(),
        "the wait answered that the killed process runs"
    );
    on_ui(end_exit);
    child.wait().unwrap();
    let (gone, _) = wait_for(pid);
    assert!(
        gone.recv_timeout(WAIT).unwrap(),
        "the wait for a process that no longer exists answered that it runs"
    );
    assert!(ends.try_recv().is_err(), "the ended wait answered again");
    assert!(
        exits.try_recv().is_err(),
        "the answered wait answered again"
    );
}
