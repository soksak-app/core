//! The document regions and the views of the surfaces, the core root and the view import map of the native view handler
//! (host_api_document.h). The library runs each operation on the main thread and answers through the callbacks of
//! callback_handlers.rs with the context of the call. The capture of a region, the covered drawing and the viewport marker are not
//! implemented on Linux (unsupported.rs).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::rc::Rc;
use std::sync::OnceLock;

use super::super::{CoreRootResolver, DocumentOptions, Handle, Insets};
use crate::application_log::log_error;

unsafe extern "C" {
    fn coreRootSet(context: usize);
    fn coreRootBufferCreate(length: usize) -> *mut c_void;
    fn main_sp_view_import_map_set(map: *const c_char);
    fn documentCreate(
        surface: *mut c_void,
        store: *const c_char,
        package: *const c_char,
        plugin: *const c_char,
        label: *const c_char,
        channel: *const c_char,
        shares_process: bool,
        context: usize,
    ) -> *mut c_void;
    fn main_sp_document_last_error() -> *const c_char;
    fn documentSetMessage(document: *mut c_void, context: usize);
    fn documentSetStream(document: *mut c_void, context: usize);
    fn documentSetEvent(document: *mut c_void, context: usize);
    fn documentSetViewMessage(document: *mut c_void, context: usize);
    fn documentSetViewEnded(document: *mut c_void, context: usize);
    fn documentSetViewResponsiveness(document: *mut c_void, context: usize);
    fn documentAddScript(document: *mut c_void, source: *const c_char);
    fn documentQuery(document: *mut c_void, context: usize);
    fn documentBoxes(
        document: *mut c_void,
        selector: *const c_char,
        properties: *const c_char,
        context: usize,
    );
    fn documentCapture(
        document: *mut c_void,
        options: *const c_char,
        path: *const c_char,
        context: usize,
    );
    fn documentBinaryTake(
        document: *mut c_void,
        id: *const c_char,
        bytes: *mut *mut c_void,
        length: *mut usize,
    ) -> *const c_char;
    fn documentBinaryPut(
        document: *mut c_void,
        bytes: *const c_void,
        length: usize,
        content_type: *const c_char,
        id: *mut c_char,
    ) -> *mut c_char;
    fn main_sp_document_load(document: *mut c_void, url: *const c_char) -> bool;
    fn main_sp_document_zoom(document: *mut c_void, zoom: f64) -> bool;
    fn main_sp_document_go(document: *mut c_void, action: i32, offset: i32) -> bool;
    fn main_sp_document_stream_on(document: *mut c_void, stream: *const c_char, on: bool) -> bool;
    fn main_sp_document_stream_ack(document: *mut c_void, seq: u64) -> bool;
    fn main_sp_document_post(document: *mut c_void, json: *const c_char) -> bool;
    fn main_sp_document_place(
        document: *mut c_void,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        visible: bool,
    );
    fn main_sp_document_background(document: *mut c_void, enabled: bool);
    fn main_sp_document_appearance(document: *mut c_void, dark: bool);
    fn main_sp_document_close(document: *mut c_void);
    fn main_sp_document_interaction_state(document: *mut c_void) -> *mut c_char;
    fn main_sp_document_restore(document: *mut c_void, state: *const c_char) -> *const c_char;
    fn strdup(text: *const c_char) -> *mut c_char;
    fn free(pointer: *mut c_void);
    #[cfg(feature = "diagnostics")]
    fn main_sp_document_draw_covered(window: usize, draw: bool) -> bool;
    #[cfg(feature = "diagnostics")]
    fn main_sp_document_viewport_marker(
        document: *mut c_void,
        enabled: bool,
        rgb3: *mut u8,
        border_width: *mut f64,
        error: *mut *mut c_char,
    ) -> bool;
}

