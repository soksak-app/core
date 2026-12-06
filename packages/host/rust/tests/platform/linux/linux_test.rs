//! Tests of the Linux module of the host library (src/platform/linux/) against the shared native library on an X11 display. GTK and
//! the library run on the main thread of the process, so this target runs its tests there through the runner of tests/support, one
//! test per process. The target exists on every system, because Cargo declares a test target for all of them, and holds its tests
//! only on Linux, where xvfb-run gives it the display.

use soksak_host_test_support::main_thread::{self, MainTest};

#[cfg(target_os = "linux")]
#[path = "application_appearance_test.rs"]
mod application_appearance_test;
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
#[path = "capture_test.rs"]
mod capture_test;
#[cfg(target_os = "linux")]
#[path = "clipboard_test.rs"]
mod clipboard_test;
#[cfg(target_os = "linux")]
#[path = "display_test.rs"]
mod display_test;
#[cfg(target_os = "linux")]
#[path = "dock_test.rs"]
mod dock_test;
#[cfg(target_os = "linux")]
#[path = "document_test.rs"]
mod document_test;
#[cfg(target_os = "linux")]
#[path = "events_test.rs"]
mod events_test;
#[cfg(target_os = "linux")]
#[path = "gtk_window.rs"]
mod gtk_window;
#[cfg(target_os = "linux")]
#[path = "image_test.rs"]
mod image_test;
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
#[path = "input_source_test.rs"]
mod input_source_test;
#[cfg(target_os = "linux")]
#[path = "input_test.rs"]
mod input_test;
#[cfg(target_os = "linux")]
#[path = "input_watch_test.rs"]
mod input_watch_test;
#[cfg(target_os = "linux")]
#[path = "link_test.rs"]
mod link_test;
#[cfg(target_os = "linux")]
#[path = "memory_pressure_test.rs"]
mod memory_pressure_test;
#[cfg(target_os = "linux")]
#[path = "menu_bar_test.rs"]
mod menu_bar_test;
#[cfg(target_os = "linux")]
#[path = "mouse_buttons_test.rs"]
mod mouse_buttons_test;
#[cfg(target_os = "linux")]
#[path = "notifications_test.rs"]
mod notifications_test;
#[cfg(target_os = "linux")]
#[path = "observation_test.rs"]
mod observation_test;
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
#[path = "page_objects_test.rs"]
mod page_objects_test;
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
#[path = "process_exit_test.rs"]
mod process_exit_test;
#[cfg(target_os = "linux")]
#[path = "process_footprint_test.rs"]
mod process_footprint_test;
#[cfg(target_os = "linux")]
#[path = "shapes_test.rs"]
mod shapes_test;
#[cfg(target_os = "linux")]
#[path = "termination_test.rs"]
mod termination_test;
#[cfg(target_os = "linux")]
#[path = "ui_queue_test.rs"]
mod ui_queue_test;
#[cfg(target_os = "linux")]
#[path = "webview_test.rs"]
mod webview_test;
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
#[path = "window_objects_test.rs"]
mod window_objects_test;
#[cfg(target_os = "linux")]
#[path = "window_test.rs"]
mod window_test;

/// Starts GTK on the main thread and runs one test.
#[cfg(target_os = "linux")]
fn on_display(test: fn() -> Result<(), String>) -> Result<(), String> {
    gtk_window::start()?;
    test()
}

