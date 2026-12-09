//! The background of the document regions (docs/spec/native-surfaces.md#document-regions-on-windows): WebView2 with windowed hosting
//! has no filter of its content, so while a dialog is open a region shows a blurred still of its content in an opaque child window of
//! its document window, above its web view, which is hidden while the still shows (`shown_with` of document.rs says why). The still is a PNG of `CapturePreview`, blurred with three box blurs of the width that
//! W3C Filter Effects gives for a Gaussian blur of 3 CSS pixels times the zoom times the DPI scale, as Linux blurs its regions
//! (packages/native/src/platform/linux/document_blur.c). Call these functions on the UI thread.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::OnceLock;

use ::windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use ::windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, InvalidateRect,
    PAINTSTRUCT, SRCCOPY, StretchDIBits,
};
use ::windows::Win32::System::Com::StructuredStorage::{
    CreateStreamOnHGlobal, GetHGlobalFromStream,
};
use ::windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, GetClientRect, HWND_TOP,
    RegisterClassExW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, WINDOW_EX_STYLE, WM_ERASEBKGND,
    WM_NCDESTROY, WM_PAINT, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
};
use ::windows::core::{PCWSTR, w};
use webview2_com::CapturePreviewCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;

use super::super::Handle;
use super::application_log::log_error;
use super::ui_thread::error;
use super::{Region, core_of, hwnd, region_of, show_web_view};

/// The class of the window that shows the still of a region.
const CLASS: PCWSTR = w!("soksak-document-blur");

/// A still of a region: premultiplied BGRA rows of width pixels, top row first.
pub(super) struct Still {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) pixels: Vec<u8>,
}

thread_local! {
    /// The stills that the blur windows show, by blur window.
    static STILLS: RefCell<HashMap<isize, Still>> = RefCell::default();
}

/// The standard deviation in device pixels of the blur of a region: 3 CSS pixels times its zoom (none is 1) times the scale of dpi.
pub(super) fn blur_deviation(zoom: Option<f64>, dpi: u32) -> f64 {
    3.0 * zoom.unwrap_or(1.0) * f64::from(dpi) / 96.0
}

/// The width of each of the three box blurs that W3C Filter Effects gives for a Gaussian blur of deviation, 0 for none.
pub(super) fn blur_box_width(deviation: f64) -> usize {
    (deviation * 3.0 * (2.0 * std::f64::consts::PI).sqrt() / 4.0 + 0.5)
        .floor()
        .max(0.0) as usize
}

/// Blurs lines of length pixels each: the pixel at of a line is at start + at * step, and line index starts at index * stride. Each
/// output pixel is the mean of the box of width pixels around it, which stops at the edges of the image.
fn box_blur(
    pixels: &mut [u8],
    lines: usize,
    length: usize,
    step: usize,
    stride: usize,
    width: usize,
    line: &mut [u8],
) {
    let before = width / 2;
    let after = width - before - 1;
    for index in 0..lines {
        let start = index * stride;
        for at in 0..length {
            line[at * 4..at * 4 + 4]
                .copy_from_slice(&pixels[start + at * step..start + at * step + 4]);
        }
        for channel in 0..4 {
            let mut sum = 0u32;
            let mut count = 0u32;
            for at in 0..=after.min(length - 1) {
                sum += u32::from(line[at * 4 + channel]);
                count += 1;
            }
            for at in 0..length {
                pixels[start + at * step + channel] = ((sum + count / 2) / count) as u8;
                let enter = at + after + 1;
                if enter < length {
                    sum += u32::from(line[enter * 4 + channel]);
                    count += 1;
                }
                if at >= before {
                    sum -= u32::from(line[(at - before) * 4 + channel]);
                    count -= 1;
                }
            }
        }
    }
}

/// Blurs the BGRA pixels of an image of width × height with three box blurs of the rows and the columns for deviation.
pub(super) fn blur_pixels(pixels: &mut [u8], width: usize, height: usize, deviation: f64) {
    let width_of_box = blur_box_width(deviation);
    if width_of_box < 1 || width < 1 || height < 1 {
        return;
    }
    let mut line = vec![0u8; width.max(height) * 4];
    for _ in 0..3 {
        box_blur(pixels, height, width, 4, width * 4, width_of_box, &mut line);
        box_blur(pixels, width, height, width * 4, 4, width_of_box, &mut line);
    }
}

/// Premultiplies an 8-bit channel by an 8-bit alpha, rounded.
fn premultiply(channel: u8, alpha: u8) -> u8 {
    ((u32::from(channel) * u32::from(alpha) + 127) / 255) as u8
}