/// The state receiver of each document handle, the receivers of its messages, streams and events, and the receivers of the view
/// messages, the end and the responsiveness of a view. The tables belong to the thread that creates and closes the regions, and the
/// library calls each receiver through the pointer that the call passed on the main thread (native.rs). Each invocation retains its
/// callback, so a close during the call does not release the executing closure.
struct Receiver(Rc<dyn Fn(String)>);
struct EventReceiver(Rc<dyn Fn(String) + Send>);
struct EndedReceiver(Rc<dyn Fn() + Send>);
struct ResponsivenessReceiver(Rc<dyn Fn(bool) + Send>);

thread_local! {
    static RECEIVERS: RefCell<HashMap<Handle, *mut Receiver>> = RefCell::new(HashMap::new());
    static EVENTS: RefCell<HashMap<Handle, *mut EventReceiver>> = RefCell::new(HashMap::new());
    static MESSAGES: RefCell<HashMap<Handle, *mut EventReceiver>> = RefCell::new(HashMap::new());
    static STREAMS: RefCell<HashMap<Handle, *mut EventReceiver>> = RefCell::new(HashMap::new());
    static VIEW_MESSAGES: RefCell<HashMap<Handle, *mut EventReceiver>> = RefCell::new(HashMap::new());
    static VIEW_ENDS: RefCell<HashMap<Handle, *mut EndedReceiver>> = RefCell::new(HashMap::new());
    static VIEW_RESPONSIVENESS: RefCell<HashMap<Handle, *mut ResponsivenessReceiver>> =
        RefCell::new(HashMap::new());
}

/// The text of a callback, which the library holds during the call.
fn text_of(value: *mut c_char) -> String {
    // SAFETY: the library passes a NUL-terminated text that lives during the call.
    unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned()
}

/// The callback document_changed: delivers the state of a region to its receiver.
pub extern "C" fn changed(context: usize, state: *mut c_char) {
    // SAFETY: the context is a receiver of create that close has not released, because the library calls no callback after close.
    let receiver = unsafe { &*(context as *const Receiver) };
    let callback = receiver.0.clone();
    callback(text_of(state));
}

/// The callback document_message, document_stream, document_event and view_message: delivers a message of a region or a view to its
/// receiver.
pub extern "C" fn event(context: usize, value: *mut c_char) {
    // SAFETY: the context is a receiver that close has not released, because the library calls no callback after close.
    let receiver = unsafe { &*(context as *const EventReceiver) };
    let callback = receiver.0.clone();
    callback(text_of(value));
}

/// The callback view_ended: tells the receiver of a view that the WebContent process of the view ended.
pub extern "C" fn ended(context: usize) {
    // SAFETY: the context is a receiver that close has not released, because the library calls no callback after close.
    let receiver = unsafe { &*(context as *const EndedReceiver) };
    let callback = receiver.0.clone();
    callback();
}

/// The callback view_responsiveness: delivers a responsiveness notice of a view to its receiver.
pub extern "C" fn responsiveness(context: usize, responsive: bool) {
    // SAFETY: the context is a receiver that close has not released, because the library calls no callback after close.
    let receiver = unsafe { &*(context as *const ResponsivenessReceiver) };
    let callback = receiver.0.clone();
    callback(responsive);
}

/// The receiver of one reply of a query, a box query or a capture. The library answers each call once.
struct ReplyReceiver(Box<dyn FnOnce(String) + Send>);

/// The callback document_queried, document_boxed and document_captured: delivers the one reply of a call.
pub extern "C" fn replied(context: usize, value: *mut c_char) {
    // SAFETY: the context is the receiver that the call passed with Box::into_raw, and the library answers each call once.
    let receiver = unsafe { Box::from_raw(context as *mut ReplyReceiver) };
    (receiver.0)(text_of(value));
}

