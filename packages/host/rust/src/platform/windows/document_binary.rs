//! The binary store of a document region on Windows (docs/spec/native-surfaces.md#document-regions-on-windows): the bytes that a
//! document of the plugin of the region uploads and the host puts, under ids that the host mints, with the bounds, the statuses and
//! the texts of Linux (document_binary.c). The scheme handler answers the binary path before it looks up a file: an upload to
//! `/.binary` stores the bytes of its body and answers `{id, length}`, and a download of `soksak://<plugin>/.binary/<id>` and a native
//! take release the id. The sender origin is the `Origin` header of the request, or else the origin of the main document; a request
//! of the resource context `Document` is a navigation, which no document sends. Each refusal of a request answers its status with
//! `{error}` in application/json and writes the reason to the application log.

use std::collections::HashMap;

use ::windows::Win32::System::Com::IStream;
use ::windows::Win32::UI::Shell::SHCreateMemStream;
use ::windows::core::{BOOL, HSTRING};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, ICoreWebView2,
    ICoreWebView2Environment, ICoreWebView2WebResourceRequest,
    ICoreWebView2WebResourceRequestedEventArgs, ICoreWebView2WebResourceResponse,
};

use super::scheme::{SCHEME, response_headers};
use super::{REGIONS, Region, read_text};
use crate::platform::Handle;
use crate::platform::windows::application_log::log_error;

/// The bytes of one put or upload.
pub(super) const PUT_LIMIT: usize = 16 * 1024 * 1024;
/// The bytes of the store of a region.
pub(super) const STORE_LIMIT: usize = 64 * 1024 * 1024;
/// The upload path and the prefix of a download path.
const UPLOAD_PATH: &str = "/.binary";
const DOWNLOAD_PREFIX: &str = "/.binary/";

/// The binary store of a region: the bytes and the content type of each id, and the bytes that it holds.
#[derive(Default)]
pub(super) struct Store {
    entries: HashMap<String, (Vec<u8>, String)>,
    total: usize,
}

impl Store {
    /// Stores bytes with their content type under a new id, 32 lowercase hexadecimal characters of the random source of the system.
    pub(super) fn add(&mut self, bytes: Vec<u8>, kind: &str) -> String {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).expect("the random source of the system gives no bytes");
        let id: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        self.total += bytes.len();
        self.entries.insert(id.clone(), (bytes, kind.to_string()));
        id
    }

    /// The bytes and the content type of id, which the take releases; none for an id that is not stored.
    pub(super) fn take(&mut self, id: &str) -> Option<(Vec<u8>, String)> {
        let entry = self.entries.remove(id)?;
        self.total -= entry.0.len();
        Some(entry)
    }

    /// The bytes that the store holds.
    pub(super) fn total(&self) -> usize {
        self.total
    }
}

/// The refusal of length bytes, named by the operation that brings them (an upload or a put), with its HTTP status, for a store that
/// holds total bytes; none when the store takes them.
pub(super) fn refusal(total: usize, length: usize, operation: &str) -> Option<(u16, String)> {
    if length == 0 {
        return Some((400, format!("the {operation} holds no bytes")));
    }
    if length > PUT_LIMIT {
        return Some((
            413,
            format!("the {operation} is over the limit of {PUT_LIMIT} bytes"),
        ));
    }
    let held = total + length;
    (held > STORE_LIMIT).then(|| {
        (
            413,
            format!(
                "the binary store of the page would hold {held} bytes, over the limit of {STORE_LIMIT} bytes"
            ),
        )
    })
}

/// The body of a refusal: `{"error": reason}`.
pub(super) fn error_body(reason: &str) -> String {
    serde_json::json!({ "error": reason }).to_string()
}

/// The origin of url: its scheme and its authority without user information, or `null` for an address without an authority.
fn origin_of(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return "null".into();
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    if host.is_empty() {
        return "null".into();
    }
    format!("{}://{host}", scheme.to_ascii_lowercase())
}

/// The sender origin of a request: its Origin header, or else the origin of source, the address of the main document; none for a
/// navigation, which no document sends.
pub(super) fn sender_origin(
    origin: Option<&str>,
    source: &str,
    navigation: bool,
) -> Option<String> {
    if navigation {
        return None;
    }
    Some(origin.map_or_else(|| origin_of(source), str::to_string))
}

/// A request of the binary path that the region answers.
#[derive(Debug, PartialEq)]
pub(super) enum Request {
    Upload,
    Download(String),
}

/// The binary request of url for a region of plugin, sent with method by sender (none for a navigation): none for a path that is not
/// the binary path, else the request or its refusal with its status. The host and the sender are checked before the method.
pub(super) fn request(
    plugin: &str,
    url: &str,
    method: &str,
    sender: Option<&str>,
) -> Option<Result<Request, (u16, String)>> {
    let (_, rest) = url.split_once("://")?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let slash = rest.find('/')?;
    let (host, path) = rest.split_at(slash);
    let upload = path == UPLOAD_PATH;
    if !upload && !path.starts_with(DOWNLOAD_PREFIX) {
        return None;
    }
    if plugin.is_empty() || host != plugin {
        return Some(Err((
            403,
            format!("{url} is not a binary path of plugin {plugin}"),
        )));
    }
    let Some(sender) = sender else {
        return Some(Err((
            403,
            format!("{url} is a navigation, not a request of a document of plugin {plugin}"),
        )));
    };
    if sender != format!("{SCHEME}://{plugin}") {
        return Some(Err((
            403,
            format!("{url} is sent by {sender}, not by a document of plugin {plugin}"),
        )));
    }
    if method != if upload { "POST" } else { "GET" } {
        return Some(Err((405, format!("{url} does not take {method}"))));
    }
    Some(Ok(if upload {
        Request::Upload
    } else {
        Request::Download(path[DOWNLOAD_PREFIX.len()..].to_string())
    }))
}

