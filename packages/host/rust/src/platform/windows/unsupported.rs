//! The platform functions that are not implemented on Windows. Every function returns a "not implemented on windows"
//! error.

use std::path::Path;

use crate::framework::PlatformWebview;
use crate::framework::Window;
use serde_json::Value;

use super::super::{
    ClipboardValue, CoreRootResolver, DOMOverlay, DocumentOptions, Frame, Handle, Hit,
    ImagePresentation, ImageReleased, Insets, Listener, NativeEventWait, PersistentStream,
    ProcessFootprint, Raster, WindowOverlay,
};

/// Returns an error that contains operation in its name.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on windows"))
}

pub fn window_handle(_window: &Window) -> Result<Handle, String> {
    missing("native window handle")
}
#[cfg(feature = "diagnostics")]
pub fn window_color_space(_window: Handle) -> Result<Value, String> {
    missing("window color space")
}
pub fn place_new_window(_window: Handle) -> Result<(), String> {
    missing("new window placement")
}
pub fn reveal_after_load(_window: Handle) -> Result<(), String> {
    missing("window reveal")
}
pub fn set_main_webview(_window: Handle, _main: Handle) -> Result<(), String> {
    missing("main webview identity")
}
pub fn set_main_appearance(_view: &PlatformWebview, _dark: bool) -> Result<(), String> {
    missing("main webview appearance")
}

pub fn fullscreen(
    _window: Handle,
    _on: bool,
    _done: Box<dyn Fn(super::super::FullscreenResult, String)>,
) -> Result<(), String> {
    missing("full screen")
}

pub fn observe_occlusion(_window: Handle, _changed: Box<dyn Fn(bool)>) -> Result<(), String> {
    missing("window occlusion")
}

pub fn observe_responder(_window: Handle, _changed: Box<dyn Fn()>) -> Result<Handle, String> {
    missing("first responder observation")
}

pub fn end_responder_observation(_observation: Handle) {}

pub fn observe_cursor(_window: Handle, _changed: Box<dyn Fn()>) -> Result<Handle, String> {
    missing("cursor observation")
}

pub fn end_cursor_observation(_observation: Handle) {}

pub fn observe_sheet(_window: Handle, _changed: Box<dyn Fn()>) -> Result<Handle, String> {
    missing("sheet observation")
}

pub fn end_sheet_observation(_observation: Handle) {}

pub fn hold_dialogs(
    _window: Handle,
    _requested: Box<dyn Fn(u64, String)>,
) -> Result<Handle, String> {
    missing("dialog hold")
}

pub fn release_dialogs(_hold: Handle) {}

pub fn answer_dialog(
    _request: u64,
    _paths: Vec<String>,
    _cancel: bool,
    answered: Box<dyn FnOnce(Result<(), String>) + Send>,
) {
    answered(missing("dialog answer"))
}

pub fn titlebar_height(_window: Handle) -> Result<f64, String> {
    missing("window title bar")
}

pub fn set_titlebar_height(_window: Handle, _height: f64) -> Result<(), String> {
    missing("window title bar")
}

pub fn window_controls(_window: Handle) -> Result<Frame, String> {
    missing("window controls")
}

pub fn clipboard_read(_kind: &str) -> Result<ClipboardValue, String> {
    missing("clipboard read")
}
pub fn clipboard_write_text(_text: &str) -> Result<(), String> {
    missing("clipboard text write")
}
pub fn open_link(_url: &str) -> Result<(), String> {
    missing("link open")
}
pub fn diagnostic_reports_directory() -> Result<std::path::PathBuf, String> {
    missing("crash reports")
}
pub fn start_notifications(_receive: Box<dyn Fn(String) + Send + Sync>) -> Result<(), String> {
    missing("system notifications")
}
pub fn post_notification(_identifier: &str, _title: &str, _body: &str) -> Result<(), String> {
    missing("system notifications")
}
pub fn remove_notification(_identifier: &str) -> Result<(), String> {
    missing("system notifications")
}

pub fn hit(_window: Handle, _x: f64, _y: f64) -> Result<Hit, String> {
    missing("window hit testing")
}

