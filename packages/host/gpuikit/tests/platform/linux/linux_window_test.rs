//! The target of the tests of the Linux implementation of the GPUI framework adapter on an X11 display (window_test.rs). GTK
//! and GPUI run on the main thread of the process, so this target runs its tests there through the runner of tests/support. The
//! target exists on every system, because Cargo declares a test target for all of them, and holds its tests only on Linux,
//! where `make test-gpuikit-linux` runs it under Xvfb. Each test fails on a warning or critical message that GDK or GTK logs while
//! it runs (`without_toolkit_warnings`).

#[cfg(target_os = "linux")]
#[path = "../../support/main_thread.rs"]
mod main_thread;
#[cfg(target_os = "linux")]
#[path = "window_test.rs"]
mod window_test;

/// The named tests of window_test.rs, each run through `without_toolkit_warnings`.
#[cfg(target_os = "linux")]
macro_rules! without_toolkit_warnings {
    ($($test:ident),* $(,)?) => {
        [$((
            stringify!($test),
            (|| window_test::without_toolkit_warnings(window_test::$test)) as fn() -> Result<(), String>,
        )),*]
    };
}

fn main() {
    #[cfg(target_os = "linux")]
    main_thread::run(&without_toolkit_warnings![
        a_step_of_the_main_thread_opens_a_window_at_once,
        a_task_of_gpui_runs_while_a_panel_shows,
        a_child_web_view_of_the_gpui_window_loads_its_page_and_answers,
        the_window_operations_act_on_the_gpui_window_through_the_native_library,
        each_change_of_the_gpui_window_is_an_event_of_the_frontend,
        a_web_view_outside_a_window_has_no_native_window,
        a_window_task_that_fails_after_the_focus_ends_its_window_and_answers_its_error,
        the_main_web_view_registers_the_gtk_window_that_holds_it,
        the_gtk_window_of_the_container_takes_the_focus_of_its_x_window,
        the_field_of_the_main_web_view_receives_the_keys_that_a_person_types,
        a_child_web_view_shows_without_a_gdk_critical_message,
        a_closed_child_web_view_frees_its_gtk_window,
        the_menu_bar_of_the_window_runs_the_items_of_the_host,
        the_keys_of_the_menu_run_the_items_of_the_host_in_gpui,
        the_close_of_a_gpui_window_closes_its_web_views_first_and_warns_nothing,
        the_framework_receives_the_launcher_actions_and_the_deep_links_through_the_session_bus,
        the_folder_panel_answers_the_chosen_folder_and_none_for_a_cancel,
        the_save_panel_answers_the_chosen_path_and_none_for_a_cancel,
        a_window_without_a_main_page_holds_the_menu_bar_above_its_composition,
        the_frames_of_a_gpui_window_answer_the_notices_and_settle,
    ]);
}
