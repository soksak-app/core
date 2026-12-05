use super::main_thread_name;

// contract: platform.windows.task-window-starts-on-the-main-thread
#[test]
fn the_main_thread_of_the_process_starts_the_task_window() {
    assert_eq!(main_thread_name(Some("main")), Ok(()));
}

// contract: platform.windows.task-window-starts-on-the-main-thread
#[test]
fn another_thread_does_not_start_the_task_window() {
    assert_eq!(
        main_thread_name(Some("ui-delay")),
        Err("the thread Some(\"ui-delay\") is not the main thread".to_string())
    );
    assert_eq!(
        main_thread_name(None),
        Err("the thread None is not the main thread".to_string())
    );
}