pub fn place_webview(
    _view: &PlatformWebview,
    _x: f64,
    _y: f64,
    _w: f64,
    _h: f64,
) -> Result<(), String> {
    missing("webview placement")
}

pub fn render_occluded(_view: &PlatformWebview, _render: bool) -> Result<(), String> {
    missing("webview rendering while occluded")
}

pub fn create_surface(_window: Handle) -> Result<Handle, String> {
    missing("surface host")
}
pub fn mark_dialog_surface(_surface: Handle) -> Result<(), String> {
    missing("dialog surface host")
}
pub fn close_surface(_surface: Handle) -> Result<(), String> {
    missing("surface host removal")
}
pub fn place_surface(_surface: Handle, _x: f64, _y: f64, _w: f64, _h: f64) -> Result<(), String> {
    missing("surface host placement")
}
pub fn surface_frame(_surface: Handle) -> Result<[f64; 4], String> {
    missing("surface host frame")
}
pub fn set_surface_hidden_handle(_surface: Handle, _hidden: bool) -> Result<(), String> {
    missing("surface visibility")
}
pub fn focus_surface(_surface: Handle) -> Result<(), String> {
    missing("surface keyboard")
}
pub fn focus_surface_for_region(_surface: Handle) -> Result<(), String> {
    missing("surface keyboard")
}
pub fn focus_workbench(_window: Handle) -> Result<(), String> {
    missing("workbench keyboard")
}
pub fn keys_decided(_window: Handle) -> Result<(), String> {
    missing("workbench keyboard")
}
pub fn keys_page_ended(_window: Handle) -> Result<(), String> {
    missing("workbench keyboard")
}
pub fn keyboard_after_modal(_window: Handle) -> Result<(), String> {
    missing("modal keyboard")
}
pub fn modal_hold(_window: Handle) -> Result<(), String> {
    missing("modal keyboard")
}
pub fn modal_hold_end(_window: Handle) -> Result<(), String> {
    missing("modal keyboard")
}
pub fn set_surface_alpha_handle(_surface: Handle, _alpha: f64) -> Result<(), String> {
    missing("surface opacity")
}
pub fn set_window_overlays(_main: Handle, _overlays: &[WindowOverlay]) -> Result<(), String> {
    missing("window DOM overlays")
}

pub fn file_drop(_main: Handle, _receive: Box<dyn Fn(String)>) -> Result<(), String> {
    missing("file drop")
}

pub fn set_surface_overlays(_surface: Handle, _overlays: &[DOMOverlay]) -> Result<(), String> {
    missing("surface DOM overlays")
}

pub fn sample_threads(_path: &std::path::Path) -> Result<(), String> {
    missing("thread sampling")
}

pub fn stall_heartbeat() -> Result<(u64, u64), String> {
    missing("stall heartbeat")
}

pub fn stall_await_awake() -> Result<(), String> {
    missing("stall await awake")
}

pub fn stall_schedule() -> Result<(i32, u64), String> {
    missing("process schedule")
}

pub fn stall_main_stack() -> Result<String, String> {
    missing("main thread state")
}

pub fn hold_connection_activity(_held: bool) -> Result<(), String> {
    missing("connection activity")
}

pub fn collect_garbage(_view: &PlatformWebview) -> Result<(), String> {
    missing("JavaScript garbage collection")
}

pub fn raise_webview(_view: &PlatformWebview) -> Result<(), String> {
    missing("webview ordering")
}

pub fn round_corners(_view: &PlatformWebview, _radius: f64) -> Result<(), String> {
    missing("webview corners")
}

pub fn focus_webview(_view: &PlatformWebview) -> Result<(), String> {
    missing("webview focus")
}

pub fn set_core_root(_resolve: CoreRootResolver) -> Result<(), String> {
    missing("core root")
}

pub fn set_view_import_map(_map: &str) -> Result<(), String> {
    missing("view import map")
}

pub fn create_document(
    _surface: Handle,
    _options: DocumentOptions<'_>,
    _changed: Box<dyn Fn(String)>,
) -> Result<Handle, String> {
    missing("document view")
}

pub fn set_view_message(
    _document: Handle,
    _message: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    missing("view channel")
}

pub fn set_view_ended(_document: Handle, _ended: Box<dyn Fn() + Send>) -> Result<(), String> {
    missing("view channel")
}

