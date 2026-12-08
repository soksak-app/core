use super::*;

use std::sync::{OnceLock, mpsc};

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::System::Threading::{
    CreateEventW, GetCurrentThreadId, INFINITE, SetEvent, WaitForSingleObject,
};
use ::windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};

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

/// Sends heartbeats until the UI thread answered one after `after`, and returns the last answer. The wait has no bound of its own:
/// the runner of the tests ends a test that waits beyond its limit.
fn await_answer(after: u64) -> u64 {
    loop {
        let (_, answered) = stall_heartbeat().expect("the heartbeat is sent");
        if answered > after {
            return answered;
        }
        // timer after heartbeat: the answer of a heartbeat is a time that the UI thread stores, which announces no change, so
        // the test reads it again after this pause
        std::thread::sleep(Duration::from_millis(10));
    }
}

// contract: platform.windows.stall.heartbeat-is-a-message-of-the-ui-thread
#[test]
fn the_ui_thread_answers_the_heartbeat() {
    start_test_ui_thread();
    let (now, answered) = stall_heartbeat().unwrap();
    assert!(
        answered != 0 && answered <= now,
        "the first heartbeat at {now} answered {answered}"
    );
    await_answer(now);
}

// contract: platform.windows.stall.heartbeat-is-a-message-of-the-ui-thread
#[test]
fn a_busy_ui_thread_leaves_the_heartbeat_late() {
    start_test_ui_thread();
    let (started, _) = stall_heartbeat().unwrap();
    await_answer(started);
    let (release, released) = mpsc::channel::<()>();
    let (running, run) = mpsc::channel();
    super::super::ui_thread::post(Box::new(move || {
        running.send(()).expect("the test waits for the task");
        // The task holds the UI thread until the test releases it.
        released.recv().expect("the test releases the task");
    }))
    .unwrap();
    run.recv().expect("the UI task runs");
    stall_heartbeat().unwrap();
    // timer clock late heartbeat: the 1.2 s that the UI thread runs one task is the input that makes the heartbeat late
    std::thread::sleep(Duration::from_millis(1200));
    let (now, answered) = stall_heartbeat().unwrap();
    release.send(()).expect("the task waits for its release");
    let late = Duration::from_nanos(now - answered);
    assert!(
        late >= Duration::from_secs(1),
        "the heartbeat of a UI thread that ran one task for 1.2 s was {late:?} late"
    );
    await_answer(now);
}

// contract: platform.windows.stall.heartbeat-is-a-message-of-the-ui-thread
#[test]
fn the_await_of_the_wake_returns_at_once() {
    let started = Instant::now();
    stall_await_awake().unwrap();
    assert!(started.elapsed() < Duration::from_secs(1));
}

// contract: platform.windows.stall.schedule-reads-the-priority-class-and-the-processor-time
#[test]
fn the_schedule_reads_the_base_priority_and_the_processor_time() {
    let (priority, before) = stall_schedule().unwrap();
    assert_eq!(
        priority, 8,
        "the base priority of a process of the normal class"
    );
    let spin = Instant::now();
    while spin.elapsed() < Duration::from_millis(100) {
        std::hint::spin_loop();
    }
    let (_, after) = stall_schedule().unwrap();
    // A loaded machine gives the work less processor time than its 100 ms, but some.
    assert!(
        after > before,
        "the processor time went from {before} to {after} ns over 100 ms of work"
    );
}

// contract: platform.windows.stall.sample-writes-the-stacks-of-the-threads
#[test]
fn the_sample_writes_the_stack_of_a_waiting_thread() {
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.unwrap();
    let event_address = event.0 as isize;
    let (thread, id) = mpsc::channel();
    let waiter = std::thread::spawn(move || {
        thread.send(unsafe { GetCurrentThreadId() }).unwrap();
        unsafe { WaitForSingleObject(HANDLE(event_address as *mut _), INFINITE) }
    });
    let id = id.recv().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("stall.txt");
    let sampled = sample_threads(&path);
    unsafe { SetEvent(event) }.unwrap();
    waiter.join().unwrap();
    unsafe { ::windows::Win32::Foundation::CloseHandle(event) }.unwrap();
    sampled.unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let first = format!(
        "Sample of process {}: 10 snapshots of every thread, one each 100 ms.\n",
        std::process::id()
    );
    assert!(
        text.starts_with(&first),
        "the sample starts with {text:.120}"
    );
    let heading = format!("\nThread {id}: in 10 snapshots\n");
    let at = text
        .find(&heading)
        .unwrap_or_else(|| panic!("the sample holds no thread {id} in every snapshot:\n{text}"));
    let section = &text[at + heading.len()..];
    let section = section
        .find("\nThread ")
        .map_or(section, |end| &section[..end]);
    assert!(
        section.contains(".dll!WaitForSingleObjectEx+"),
        "the stack of thread {id} holds no wait of the system:\n{section}"
    );
}
