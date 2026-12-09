//! The target of the tests of the Windows implementation of the GPUI framework adapter on the desktop of a signed-in session
//! (window_test.rs). GPUI and WebView2 run on the main thread of the process, so this target runs its tests there through the runner
//! of tests/support. The target exists on every system, because Cargo declares a test target for all of them, and holds its tests
//! only on Windows.

#[cfg(windows)]
#[path = "../../support/main_thread.rs"]
mod main_thread;
#[cfg(windows)]
#[path = "window_test.rs"]
mod window_test;

fn main() {
    #[cfg(windows)]
    main_thread::run(&[
        (
            "the_composition_of_a_window_is_the_native_view_over_its_client_area",
            window_test::the_composition_of_a_window_is_the_native_view_over_its_client_area,
        ),
        (
            "the_surface_hosts_of_a_composed_window_lie_in_its_native_view",
            window_test::the_surface_hosts_of_a_composed_window_lie_in_its_native_view,
        ),
        (
            "the_surface_hosts_stay_above_the_wry_web_view",
            window_test::the_surface_hosts_stay_above_the_wry_web_view,
        ),
        (
            "the_panels_of_the_window_return_the_chosen_path_or_none",
            window_test::the_panels_of_the_window_return_the_chosen_path_or_none,
        ),
        (
            "the_hidden_menu_of_the_window_runs_the_items_of_the_host",
            window_test::the_hidden_menu_of_the_window_runs_the_items_of_the_host,
        ),
        (
            "the_end_of_the_web_views_leaves_no_browser_process",
            window_test::the_end_of_the_web_views_leaves_no_browser_process,
        ),
        (
            "the_main_web_view_registers_with_the_gpui_window",
            window_test::the_main_web_view_registers_with_the_gpui_window,
        ),
        (
            "the_main_web_view_registers_with_the_identity_of_the_host",
            window_test::the_main_web_view_registers_with_the_identity_of_the_host,
        ),
        (
            "the_deep_link_of_a_later_start_arrives_at_the_listening_process",
            window_test::the_deep_link_of_a_later_start_arrives_at_the_listening_process,
        ),
        (
            "the_windows_application_opens_a_gpui_window",
            window_test::the_windows_application_opens_a_gpui_window,
        ),
        (
            "the_window_operations_act_on_the_hwnd_of_the_gpui_window",
            window_test::the_window_operations_act_on_the_hwnd_of_the_gpui_window,
        ),
        (
            "a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size",
            window_test::a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size,
        ),
    ]);
}