pub fn take_document_binary(_document: Handle, _id: &str) -> Result<Vec<u8>, String> {
    missing("document region")
}

pub fn put_document_binary(
    _document: Handle,
    _bytes: &[u8],
    _content_type: &str,
) -> Result<String, String> {
    missing("document region")
}

pub fn add_document_script(_document: Handle, _source: &str) -> Result<(), String> {
    missing("view channel")
}

pub fn set_view_responsiveness(
    _document: Handle,
    _responsiveness: Box<dyn Fn(bool) + Send>,
) -> Result<(), String> {
    missing("view channel")
}

pub fn set_document_message(
    _document: Handle,
    _message: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    missing("document messages")
}

pub fn set_document_stream(
    _document: Handle,
    _stream: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    missing("document streams")
}

pub fn set_document_stream_on(_document: Handle, _stream: &str, _on: bool) -> Result<bool, String> {
    missing("document streams")
}

pub fn ack_document_stream(_document: Handle, _seq: u64) -> Result<bool, String> {
    missing("document streams")
}

pub fn post_document(_document: Handle, _json: &str) -> Result<bool, String> {
    missing("document messages")
}

pub fn set_document_event(
    _document: Handle,
    _event: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    missing("document events")
}

pub fn load_document(_document: Handle, _url: &str) -> Result<bool, String> {
    missing("document navigation")
}

pub fn zoom_document(_document: Handle, _zoom: f64) -> Result<bool, String> {
    missing("document zoom")
}

pub fn go_document(_document: Handle, _action: i32, _offset: i32) -> Result<bool, String> {
    missing("document history")
}

pub fn query_document(
    _document: Handle,
    _reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    missing("document query")
}

pub fn capture_document(
    _document: Handle,
    _options: &str,
    _path: &str,
    _reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    missing("document capture")
}

pub fn box_document(
    _document: Handle,
    _selector: &str,
    _properties: &str,
    _reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    missing("document boxes")
}

pub fn document_interaction_state(_document: Handle) -> Result<Option<String>, String> {
    missing("document interaction state")
}

pub fn restore_document(_document: Handle, _state: &str) -> Result<(), String> {
    missing("document restore")
}

pub fn place_document(_document: Handle, _insets: Insets, _visible: bool) -> Result<(), String> {
    missing("document placement")
}

pub fn set_document_background(_document: Handle, _enabled: bool) -> Result<(), String> {
    missing("document background")
}

pub fn set_document_appearance(_document: Handle, _dark: bool) -> Result<(), String> {
    missing("document appearance")
}

pub fn close_document(_document: Handle) -> Result<(), String> {
    missing("document removal")
}

pub fn view_id(_view: &PlatformWebview) -> Result<Handle, String> {
    missing("webview identity")
}

pub fn begin_layout(
    _window: Handle,
    _ticket: u64,
    _ready: Box<dyn Fn(bool)>,
) -> Result<(), String> {
    missing("surface layout")
}

pub fn commit_layout(_window: Handle, _ticket: u64) -> Result<bool, String> {
    missing("surface layout commit")
}

pub fn cancel_layout(_window: Handle) -> Result<(), String> {
    missing("surface layout cancel")
}

pub fn cancel_layout_ticket(_window: Handle, _ticket: u64) -> Result<(), String> {
    missing("surface layout ticket cancel")
}

pub fn join_view(
    _window: Handle,
    _ticket: u64,
    _view: Handle,
    _presented: Box<dyn FnOnce() + Send>,
    _ended: Box<dyn FnOnce(&str) + Send>,
) -> Result<Option<crate::platform::ViewAbandon>, String> {
    missing("view presentation wait")
}

/// A platform without layout transactions has no end of one to tell.
pub fn watch_layout_ends() -> Result<(), String> {
    Ok(())
}

pub fn start_page_titlebar(
    _window: Handle,
    _ticket: u64,
    _height: f64,
    _ready: Box<dyn Fn(Result<(), String>)>,
) -> Result<(), String> {
    missing("start title bar")
}

pub fn main_presentation(_view: &PlatformWebview) -> Result<Handle, String> {
    missing("native presentation")
}

