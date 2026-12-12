//! The Windows implementation.
//!
//! It implements directory identification, the files and directories of the current user only, the pointer and key input of a WebView2 and, with the diagnostics feature, the still capture of a window, the watches of the mouse buttons and of window input, and the named pipe of the local endpoint with the process entries. The other functions return a
//! "not implemented on windows" error from unsupported.

use std::fs::Metadata;
use std::path::Path;

use crate::framework::PlatformWebview;
use crate::framework::Window;
use serde_json::Value;

use std::time::Duration;

#[cfg(feature = "diagnostics")]
use super::DocumentViewportMarker;
use super::{
    ClipboardValue, CoreRootHost, CoreRootResolver, DOMOverlay, Delivery, DocumentOptions, Frame,
    FullscreenResult, Handle, Hit, ImagePresentation, ImageReleased, Insets, Key, Listener,
    NativeEventWait, PersistentStream, Platform, Pointer, ProcessFootprint, Raster, TextInput,
    WindowOverlay,
};

/// The facts of a window that window_facts_begin read on the UI thread, without the order of the window, which window_facts_finish
/// reads after the step (window.rs). read is the address of the boxed facts, 0 once they are taken, and order the handle of the
/// window. A read that is dropped unfinished releases its facts.
pub struct WindowFactsRead {
    pub(crate) read: usize,
    pub(crate) order: i64,
}

/// The time that a press or a release waits for the web view to receive it, and the time that an activation waits for the
/// foreground. They are time limits of the Windows host, which no Windows machine verifies (F584-6).
const RECEIVE_WAIT: Duration = Duration::from_secs(2);
const ACTIVATE_WAIT: Duration = Duration::from_secs(5);

/// The status of a system call as a result whose error keeps the status, so the caller names the call in its error. The `ok` of
/// the status type converts the same way; the name states that the status is checked, not dropped.
pub trait Checked {
    fn checked(self) -> ::windows::core::Result<()>;
}

impl Checked for ::windows::Win32::Foundation::WIN32_ERROR {
    fn checked(self) -> ::windows::core::Result<()> {
        if self.is_ok() {
            Ok(())
        } else {
            Err(self.to_hresult().into())
        }
    }
}

impl Checked for ::windows::Win32::Foundation::NTSTATUS {
    fn checked(self) -> ::windows::core::Result<()> {
        if self.is_ok() {
            Ok(())
        } else {
            Err(self.to_hresult().into())
        }
    }
}

#[path = "activity_observers.rs"]
mod activity_observers;
#[path = "application_appearance.rs"]
mod application_appearance;
#[path = "application_identifier.rs"]
mod application_identifier;
#[path = "application_log.rs"]
mod application_log;
#[cfg(feature = "diagnostics")]
#[path = "capture.rs"]
mod capture;
#[cfg(feature = "diagnostics")]
#[path = "capture_frame.rs"]
mod capture_frame;
#[cfg(feature = "diagnostics")]
#[path = "capture_recording.rs"]
mod capture_recording;
#[path = "child_process.rs"]
mod child_process;
#[path = "connection_activity.rs"]
mod connection_activity;
#[path = "deep_links.rs"]
mod deep_links;
#[path = "diagnostic_reports.rs"]
mod diagnostic_reports;
#[path = "dock.rs"]
mod dock;
#[path = "document.rs"]
mod document;
#[path = "drawing_notice.rs"]
mod drawing_notice;
#[path = "endpoint.rs"]
mod endpoint;
#[path = "events.rs"]
mod events;
#[path = "file_drop.rs"]
mod file_drop;
#[path = "file_mode.rs"]
mod file_mode;
#[path = "foreground_wait_windows.rs"]
mod foreground_wait_windows;
#[path = "identity.rs"]
mod identity;
#[path = "image.rs"]
mod image;
#[path = "input.rs"]
mod input;
#[cfg(feature = "diagnostics")]
#[path = "input_person.rs"]
mod input_person;
#[cfg(all(test, feature = "diagnostics"))]
#[path = "input_person_test.rs"]
mod input_person_test;
#[cfg(feature = "diagnostics")]
#[path = "input_reference.rs"]
mod input_reference;
#[cfg(all(test, feature = "diagnostics"))]
#[path = "input_reference_test.rs"]
mod input_reference_test;
#[cfg(feature = "diagnostics")]
#[path = "input_source.rs"]
mod input_source;
#[cfg(all(test, feature = "diagnostics"))]
#[path = "input_source_test.rs"]
mod input_source_test;
#[path = "keyboard.rs"]
mod keyboard;
#[path = "layout.rs"]
mod layout;
#[path = "login_shell.rs"]
mod login_shell;
#[path = "memory_pressure.rs"]
mod memory_pressure;
#[path = "mouse_watch_windows.rs"]
mod mouse_watch_windows;
#[path = "notifications.rs"]
mod notifications;
#[path = "observation.rs"]
mod observation;
#[path = "observe.rs"]
mod observe;
#[path = "private_files.rs"]
mod private_files;
#[cfg(feature = "diagnostics")]
#[path = "process_exit.rs"]
mod process_exit;
#[path = "show_windows.rs"]
mod show_windows;
#[path = "stall_sample.rs"]
mod stall_sample;
#[path = "standard_error.rs"]
mod standard_error;
#[path = "surface.rs"]
mod surface;
#[path = "system_keys.rs"]
mod system_keys;
#[cfg(test)]
#[path = "system_keys_test.rs"]
mod system_keys_test;
#[path = "termination.rs"]
mod termination;
#[path = "titlebar.rs"]
mod titlebar;
#[path = "ui_thread.rs"]
mod ui_thread;
#[path = "unsupported.rs"]
mod unsupported;
#[path = "webview.rs"]
mod webview;
#[path = "window.rs"]
mod window;
#[path = "window_buttons.rs"]
mod window_buttons;