/// Decodes encoded into a still of premultiplied BGRA rows.
pub(super) fn still_of_png(encoded: &[u8]) -> Result<Still, String> {
    let mut decoder = png::Decoder::new(Cursor::new(encoded));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|e| error("document still", e))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "document still: the image is too large".to_string())?;
    let mut decoded = vec![0u8; size];
    let info = reader
        .next_frame(&mut decoded)
        .map_err(|e| error("document still", e))?;
    let (width, height) = (info.width as usize, info.height as usize);
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => {
            return Err("document still: an indexed image was not expanded".into());
        }
    };
    let mut pixels = Vec::with_capacity(width * height * 4);
    for row in decoded.chunks(info.line_size).take(height) {
        for pixel in row[..width * channels].chunks(channels) {
            let (red, green, blue, alpha) = match pixel {
                [gray] => (*gray, *gray, *gray, 255),
                [gray, alpha] => (*gray, *gray, *gray, *alpha),
                [red, green, blue] => (*red, *green, *blue, 255),
                [red, green, blue, alpha] => (*red, *green, *blue, *alpha),
                _ => unreachable!("chunks of the channel count"),
            };
            pixels.extend_from_slice(&[
                premultiply(blue, alpha),
                premultiply(green, alpha),
                premultiply(red, alpha),
                alpha,
            ]);
        }
    }
    Ok(Still {
        width,
        height,
        pixels,
    })
}

/// Registers the class of the blur windows once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("document background module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(blur_procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error(
                    "document background class",
                    ::windows::core::Error::from_thread(),
                ));
            }
            Ok(())
        })
        .clone()
}

/// The window procedure of a blur window: it paints its still stretched to its client area, erases nothing, since the still covers
/// the whole area, and forgets its still with its window.
unsafe extern "system" fn blur_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let context = unsafe { BeginPaint(window, &mut paint) };
            let mut client = RECT::default();
            if !context.is_invalid() && unsafe { GetClientRect(window, &mut client) }.is_ok() {
                STILLS.with(|stills| {
                    let stills = stills.borrow();
                    let Some(still) = stills.get(&(window.0 as isize)) else {
                        return;
                    };
                    if still.pixels.is_empty() {
                        return;
                    }
                    let info = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: still.width as i32,
                            // A negative height makes the rows run from the top down.
                            biHeight: -(still.height as i32),
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    // default: StretchDIBits answers the count of the lines that it drew and 0 for a failure, which leaves the area
                    // unpainted until the next still; a window procedure has no caller to tell.
                    let _lines = unsafe {
                        StretchDIBits(
                            context,
                            0,
                            0,
                            client.right,
                            client.bottom,
                            0,
                            0,
                            still.width as i32,
                            still.height as i32,
                            Some(still.pixels.as_ptr().cast()),
                            &info,
                            DIB_RGB_COLORS,
                            SRCCOPY,
                        )
                    };
                });
            }
            let _ended = unsafe { EndPaint(window, &paint) };
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            STILLS.with(|stills| stills.borrow_mut().remove(&(window.0 as isize)));
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The blur window of the document window document, none when it shows none.
pub(super) fn blur_window(document: HWND) -> Option<HWND> {
    unsafe { FindWindowExW(Some(document), None, CLASS, PCWSTR::null()) }.ok()
}

/// Places blur above every other child of document over its client area, shown, and paints it again.
fn fit_blur(document: HWND, blur: HWND) -> Result<(), String> {
    let mut client = RECT::default();
    unsafe { GetClientRect(document, &mut client) }
        .map_err(|e| error("document background area", e))?;
    unsafe {
        SetWindowPos(
            blur,
            Some(HWND_TOP),
            0,
            0,
            client.right,
            client.bottom,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
    }
    .map_err(|e| error("document background placement", e))?;
    // default: InvalidateRect of a window of this thread with no rectangle fails only for a destroyed window, which SetWindowPos
    // above refused.
    let _invalidated = unsafe { InvalidateRect(Some(blur), None, false) };
    // The marker of a diagnostic build stays above the still.
    #[cfg(feature = "diagnostics")]
    super::marker::raise(document)?;
    Ok(())
}

/// Shows still in the blur window of document, which it creates above every other child of document and over its client area, and
/// hides its web view; a region whose background is not enabled shows nothing.
pub(super) fn show_still(document: Handle, still: Still) -> Result<(), String> {
    let region = region_of(document, "document background")?;
    if !region.blurred.get() {
        return Ok(());
    }
    let window = hwnd(document);
    let blur = match blur_window(window) {
        Some(blur) => blur,
        None => {
            register_class()?;
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("document background module", e))?;
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    CLASS,
                    PCWSTR::null(),
                    WS_CHILD | WS_CLIPSIBLINGS,
                    0,
                    0,
                    0,
                    0,
                    Some(window),
                    None,
                    Some(instance.into()),
                    None,
                )
            }
            .map_err(|e| error("document background window", e))?
        }
    };
    STILLS.with(|stills| stills.borrow_mut().insert(blur.0 as isize, still));
    fit_blur(window, blur)?;
    region.stilled.set(true);
    let controller = region.controller.borrow().clone();
    match controller {
        Some(controller) => show_web_view(document, &region, &controller),
        None => Ok(()),
    }
}