/// The tests of the window facts, the on-screen state and the window numbers.
#[cfg(target_os = "linux")]
fn window_tests() -> Vec<MainTest> {
    vec![
        ("the_facts_of_a_window_are_read_in_two_parts", || {
            on_display(window_test::the_facts_of_a_window_are_read_in_two_parts)
        }),
        ("a_window_is_on_screen_while_it_is_shown", || {
            on_display(window_test::a_window_is_on_screen_while_it_is_shown)
        }),
        (
            "the_display_list_holds_the_monitors_of_the_x_server",
            || on_display(window_test::the_display_list_holds_the_monitors_of_the_x_server),
        ),
        ("a_window_moves_and_is_ordered_through_the_library", || {
            on_display(window_test::a_window_moves_and_is_ordered_through_the_library)
        }),
        ("the_hit_test_answers_the_widget_at_the_point", || {
            on_display(window_test::the_hit_test_answers_the_widget_at_the_point)
        }),
        (
            "a_window_on_a_monitor_without_a_rate_has_no_refresh_rate",
            || on_display(window_test::a_window_on_a_monitor_without_a_rate_has_no_refresh_rate),
        ),
        (
            "a_full_screen_request_is_answered_through_its_callback",
            || on_display(window_test::a_full_screen_request_is_answered_through_its_callback),
        ),
        (
            "a_settled_wait_presents_a_window_through_its_function",
            || on_display(window_test::a_settled_wait_presents_a_window_through_its_function),
        ),
        (
            "the_dialogs_of_a_window_are_held_and_answered_through_the_library",
            || {
                on_display(
                    window_test::the_dialogs_of_a_window_are_held_and_answered_through_the_library,
                )
            },
        ),
        (
            "the_main_window_and_its_menu_are_read_through_the_library",
            || on_display(dock_test::the_main_window_and_its_menu_are_read_through_the_library),
        ),
    ]
}

/// The tests of the window numbers and the colour space, which exist only in a diagnostic build.
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
fn window_number_tests() -> Vec<MainTest> {
    vec![
        (
            "the_window_numbers_name_the_window_and_its_transient_windows",
            || {
                on_display(
                    window_test::the_window_numbers_name_the_window_and_its_transient_windows,
                )
            },
        ),
        (
            "a_window_on_a_monitor_without_a_profile_has_no_colour_space",
            || on_display(window_test::a_window_on_a_monitor_without_a_profile_has_no_colour_space),
        ),
    ]
}

/// The tests of the still capture and the recording, which exist only in a diagnostic build.
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
fn capture_tests() -> Vec<MainTest> {
    vec![
        (
            "a_still_off_the_main_thread_writes_the_image_of_the_window",
            || on_display(capture_test::a_still_off_the_main_thread_writes_the_image_of_the_window),
        ),
        (
            "a_recording_off_the_main_thread_writes_the_frames_of_the_window",
            || {
                on_display(
                    capture_test::a_recording_off_the_main_thread_writes_the_frames_of_the_window,
                )
            },
        ),
        (
            "each_list_of_the_delivered_notifications_reaches_its_caller",
            || {
                on_display(
                    capture_test::each_list_of_the_delivered_notifications_reaches_its_caller,
                )
            },
        ),
        (
            "a_held_new_window_is_reported_and_released_through_the_library",
            || {
                on_display(
                    capture_test::a_held_new_window_is_reported_and_released_through_the_library,
                )
            },
        ),
    ]
}

/// The tests of the diagnostic waits and counts, which exist only in a diagnostic build.
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
fn diagnostic_tests() -> Vec<MainTest> {
    vec![
        (
            "a_wait_answers_the_end_of_the_process_or_its_own_end",
            || on_display(process_exit_test::a_wait_answers_the_end_of_the_process_or_its_own_end),
        ),
        (
            "the_objects_of_a_page_are_counted_through_the_library",
            || on_display(page_objects_test::the_objects_of_a_page_are_counted_through_the_library),
        ),
        ("a_count_wait_answers_the_count_or_its_own_end", || {
            on_display(window_objects_test::a_count_wait_answers_the_count_or_its_own_end)
        }),
        ("a_role_is_selected_and_read_back_through_ibus", || {
            on_display(input_source_test::a_role_is_selected_and_read_back_through_ibus)
        }),
        (
            "a_covered_drawing_is_applied_to_a_window_and_refused_without_one",
            || {
                on_display(
                    document_test::a_covered_drawing_is_applied_to_a_window_and_refused_without_one,
                )
            },
        ),
        ("the_viewport_marker_answers_the_library", || {
            on_display(document_test::the_viewport_marker_answers_the_library)
        }),
    ]
}