pub fn after_settled(
    _window: Handle,
    _present: Handle,
    _done: Box<dyn Fn(Result<f64, String>)>,
) -> Result<(), String> {
    missing("native presentation")
}

pub fn after_refresh(
    _window: Handle,
    _done: Box<dyn Fn(Result<f64, String>)>,
) -> Result<(), String> {
    missing("display refresh wait")
}

pub fn inject_settled_failure() -> Result<(), String> {
    missing("native presentation")
}

pub fn after_presentation(_view: &PlatformWebview, _done: Box<dyn Fn()>) -> Result<(), String> {
    missing("native presentation")
}

pub fn after_drawn(
    _window: Handle,
    _ticket: u64,
    _done: Box<dyn Fn(Result<(), String>)>,
) -> Result<(), String> {
    missing("native presentation")
}

pub fn create_shape(_window: Handle, _frame: Frame) -> Result<Handle, String> {
    missing("native shapes")
}

pub fn place_shape(_shape: Handle, _frame: Frame) -> Result<(), String> {
    missing("native shape frame")
}

pub fn style_shape(
    _shape: Handle,
    _radius: f64,
    _line_width: f64,
    _fill: [f64; 4],
    _line: [f64; 4],
) -> Result<(), String> {
    missing("native shape style")
}

pub fn destroy_shape(_shape: Handle) -> Result<(), String> {
    missing("native shape destroy")
}

pub fn ignore_page_focus(_view: &PlatformWebview) -> Result<bool, String> {
    missing("webview focus isolation")
}

pub fn unregister_input(_view: &PlatformWebview) -> Result<(), String> {
    missing("webview input unregistration")
}

#[cfg(feature = "diagnostics")]
pub fn capture_open(_window_number: isize, _display: bool) -> Result<(), String> {
    missing("window capture")
}

#[cfg(feature = "diagnostics")]
pub fn capture_start(_directory: &str) -> Result<(), String> {
    missing("window capture")
}

#[cfg(feature = "diagnostics")]
pub fn capture_stop(_after: f64) -> Result<i32, String> {
    missing("window capture")
}

#[cfg(feature = "diagnostics")]
pub fn capture_missed() -> Result<i32, String> {
    missing("window capture")
}

#[cfg(feature = "diagnostics")]
pub fn capture_late() -> Result<i32, String> {
    missing("window capture")
}

#[cfg(feature = "diagnostics")]
pub fn capture_longest_gap() -> Result<f64, String> {
    missing("window capture")
}

#[cfg(feature = "diagnostics")]
pub fn capture_clock() -> Result<f64, String> {
    missing("window capture")
}

#[cfg(feature = "diagnostics")]
pub fn delivered_notifications(_done: Box<dyn FnOnce(String) + Send>) -> Result<(), String> {
    missing("system notifications")
}

#[cfg(feature = "diagnostics")]
#[cfg(feature = "diagnostics")]
pub fn count_page_objects(
    _view: super::super::Handle,
    _document: bool,
    _done: crate::object_counts::PageCountDone,
) -> Result<(), String> {
    missing("page object counts")
}

#[cfg(feature = "diagnostics")]
pub fn window_objects_when(
    _expected: Option<super::super::WindowObjects>,
    _done: Box<dyn FnOnce(super::super::WindowObjects, bool) + Send>,
) -> Result<super::super::WaitEnd, String> {
    missing("window object counts")
}

#[cfg(feature = "diagnostics")]
pub fn when_process_exited(
    _pid: i32,
    _done: Box<dyn FnOnce(bool) + Send>,
) -> Result<super::super::WaitEnd, String> {
    missing("process exit waits")
}

#[cfg(feature = "diagnostics")]
pub fn layout_trace_start() -> Result<(), String> {
    missing("surface layout trace")
}

#[cfg(feature = "diagnostics")]
pub fn layout_trace_stop() -> Result<Vec<crate::platform::LayoutRecord>, String> {
    missing("surface layout trace")
}

#[cfg(feature = "diagnostics")]
pub fn settle_state() -> Result<String, String> {
    missing("surface settle state")
}

#[cfg(feature = "diagnostics")]
pub fn input_source() -> Result<(Option<String>, String), String> {
    missing("keyboard input sources")
}

