//! The soksak scheme of the document regions on Windows (docs/spec/native-surfaces.md#document-regions-on-windows):
//! `soksak://<plugin>/<path>` serves `<path>` from the installed folder of the plugin whose surface owns the region, as on Linux. The
//! environment of every region registers the scheme as secure, with an authority and no other origin that may request it, and each
//! region answers the requests of the scheme in `WebResourceRequested` with a stream of the file, so the host holds no whole copy of it.
//! An address of another plugin, a path with an empty, `.` or `..` segment, a segment with a backslash or a colon, a bad escape and a
//! missing file answer 404 with an error record that names the address. The binary path of the region (document_binary.rs) is answered
//! before a file is looked up.

use std::path::PathBuf;

use ::windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use ::windows::Win32::System::Com::{IStream, STGM_READ, STGM_SHARE_DENY_WRITE};
use ::windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
use ::windows::core::{HSTRING, Interface, w};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, ICoreWebView2, ICoreWebView2_2,
    ICoreWebView2Environment, ICoreWebView2WebResourceResponse,
};
use webview2_com::{
    CoreWebView2CustomSchemeRegistration, CoreWebView2EnvironmentOptions,
    WebResourceRequestedEventHandler,
};

use super::{Region, binary, read_text, region_of};
use crate::platform::Handle;
use crate::platform::windows::application_log::log_error;
use crate::platform::windows::ui_thread::error;

/// The scheme of the plugin documents.
pub(super) const SCHEME: &str = "soksak";

/// The options of the environment of every region: the scheme soksak, secure, so a plugin document is a secure context as on Linux,
/// with an authority, the plugin, and no allowed origin, so a page of another origin cannot request the files of a plugin.
pub(super) fn environment_options() -> CoreWebView2EnvironmentOptions {
    let options = CoreWebView2EnvironmentOptions::default();
    let registration = CoreWebView2CustomSchemeRegistration::new(SCHEME.to_string());
    // SAFETY: the setters write cells of objects that this function owns alone.
    unsafe {
        registration.set_treat_as_secure(true);
        registration.set_has_authority_component(true);
        options.set_scheme_registrations(vec![Some(registration.into())]);
        // A diagnostic build turns off the native window occlusion of Chromium, which no call can turn off for the regions of one
        // window, so the document of a region of a covered window stays visible (docs/spec/native-surfaces.md#document-regions-on-windows,
        // covered drawing).
        #[cfg(feature = "diagnostics")]
        options.set_additional_browser_arguments(OCCLUSION_OFF.to_string());
    }
    options
}

/// The browser argument of the region environments of a diagnostic build.
#[cfg(feature = "diagnostics")]
const OCCLUSION_OFF: &str = "--disable-features=CalculateNativeWinOcclusion";

/// The value of a hexadecimal digit.
fn hex(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).map(|value| value as u8)
}

/// The path with its percent escapes decoded, none for a bad escape, a NUL or a text that is not UTF-8.
fn decoded(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let byte = match bytes[index] {
            b'%' => {
                let high = hex(*bytes.get(index + 1)?)?;
                let low = hex(*bytes.get(index + 2)?)?;
                index += 2;
                high << 4 | low
            }
            byte => byte,
        };
        if byte == 0 {
            return None;
        }
        out.push(byte);
        index += 1;
    }
    String::from_utf8(out).ok()
}

/// The file of `soksak://<plugin>/<path>` below folder, none for an address of another plugin or scheme, a region without a folder or a
/// plugin, and a path with an empty, `.` or `..` segment, a segment with a backslash or a colon, or a bad escape. The query and the
/// fragment are not part of the file.
pub(super) fn plugin_file(folder: &str, plugin: &str, url: &str) -> Option<PathBuf> {
    if folder.is_empty() || plugin.is_empty() {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = rest.split_once('/')?;
    if host != plugin {
        return None;
    }
    let mut file = PathBuf::from(folder);
    for segment in decoded(path)?.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." || segment.contains(['\\', ':'])
        {
            return None;
        }
        file.push(segment);
    }
    Some(file)
}