/// The tests of the input delivery and the window activation.
#[cfg(target_os = "linux")]
fn input_tests() -> Vec<MainTest> {
    vec![
        ("a_pointer_input_is_answered_through_its_callback", || {
            on_display(input_test::a_pointer_input_is_answered_through_its_callback)
        }),
        ("an_activation_is_answered_through_its_callback", || {
            on_display(input_test::an_activation_is_answered_through_its_callback)
        }),
        ("a_key_input_reaches_the_window", || {
            on_display(input_test::a_key_input_reaches_the_window)
        }),
        ("a_press_over_a_surface_host_reaches_the_watch", || {
            on_display(input_watch_test::a_press_over_a_surface_host_reaches_the_watch)
        }),
    ]
}

/// The tests of the clipboard and the link opening.
#[cfg(target_os = "linux")]
fn service_tests() -> Vec<MainTest> {
    vec![
        ("a_written_text_is_read_back_from_the_clipboard", || {
            on_display(clipboard_test::a_written_text_is_read_back_from_the_clipboard)
        }),
        (
            "the_footprint_of_a_process_is_read_from_its_counters",
            || {
                on_display(
                    process_footprint_test::the_footprint_of_a_process_is_read_from_its_counters,
                )
            },
        ),
        (
            "a_url_that_does_not_parse_is_refused_with_the_reason_of_the_library",
            || {
                on_display(
                    link_test::a_url_that_does_not_parse_is_refused_with_the_reason_of_the_library,
                )
            },
        ),
        (
            "the_launcher_actions_hold_the_new_window_item_and_run_it",
            || {
                // GLib reads the data folder of the user once, so the test sets it before GTK starts, while the process runs
                // only this thread.
                let data = soksak_host_test_support::folder::Folder::new();
                // SAFETY: no other thread of the process reads the environment at this point.
                unsafe { std::env::set_var("XDG_DATA_HOME", data.path()) };
                on_display(dock_test::the_launcher_actions_hold_the_new_window_item_and_run_it)
            },
        ),
    ]
}

/// The tests of the keyboard of a web view.
#[cfg(target_os = "linux")]
fn webview_tests() -> Vec<MainTest> {
    vec![
        ("the_host_gives_the_keyboard_to_a_web_view", || {
            on_display(webview_test::the_host_gives_the_keyboard_to_a_web_view)
        }),
        ("the_host_places_surface_hosts_and_shapes", || {
            on_display(webview_test::the_host_places_surface_hosts_and_shapes)
        }),
        ("the_host_places_a_web_view_of_the_framework", || {
            on_display(webview_test::the_host_places_a_web_view_of_the_framework)
        }),
        ("the_host_raises_a_web_view_of_the_framework", || {
            on_display(webview_test::the_host_raises_a_web_view_of_the_framework)
        }),
        ("the_host_rounds_the_corners_of_a_web_view", || {
            on_display(webview_test::the_host_rounds_the_corners_of_a_web_view)
        }),
        ("the_host_ignores_the_page_focus_of_a_web_view", || {
            on_display(webview_test::the_host_ignores_the_page_focus_of_a_web_view)
        }),
        ("the_host_registers_the_input_of_a_web_view", || {
            on_display(webview_test::the_host_registers_the_input_of_a_web_view)
        }),
        ("the_host_ends_the_input_registration_of_a_web_view", || {
            on_display(webview_test::the_host_ends_the_input_registration_of_a_web_view)
        }),
        ("the_host_renders_a_web_view_while_occluded", || {
            on_display(webview_test::the_host_renders_a_web_view_while_occluded)
        }),
        ("the_host_gives_the_window_overlays_to_the_library", || {
            on_display(webview_test::the_host_gives_the_window_overlays_to_the_library)
        }),
        (
            "the_host_sends_the_collection_request_of_a_web_view",
            || on_display(webview_test::the_host_sends_the_collection_request_of_a_web_view),
        ),
        (
            "the_end_of_the_web_process_is_delivered_to_its_receiver",
            || on_display(webview_test::the_end_of_the_web_process_is_delivered_to_its_receiver),
        ),
        ("the_host_presents_an_image_region", || {
            on_display(image_test::the_host_presents_an_image_region)
        }),
        ("a_frame_line_brings_its_transfer_image", || {
            on_display(image_test::a_frame_line_brings_its_transfer_image)
        }),
        (
            "a_failed_receive_of_the_service_is_an_error_that_names_the_receive",
            || {
                on_display(
                    image_test::a_failed_receive_of_the_service_is_an_error_that_names_the_receive,
                )
            },
        ),
        (
            "a_memfd_frame_presents_the_transfer_image_of_its_line",
            || on_display(image_test::a_memfd_frame_presents_the_transfer_image_of_its_line),
        ),
    ]
}