#[cfg(feature = "diagnostics")]
pub fn change_input_source() -> Result<(), String> {
    missing("keyboard input sources")
}

pub fn on_termination(_quit: Box<dyn Fn(i32, i32) + Send>) -> Result<(), String> {
    missing("termination requests")
}

pub fn on_quit_request(_quit: Box<dyn Fn(i32, String)>) -> Result<(), String> {
    missing("quit requests")
}

/// The application does not run on this platform, so it handles no event.
pub fn quit_event_type() -> i32 {
    -1
}

/// No termination request was received, so there is nothing to answer. When on_quit_request fails, the application does
/// not start.
pub fn answer_quit_requests() {}
pub fn cancel_quit_requests() {}

pub fn on_memory_pressure(_report: crate::memory_pressure::Report) -> Result<(), String> {
    missing("memory pressure reports")
}

pub fn application_appearance_dark() -> Result<bool, String> {
    missing("application appearance")
}

pub fn watch_appearance(_changed: crate::appearance::Changed) -> Result<(), String> {
    missing("application appearance")
}

pub fn inject_memory_pressure(_level: &str) -> Result<(), String> {
    missing("memory pressure reports")
}

pub fn instant_window_resize() -> Result<(), String> {
    missing("window resize animation")
}

pub fn install_fatal_handlers() -> Result<(), String> {
    Err("install fatal handlers: not implemented on windows".to_string())
}

pub fn flush_native_observers() -> Result<(), String> {
    missing("native observer flush")
}

pub fn observe_activity() -> Result<(), String> {
    missing("activity observers")
}

pub fn pull_native_events(_buffer: &mut [u8]) -> Result<usize, String> {
    missing("native event pull")
}

pub fn native_event_wake() -> Result<NativeEventWait, String> {
    missing("native event wake")
}

pub fn set_native_event_policy(_levels: [i8; 5]) -> Result<(), String> {
    missing("native event policy")
}

pub fn monotonic_ns() -> Result<u64, String> {
    missing("monotonic clock")
}

pub fn set_event_boot(_boot: &str) -> Result<(), String> {
    missing("native event boot identifier")
}

pub fn take_native_event_loss(_channel: u8) -> Result<(u64, u64), String> {
    missing("native event loss")
}

pub fn replace_standard_error(_file: &std::fs::File) -> Result<(), String> {
    missing("standard error replacement")
}

pub fn install_dock_menu(_new_window: Box<dyn Fn()>) -> Result<(), String> {
    missing("Dock menu")
}

pub fn dock_items() -> Result<Value, String> {
    missing("Dock menu")
}

pub fn menu_items() -> Result<Value, String> {
    missing("application menu")
}

pub fn preferred_language() -> Result<String, String> {
    missing("preferred language")
}

pub fn os_version() -> Result<String, String> {
    missing("operating system version")
}

pub fn application_active() -> Result<bool, String> {
    missing("application activation state")
}

pub fn menu_select(_window: Handle, _menu: &str, _title: &str) -> Result<(), String> {
    missing("application menu")
}

pub fn main_window() -> Result<Handle, String> {
    missing("main window")
}

pub fn dock_select(_title: &str) -> Result<(), String> {
    missing("Dock menu")
}

pub fn window_facts_begin(_window: Handle) -> Result<super::super::WindowFactsRead, String> {
    missing("window state")
}

pub fn window_facts_finish(_read: super::super::WindowFactsRead) -> Result<Value, String> {
    missing("window state")
}

pub fn window_on_screen(_window: Handle) -> Result<bool, String> {
    missing("window on screen")
}

pub fn window_refresh_rate(_window: Handle) -> Result<Option<u64>, String> {
    missing("window refresh rate")
}

pub fn process_footprint(_pid: u32) -> Result<ProcessFootprint, String> {
    missing("process footprint")
}

pub fn bundle_original_path(_path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    missing("bundle original path")
}

pub fn processor_time() -> Result<std::time::Duration, String> {
    missing("processor time")
}

pub fn login_shell() -> Result<String, String> {
    missing("login shell")
}

pub fn secret_set(_service: &str, _account: &str, _value: &[u8]) -> Result<(), String> {
    missing("secret store")
}