/// Creates a hidden document region in the surface, or a view when the options carry a view channel.
pub fn create(
    surface: Handle,
    options: DocumentOptions<'_>,
    receive: Box<dyn Fn(String)>,
) -> Result<Handle, String> {
    let store = CString::new(options.directory).map_err(|e| e.to_string())?;
    let folder = CString::new(options.folder).map_err(|e| e.to_string())?;
    let plugin = CString::new(options.plugin).map_err(|e| e.to_string())?;
    let label = CString::new(options.label).map_err(|e| e.to_string())?;
    let channel = options
        .channel
        .map(CString::new)
        .transpose()
        .map_err(|e| e.to_string())?;
    let receiver = Box::into_raw(Box::new(Receiver(receive.into())));
    // SAFETY: the texts live during the call, which copies them, and the library keeps the receiver until close.
    let document = unsafe {
        documentCreate(
            surface as *mut c_void,
            store.as_ptr(),
            folder.as_ptr(),
            plugin.as_ptr(),
            label.as_ptr(),
            channel
                .as_ref()
                .map_or(std::ptr::null(), |text| text.as_ptr()),
            options.shares_process,
            receiver as usize,
        )
    };
    if document.is_null() {
        // SAFETY: the library keeps no receiver of a region that it did not create.
        drop(unsafe { Box::from_raw(receiver) });
        return Err(creation_error(
            "cannot create a document view in this surface",
        ));
    }
    let handle = document as Handle;
    RECEIVERS.with(|all| all.borrow_mut().insert(handle, receiver));
    Ok(handle)
}

/// The message of a native creation that returned no handle, followed by the native cause. Every failure of the native creation
/// states its cause, so an empty cause is reported as missing rather than left out.
fn creation_error(message: &str) -> String {
    // SAFETY: the library returns a static text.
    let cause = unsafe { CStr::from_ptr(main_sp_document_last_error()) }.to_string_lossy();
    if cause.is_empty() {
        format!("{message}: {MISSING_NATIVE_CAUSE}")
    } else {
        format!("{message}: {cause}")
    }
}

/// The cause that an error states when the native layer failed a creation without a cause.
const MISSING_NATIVE_CAUSE: &str = "the native layer stated no cause";

/// Asks the region for its media, capture and form state; reply receives the JSON reply of native once.
pub fn query(document: Handle, reply: Box<dyn FnOnce(String) + Send>) {
    let receiver = Box::into_raw(Box::new(ReplyReceiver(reply)));
    // SAFETY: the library answers the context once through document_queried.
    unsafe { documentQuery(document as *mut c_void, receiver as usize) };
}

/// Measures the elements of the region that match the selector with the named CSS properties; reply receives the JSON reply of
/// native once. Native reads the selector and the properties before the call returns, so the C strings live only for the call.
pub fn boxes(
    document: Handle,
    selector: &str,
    properties: &str,
    reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    let selector = CString::new(selector)
        .map_err(|_| "selector must not contain a NUL character".to_string())?;
    let properties = CString::new(properties)
        .map_err(|_| "properties must not contain a NUL character".to_string())?;
    let receiver = Box::into_raw(Box::new(ReplyReceiver(reply)));
    // SAFETY: the texts live during the call, which copies them, and the library answers the context once through document_boxed.
    unsafe {
        documentBoxes(
            document as *mut c_void,
            selector.as_ptr(),
            properties.as_ptr(),
            receiver as usize,
        )
    };
    Ok(())
}

/// Writes the capture of the region as a PNG file at path, with options the JSON object of the capture options; reply receives the
/// JSON reply of native once, as {path}, {frames, count} or {error}. Native reads the options and copies the path before the call
/// returns, so the C strings live only for the call.
pub fn capture(
    document: Handle,
    options: &str,
    path: &str,
    reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    let options = CString::new(options)
        .map_err(|_| "options must not contain a NUL character".to_string())?;
    let path =
        CString::new(path).map_err(|_| "path must not contain a NUL character".to_string())?;
    let receiver = Box::into_raw(Box::new(ReplyReceiver(reply)));
    // SAFETY: the texts live during the call, which reads them, and the library answers the context once through
    // document_captured.
    unsafe {
        documentCapture(
            document as *mut c_void,
            options.as_ptr(),
            path.as_ptr(),
            receiver as usize,
        )
    };
    Ok(())
}

/// The session state of the region as base64, empty when the region has loaded nothing, or None for a closed region.
pub fn interaction_state(document: Handle) -> Option<String> {
    // SAFETY: the library returns NULL or a text that the caller frees.
    let state = unsafe { main_sp_document_interaction_state(document as *mut c_void) };
    if state.is_null() {
        return None;
    }
    let text = text_of(state);
    // SAFETY: the text was allocated by the library with malloc and is freed once.
    unsafe { free(state.cast()) };
    Some(text)
}

