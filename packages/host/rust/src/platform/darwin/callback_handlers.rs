//! The callback tables of the host (host_callbacks.h): one function for each entry of `SP_HOST_CALLBACKS` and
//! `SP_HOST_DIAGNOSTIC_CALLBACKS`, in the order of the header, which callback_handlers_test checks against the header.
//!
//! An entry whose operation of host_api_*.h the macOS module calls is handled by that module. The module calls the other operations
//! of the library through functions that answer through function pointers or blocks of their own, so the library never delivers
//! the other entries; an arrival is a defect of the binding, and its function ends the process with the name of the entry.

#[cfg(feature = "diagnostics")]
use std::ffi::c_long;
use std::ffi::{c_char, c_int, c_ulonglong, c_void};

/// Declares the table type, the names of its entries in their order and the table value from one list.
macro_rules! callback_table {
    ($table:ident, $names:ident, $value:ident, { $($name:ident: fn($($argument:ty),*) $(-> $result:ty)? = $handler:path;)* }) => {
        #[repr(C)]
        pub struct $table {
            $($name: extern "C" fn($($argument),*) $(-> $result)?,)*
        }

        /// The names of the entries in the order of the table.
        #[cfg(test)]
        pub const $names: &[&str] = &[$(stringify!($name)),*];

        pub static $value: $table = $table {
            $($name: $handler,)*
        };
    };
}

/// Declares the function of an entry that no operation of the macOS module starts.
macro_rules! unbound {
    ($($name:ident($($argument:ty),*) $(-> $result:ty)?;)*) => {
        $(
            pub extern "C" fn $name($(_: $argument),*) $(-> $result)? {
                arrived(stringify!($name))
            }
        )*
    };
}

/// Ends the process for an entry that arrived although the binding called no operation that delivers it.
fn arrived(name: &str) -> ! {
    eprintln!(
        "native callback {name} arrived, but the macOS module of the Rust host started no operation that delivers it"
    );
    std::process::abort()
}

mod unbound {
    use super::*;

    unbound! {
        native_committed(c_ulonglong, *mut c_char);
        native_terminated(c_ulonglong);
        native_message(c_ulonglong, *mut c_char);
        file_dropped(usize, *mut c_char);
        file_drop_released(usize);
        image_released(usize, u64, u64, c_int);
        image_changed(usize, *mut c_char);
        native_start_page_ready(usize, *mut c_char);
        native_layout_ready(usize, bool);
        native_presentation_done(usize);
        native_join_ended(usize, *mut c_char);
        native_drawn_done(usize, *mut c_char);
        native_layout_started(usize);
        native_layout_ended(usize);
        native_settled_done(usize, f64, *mut c_char);
        notification_event(usize, *mut c_char);
        quit_request(c_int, *mut c_char);
        native_ui_run(usize);
        native_responder_changed(usize);
        native_cursor_changed(usize);
        native_sheet_changed(usize);
        native_dialog_requested(usize, c_ulonglong, *mut c_char);
        native_dialog_answered(usize, *mut c_char);
        native_fullscreen_done(usize, c_int, *mut c_char);
        input_delivered(usize, c_int, *mut super::super::input::SpInputHeld, usize);
        input_activated(usize, c_int, *mut c_char);
        document_changed(usize, *mut c_char);
        document_message(usize, *mut c_char);
        view_message(usize, *mut c_char);
        view_ended(usize);
        view_responsiveness(usize, bool);
        document_stream(usize, *mut c_char);
        core_root_serve(usize, *mut c_char, *mut c_char, *mut *mut c_void, *mut usize, *mut *mut c_char) -> bool;
        document_queried(usize, *mut c_char);
        document_boxed(usize, *mut c_char);
        document_captured(usize, *mut c_char);
        document_event(usize, *mut c_char);
        memory_pressure(*mut c_char, c_ulonglong);
        dock_new_window();
        mouse_buttons_changed(usize, c_ulonglong);
        appearance_changed(bool);
        deep_link_opened(*mut c_char);
        menu_selected(*mut c_char);
    }
}

#[cfg(feature = "diagnostics")]
mod diagnostic_unbound {
    use super::*;

    unbound! {
        native_input_source_adopted(usize, *mut c_char);
        window_objects_counted(usize, c_long, c_long, c_long, bool);
        page_objects_counted(usize, c_long, c_long, *mut c_char);
        delivered_notifications(usize, *mut c_char);
        input_reference_reply(usize, *mut c_char, *mut c_char);
        process_exit_answered(usize, bool);
        capture_answered(usize, c_long, *mut c_char);
    }
}