pub use show_windows::keep_front_on_show;

/// Releases the facts of a window facts read that was dropped unfinished.
impl Drop for super::WindowFactsRead {
    fn drop(&mut self) {
        drop(window::take_facts(self));
    }
}

/// The token kind of the images that Windows presents: the handle of a section in the process of the supplier
/// (docs/spec/native-surfaces.md#image-frames-on-windows).
pub const IMAGE_TOKEN_KIND: Option<&str> = Some("section");

pub use image::{ImageSupplier, TransferImage};

/// The Windows platform implementation.
pub struct Windows;

/// Returns the Windows implementation.
pub fn current() -> Result<&'static dyn Platform, String> {
    Ok(&Windows)
}

/// Runs body; Windows throws no Objective-C exception that ends the process.
pub fn end_on_exception<T>(body: impl FnOnce() -> T) -> T {
    body()
}

impl CoreRootHost for Windows {
    fn set_core_root(&self, resolve: CoreRootResolver) -> Result<(), String> {
        document::set_core_root(resolve)
    }

    fn set_view_import_map(&self, map: &str) -> Result<(), String> {
        document::set_view_import_map(map)
    }
}

/// The native top layer of this platform comes with its row of the top layer
/// ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)), so the creation is refused and a workbench sends
/// no `topLayer` here yet; the other operations take only a layer that the creation returned, which it returns none of.
impl crate::platform::TopLayerPlatform for Windows {
    fn create_top_layer(&self, _window: Handle) -> Result<Handle, String> {
        Err(crate::platform::NO_TOP_LAYER.to_string())
    }

    fn set_top_layer_items(
        &self,
        _layer: Handle,
        _items: &[crate::top_layer::TopLayerItem],
    ) -> Result<(), String> {
        Err(crate::platform::NO_TOP_LAYER.to_string())
    }

    fn top_layer_blended(&self, _layer: Handle) -> bool {
        false
    }

    fn destroy_top_layer(&self, _layer: Handle) -> Result<(), String> {
        Err(crate::platform::NO_TOP_LAYER.to_string())
    }
}