/// Restores the base64 session state into a region that has loaded nothing; the error is the refusal of native.
pub fn restore(document: Handle, state: &str) -> Result<(), String> {
    let state = CString::new(state).map_err(|e| e.to_string())?;
    // SAFETY: the text lives during the call, and the library returns NULL or a static text.
    let refusal = unsafe { main_sp_document_restore(document as *mut c_void, state.as_ptr()) };
    if refusal.is_null() {
        return Ok(());
    }
    // SAFETY: the refusal is a static NUL-terminated text.
    Err(unsafe { CStr::from_ptr(refusal) }
        .to_string_lossy()
        .into_owned())
}

/// Opens an http, https, file or soksak address; returns false for another address.
pub fn load(document: Handle, url: &str) -> Result<bool, String> {
    let url = CString::new(url).map_err(|e| e.to_string())?;
    // SAFETY: the text lives during the call.
    Ok(unsafe { main_sp_document_load(document as *mut c_void, url.as_ptr()) })
}

/// Sets the page zoom of the document. It is false when the value is not a finite positive number.
pub fn zoom(document: Handle, zoom: f64) -> bool {
    // SAFETY: the library refuses the handle of a closed region with an error record.
    unsafe { main_sp_document_zoom(document as *mut c_void, zoom) }
}

/// Receives the native events of the region.
pub fn set_event(document: Handle, receive: Box<dyn Fn(String) + Send>) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(EventReceiver(receive.into())));
    // SAFETY: the library keeps the receiver until close.
    unsafe { documentSetEvent(document as *mut c_void, receiver as usize) };
    replace(&EVENTS, document, receiver);
    Ok(())
}

/// Receives the messages of plugin documents as {"message": value} or {"error": reason}.
pub fn set_message(document: Handle, receive: Box<dyn Fn(String) + Send>) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(EventReceiver(receive.into())));
    // SAFETY: the library keeps the receiver until close.
    unsafe { documentSetMessage(document as *mut c_void, receiver as usize) };
    replace(&MESSAGES, document, receiver);
    Ok(())
}

/// Receives the stream messages of the document as {"stream", "message"}.
pub fn set_stream(document: Handle, receive: Box<dyn Fn(String) + Send>) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(EventReceiver(receive.into())));
    // SAFETY: the library keeps the receiver until close.
    unsafe { documentSetStream(document as *mut c_void, receiver as usize) };
    replace(&STREAMS, document, receiver);
    Ok(())
}

/// Receives the messages of the sok-view handler of a view as {"message": value} or {"error": reason}.
pub fn set_view_message(
    document: Handle,
    receive: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(EventReceiver(receive.into())));
    // SAFETY: the library keeps the receiver until close.
    unsafe { documentSetViewMessage(document as *mut c_void, receiver as usize) };
    replace(&VIEW_MESSAGES, document, receiver);
    Ok(())
}

/// Receives the end of the WebContent process of a view.
pub fn set_view_ended(document: Handle, receive: Box<dyn Fn() + Send>) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(EndedReceiver(receive.into())));
    // SAFETY: the library keeps the receiver until close.
    unsafe { documentSetViewEnded(document as *mut c_void, receiver as usize) };
    replace(&VIEW_ENDS, document, receiver);
    Ok(())
}

/// Receives the responsiveness notices of the WebContent process of a view.
pub fn set_view_responsiveness(
    document: Handle,
    receive: Box<dyn Fn(bool) + Send>,
) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(ResponsivenessReceiver(receive.into())));
    // SAFETY: the library keeps the receiver until close.
    unsafe { documentSetViewResponsiveness(document as *mut c_void, receiver as usize) };
    replace(&VIEW_RESPONSIVENESS, document, receiver);
    Ok(())
}