/// The reason phrase of a status of the binary path.
fn phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Payload Too Large",
    }
}

/// A response of environment that holds bytes in a memory stream.
fn respond(
    environment: &ICoreWebView2Environment,
    status: u16,
    kind: &str,
    bytes: &[u8],
) -> ::windows::core::Result<ICoreWebView2WebResourceResponse> {
    let stream = unsafe { SHCreateMemStream(Some(bytes)) };
    unsafe {
        environment.CreateWebResourceResponse(
            stream.as_ref(),
            i32::from(status),
            &HSTRING::from(phrase(status)),
            &HSTRING::from(response_headers(kind, bytes.len() as u64)),
        )
    }
}

/// The refusal of a request: its status with `{error}`, whose reason goes to the application log.
fn refuse(
    environment: &ICoreWebView2Environment,
    status: u16,
    reason: &str,
) -> ::windows::core::Result<ICoreWebView2WebResourceResponse> {
    log_error("document view", reason);
    respond(
        environment,
        status,
        "application/json",
        error_body(reason).as_bytes(),
    )
}

/// The value of the header name of request, none when the request has none.
fn header(request: &ICoreWebView2WebResourceRequest, name: &HSTRING) -> Option<String> {
    let headers = unsafe { request.Headers() }.ok()?;
    let mut contained = BOOL::default();
    unsafe { headers.Contains(name, &mut contained) }.ok()?;
    if !contained.as_bool() {
        return None;
    }
    read_text(|text| unsafe { headers.GetHeader(name, text) }).ok()
}

/// The body of an upload, read up to one byte past the bound of an upload, so an oversized body is refused without a read of all of
/// it; empty for a request without a body stream.
fn body(request: &ICoreWebView2WebResourceRequest) -> Result<Vec<u8>, String> {
    let Ok(stream) = (unsafe { request.Content() }) else {
        return Ok(Vec::new());
    };
    read_stream(&stream)
}

fn read_stream(stream: &IStream) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let mut read = 0u32;
        let result = unsafe {
            stream.Read(
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                Some(&raw mut read),
            )
        };
        if result.is_err() {
            return Err(format!(
                "the request body could not be read: {}",
                ::windows::core::Error::from(result).message()
            ));
        }
        bytes.extend_from_slice(&chunk[..read as usize]);
        if read == 0 || bytes.len() > PUT_LIMIT {
            return Ok(bytes);
        }
    }
}

/// The answer of region to a request of the binary path, none for a request of another path, which the files answer.
pub(super) fn answer(
    environment: &ICoreWebView2Environment,
    region: &Region,
    core: &ICoreWebView2,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
    resource: &ICoreWebView2WebResourceRequest,
    url: &str,
) -> ::windows::core::Result<Option<ICoreWebView2WebResourceResponse>> {
    let method = read_text(|text| unsafe { resource.Method(text) })?;
    let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
    unsafe { args.ResourceContext(&mut context) }?;
    let source = read_text(|text| unsafe { core.Source(text) })?;
    let origin = header(resource, &HSTRING::from("Origin"));
    let sender = sender_origin(
        origin.as_deref(),
        &source,
        context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
    );
    let response = match request(&region.plugin, url, &method, sender.as_deref()) {
        None => return Ok(None),
        Some(Err((status, reason))) => refuse(environment, status, &reason),
        Some(Ok(Request::Upload)) => match body(resource) {
            Err(reason) => refuse(environment, 400, &reason),
            Ok(bytes) => {
                let mut store = region.binaries.borrow_mut();
                match refusal(store.total(), bytes.len(), "upload") {
                    Some((status, reason)) => {
                        drop(store);
                        refuse(environment, status, &reason)
                    }
                    None => {
                        let kind = header(resource, &HSTRING::from("Content-Type"))
                            .unwrap_or_else(|| "application/octet-stream".into());
                        let length = bytes.len();
                        let id = store.add(bytes, &kind);
                        drop(store);
                        let answer = serde_json::json!({ "id": id, "length": length }).to_string();
                        respond(environment, 200, "application/json", answer.as_bytes())
                    }
                }
            }
        },
        Some(Ok(Request::Download(id))) => {
            let taken = region.binaries.borrow_mut().take(&id);
            match taken {
                // The response holds the bytes, so the id is released when the response is given.
                Some((bytes, kind)) => respond(environment, 200, &kind, &bytes),
                None => refuse(environment, 404, &format!("binary id {id} is not stored")),
            }
        }
    };
    response.map(Some)
}

/// The region of document, or the text of Linux for a closed region.
fn open_region(document: Handle) -> Result<std::rc::Rc<Region>, String> {
    REGIONS
        .with(|regions| regions.borrow().get(&document).cloned())
        .ok_or_else(|| "the document region is closed".to_string())
}

/// Takes the bytes that the store of document keeps under id and releases the id.
pub fn take_document_binary(document: Handle, id: &str) -> Result<Vec<u8>, String> {
    let region = open_region(document)?;
    let taken = region.binaries.borrow_mut().take(id);
    taken
        .map(|(bytes, _)| bytes)
        .ok_or_else(|| "the binary id is not stored".to_string())
}

/// Stores bytes with their content type in the store of document under an id that it mints, with the bounds of an upload.
pub fn put_document_binary(
    document: Handle,
    bytes: &[u8],
    content_type: &str,
) -> Result<String, String> {
    let region = open_region(document)?;
    let mut store = region.binaries.borrow_mut();
    if let Some((_, reason)) = refusal(store.total(), bytes.len(), "put") {
        return Err(reason);
    }
    Ok(store.add(bytes.to_vec(), content_type))
}
