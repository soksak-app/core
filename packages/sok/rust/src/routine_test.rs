use super::*;

// guard returns the result of the command, or the panic of the command as a value with the name main.
// contract: cli.routine.guard-returns-the-outcome-or-the-panic
#[test]
fn guard_returns_the_result_or_the_panic_of_the_command() {
    assert_eq!(guard(|| 3).expect("no panic"), 3);
    let panicked = guard(|| -> i32 { panic!("the command failed") }).expect_err("a panic");
    assert_eq!(panicked.name, "main");
    assert_eq!(panicked.text, "the command failed");
    assert!(
        panicked.stack.contains("routine_test.rs"),
        "the stack does not name the panic location:\n{}",
        panicked.stack
    );
}

// spawn_named runs the body in a thread of the name and returns its result.
// contract: cli.routine.runs-the-function-in-its-own-routine
#[test]
fn spawn_named_runs_the_body_in_a_thread_of_the_name() {
    let name = spawn_named("probe", || {
        std::thread::current().name().map(str::to_string)
    })
    .join()
    .expect("the thread ended");
    assert_eq!(name.as_deref(), Some("probe"));
}

// A panic of a spawned thread is written to the standard error with the name of the thread, handed to the recorder and ends
// the process with PANIC_STATUS. The test runs itself as a child process, whose thread panics.
// contract: cli.routine.panic-ends-the-process-with-the-panic-status
#[test]
fn a_panic_of_a_spawned_thread_ends_the_process_with_the_panic_status() {
    if std::env::var_os("SOK_ROUTINE_TEST_CHILD").is_some() {
        set_recorder(Some(Arc::new(|panic: &Panic| {
            eprintln!("recorded {}: {}", panic.name, panic.text)
        })));
        let _worker = spawn_named("worker", || panic!("the worker failed"));
        // The panic of the worker ends the process, so this thread waits for that end.
        loop {
            std::thread::park();
        }
    }
    let executable = std::env::current_exe().expect("test executable");
    let child = std::process::Command::new(executable)
        .args([
            // The test harness keeps the output of a test until it ends, and the child ends inside the test.
            "--nocapture",
            "--exact",
            "routine::tests::a_panic_of_a_spawned_thread_ends_the_process_with_the_panic_status",
        ])
        .env("SOK_ROUTINE_TEST_CHILD", "panic")
        .output()
        .expect("child process");
    let stderr = String::from_utf8_lossy(&child.stderr);
    assert_eq!(
        child.status.code(),
        Some(PANIC_STATUS),
        "child status; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("sok: panic: the worker failed\n\nthread worker:\n"),
        "child stderr:\n{stderr}"
    );
    assert!(
        stderr.ends_with("recorded worker: the worker failed\n"),
        "child stderr:\n{stderr}"
    );
}