/// Adds a script that runs at document start in the page world of the main frame of the document, for each load from now on. The
/// library copies the source.
pub fn add_document_script(document: Handle, source: &str) -> Result<(), String> {
    let source = CString::new(source)
        .map_err(|error| format!("the document script contains a NUL byte: {error}"))?;
    // SAFETY: the text lives during the call, which copies it.
    unsafe { documentAddScript(document as *mut c_void, source.as_ptr()) };
    Ok(())
}

/// Records the receiver of a document and releases the receiver that it replaces, which the library no longer calls.
fn replace<T>(
    table: &'static std::thread::LocalKey<RefCell<HashMap<Handle, *mut T>>>,
    document: Handle,
    receiver: *mut T,
) {
    if let Some(earlier) = table.with(|all| all.borrow_mut().insert(document, receiver)) {
        // SAFETY: the earlier receiver came from Box::into_raw, and the library replaced it with receiver.
        drop(unsafe { Box::from_raw(earlier) });
    }
}

/// Turns the stream elements or requests on or off. It is false for another stream or a closed document.
pub fn set_stream_on(document: Handle, stream: &str, on: bool) -> Result<bool, String> {
    let stream = CString::new(stream).map_err(|e| e.to_string())?;
    // SAFETY: the text lives during the call.
    Ok(unsafe { main_sp_document_stream_on(document as *mut c_void, stream.as_ptr(), on) })
}

/// Acknowledges the element snapshot seq. It is false for a seq that native has not sent.
pub fn ack_stream(document: Handle, seq: u64) -> bool {
    // SAFETY: the library refuses the handle of a closed region with an error record.
    unsafe { main_sp_document_stream_ack(document as *mut c_void, seq) }
}

/// Posts the JSON value json to the committed plugin document; false when there is none.
pub fn post(document: Handle, json: &str) -> Result<bool, String> {
    let json = CString::new(json).map_err(|e| e.to_string())?;
    // SAFETY: the text lives during the call.
    Ok(unsafe { main_sp_document_post(document as *mut c_void, json.as_ptr()) })
}

/// Runs back 0, forward 1, reload 2, stop 3 and the history entry 4, and returns whether it ran.
pub fn go(document: Handle, action: i32, offset: i32) -> bool {
    // SAFETY: the library refuses the handle of a closed region with an error record.
    unsafe { main_sp_document_go(document as *mut c_void, action, offset) }
}

/// Sets the document region with the CSS pixel insets of the native plane of its surface.
pub fn place(document: Handle, insets: Insets, visible: bool) {
    // SAFETY: the library refuses the handle of a closed region with an error record.
    unsafe {
        main_sp_document_place(
            document as *mut c_void,
            insets.left,
            insets.top,
            insets.right,
            insets.bottom,
            visible,
        )
    }
}

/// Blurs the document while a dialog is open.
pub fn background(document: Handle, enabled: bool) {
    // SAFETY: the library refuses the handle of a closed region with an error record.
    unsafe { main_sp_document_background(document as *mut c_void, enabled) }
}

/// Sets the appearance that the document uses.
pub fn appearance(document: Handle, dark: bool) {
    // SAFETY: the library refuses the handle of a closed region with an error record.
    unsafe { main_sp_document_appearance(document as *mut c_void, dark) }
}

/// Makes the document regions of the window show their documents while the window is covered, or ends that
/// (docs/spec/native-surfaces.md#document-regions). The library writes the reason of a refusal to the application log.
#[cfg(feature = "diagnostics")]
pub fn draw_covered(window: Handle, draw: bool) -> Result<(), String> {
    // SAFETY: the library checks on the main thread that the handle names a GtkWindow.
    if unsafe { main_sp_document_draw_covered(window, draw) } {
        Ok(())
    } else {
        Err("the covered drawing names no window: the application log states the reason".into())
    }
}