/// The content type of a plugin file by its extension, the table of Linux; any other extension is application/octet-stream.
pub(super) fn content_type(path: &str) -> &'static str {
    const TYPES: [(&str, &str); 17] = [
        ("html", "text/html"),
        ("js", "text/javascript"),
        ("mjs", "text/javascript"),
        ("css", "text/css"),
        ("json", "application/json"),
        ("wasm", "application/wasm"),
        ("svg", "image/svg+xml"),
        ("png", "image/png"),
        ("jpg", "image/jpeg"),
        ("jpeg", "image/jpeg"),
        ("webp", "image/webp"),
        ("ico", "image/x-icon"),
        ("woff2", "font/woff2"),
        ("woff", "font/woff"),
        ("ttf", "font/ttf"),
        ("otf", "font/otf"),
        ("txt", "text/plain"),
    ];
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    name.rsplit_once('.')
        .and_then(|(_, extension)| {
            TYPES
                .iter()
                .find(|(known, _)| known.eq_ignore_ascii_case(extension))
        })
        .map_or("application/octet-stream", |(_, kind)| kind)
}

/// The headers of a served file.
pub(super) fn response_headers(kind: &str, length: u64) -> String {
    format!("Content-Type: {kind}\r\nContent-Length: {length}")
}

/// The response of region to url: the file of its plugin as a stream of the file, or 404 with an error record.
fn answer(
    environment: &ICoreWebView2Environment,
    region: &Region,
    url: &str,
) -> ::windows::core::Result<ICoreWebView2WebResourceResponse> {
    let opened = plugin_file(&region.folder, &region.plugin, url).and_then(|file| {
        let facts = std::fs::metadata(&file)
            .ok()
            .filter(|facts| facts.is_file())?;
        let stream = unsafe {
            SHCreateStreamOnFileEx(
                &HSTRING::from(file.as_path()),
                STGM_READ.0 | STGM_SHARE_DENY_WRITE.0,
                FILE_ATTRIBUTE_NORMAL.0,
                false,
                None::<&IStream>,
            )
        }
        .ok()?;
        Some((stream, facts.len(), content_type(&file.to_string_lossy())))
    });
    match opened {
        Some((stream, length, kind)) => unsafe {
            environment.CreateWebResourceResponse(
                &stream,
                200,
                w!("OK"),
                &HSTRING::from(response_headers(kind, length)),
            )
        },
        None => {
            log_error("document region", format!("plugin file not found: {url}"));
            unsafe {
                environment.CreateWebResourceResponse(
                    None::<&IStream>,
                    404,
                    w!("Not Found"),
                    w!(""),
                )
            }
        }
    }
}

/// Makes core of document answer the requests of the scheme. The close of the controller ends the subscription.
pub(super) fn serve(document: Handle, core: &ICoreWebView2) -> Result<(), String> {
    unsafe {
        core.AddWebResourceRequestedFilter(w!("soksak://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
    }
    .map_err(|e| error("document scheme filter", e))?;
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
        let (Some(sender), Some(args)) = (sender, args) else {
            return Ok(());
        };
        let Ok(region) = region_of(document, "document scheme") else {
            return Ok(());
        };
        let request = unsafe { args.Request() }?;
        let url = read_text(|text| unsafe { request.Uri(text) })?;
        let environment = unsafe { sender.cast::<ICoreWebView2_2>()?.Environment() }?;
        // The binary path is answered before a file is looked up.
        let response = match binary::answer(&environment, &region, &sender, &args, &request, &url)?
        {
            Some(response) => response,
            None => answer(&environment, &region, &url)?,
        };
        unsafe { args.SetResponse(&response) }
    }));
    let mut token = 0i64;
    unsafe { core.add_WebResourceRequested(&handler, &mut token) }
        .map_err(|e| error("document scheme", e))
}