pub fn secret_get(_service: &str, _account: &str) -> Result<Option<Vec<u8>>, String> {
    missing("secret store")
}

pub fn secret_delete(_service: &str, _account: &str) -> Result<(), String> {
    missing("secret store")
}

pub fn move_window(_window: Handle, _x: f64, _y: f64) -> Result<(), String> {
    missing("window placement")
}

pub fn screens() -> Result<Value, String> {
    missing("display list")
}

#[cfg(feature = "diagnostics")]
pub fn private_directory(_path: &std::path::Path) -> Result<(), String> {
    missing("private directory")
}

pub fn endpoint_listen(_directory: &Path, _name: &str) -> Result<Box<dyn Listener>, String> {
    missing("local endpoint")
}

pub fn connect_service(_address: &str) -> Result<Box<dyn PersistentStream>, String> {
    missing("persistent sidecar transport")
}

pub fn secure_service_directory(_path: &Path) -> Result<(), String> {
    missing("persistent sidecar service directory")
}

pub fn create_image(
    _surface: Handle,
    _name: &str,
    _event: Box<dyn Fn(String)>,
    _released: ImageReleased,
) -> Result<Handle, String> {
    missing("image view")
}

pub fn place_image(_image: Handle, _insets: Insets, _visible: bool) -> Result<(), String> {
    missing("image placement")
}

pub fn image_raster(_image: Handle) -> Result<Option<Raster>, String> {
    missing("image raster geometry")
}
pub fn image_surface_placed(_image: Handle) -> Result<bool, String> {
    missing("image surface placement")
}

pub fn set_image_background(_image: Handle, _enabled: bool) -> Result<(), String> {
    missing("image background")
}

pub fn image_facts(_image: Handle) -> Result<String, String> {
    missing("image facts")
}

pub fn present_image(_image: Handle, _presentation: ImagePresentation) -> Result<bool, String> {
    missing("image presentation")
}

pub fn focus_image(_image: Handle) -> Result<(), String> {
    missing("image focus")
}

pub fn caret_image(_image: Handle, _x: f64, _y: f64, _w: f64, _h: f64) -> Result<(), String> {
    missing("image caret")
}

pub fn text_image(_image: Handle, _utf8: &str) -> Result<(), String> {
    missing("image text")
}

pub fn close_image(_image: Handle) -> Result<(), String> {
    missing("image removal")
}

pub fn want_image_frame(_image: Handle) -> Result<(), String> {
    missing("image frame request")
}

pub fn process_entry(_pid: u32) -> Result<Option<super::super::ProcessEntry>, String> {
    missing("process entry")
}

pub fn wait_service_process_end(
    _pid: u32,
    _stop: &super::super::StopSignal,
) -> Result<bool, String> {
    missing("service process wait")
}

pub fn new_session(_command: &mut std::process::Command) -> Result<(), String> {
    missing("new process session")
}

pub fn exit_status(_status: std::process::ExitStatus) -> Result<String, String> {
    missing("process exit status")
}

pub fn create_private_directories(_path: &std::path::Path) -> Result<(), String> {
    missing("private directory creation")
}

pub fn replace_symlink(_path: &std::path::Path, _target: &std::path::Path) -> Result<(), String> {
    missing("symbolic link replacement")
}

pub fn append_private_file(_path: &std::path::Path) -> Result<std::fs::File, String> {
    missing("private file creation")
}

pub fn create_private_file(_path: &std::path::Path) -> std::io::Result<std::fs::File> {
    missing("new private file creation").map_err(std::io::Error::other)
}

pub fn open_private_file(_path: &std::path::Path) -> std::io::Result<std::fs::File> {
    missing("existing private file opening").map_err(std::io::Error::other)
}

pub fn is_named_file(_file: &std::fs::File, _path: &std::path::Path) -> Result<bool, String> {
    missing("file identity")
}

pub fn write_private_file(_path: &std::path::Path, _data: &[u8]) -> Result<(), String> {
    missing("private file writing")
}

#[cfg(feature = "diagnostics")]
pub fn input_reference() -> Result<serde_json::Value, String> {
    Err("input reference is not implemented on windows".into())
}