/// Starts or stops the cyan border that the web view of the document region draws inside its bounds.
#[cfg(feature = "diagnostics")]
pub fn viewport_marker(
    document: Option<Handle>,
    enabled: bool,
) -> Result<super::super::DocumentViewportMarker, String> {
    let document = document.map_or(std::ptr::null_mut(), |handle| handle as *mut c_void);
    let mut color = [0_u8; 3];
    let mut border_width_pt = 0.0;
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the library checks the handle against its open regions on the main thread and writes the outputs during the call.
    let succeeded = unsafe {
        main_sp_document_viewport_marker(
            document,
            enabled,
            color.as_mut_ptr(),
            &mut border_width_pt,
            &mut error,
        )
    };
    if !error.is_null() {
        // SAFETY: the library returns a NUL-terminated text that malloc allocated, which the caller frees once.
        let message = unsafe { CStr::from_ptr(error) }.to_bytes().to_vec();
        unsafe { free(error.cast()) };
        let message = String::from_utf8(message)
            .map_err(|invalid| format!("document viewport marker error is not UTF-8: {invalid}"))?;
        return Err(format!("document viewport marker failed: {message}"));
    }
    if !succeeded {
        return Err("document viewport marker failed without a native error".into());
    }
    if !border_width_pt.is_finite() || border_width_pt <= 0.0 {
        return Err(format!(
            "document viewport marker returned an invalid border width: {border_width_pt}"
        ));
    }
    Ok(super::super::DocumentViewportMarker {
        enabled,
        color,
        border_width_pt,
    })
}

/// Removes the document region and releases its receivers.
pub fn close(document: Handle) {
    // SAFETY: the library refuses the handle of a closed region with an error record.
    unsafe { main_sp_document_close(document as *mut c_void) };
    release_receivers(document);
}

fn release_receivers(document: Handle) {
    if let Some(receiver) = RECEIVERS.with(|all| all.borrow_mut().remove(&document)) {
        // SAFETY: the receiver came from Box::into_raw, and the library calls no callback after close.
        drop(unsafe { Box::from_raw(receiver) });
    }
    for table in [&EVENTS, &MESSAGES, &STREAMS, &VIEW_MESSAGES] {
        if let Some(receiver) = table.with(|all| all.borrow_mut().remove(&document)) {
            // SAFETY: as above.
            drop(unsafe { Box::from_raw(receiver) });
        }
    }
    if let Some(receiver) = VIEW_ENDS.with(|all| all.borrow_mut().remove(&document)) {
        // SAFETY: as above.
        drop(unsafe { Box::from_raw(receiver) });
    }
    if let Some(receiver) = VIEW_RESPONSIVENESS.with(|all| all.borrow_mut().remove(&document)) {
        // SAFETY: as above.
        drop(unsafe { Box::from_raw(receiver) });
    }
}

/// Takes the bytes that the binary store of the document keeps under id, and releases the id. The copy that the native layer makes
/// is released here. The error is the text of the native layer.
pub fn take_document_binary(document: Handle, id: &str) -> Result<Vec<u8>, String> {
    let id =
        CString::new(id).map_err(|error| format!("the binary id contains a NUL byte: {error}"))?;
    let mut bytes: *mut c_void = std::ptr::null_mut();
    let mut length: usize = 0;
    // SAFETY: the text lives during the call, and the library writes the out pointers or returns a static text.
    let text = unsafe {
        documentBinaryTake(
            document as *mut c_void,
            id.as_ptr(),
            &mut bytes,
            &mut length,
        )
    };
    if !text.is_null() {
        // SAFETY: the refusal is a static NUL-terminated text.
        return Err(unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned());
    }
    let data = if length == 0 {
        Vec::new()
    } else {
        // SAFETY: the library allocated length bytes at bytes.
        unsafe { std::slice::from_raw_parts(bytes as *const u8, length) }.to_vec()
    };
    // SAFETY: the copy was allocated by the library with malloc and is freed once.
    unsafe { free(bytes) };
    Ok(data)
}