impl Platform for Windows {
    fn enqueue_ui(&self, work: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        ui_thread::enqueue_ui(work)
    }
    fn window_handle(&self, window: &Window) -> Result<Handle, String> {
        window::handle(window)
    }
    #[cfg(feature = "diagnostics")]
    fn window_color_space(&self, window: Handle) -> Result<Value, String> {
        unsupported::window_color_space(window)
    }
    fn set_main_webview(&self, window: Handle, main: Handle) -> Result<(), String> {
        // The Rust host has no preparation of its own: the registration of the main web view is the step of each new window before its
        // first show, so it prepares the window.
        webview::set_main(window, main)?;
        window::prepare(window)
    }
    fn reveal_after_load(&self, window: Handle) -> Result<(), String> {
        window::reveal_after_load(window)
    }
    fn place_new_window(&self, window: Handle) -> Result<(), String> {
        window::place_new_window(window)
    }
    fn show_window(&self, window: Handle) -> Result<(), String> {
        show_windows::show_window(window)
    }
    fn set_main_appearance(&self, view: &PlatformWebview, dark: bool) -> Result<(), String> {
        webview::set_main_appearance(view, dark)
    }
    fn observe_occlusion(&self, window: Handle, changed: Box<dyn Fn(bool)>) -> Result<(), String> {
        window::observe_occlusion(window, changed)
    }
    fn observe_responder(&self, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String> {
        observation::observe(observation::Kind::Responder, window, changed)
    }
    fn end_responder_observation(&self, observation: Handle) {
        observation::end(observation)
    }
    fn observe_cursor(&self, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String> {
        observation::observe(observation::Kind::Cursor, window, changed)
    }
    fn end_cursor_observation(&self, observation: Handle) {
        observation::end(observation)
    }
    fn observe_sheet(&self, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String> {
        observation::observe(observation::Kind::Sheet, window, changed)
    }
    fn end_sheet_observation(&self, observation: Handle) {
        observation::end(observation)
    }
    fn hold_dialogs(
        &self,
        window: Handle,
        requested: Box<dyn Fn(u64, String)>,
    ) -> Result<Handle, String> {
        unsupported::hold_dialogs(window, requested)
    }
    fn release_dialogs(&self, hold: Handle) {
        unsupported::release_dialogs(hold)
    }
    fn answer_dialog(
        &self,
        request: u64,
        paths: Vec<String>,
        cancel: bool,
        answered: Box<dyn FnOnce(Result<(), String>) + Send>,
    ) {
        unsupported::answer_dialog(request, paths, cancel, answered)
    }

    fn fullscreen(
        &self,
        window: Handle,
        on: bool,
        done: Box<dyn Fn(FullscreenResult, String)>,
    ) -> Result<(), String> {
        unsupported::fullscreen(window, on, done)
    }
    fn titlebar_height(&self, window: Handle) -> Result<f64, String> {
        titlebar::titlebar_height(window)
    }
    fn set_titlebar_height(&self, window: Handle, height: f64) -> Result<(), String> {
        titlebar::set_titlebar_height(window, height)
    }
    fn window_controls(&self, window: Handle) -> Result<Frame, String> {
        titlebar::window_controls(window)
    }
    #[cfg(feature = "diagnostics")]
    fn window_numbers(&self, window: &Window) -> Result<Vec<isize>, String> {
        capture::window_numbers(window)
    }
    fn hit(&self, window: Handle, x: f64, y: f64) -> Result<Hit, String> {
        unsupported::hit(window, x, y)
    }
    fn window_facts_begin(&self, window: Handle) -> Result<super::WindowFactsRead, String> {
        window::window_facts_begin(window)
    }
    fn window_facts_finish(&self, read: super::WindowFactsRead) -> Result<Value, String> {
        window::window_facts_finish(read)
    }
    fn window_on_screen(&self, window: Handle) -> Result<bool, String> {
        window::window_on_screen(window)
    }
    fn window_refresh_rate(&self, window: Handle) -> Result<Option<u64>, String> {
        unsupported::window_refresh_rate(window)
    }
    fn process_footprint(&self, pid: u32) -> Result<ProcessFootprint, String> {
        unsupported::process_footprint(pid)
    }
    fn bundle_original_path(&self, path: &std::path::Path) -> Result<std::path::PathBuf, String> {
        unsupported::bundle_original_path(path)
    }
    fn processor_time(&self) -> Result<std::time::Duration, String> {
        unsupported::processor_time()
    }
    fn login_shell(&self) -> Result<String, String> {
        login_shell::login_shell()
    }
    fn logon_environment(
        &self,
    ) -> Result<Option<Vec<(std::ffi::OsString, std::ffi::OsString)>>, String> {
        login_shell::logon_environment()
    }
    fn secret_set(&self, service: &str, account: &str, value: &[u8]) -> Result<(), String> {
        unsupported::secret_set(service, account, value)
    }
    fn secret_get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
        unsupported::secret_get(service, account)
    }
    fn secret_delete(&self, service: &str, account: &str) -> Result<(), String> {
        unsupported::secret_delete(service, account)
    }
    fn move_window(&self, window: Handle, x: f64, y: f64) -> Result<(), String> {
        unsupported::move_window(window, x, y)
    }
    fn raise_window(&self, _window: Handle) -> Result<(), String> {
        Err("host.window.raise is not implemented on windows".into())
    }
    fn lower_window(&self, _window: Handle) -> Result<(), String> {
        Err("host.window.lower is not implemented on windows".into())
    }
    fn screens(&self) -> Result<Value, String> {
        unsupported::screens()
    }
    /// A Windows application ends when its last window closes.
    fn stays_open_without_windows(&self) -> bool {
        false
    }

    fn place_webview(
        &self,
        view: &PlatformWebview,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    ) -> Result<(), String> {
        unsupported::place_webview(view, x, y, w, h)
    }
    fn render_occluded(&self, view: &PlatformWebview, render: bool) -> Result<(), String> {
        unsupported::render_occluded(view, render)
    }
    fn create_surface(&self, window: Handle) -> Result<Handle, String> {
        surface::create_surface(window)
    }
    fn set_surface_layer(&self, surface: Handle, layer: u8) -> Result<(), String> {
        surface::set_surface_layer(surface, layer)
    }
    fn raise_surface(&self, surface: Handle) -> Result<(), String> {
        surface::raise_surface(surface)
    }
    fn retain_view(&self, view: Handle) -> Result<(), String> {
        unsupported::retain_view(view)
    }
    fn release_view(&self, view: Handle) -> Result<(), String> {
        unsupported::release_view(view)
    }
    fn close_surface(&self, surface: Handle) -> Result<(), String> {
        surface::close_surface(surface)
    }
    fn place_surface(&self, surface: Handle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
        surface::place_surface(surface, x, y, w, h)
    }
    fn surface_frame(&self, surface: Handle) -> Result<[f64; 4], String> {
        surface::surface_frame(surface)
    }
    fn set_surface_hidden_handle(&self, surface: Handle, hidden: bool) -> Result<(), String> {
        surface::set_surface_hidden_handle(surface, hidden)
    }
    fn focus_surface(&self, surface: Handle) -> Result<(), String> {
        keyboard::focus_surface(surface)
    }
    fn focus_surface_for_region(&self, surface: Handle) -> Result<(), String> {
        unsupported::focus_surface_for_region(surface)
    }
    fn focus_workbench(&self, window: Handle) -> Result<(), String> {
        keyboard::focus_workbench(window)
    }
    fn keys_decided(&self, window: Handle) -> Result<(), String> {
        keyboard::keys_decided(window)
    }
    fn keys_page_ended(&self, window: Handle) -> Result<(), String> {
        keyboard::keys_page_ended(window)
    }
    fn keyboard_after_modal(&self, window: Handle) -> Result<(), String> {
        keyboard::keyboard_after_modal(window)
    }
    fn modal_hold(&self, window: Handle) -> Result<(), String> {
        keyboard::modal_hold(window)
    }
    fn modal_hold_end(&self, window: Handle) -> Result<(), String> {
        keyboard::modal_hold_end(window)
    }
    fn set_surface_alpha_handle(&self, surface: Handle, alpha: f64) -> Result<(), String> {
        surface::set_surface_alpha_handle(surface, alpha)
    }
    fn set_window_overlays(
        &self,
        window: Handle,
        overlays: &[WindowOverlay],
    ) -> Result<(), String> {
        surface::set_window_overlays(window, overlays)
    }
    fn set_window_dialog_background(
        &self,
        _window: Handle,
        _enabled: bool,
        _radius: f64,
    ) -> Result<(), String> {
        // The native filter of the drawing below the composition on Windows is an item of its own (docs/features.md F2101); the
        // window stays unchanged, as a window with a main page does, whose page blurs itself.
        Ok(())
    }
    fn file_drop(&self, main: Handle, receive: Box<dyn Fn(String)>) -> Result<(), String> {
        file_drop::file_drop(main, receive)
    }
    fn set_surface_overlays(&self, surface: Handle, overlays: &[DOMOverlay]) -> Result<(), String> {
        surface::set_surface_overlays(surface, overlays)
    }
    fn sample_threads(&self, path: &std::path::Path) -> Result<(), String> {
        stall_sample::sample_threads(path)
    }

    fn stall_heartbeat(&self) -> Result<(u64, u64), String> {
        stall_sample::stall_heartbeat()
    }

    fn stall_await_awake(&self) -> Result<(), String> {
        stall_sample::stall_await_awake()
    }

    fn stall_schedule(&self) -> Result<(i32, u64), String> {
        stall_sample::stall_schedule()
    }

    fn stall_main_stack(&self) -> Result<String, String> {
        unsupported::stall_main_stack()
    }
    fn hold_connection_activity(&self, held: bool) -> Result<(), String> {
        connection_activity::hold_connection_activity(held)
    }
    fn collect_garbage(&self, view: &PlatformWebview) -> Result<(), String> {
        unsupported::collect_garbage(view)
    }

    fn raise_webview(&self, view: &PlatformWebview) -> Result<(), String> {
        unsupported::raise_webview(view)
    }
    fn round_corners(&self, view: &PlatformWebview, radius: f64) -> Result<(), String> {
        unsupported::round_corners(view, radius)
    }
    fn focus_webview(&self, view: &PlatformWebview) -> Result<(), String> {
        unsupported::focus_webview(view)
    }
    fn create_document(
        &self,
        surface: Handle,
        options: DocumentOptions<'_>,
        changed: Box<dyn Fn(String)>,
    ) -> Result<Handle, String> {
        unsupported::create_document(surface, options, changed)
    }
    fn set_view_message(
        &self,
        document: Handle,
        message: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String> {
        unsupported::set_view_message(document, message)
    }
    fn set_view_ended(&self, document: Handle, ended: Box<dyn Fn() + Send>) -> Result<(), String> {
        unsupported::set_view_ended(document, ended)
    }
    fn set_view_responsiveness(
        &self,
        document: Handle,
        responsiveness: Box<dyn Fn(bool) + Send>,
    ) -> Result<(), String> {
        unsupported::set_view_responsiveness(document, responsiveness)
    }
    fn take_document_binary(&self, document: Handle, id: &str) -> Result<Vec<u8>, String> {
        unsupported::take_document_binary(document, id)
    }
    fn put_document_binary(
        &self,
        document: Handle,
        bytes: &[u8],
        content_type: &str,
    ) -> Result<String, String> {
        unsupported::put_document_binary(document, bytes, content_type)
    }
    fn add_document_script(&self, document: Handle, source: &str) -> Result<(), String> {
        unsupported::add_document_script(document, source)
    }
    fn set_document_message(
        &self,
        document: Handle,
        message: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String> {
        unsupported::set_document_message(document, message)
    }
    fn set_document_stream(
        &self,
        document: Handle,
        stream: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String> {
        unsupported::set_document_stream(document, stream)
    }
    fn set_document_stream_on(
        &self,
        document: Handle,
        stream: &str,
        on: bool,
    ) -> Result<bool, String> {
        unsupported::set_document_stream_on(document, stream, on)
    }
    fn ack_document_stream(&self, document: Handle, seq: u64) -> Result<bool, String> {
        unsupported::ack_document_stream(document, seq)
    }
    fn post_document(&self, document: Handle, json: &str) -> Result<bool, String> {
        unsupported::post_document(document, json)
    }
    fn set_document_event(
        &self,
        document: Handle,
        event: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String> {
        unsupported::set_document_event(document, event)
    }
    fn load_document(&self, document: Handle, url: &str) -> Result<bool, String> {
        unsupported::load_document(document, url)
    }
    fn zoom_document(&self, document: Handle, zoom: f64) -> Result<bool, String> {
        unsupported::zoom_document(document, zoom)
    }
    fn go_document(&self, document: Handle, action: i32, offset: i32) -> Result<bool, String> {
        unsupported::go_document(document, action, offset)
    }
    fn query_document(
        &self,
        document: Handle,
        reply: Box<dyn FnOnce(String) + Send>,
    ) -> Result<(), String> {
        unsupported::query_document(document, reply)
    }
    fn capture_document(
        &self,
        document: Handle,
        options: &str,
        path: &str,
        reply: Box<dyn FnOnce(String) + Send>,
    ) -> Result<(), String> {
        unsupported::capture_document(document, options, path, reply)
    }
    fn box_document(
        &self,
        document: Handle,
        selector: &str,
        properties: &str,
        reply: Box<dyn FnOnce(String) + Send>,
    ) -> Result<(), String> {
        unsupported::box_document(document, selector, properties, reply)
    }
    fn document_interaction_state(&self, document: Handle) -> Result<Option<String>, String> {
        unsupported::document_interaction_state(document)
    }
    fn restore_document(&self, document: Handle, state: &str) -> Result<(), String> {
        unsupported::restore_document(document, state)
    }
    fn place_document(
        &self,
        document: Handle,
        insets: Insets,
        visible: bool,
    ) -> Result<(), String> {
        unsupported::place_document(document, insets, visible)
    }
    #[cfg(feature = "diagnostics")]
    fn draw_documents_covered(&self, _window: Handle, _draw: bool) -> Result<(), String> {
        Err("not implemented on Windows".into())
    }
    #[cfg(feature = "diagnostics")]
    fn document_viewport_marker(
        &self,
        _document: Option<Handle>,
        _enabled: bool,
    ) -> Result<DocumentViewportMarker, String> {
        Err("not implemented on Windows".into())
    }
    fn set_document_background(&self, document: Handle, enabled: bool) -> Result<(), String> {
        unsupported::set_document_background(document, enabled)
    }
    fn set_document_appearance(&self, document: Handle, dark: bool) -> Result<(), String> {
        unsupported::set_document_appearance(document, dark)
    }
    fn close_document(&self, document: Handle) -> Result<(), String> {
        unsupported::close_document(document)
    }
    fn view_id(&self, view: &PlatformWebview) -> Result<Handle, String> {
        webview::id(view)
    }

    fn create_image(
        &self,
        surface: Handle,
        name: &str,
        event: Box<dyn Fn(String)>,
        released: ImageReleased,
    ) -> Result<Handle, String> {
        surface::image_region::create_image(surface, name, event, released)
    }
    fn place_image(&self, image: Handle, insets: Insets, visible: bool) -> Result<(), String> {
        surface::image_region::place_image(image, insets, visible)
    }
    fn image_raster(&self, image: Handle) -> Result<Option<Raster>, String> {
        surface::image_region::image_raster(image)
    }
    fn image_surface_placed(&self, image: Handle) -> Result<bool, String> {
        surface::image_region::image_surface_placed(image)
    }
    fn set_image_background(&self, image: Handle, enabled: bool) -> Result<(), String> {
        surface::image_region::set_image_background(image, enabled)
    }
    fn image_facts(&self, image: Handle) -> Result<String, String> {
        surface::image_region::image_facts(image)
    }
    fn present_image(
        &self,
        image: Handle,
        presentation: ImagePresentation,
    ) -> Result<bool, String> {
        unsupported::present_image(image, presentation)
    }
    fn focus_image(&self, image: Handle) -> Result<(), String> {
        unsupported::focus_image(image)
    }
    fn caret_image(&self, image: Handle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
        unsupported::caret_image(image, x, y, w, h)
    }
    fn text_image(&self, image: Handle, utf8: &str) -> Result<(), String> {
        unsupported::text_image(image, utf8)
    }
    fn close_image(&self, image: Handle) -> Result<(), String> {
        surface::image_region::close_image(image)
    }
    fn want_image_frame(&self, image: Handle) -> Result<(), String> {
        unsupported::want_image_frame(image)
    }

    fn begin_layout(
        &self,
        window: Handle,
        ticket: u64,
        ready: Box<dyn Fn(bool)>,
    ) -> Result<(), String> {
        layout::begin_layout(window, ticket, ready)
    }
    fn commit_layout(&self, window: Handle, ticket: u64) -> Result<bool, String> {
        Ok(layout::commit_layout(window, ticket))
    }
    fn cancel_layout(&self, window: Handle) -> Result<(), String> {
        layout::cancel_layout(window);
        Ok(())
    }
    fn cancel_layout_ticket(&self, window: Handle, ticket: u64) -> Result<(), String> {
        layout::cancel_layout_ticket(window, ticket);
        Ok(())
    }
    fn join_view(
        &self,
        window: Handle,
        ticket: u64,
        view: Handle,
        presented: Box<dyn FnOnce() + Send>,
        ended: Box<dyn FnOnce(&str) + Send>,
    ) -> Result<Option<crate::platform::ViewAbandon>, String> {
        layout::join_view(window, ticket, view, presented, ended)
    }
    fn observe_layout(
        &self,
        started: Box<dyn Fn(Handle) + Send + Sync>,
        ended: Box<dyn Fn(Handle) + Send + Sync>,
    ) -> Result<(), String> {
        layout::observe_layout(started, ended);
        Ok(())
    }
    fn watch_layout_ends(&self, ended: Box<dyn Fn(Handle) + Send + Sync>) -> Result<(), String> {
        layout::watch_layout_ends(ended)
    }
    fn start_page_titlebar(
        &self,
        window: Handle,
        ticket: u64,
        height: f64,
        ready: Box<dyn Fn(Result<(), String>)>,
    ) -> Result<(), String> {
        titlebar::start_page_titlebar(window, ticket, height, ready)
    }
    fn main_presentation(&self, view: &PlatformWebview) -> Result<Handle, String> {
        layout::main_presentation(view)
    }
    /// Each window of a Windows host holds a main web view, whose presentation main_presentation makes, so no framework draws a
    /// window without one.
    fn function_presentation(&self, _present: crate::platform::Present) -> Result<Handle, String> {
        Err(
            "a window of a Windows host holds a main web view, so it has no function presentation"
                .into(),
        )
    }
    fn after_settled(
        &self,
        window: Handle,
        present: Handle,
        done: Box<dyn Fn(Result<f64, String>)>,
    ) -> Result<(), String> {
        layout::after_settled(window, present, done)
    }
    fn after_refresh(
        &self,
        window: Handle,
        done: Box<dyn Fn(Result<f64, String>)>,
    ) -> Result<(), String> {
        unsupported::after_refresh(window, done)
    }
    fn inject_settled_failure(&self) -> Result<(), String> {
        unsupported::inject_settled_failure()
    }
    fn after_presentation(
        &self,
        view: &PlatformWebview,
        done: Box<dyn Fn()>,
    ) -> Result<(), String> {
        layout::after_presentation(view, done)
    }
    fn after_drawn(
        &self,
        window: Handle,
        ticket: u64,
        done: Box<dyn Fn(Result<(), String>)>,
    ) -> Result<(), String> {
        layout::after_drawn(window, ticket, done)
    }

    fn create_shape(&self, window: Handle, frame: Frame) -> Result<Handle, String> {
        unsupported::create_shape(window, frame)
    }
    fn place_shape(&self, shape: Handle, frame: Frame) -> Result<(), String> {
        unsupported::place_shape(shape, frame)
    }
    fn style_shape(
        &self,
        shape: Handle,
        radius: f64,
        line_width: f64,
        fill: [f64; 4],
        line: [f64; 4],
    ) -> Result<(), String> {
        unsupported::style_shape(shape, radius, line_width, fill, line)
    }
    fn destroy_shape(&self, shape: Handle) -> Result<(), String> {
        unsupported::destroy_shape(shape)
    }

    fn register_input(&self, view: &PlatformWebview) -> Result<bool, String> {
        webview::register(view)
    }
    fn unregister_input(&self, view: &PlatformWebview) -> Result<(), String> {
        unsupported::unregister_input(view)
    }
    fn ignore_page_focus(&self, view: &PlatformWebview) -> Result<bool, String> {
        unsupported::ignore_page_focus(view)
    }
    fn watch_input(
        &self,
        window: Handle,
        pressed: Box<dyn Fn(Vec<Handle>) -> bool>,
        pointed: Box<dyn Fn(u8, f64, f64)>,
    ) -> Result<Handle, String> {
        mouse_watch_windows::watch_input(window, pressed, pointed)
    }
    fn unwatch_input(&self, monitor: Handle) -> Result<(), String> {
        mouse_watch_windows::unwatch_input(monitor)
    }
    fn input_pointer(
        &self,
        window: Handle,
        pointer: Pointer,
        done: Box<dyn FnOnce(Delivery, Option<Handle>) + Send>,
    ) -> Result<(), String> {
        input::pointer(window, pointer, RECEIVE_WAIT, done)
    }
    fn input_activate(
        &self,
        window: Handle,
        _x: f64,
        _y: f64,
        done: Box<dyn FnOnce(Result<(), String>) + Send>,
    ) -> Result<(), String> {
        input::activate(window, ACTIVATE_WAIT, done)
    }
    fn input_key(&self, window: Handle, key: &Key) -> Result<Delivery, String> {
        input::key(window, key)
    }
    fn input_text(&self, window: Handle, text: &TextInput) -> Result<Delivery, String> {
        input::text(window, text)
    }
    fn virtual_key_end(&self, reason: &str) -> Result<(), String> {
        input::virtual_key_end(reason)
    }

    #[cfg(feature = "diagnostics")]
    fn capture_open(&self, window_number: isize, display: bool) -> Result<(), String> {
        capture_recording::open(window_number, display)
    }
    #[cfg(feature = "diagnostics")]
    fn capture_start(
        &self,
        directory: &str,
        gap: f64,
        seconds: f64,
        frames: i32,
        token: u64,
    ) -> Result<(), String> {
        capture_recording::start(directory, gap, seconds, frames, token)
    }
    #[cfg(feature = "diagnostics")]
    fn capture_stop(&self, after: f64, token: u64) -> Result<i32, String> {
        capture_recording::stop(after, token)
    }
    #[cfg(feature = "diagnostics")]
    fn capture_hold_new_window(&self) -> Result<(), String> {
        capture_recording::hold_new_window()
    }
    #[cfg(feature = "diagnostics")]
    fn capture_wait_new_window(&self, token: u64) -> Result<isize, String> {
        capture_recording::wait_new_window(token)
    }
    #[cfg(feature = "diagnostics")]
    fn capture_release_new_window(&self) {
        capture_recording::release_new_window();
    }
    #[cfg(feature = "diagnostics")]
    fn capture_end_wait(&self, token: u64, reason: &str) {
        capture_recording::end_wait(token, reason);
    }
    #[cfg(feature = "diagnostics")]
    // Nothing to prepare: `end_wait` keeps every end of a token until the call of the token returns, so an end that comes before its
    // call waits ends the call when it waits.
    fn capture_begin_wait(&self, _token: u64) {}
    #[cfg(feature = "diagnostics")]
    fn capture_finish_wait(&self, token: u64) {
        capture_recording::forget_finished_end(token);
    }
    #[cfg(feature = "diagnostics")]
    fn capture_missed(&self) -> Result<i32, String> {
        Ok(capture_recording::missed())
    }
    #[cfg(feature = "diagnostics")]
    fn capture_late(&self) -> Result<i32, String> {
        Ok(capture_recording::late())
    }
    #[cfg(feature = "diagnostics")]
    fn capture_longest_gap(&self) -> Result<f64, String> {
        Ok(capture_recording::longest_gap())
    }
    #[cfg(feature = "diagnostics")]
    fn capture_clock(&self) -> Result<f64, String> {
        capture_recording::clock()
    }
    #[cfg(feature = "diagnostics")]
    // `window_number` is the handle that `window_numbers` gives; the wait for the frames ends by the frames, by the close of a window or
    // by the end of token.
    fn capture_still(&self, window_number: isize, path: &str, token: u64) -> Result<(), String> {
        capture::capture_still(window_number, path, token)
    }
    #[cfg(feature = "diagnostics")]
    fn delivered_notifications(&self, done: Box<dyn FnOnce(String) + Send>) -> Result<(), String> {
        notifications::delivered(done)
    }
    #[cfg(feature = "diagnostics")]
    fn window_objects_when(
        &self,
        expected: Option<super::WindowObjects>,
        done: Box<dyn FnOnce(super::WindowObjects, bool) + Send>,
    ) -> Result<super::WaitEnd, String> {
        unsupported::window_objects_when(expected, done)
    }

    #[cfg(feature = "diagnostics")]
    fn count_page_objects(
        &self,
        view: Handle,
        document: bool,
        done: crate::object_counts::PageCountDone,
    ) -> Result<(), String> {
        unsupported::count_page_objects(view, document, done)
    }
    #[cfg(feature = "diagnostics")]
    fn when_process_exited(
        &self,
        pid: i32,
        done: Box<dyn FnOnce(bool) + Send>,
    ) -> Result<super::WaitEnd, String> {
        process_exit::when_exited(pid, done)
    }
    #[cfg(feature = "diagnostics")]
    fn layout_trace_start(&self) -> Result<(), String> {
        layout::layout_trace_start();
        Ok(())
    }
    #[cfg(feature = "diagnostics")]
    fn layout_trace_stop(&self) -> Result<Vec<crate::platform::LayoutRecord>, String> {
        Ok(layout::layout_trace_stop())
    }
    #[cfg(feature = "diagnostics")]
    fn settle_state(&self) -> Result<String, String> {
        Ok(layout::settle_state())
    }
    #[cfg(feature = "diagnostics")]
    fn input_reference(
        &self,
        window: Handle,
        action: &str,
        document: Option<&str>,
        done: Box<dyn Fn(Result<Value, String>)>,
    ) {
        input_reference::call(window, action, document, done);
    }
    #[cfg(feature = "diagnostics")]
    fn end_input_reference_wait(&self, window: Handle, reason: &str) {
        input_reference::end(window, reason);
    }
    #[cfg(feature = "diagnostics")]
    fn dispatch_person_input(
        &self,
        window: Handle,
        action: &str,
        x: f64,
        y: f64,
    ) -> Result<(), String> {
        input_person::dispatch(window, action, x, y)
    }
    #[cfg(feature = "diagnostics")]
    fn input_source(&self) -> Result<(Option<String>, String), String> {
        input_source::input_source()
    }
    #[cfg(feature = "diagnostics")]
    fn select_input_source(
        &self,
        role: &str,
        adopted: Box<dyn Fn(Result<(), String>)>,
    ) -> super::InputSourceEnd {
        input_source::select_input_source(role, adopted)
    }
    #[cfg(feature = "diagnostics")]
    fn restore_input_source(
        &self,
        source: &str,
        adopted: Box<dyn Fn(Result<(), String>)>,
    ) -> super::InputSourceEnd {
        input_source::restore_input_source(source, adopted)
    }

    fn on_termination(&self, quit: Box<dyn Fn(i32, i32) + Send>) -> Result<(), String> {
        termination::on_termination(quit)
    }
    fn on_quit_request(&self, quit: Box<dyn Fn(i32, String)>) -> Result<(), String> {
        termination::on_quit_request(quit)
    }
    fn quit_event_type(&self) -> i32 {
        termination::quit_event_type()
    }
    fn answer_quit_requests(&self) {
        termination::answer_quit_requests()
    }
    fn cancel_quit_requests(&self) {
        termination::cancel_quit_requests()
    }
    fn on_memory_pressure(&self, report: crate::memory_pressure::Report) -> Result<(), String> {
        memory_pressure::start(report)
    }
    fn inject_memory_pressure(&self, level: &str) -> Result<(), String> {
        memory_pressure::inject(level)
    }
    fn application_appearance_dark(&self) -> Result<bool, String> {
        application_appearance::is_dark()
    }
    fn watch_appearance(&self, changed: crate::appearance::Changed) -> Result<(), String> {
        application_appearance::observe(changed)
    }
    fn instant_window_resize(&self) -> Result<(), String> {
        window::instant_window_resize()
    }
    fn pull_native_events(&self, buffer: &mut [u8]) -> Result<usize, String> {
        events::pull(buffer)
    }
    fn native_event_wake(&self) -> Result<NativeEventWait, String> {
        events::wake()
    }
    fn set_native_event_policy(&self, levels: [i8; 5]) -> Result<(), String> {
        events::set_policy(levels)
    }
    fn monotonic_ns(&self) -> Result<u64, String> {
        events::monotonic_ns()
    }
    fn set_event_boot(&self, boot: &str) -> Result<(), String> {
        events::set_boot(boot)
    }
    fn take_native_event_loss(&self, channel: u8) -> Result<(u64, u64), String> {
        events::take_loss(channel)
    }
    fn flush_native_observers(&self) -> Result<(), String> {
        events::flush_observers()
    }
    fn observe_activity(&self) -> Result<(), String> {
        activity_observers::observe_activity()
    }
    fn replace_standard_error(&self, file: &std::fs::File) -> Result<(), String> {
        standard_error::replace(file)
    }
    fn install_fatal_handlers(&self) -> Result<(), String> {
        standard_error::install_fatal_handlers()
    }
    // The jump list belongs to the application identifier of the process (application_identifier), and Windows delivers a deep
    // link as an argument of a new process (docs/spec/hosts.md#application-arguments), so identifier and open_link are not read.
    fn install_dock_menu(
        &self,
        _identifier: &str,
        new_window_title: &str,
        new_window: Box<dyn Fn()>,
        _open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String> {
        dock::install_menu(new_window_title, new_window)
    }
    fn dock_items(&self) -> Result<Value, String> {
        Ok(dock::items())
    }
    fn menu_items(&self) -> Result<Value, String> {
        dock::menu()
    }
    fn preferred_language(&self) -> Result<String, String> {
        dock::preferred_language()
    }
    fn os_version(&self) -> Result<String, String> {
        unsupported::os_version()
    }
    fn application_active(&self) -> Result<bool, String> {
        unsupported::application_active()
    }
    fn menu_select(&self, window: Handle, menu: &str, title: &str) -> Result<(), String> {
        dock::menu_select(window, menu, title)
    }
    fn main_window(&self) -> Result<Handle, String> {
        unsupported::main_window()
    }
    fn dock_select(&self, title: &str) -> Result<(), String> {
        dock::select(title)
    }

    fn clipboard_read(&self, kind: &str) -> Result<ClipboardValue, String> {
        unsupported::clipboard_read(kind)
    }
    fn clipboard_write_text(&self, text: &str) -> Result<(), String> {
        unsupported::clipboard_write_text(text)
    }
    fn open_link(&self, url: &str) -> Result<(), String> {
        unsupported::open_link(url)
    }
    fn diagnostic_reports_directory(&self) -> Result<std::path::PathBuf, String> {
        diagnostic_reports::directory()
    }
    fn watch_buttons(&self, changed: Box<dyn Fn(u64) + Send + Sync>) -> Result<(), String> {
        mouse_watch_windows::watch_buttons(changed)
    }
    fn start_notifications(
        &self,
        receive: Box<dyn Fn(String) + Send + Sync>,
    ) -> Result<(), String> {
        notifications::start(receive)
    }
    fn post_notification(&self, identifier: &str, title: &str, body: &str) -> Result<(), String> {
        notifications::post(identifier, title, body)
    }
    fn remove_notification(&self, identifier: &str) -> Result<(), String> {
        notifications::remove(identifier)
    }
    fn receive_deep_links(
        &self,
        identifier: &str,
        scheme: &str,
        address: Option<&str>,
        opened: Box<dyn Fn(String)>,
    ) -> Result<super::DeepLinkStart, String> {
        deep_links::receive(identifier, scheme, address, opened)
    }
    fn set_application_identifier(&self, identifier: &str) -> Result<(), String> {
        application_identifier::set(identifier)
    }

    fn create_private_directories(&self, path: &Path) -> Result<(), String> {
        private_files::create_private_directories(path)
    }
    fn link_sok(&self, path: &Path, target: &Path) -> Result<(), String> {
        private_files::link_sok(path, target)
    }
    fn symbolic_link(&self, target: &Path, path: &Path) -> Result<(), String> {
        private_files::symbolic_link(target, path)
    }
    fn append_private_file(&self, path: &Path) -> Result<std::fs::File, String> {
        private_files::append_private_file(path)
    }
    fn create_private_file(&self, path: &Path) -> std::io::Result<std::fs::File> {
        private_files::create_private_file(path)
    }
    fn open_private_file(&self, path: &Path) -> std::io::Result<std::fs::File> {
        private_files::open_private_file(path)
    }
    fn is_named_file(&self, file: &std::fs::File, path: &Path) -> Result<bool, String> {
        private_files::is_named_file(file, path)
    }
    fn try_lock_file(&self, file: &std::fs::File) -> std::io::Result<bool> {
        private_files::try_lock_file(file)
    }
    fn write_private_file(&self, path: &Path, data: &[u8]) -> Result<(), String> {
        private_files::write_private_file(path, data)
    }
    fn private_file_options(&self) -> std::fs::OpenOptions {
        // The access of a new file comes from its folder.
        std::fs::OpenOptions::new()
    }
    fn file_mode(&self, path: &Path) -> Result<u32, String> {
        file_mode::file_mode(path)
    }
    fn set_file_mode(&self, path: &Path, mode: u32) -> Result<(), String> {
        file_mode::set_file_mode(path, mode)
    }
    fn directory_identity(&self, path: &Path, _metadata: &Metadata) -> Result<String, String> {
        identity::identity(path)
    }
    fn directory_identity_form(&self) -> &'static str {
        identity::FORM
    }
    fn is_valid_directory_identity(&self, identity: &str) -> bool {
        identity::is_valid(identity)
    }
    #[cfg(feature = "diagnostics")]
    fn private_directory(&self, path: &Path) -> Result<(), String> {
        private_files::private_directory(path)
    }

    fn endpoint_listen(&self, directory: &Path, name: &str) -> Result<Box<dyn Listener>, String> {
        endpoint::listen(directory, name)
    }
    fn connect_service(&self, address: &str) -> Result<Box<dyn PersistentStream>, String> {
        endpoint::connect_service(address)
    }
    fn secure_service_directory(&self, path: &Path) -> Result<(), String> {
        private_files::secure_service_directory(path)
    }
    fn process_entry(&self, pid: u32) -> Result<Option<super::ProcessEntry>, String> {
        endpoint::process_entry(pid)
    }
    fn wait_service_process_end(&self, pid: u32, stop: &super::StopSignal) -> Result<bool, String> {
        endpoint::wait_service_process_end(pid, stop)
    }
    fn new_session(&self, command: &mut std::process::Command) -> Result<(), String> {
        endpoint::new_session(command)
    }
    fn exit_status(&self, status: std::process::ExitStatus) -> Result<String, String> {
        endpoint::exit_status(status)
    }
    fn child_image_supplier(&self, pid: u32) -> Result<Option<ImageSupplier>, String> {
        image::image_supplier(pid).map(Some)
    }
    fn take_image_section(
        &self,
        supplier: &ImageSupplier,
        handle: u64,
        width: u32,
        height: u32,
    ) -> Result<TransferImage, super::ImageRefusal> {
        image::take_image_section(supplier, handle, width, height)
    }
    fn new_process_group(&self, command: &mut std::process::Command) -> Result<(), String> {
        child_process::new_process_group(command);
        Ok(())
    }
    fn join_process_group(&self, child: &std::process::Child) -> Result<(), String> {
        child_process::join_process_group(child)
    }
    fn spawn_program(
        &self,
        program: super::ProgramStart<'_>,
    ) -> Result<super::StartedProgram, String> {
        child_process::spawn_program(program)
    }
    fn exit_signal(&self, _status: std::process::ExitStatus) -> Option<i32> {
        // Windows has no signals: every process ends with an exit code.
        None
    }
    fn end_process_group(&self, pid: u32) -> Result<(), String> {
        child_process::end_process_group(pid)
    }
    fn terminate_process_group(&self, pid: u32) -> Result<(), String> {
        child_process::terminate_process_group(pid)
    }
    fn exited_by_termination(&self, _status: std::process::ExitStatus) -> bool {
        // Windows has no terminate signal, and a process that the termination asked to end exits with the code that it chooses.
        false
    }
    fn wait_process_exit(&self, pid: u32) -> Result<(), String> {
        child_process::wait_process_exit(pid)
    }
    fn exit_output(
        &self,
        output: super::OutputPipe,
    ) -> Result<(Box<dyn std::io::Read + Send>, super::OutputEnd), String> {
        let handle = match output {
            super::OutputPipe::Stdout(pipe) => std::os::windows::io::OwnedHandle::from(pipe),
            super::OutputPipe::Stderr(pipe) => std::os::windows::io::OwnedHandle::from(pipe),
        };
        let (reads, end) = child_process::exit_output(handle)?;
        Ok((Box::new(reads), Box::new(move || end.end())))
    }
}