/// The tests of the display check, of the UI queue of the library, of the shapes and of the creation error of a document region.
#[cfg(target_os = "linux")]
fn main_loop_tests() -> Vec<MainTest> {
    vec![
        ("the_display_of_the_x_server_passes_the_check", || {
            on_display(display_test::the_display_of_the_x_server_passes_the_check)
        }),
        ("enqueued_work_runs_on_the_main_thread_in_its_order", || {
            on_display(ui_queue_test::enqueued_work_runs_on_the_main_thread_in_its_order)
        }),
        ("a_window_without_a_main_web_view_refuses_a_shape", || {
            on_display(shapes_test::a_window_without_a_main_web_view_refuses_a_shape)
        }),
        ("a_creation_reports_the_native_cause", || {
            on_display(document_test::a_creation_reports_the_native_cause)
        }),
        ("a_creation_reports_a_missing_native_cause", || {
            on_display(document_test::a_creation_reports_a_missing_native_cause)
        }),
    ]
}

/// The tests of the services of the session and of the observers of the process: the appearance, the event ring, the memory
/// pressure, the menu bar, the mouse buttons, the notifications, the observations of a window and the termination.
#[cfg(target_os = "linux")]
fn process_tests() -> Vec<MainTest> {
    vec![
        (
            "the_appearance_is_the_scheme_of_the_portal_and_has_one_observer",
            || {
                on_display(application_appearance_test::the_appearance_is_the_scheme_of_the_portal_and_has_one_observer)
            },
        ),
        ("the_event_ring_refuses_values_outside_their_forms", || {
            on_display(events_test::the_event_ring_refuses_values_outside_their_forms)
        }),
        ("the_clock_of_the_event_ring_does_not_go_back", || {
            on_display(events_test::the_clock_of_the_event_ring_does_not_go_back)
        }),
        ("an_injected_level_reaches_the_report_of_the_source", || {
            on_display(memory_pressure_test::an_injected_level_reaches_the_report_of_the_source)
        }),
        ("the_menu_bar_answers_the_library", || {
            on_display(menu_bar_test::the_menu_bar_answers_the_library)
        }),
        (
            "the_button_watch_reports_the_held_buttons_at_its_start",
            || {
                on_display(
                    mouse_buttons_test::the_button_watch_reports_the_held_buttons_at_its_start,
                )
            },
        ),
        ("the_start_of_the_notifications_reports_their_state", || {
            on_display(notifications_test::the_start_of_the_notifications_reports_their_state)
        }),
        ("the_observations_of_a_window_start_and_report", || {
            on_display(observation_test::the_observations_of_a_window_start_and_report)
        }),
        (
            "a_termination_signal_reaches_its_function_with_its_sender",
            || {
                on_display(
                    termination_test::a_termination_signal_reaches_its_function_with_its_sender,
                )
            },
        ),
        ("the_quit_request_installs_once", || {
            on_display(termination_test::the_quit_request_installs_once)
        }),
    ]
}

/// The tests of the target in a diagnostic build.
#[cfg(all(target_os = "linux", feature = "diagnostics"))]
fn tests() -> Vec<MainTest> {
    [
        window_tests(),
        main_loop_tests(),
        window_number_tests(),
        capture_tests(),
        diagnostic_tests(),
        input_tests(),
        webview_tests(),
        service_tests(),
        process_tests(),
    ]
    .concat()
}

/// The tests of the target in a build without diagnostics.
#[cfg(all(target_os = "linux", not(feature = "diagnostics")))]
fn tests() -> Vec<MainTest> {
    [
        window_tests(),
        main_loop_tests(),
        input_tests(),
        webview_tests(),
        service_tests(),
        process_tests(),
    ]
    .concat()
}

/// Another system has no tests in this target.
#[cfg(not(target_os = "linux"))]
fn tests() -> Vec<MainTest> {
    Vec::new()
}

fn main() {
    main_thread::run(&tests());
}