/// The bytes written to stream, an IStream on a global memory object.
fn stream_bytes(stream: &IStream) -> Result<Vec<u8>, String> {
    let mut stat = STATSTG::default();
    unsafe { stream.Stat(&mut stat, STATFLAG_NONAME) }
        .map_err(|e| error("document still size", e))?;
    let global: HGLOBAL =
        unsafe { GetHGlobalFromStream(stream) }.map_err(|e| error("document still memory", e))?;
    let address = unsafe { GlobalLock(global) };
    if address.is_null() {
        return Err(error(
            "document still memory",
            ::windows::core::Error::from_thread(),
        ));
    }
    let length = usize::try_from(stat.cbSize)
        .map_err(|_| "document still: the image is too large".to_string())?;
    let encoded =
        unsafe { std::slice::from_raw_parts(address.cast::<u8>().cast_const(), length) }.to_vec();
    // default: GlobalUnlock reports the last unlock as an error with NO_ERROR, which is not a failure.
    let _unlocked = unsafe { GlobalUnlock(global) };
    Ok(encoded)
}

/// Takes a new still of document when its background is enabled, its controller arrived and no still covers it yet: the web view
/// under a still is hidden and renders nothing to capture, so a still stays until the disabling and is stretched to a new size. A still
/// that arrives after a later capture, or after the disabling, is dropped.
pub(super) fn capture(document: Handle, region: &Region) -> Result<(), String> {
    if !region.blurred.get() || region.stilled.get() {
        return Ok(());
    }
    let Some(core) = core_of(region)? else {
        return Ok(());
    };
    let count = region.capture.get() + 1;
    region.capture.set(count);
    let zoom = region.zoom.get();
    let stream = unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) }
        .map_err(|e| error("document still stream", e))?;
    let held = stream.clone();
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
        let Ok(region) = region_of(document, "document background") else {
            return Ok(());
        };
        if !region.blurred.get() || region.capture.get() != count {
            return Ok(());
        }
        let shown = result
            .map_err(|e| error("document still", e))
            .and_then(|()| stream_bytes(&held))
            .and_then(|encoded| still_of_png(&encoded))
            .and_then(|mut still| {
                let dpi = unsafe { GetDpiForWindow(hwnd(document)) };
                let deviation = blur_deviation(zoom, dpi);
                blur_pixels(&mut still.pixels, still.width, still.height, deviation);
                show_still(document, still)
            });
        if let Err(failure) = shown {
            log_error("document region", failure);
        }
        Ok(())
    }));
    unsafe {
        core.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        )
    }
    .map_err(|e| error("document still", e))
}

/// Fits the blur window of document to its new size, which stretches its still, and takes a still of the new size when none arrived
/// yet.
pub(super) fn refresh(document: Handle, region: &Region) -> Result<(), String> {
    let window = hwnd(document);
    if let Some(blur) = blur_window(window) {
        fit_blur(window, blur)?;
    }
    capture(document, region)
}

/// Enables or disables the background of document: enabling takes a still, disabling shows the web view again, destroys the blur
/// window and drops a still that is still on its way.
pub fn set_document_background(document: Handle, enabled: bool) -> Result<(), String> {
    let region = region_of(document, "document background")?;
    region.blurred.set(enabled);
    region.capture.set(region.capture.get() + 1);
    if enabled {
        return capture(document, &region);
    }
    if region.stilled.replace(false) {
        let controller = region.controller.borrow().clone();
        if let Some(controller) = controller {
            show_web_view(document, &region, &controller)?;
        }
    }
    match blur_window(hwnd(document)) {
        Some(blur) => {
            unsafe { DestroyWindow(blur) }.map_err(|e| error("document background removal", e))
        }
        None => Ok(()),
    }
}
