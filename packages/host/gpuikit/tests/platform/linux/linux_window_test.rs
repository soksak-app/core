//! The target of the tests of the Linux implementation of the GPUI framework adapter on an X11 display (window_test.rs). GTK
//! and GPUI run on the main thread of the process, so this target runs its tests there through the runner of tests/support. The
//! target exists on every system, because Cargo declares a test target for all of them, and holds its tests only on Linux,
//! where `make test-gpuikit-linux` runs it under Xvfb.

#[cfg(target_os = "linux")]
#[path = "../../support/main_thread.rs"]
mod main_thread;
#[cfg(target_os = "linux")]
#[path = "window_test.rs"]
mod window_test;

fn main() {
    #[cfg(target_os = "linux")]
    main_thread::run(&[
        (
            "a_step_of_the_main_thread_opens_a_window_at_once",
            window_test::a_step_of_the_main_thread_opens_a_window_at_once,
        ),
        (
            "a_task_of_gpui_runs_while_a_panel_shows",
            window_test::a_task_of_gpui_runs_while_a_panel_shows,
        ),
        (
            "a_child_web_view_of_the_gpui_window_loads_its_page_and_answers",
            window_test::a_child_web_view_of_the_gpui_window_loads_its_page_and_answers,
        ),
        (
            "the_window_operations_act_on_the_gpui_window_through_the_native_library",
            window_test::the_window_operations_act_on_the_gpui_window_through_the_native_library,
        ),
        (
            "the_main_web_view_registers_the_gtk_window_that_holds_it",
            window_test::the_main_web_view_registers_the_gtk_window_that_holds_it,
        ),
        (
            "the_gtk_window_of_the_container_takes_the_focus_of_its_x_window",
            window_test::the_gtk_window_of_the_container_takes_the_focus_of_its_x_window,
        ),
        (
            "a_child_web_view_shows_without_a_gdk_critical_message",
            window_test::a_child_web_view_shows_without_a_gdk_critical_message,
        ),
        (
            "a_closed_child_web_view_frees_its_gtk_window",
            window_test::a_closed_child_web_view_frees_its_gtk_window,
        ),
        (
            "the_menu_bar_of_the_window_runs_the_items_of_the_host",
            window_test::the_menu_bar_of_the_window_runs_the_items_of_the_host,
        ),
        (
            "the_close_of_a_gpui_window_closes_its_web_views_first_and_warns_nothing",
            window_test::the_close_of_a_gpui_window_closes_its_web_views_first_and_warns_nothing,
        ),
        (
            "the_framework_receives_the_launcher_actions_and_the_deep_links_through_the_session_bus",
            window_test::the_framework_receives_the_launcher_actions_and_the_deep_links_through_the_session_bus,
        ),
        (
            "the_folder_panel_answers_the_chosen_folder_and_none_for_a_cancel",
            window_test::the_folder_panel_answers_the_chosen_folder_and_none_for_a_cancel,
        ),
        (
            "the_save_panel_answers_the_chosen_path_and_none_for_a_cancel",
            window_test::the_save_panel_answers_the_chosen_path_and_none_for_a_cancel,
        ),
    ]);
}