/// Stores bytes with their content type in the binary store of the document under an id that the native layer mints, and returns
/// the id. The error is the text of the native layer, whose copy is released here.
pub fn put_document_binary(
    document: Handle,
    bytes: &[u8],
    content_type: &str,
) -> Result<String, String> {
    let content_type = CString::new(content_type)
        .map_err(|error| format!("the content type contains a NUL byte: {error}"))?;
    let mut id = [0 as c_char; 33];
    // SAFETY: the bytes and the text live during the call, which copies them, and id has room for 32 characters and the NUL.
    let text = unsafe {
        documentBinaryPut(
            document as *mut c_void,
            bytes.as_ptr() as *const c_void,
            bytes.len(),
            content_type.as_ptr(),
            id.as_mut_ptr(),
        )
    };
    if !text.is_null() {
        let error = text_of(text);
        // SAFETY: the refusal was allocated by the library with malloc and is freed once.
        unsafe { free(text.cast()) };
        return Err(error);
    }
    // SAFETY: the library wrote a NUL-terminated id.
    Ok(unsafe { CStr::from_ptr(id.as_ptr()) }
        .to_string_lossy()
        .into_owned())
}

/// The resolver of the core root. The application sets one at its start, and it stays for the process.
static CORE_ROOT: OnceLock<CoreRootResolver> = OnceLock::new();

/// Registers the resolver of the core root; a second registration is refused.
pub fn set_core_root(resolve: CoreRootResolver) -> Result<(), String> {
    CORE_ROOT
        .set(resolve)
        .map_err(|_| "the core root resolver is already set".to_string())?;
    // The callback reads the one resolver of the process, so the context names nothing.
    // SAFETY: the library keeps the context and passes it back to core_root_serve.
    unsafe { coreRootSet(0) };
    Ok(())
}

/// Sets the view import map of the native view handler, which copies the text.
pub fn set_view_import_map(map: &str) -> Result<(), String> {
    let text = CString::new(map)
        .map_err(|error| format!("the view import map holds a NUL byte: {error}"))?;
    // SAFETY: the text lives during the call, which copies it.
    unsafe { main_sp_view_import_map_set(text.as_ptr()) };
    Ok(())
}

/// The callback core_root_serve: answers one request of the core root of a view with the resolver of set_core_root. It copies the
/// file into a core root buffer (coreRootBufferCreate), which the native scheme releases while it sends the file, and gives a
/// copy of the content type that native code frees. It returns false for a path that the resolver does not serve.
pub extern "C" fn core_root_serve(
    _context: usize,
    plugin: *mut c_char,
    path: *mut c_char,
    bytes: *mut *mut c_void,
    length: *mut usize,
    content_type: *mut *mut c_char,
) -> bool {
    let Some(resolver) = CORE_ROOT.get() else {
        log_error(
            "core root",
            "a view requested the core root before the resolver was set",
        );
        return false;
    };
    // SAFETY: the library passes two NUL-terminated texts that it holds during the call.
    let (Ok(plugin), Ok(path)) = (
        unsafe { CStr::from_ptr(plugin) }.to_str(),
        unsafe { CStr::from_ptr(path) }.to_str(),
    ) else {
        log_error("core root", "the request of a view is not UTF-8");
        return false;
    };
    let Some(file) = resolver(plugin, path) else {
        return false;
    };
    let Ok(kind) = CString::new(file.content_type) else {
        log_error("core root", format!("{path}: the content type is not text"));
        return false;
    };
    // SAFETY: kind is a NUL-terminated text.
    let kind_copy = unsafe { strdup(kind.as_ptr()) };
    if kind_copy.is_null() {
        log_error(
            "core root",
            format!("{path}: the content type cannot be copied"),
        );
        return false;
    }
    // The library writes a buffer that it cannot allocate to the application log.
    // SAFETY: the library allocates a buffer of the length.
    let data = unsafe { coreRootBufferCreate(file.data.len()) } as *mut u8;
    if data.is_null() {
        // SAFETY: kind_copy was allocated by strdup and is freed once.
        unsafe { free(kind_copy.cast()) };
        return false;
    }
    // SAFETY: data has the length of the file, and the out pointers are valid for the call.
    unsafe {
        std::ptr::copy_nonoverlapping(file.data.as_ptr(), data, file.data.len());
        *bytes = data.cast();
        *length = file.data.len();
        *content_type = kind_copy;
    }
    true
}

#[cfg(test)]
#[path = "document_test.rs"]
mod tests;