callback_table!(Callbacks, CALLBACK_NAMES, CALLBACKS, {
    native_committed: fn(c_ulonglong, *mut c_char) = unbound::native_committed;
    native_terminated: fn(c_ulonglong) = unbound::native_terminated;
    native_message: fn(c_ulonglong, *mut c_char) = unbound::native_message;
    file_dropped: fn(usize, *mut c_char) = unbound::file_dropped;
    file_drop_released: fn(usize) = unbound::file_drop_released;
    image_released: fn(usize, u64, u64, c_int) = unbound::image_released;
    image_changed: fn(usize, *mut c_char) = unbound::image_changed;
    native_start_page_ready: fn(usize, *mut c_char) = unbound::native_start_page_ready;
    native_layout_ready: fn(usize, bool) = unbound::native_layout_ready;
    native_presentation_done: fn(usize) = unbound::native_presentation_done;
    native_join_ended: fn(usize, *mut c_char) = unbound::native_join_ended;
    native_drawn_done: fn(usize, *mut c_char) = unbound::native_drawn_done;
    native_settled_present: fn(usize, *mut c_void) = super::layout::settled_present;
    native_settled_present_ended: fn(usize) = super::layout::settled_present_ended;
    native_layout_started: fn(usize) = unbound::native_layout_started;
    native_layout_ended: fn(usize) = unbound::native_layout_ended;
    native_settled_done: fn(usize, f64, *mut c_char) = unbound::native_settled_done;
    notification_event: fn(usize, *mut c_char) = unbound::notification_event;
    quit_request: fn(c_int, *mut c_char) = unbound::quit_request;
    native_ui_run: fn(usize) = unbound::native_ui_run;
    native_responder_changed: fn(usize) = unbound::native_responder_changed;
    native_cursor_changed: fn(usize) = unbound::native_cursor_changed;
    native_sheet_changed: fn(usize) = unbound::native_sheet_changed;
    native_dialog_requested: fn(usize, c_ulonglong, *mut c_char) = unbound::native_dialog_requested;
    native_dialog_answered: fn(usize, *mut c_char) = unbound::native_dialog_answered;
    native_fullscreen_done: fn(usize, c_int, *mut c_char) = unbound::native_fullscreen_done;
    surface_pressed: fn(usize, *mut c_void) = super::input::surface_pressed;
    surface_point: fn(usize, c_int, f64, f64) = super::input::surface_point;
    input_delivered: fn(usize, c_int, *mut super::input::SpInputHeld, usize) = unbound::input_delivered;
    input_activated: fn(usize, c_int, *mut c_char) = unbound::input_activated;
    document_changed: fn(usize, *mut c_char) = unbound::document_changed;
    document_message: fn(usize, *mut c_char) = unbound::document_message;
    view_message: fn(usize, *mut c_char) = unbound::view_message;
    view_ended: fn(usize) = unbound::view_ended;
    view_responsiveness: fn(usize, bool) = unbound::view_responsiveness;
    document_stream: fn(usize, *mut c_char) = unbound::document_stream;
    core_root_serve: fn(usize, *mut c_char, *mut c_char, *mut *mut c_void, *mut usize, *mut *mut c_char) -> bool = unbound::core_root_serve;
    document_queried: fn(usize, *mut c_char) = unbound::document_queried;
    document_boxed: fn(usize, *mut c_char) = unbound::document_boxed;
    document_captured: fn(usize, *mut c_char) = unbound::document_captured;
    document_event: fn(usize, *mut c_char) = unbound::document_event;
    memory_pressure: fn(*mut c_char, c_ulonglong) = unbound::memory_pressure;
    dock_new_window: fn() = unbound::dock_new_window;
    mouse_buttons_changed: fn(usize, c_ulonglong) = unbound::mouse_buttons_changed;
    appearance_changed: fn(bool) = unbound::appearance_changed;
    deep_link_opened: fn(*mut c_char) = unbound::deep_link_opened;
    menu_selected: fn(*mut c_char) = unbound::menu_selected;
});

#[cfg(feature = "diagnostics")]
callback_table!(DiagnosticCallbacks, DIAGNOSTIC_CALLBACK_NAMES, DIAGNOSTIC_CALLBACKS, {
    native_input_source_adopted: fn(usize, *mut c_char) = diagnostic_unbound::native_input_source_adopted;
    window_objects_counted: fn(usize, c_long, c_long, c_long, bool) = diagnostic_unbound::window_objects_counted;
    page_objects_counted: fn(usize, c_long, c_long, *mut c_char) = diagnostic_unbound::page_objects_counted;
    delivered_notifications: fn(usize, *mut c_char) = diagnostic_unbound::delivered_notifications;
    input_reference_reply: fn(usize, *mut c_char, *mut c_char) = diagnostic_unbound::input_reference_reply;
    process_exit_answered: fn(usize, bool) = diagnostic_unbound::process_exit_answered;
    capture_answered: fn(usize, c_long, *mut c_char) = diagnostic_unbound::capture_answered;
});
