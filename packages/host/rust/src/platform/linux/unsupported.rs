//! The platform functions that are not implemented on Linux. Every function returns a "not implemented on linux"
//! error, except `is_valid_directory_identity`, which answers that no identity is valid, because no Linux function gives one.

use std::path::Path;

use crate::framework::PlatformWebview;
#[cfg(feature = "diagnostics")]
use crate::framework::Window;
use serde_json::Value;

use super::super::{
    ClipboardValue, DOMOverlay, DocumentOptions, Frame, Handle, Hit, ImagePresentation,
    ImageReleased, Insets, ProcessFootprint, Raster, WindowOverlay,
};

/// Returns an error that contains operation in its name.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on linux"))
}

#[cfg(feature = "diagnostics")]
pub fn window_color_space(_window: Handle) -> Result<Value, String> {
    missing("window color space")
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

pub fn set_surface_overlays(_surface: Handle, _overlays: &[DOMOverlay]) -> Result<(), String> {
    missing("surface DOM overlays")
}

pub fn sample_threads(_path: &std::path::Path) -> Result<(), String> {
    missing("thread sampling")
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

pub fn dock_items() -> Result<Value, String> {
    missing("Dock menu")
}

pub fn menu_items() -> Result<Value, String> {
    missing("application menu")
}

pub fn os_version() -> Result<String, String> {
    missing("operating system version")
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

pub fn wait_service_process_end(
    _pid: u32,
    _stop: &super::super::StopSignal,
) -> Result<bool, String> {
    missing("service process wait")
}

#[cfg(feature = "diagnostics")]
pub fn input_reference() -> Result<serde_json::Value, String> {
    Err("input reference is not implemented on linux".into())
}

#[cfg(feature = "diagnostics")]
pub fn window_numbers(_window: &Window) -> Result<Vec<isize>, String> {
    missing("window numbers")
}

pub fn raise_window(_window: Handle) -> Result<(), String> {
    missing("window raise")
}

pub fn lower_window(_window: Handle) -> Result<(), String> {
    missing("window lower")
}

#[cfg(feature = "diagnostics")]
pub fn draw_documents_covered(_window: Handle, _draw: bool) -> Result<(), String> {
    missing("covered document drawing")
}

#[cfg(feature = "diagnostics")]
pub fn document_viewport_marker(
    _document: Option<Handle>,
    _enabled: bool,
) -> Result<super::super::DocumentViewportMarker, String> {
    missing("document viewport marker")
}

pub fn register_input(_view: &PlatformWebview) -> Result<bool, String> {
    missing("input registration")
}

pub fn watch_input(
    _window: Handle,
    _pressed: Box<dyn Fn(Vec<Handle>) -> bool>,
    _pointed: Box<dyn Fn(u8, f64, f64)>,
) -> Result<Handle, String> {
    missing("window input watch")
}

pub fn unwatch_input(_monitor: Handle) -> Result<(), String> {
    missing("window input watch")
}

pub fn input_pointer(
    _window: Handle,
    _pointer: super::super::Pointer,
    _done: Box<dyn FnOnce(super::super::Delivery, Option<Handle>) + Send>,
) -> Result<(), String> {
    missing("pointer input")
}

pub fn input_activate(
    _window: Handle,
    _x: f64,
    _y: f64,
    _done: Box<dyn FnOnce(Result<(), String>) + Send>,
) -> Result<(), String> {
    missing("window activation")
}

pub fn input_key(
    _window: Handle,
    _key: &super::super::Key,
) -> Result<super::super::Delivery, String> {
    missing("key input")
}

pub fn input_text(
    _window: Handle,
    _text: &super::super::TextInput,
) -> Result<super::super::Delivery, String> {
    missing("text input")
}

pub fn virtual_key_end(_reason: &str) -> Result<(), String> {
    missing("the virtual key window")
}

#[cfg(feature = "diagnostics")]
pub fn capture_still(_window_number: isize, _path: &str) -> Result<(), String> {
    missing("still capture")
}

#[cfg(feature = "diagnostics")]
pub fn dispatch_person_input(
    _window: Handle,
    _action: &str,
    _x: f64,
    _y: f64,
) -> Result<(), String> {
    missing("the action of a person")
}

/// The form of a directory identity that no Linux implementation gives.
pub const DIRECTORY_IDENTITY_FORM: &str = "no directory identity on linux";

pub fn directory_identity(_path: &Path, _metadata: &std::fs::Metadata) -> Result<String, String> {
    missing("directory identity")
}

/// No identity is valid, because directory_identity gives none.
pub fn is_valid_directory_identity(_identity: &str) -> bool {
    false
}

pub fn new_process_group(_command: &mut std::process::Command) -> Result<(), String> {
    missing("new process group")
}

pub fn end_process_group(_pid: u32) -> Result<(), String> {
    missing("process group end")
}

pub fn terminate_process_group(_pid: u32) -> Result<(), String> {
    missing("process group termination")
}

pub fn wait_process_exit(_pid: u32) -> Result<(), String> {
    missing("process exit wait")
}

pub fn exit_output(
    _output: super::super::OutputPipe,
) -> Result<(Box<dyn std::io::Read + Send>, super::super::OutputEnd), String> {
    missing("output end")
}
