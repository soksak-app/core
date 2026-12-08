//! The window numbers and the stills of the diagnostics on Windows (docs/spec/endpoint.md, diagnostics.capture.still). A still is the
//! picture of a window and of the windows that it owns that the desktop window manager composed, with their frames and their child
//! windows (the WebView2), at device-pixel resolution, and without the windows of other applications over them, also while those
//! windows cover them. The module takes it through Windows.Graphics.Capture, the interface of Windows that captures a window as the
//! desktop window manager composes it: a capture item of each window (IGraphicsCaptureItemInterop.CreateForWindow), a free-threaded
//! frame pool and a capture session. The desktop window manager delivers a frame of a window each time it composes a new picture of
//! the window, and the session keeps the newest one: the window shows that frame from its composition until the next frame, so a still
//! that reads the newest frame holds what the window showed at its request. The windows of a still are drawn into one picture in their
//! order on the screen (capture_frame.rs). Windows.Graphics.Capture takes only the windows that the task switcher lists, so a window
//! that another window owns, such as a dialog over it, is drawn by PrintWindow with PW_RENDERFULLCONTENT (framed_window,
//! printed_picture).
//!
//! The capture needs Windows 10 version 2004 (build 19041): CreateForWindow came with version 1903, and from version 2004 the session
//! leaves the pointer out of its frames (IsCursorCaptureEnabled). From Windows 10 build 20348, the version of Windows 11, the session
//! also draws no border around the captured window on the screen (IsBorderRequired); before it the system draws a yellow border around
//! the window on the screen while the session runs, which the frames do not hold.

use std::ffi::c_void;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use ::windows::Foundation::TypedEventHandler;
use ::windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use ::windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use ::windows::Graphics::DirectX::DirectXPixelFormat;
use ::windows::Graphics::SizeInt32;
use ::windows::Win32::Foundation::{
    E_NOINTERFACE, ERROR_INVALID_WINDOW_HANDLE, HMODULE, HWND, RECT, SetLastError, WIN32_ERROR,
};
use ::windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use ::windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use ::windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use ::windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use ::windows::Win32::Graphics::Dxgi::IDXGIDevice;
use ::windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDCW, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GetMonitorInfoW, HBITMAP, HDC, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MONITORINFOEXW, MonitorFromWindow, SelectObject,
};
use ::windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use ::windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use ::windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use ::windows::Win32::UI::ColorSystem::GetICMProfileW;
use ::windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    PW_RENDERFULLCONTENT, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use ::windows::core::{HRESULT, IInspectable, Interface, PCWSTR, PWSTR, w};

use serde_json::json;

use super::capture_frame::{StillImage, StillLayer, compose_still, still_png};
use super::capture_recording::{end_of, forget_still_end, keep_still_end};
use super::ui_thread::error;
use super::window::{exists, on_screen, top_level_windows};
use crate::event_log::Level;
use crate::event_record::emit_native;
use crate::framework::Window;
use crate::platform::Handle;

/// The frames that a pool holds: the newest frame that a source keeps and the frame that the desktop window manager composes next.
const FRAME_POOL_BUFFERS: i32 = 2;

/// The longest chain of owners that a window of a still may have; a longer chain is no chain of this application.
const OWNER_CHAIN_LIMIT: usize = 64;

/// The window of a handle.
fn hwnd(window: Handle) -> HWND {
    HWND(window as *mut c_void)
}

/// Locks a mutex of the capture; a poisoned lock holds the state that the panicking thread left, which the reader judges.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // default: a poisoned lock still holds the state that the panicking thread left, which the reader judges.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The Direct3D 11 device of the frames of a still or of a recording, with its immediate context. The immediate context runs one call
/// at a time, so its mutex guards each use of it.
pub(super) struct CaptureDevice {
    device: ID3D11Device,
    context: Mutex<ID3D11DeviceContext>,
}

impl CaptureDevice {
    /// Creates a hardware device that supports BGRA surfaces, which Windows.Graphics.Capture needs.
    pub(super) fn new() -> Result<Self, String> {
        let mut device = None;
        let mut context = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
        }
        .map_err(|e| error("D3D11CreateDevice", e))?;
        match (device, context) {
            (Some(device), Some(context)) => Ok(Self {
                device,
                context: Mutex::new(context),
            }),
            _ => Err("D3D11CreateDevice answered no device".to_string()),
        }
    }

    /// The Windows Runtime device of the device, which the frame pools take.
    fn runtime(&self) -> Result<IDirect3DDevice, String> {
        runtime_device(&self.device)
    }

    /// Copies the top left width × height pixels of texture, a B8G8R8A8 frame of a capture, through a staging texture that the
    /// processor reads.
    fn read(
        &self,
        texture: &ID3D11Texture2D,
        width: usize,
        height: usize,
    ) -> Result<StillImage, String> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        if desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
            return Err(format!(
                "the frame has the DXGI format {}, not B8G8R8A8_UNORM",
                desc.Format.0
            ));
        }
        let width = width.min(desc.Width as usize);
        let height = height.min(desc.Height as usize);
        if width == 0 || height == 0 {
            return Err(format!("the frame holds no pixel ({width} × {height})"));
        }
        let staging = D3D11_TEXTURE2D_DESC {
            Width: desc.Width,
            Height: desc.Height,
            MipLevels: 1,
            ArraySize: 1,
            Format: desc.Format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let context = lock(&self.context);
        let mut copied = None;
        unsafe {
            self.device
                .CreateTexture2D(&staging, None, Some(&mut copied))
        }
        .map_err(|e| error("ID3D11Device.CreateTexture2D", e))?;
        let copied = copied.ok_or("ID3D11Device.CreateTexture2D answered no texture")?;
        unsafe { context.CopyResource(&copied, texture) };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe { context.Map(&copied, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }
            .map_err(|e| error("ID3D11DeviceContext.Map", e))?;
        let mut pixels = vec![0u8; width * height * 4];
        for row in 0..height {
            // SAFETY: Map gave a readable mapping of desc.Height rows of RowPitch bytes, and width is at most desc.Width pixels.
            let source = unsafe {
                std::slice::from_raw_parts(
                    mapped
                        .pData
                        .cast::<u8>()
                        .add(row * mapped.RowPitch as usize),
                    width * 4,
                )
            };
            pixels[row * width * 4..(row + 1) * width * 4].copy_from_slice(source);
        }
        unsafe { context.Unmap(&copied, 0) };
        Ok(StillImage {
            width,
            height,
            pixels,
        })
    }
}

/// The Windows Runtime device of a Direct3D 11 device.
fn runtime_device(device: &ID3D11Device) -> Result<IDirect3DDevice, String> {
    let dxgi: IDXGIDevice = device.cast().map_err(|e| error("IDXGIDevice", e))?;
    let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }
        .map_err(|e| error("CreateDirect3D11DeviceFromDXGIDevice", e))?;
    inspectable.cast().map_err(|e| error("IDirect3DDevice", e))
}

/// The state of the frames of a source, which the thread of the pool changes: the newest frame, the size that the pool allocates its
/// frames at, the close of the window and the failure of the frames. A still reads the newest frame without the lock of the state
/// (picture), so a frame that a newer one replaces while stills read it waits in retired until the last of them ended.
struct SourceState {
    frame: Option<Direct3D11CaptureFrame>,
    size: SizeInt32,
    closed: bool,
    failure: Option<String>,
    released: bool,
    readers: usize,
    retired: Vec<Direct3D11CaptureFrame>,
}

/// The state of a source with the condition that announces each change of it.
struct SourceFrames {
    state: Mutex<SourceState>,
    changed: Condvar,
    device: ID3D11Device,
    /// The function that when_closed gave, which the close of the window calls once.
    on_closed: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl SourceFrames {
    /// Records that the window of the item closed and calls the function that when_closed gave.
    fn window_closed(&self) {
        {
            let mut state = lock(&self.state);
            state.closed = true;
            self.changed.notify_all();
        }
        let closed = lock(&self.on_closed).take();
        if let Some(closed) = closed {
            closed();
        }
    }

    /// Takes the frames that the pool holds and keeps the newest; the earlier ones go back to the pool. A content size that is not
    /// the size of the pool allocates the frames after it at that size, so they hold the whole window. The pool calls this handler
    /// while it holds the lock of the device, so the handler takes the lock of the state only around its changes of the state and
    /// makes no call to the pool, a frame or the device while it holds it; a still that reads a frame takes the lock of the device
    /// without the lock of the state (picture), so the two locks are never taken in the other order.
    fn arrived(&self, pool: &Direct3D11CaptureFramePool) {
        let size = {
            let state = lock(&self.state);
            if state.released || state.failure.is_some() {
                return;
            }
            state.size
        };
        let newest = Self::newest(pool, &self.device, size);
        let mut closing = Vec::new();
        {
            let mut state = lock(&self.state);
            match newest {
                Err(failure) => state.failure = Some(failure),
                // The pool announces its frames, so an announcement whose frames an earlier take emptied finds none.
                Ok(None) => {}
                Ok(Some((frame, _))) if state.released => closing.push(frame),
                Ok(Some((frame, size))) => {
                    state.size = size;
                    if let Some(kept) = state.frame.replace(frame) {
                        if state.readers > 0 {
                            state.retired.push(kept);
                        } else {
                            closing.push(kept);
                        }
                    }
                }
            }
            self.changed.notify_all();
        }
        self.close_frames(closing);
    }

    /// The newest frame that the pool holds, with the size that the pool allocates its frames at after it; the earlier frames go back
    /// to the pool, and a content size that is not size recreates the pool at that size.
    fn newest(
        pool: &Direct3D11CaptureFramePool,
        device: &ID3D11Device,
        size: SizeInt32,
    ) -> Result<Option<(Direct3D11CaptureFrame, SizeInt32)>, String> {
        let mut newest: Option<Direct3D11CaptureFrame> = None;
        loop {
            let frame = match pool.TryGetNextFrame() {
                Ok(frame) => frame,
                // A pool without a frame answers null, which windows-rs answers as an error without a code.
                Err(e) if e.code() == HRESULT(0) => break,
                Err(e) => {
                    return Err(close_failure(
                        newest,
                        error("Direct3D11CaptureFramePool.TryGetNextFrame", e),
                    ));
                }
            };
            if let Some(earlier) = newest.replace(frame) {
                earlier
                    .Close()
                    .map_err(|e| error("Direct3D11CaptureFrame.Close", e))?;
            }
        }
        let Some(frame) = newest else {
            return Ok(None);
        };
        let content = match frame.ContentSize() {
            Ok(content) => content,
            Err(e) => {
                return Err(close_failure(
                    Some(frame),
                    error("Direct3D11CaptureFrame.ContentSize", e),
                ));
            }
        };
        if content == size || content.Width <= 0 || content.Height <= 0 {
            return Ok(Some((frame, size)));
        }
        let recreated = runtime_device(device).and_then(|runtime| {
            pool.Recreate(
                &runtime,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                FRAME_POOL_BUFFERS,
                content,
            )
            .map_err(|e| error("Direct3D11CaptureFramePool.Recreate", e))
        });
        match recreated {
            Ok(()) => Ok(Some((frame, content))),
            Err(failure) => Err(close_failure(Some(frame), failure)),
        }
    }

    /// Gives frames back to the pool, without the lock of the state; a failed close is the failure of the frames.
    fn close_frames(&self, frames: Vec<Direct3D11CaptureFrame>) {
        let failures: Vec<String> = frames
            .into_iter()
            .filter_map(|frame| frame.Close().err())
            .map(|e| error("Direct3D11CaptureFrame.Close", e))
            .collect();
        if failures.is_empty() {
            return;
        }
        let mut state = lock(&self.state);
        if state.failure.is_none() {
            state.failure = Some(failures.join("; "));
        }
        self.changed.notify_all();
    }
}

/// failure, with the failure of the close of frame when a frame is given back to the pool and its close fails.
fn close_failure(frame: Option<Direct3D11CaptureFrame>, failure: String) -> String {
    match frame.map(|frame| frame.Close()) {
        Some(Err(e)) => format!("{failure}; {}", error("Direct3D11CaptureFrame.Close", e)),
        _ => failure,
    }
}

/// The capture of one window: its capture item, its frame pool and its session, and the newest frame of the window. The pool is
/// free-threaded, so the system delivers the arrival of a frame on a thread of its own. A source without an item is a window that
/// Windows.Graphics.Capture does not take (framed_window), whose picture PrintWindow draws at each read.
pub(super) struct WindowSource {
    pub(super) window: Handle,
    device: Arc<CaptureDevice>,
    item: Option<GraphicsCaptureItem>,
    pool: Option<Direct3D11CaptureFramePool>,
    session: Option<GraphicsCaptureSession>,
    arrived_token: Option<i64>,
    closed_token: Option<i64>,
    frames: Arc<SourceFrames>,
}

impl WindowSource {
    /// Starts the capture of window on device. The first frame arrives after the call returns. A window that
    /// Windows.Graphics.Capture does not take is printed at each read (printed_picture).
    pub(super) fn open(device: &Arc<CaptureDevice>, window: Handle) -> Result<Self, String> {
        Self::create(device, window)
            .map_err(|e| format!("the capture of window {window} did not start: {e}"))
    }

    fn create(device: &Arc<CaptureDevice>, window: Handle) -> Result<Self, String> {
        if !framed_window(hwnd(window)) {
            return Ok(Self::with_item(device, window, None, SizeInt32::default()));
        }
        let interop =
            ::windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
                .map_err(|e| error("IGraphicsCaptureItemInterop", e))?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd(window)) }
            .map_err(|e| error("IGraphicsCaptureItemInterop.CreateForWindow", e))?;
        let size = item
            .Size()
            .map_err(|e| error("GraphicsCaptureItem.Size", e))?;
        let mut source = Self::with_item(device, window, Some(item.clone()), size);
        if let Err(failure) = source.start(&item, size) {
            return Err(match source.release() {
                Ok(()) => failure,
                Err(release) => format!("{failure}; {release}"),
            });
        }
        Ok(source)
    }

    /// A source of window with item, before its start.
    fn with_item(
        device: &Arc<CaptureDevice>,
        window: Handle,
        item: Option<GraphicsCaptureItem>,
        size: SizeInt32,
    ) -> Self {
        Self {
            window,
            device: device.clone(),
            item,
            pool: None,
            session: None,
            arrived_token: None,
            closed_token: None,
            frames: Arc::new(SourceFrames {
                state: Mutex::new(SourceState {
                    frame: None,
                    readers: 0,
                    retired: Vec::new(),
                    size,
                    closed: false,
                    failure: None,
                    released: false,
                }),
                changed: Condvar::new(),
                device: device.device.clone(),
                on_closed: Mutex::new(None),
            }),
        }
    }

    fn start(&mut self, item: &GraphicsCaptureItem, size: SizeInt32) -> Result<(), String> {
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &self.device.runtime()?,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            FRAME_POOL_BUFFERS,
            size,
        )
        .map_err(|e| error("Direct3D11CaptureFramePool.CreateFreeThreaded", e))?;
        self.pool = Some(pool.clone());
        let frames = self.frames.clone();
        // The handler holds the pool until release removes it from the pool, as the pool holds the handler.
        let arrived = pool.clone();
        self.arrived_token = Some(
            pool.FrameArrived(
                &TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
                    frames.arrived(&arrived);
                    Ok(())
                }),
            )
            .map_err(|e| error("Direct3D11CaptureFramePool.FrameArrived", e))?,
        );
        let frames = self.frames.clone();
        self.closed_token = Some(
            item.Closed(
                &TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
                    frames.window_closed();
                    Ok(())
                }),
            )
            .map_err(|e| error("GraphicsCaptureItem.Closed", e))?,
        );
        let session = pool
            .CreateCaptureSession(item)
            .map_err(|e| error("Direct3D11CaptureFramePool.CreateCaptureSession", e))?;
        self.session = Some(session.clone());
        session
            .SetIsCursorCaptureEnabled(false)
            .map_err(|e| error("GraphicsCaptureSession.IsCursorCaptureEnabled", e))?;
        // A system before Windows 10 build 20348 has no IGraphicsCaptureSession3 and draws the border; the frames do not hold it.
        match session.SetIsBorderRequired(false) {
            Err(e) if e.code() != E_NOINTERFACE => {
                return Err(error("GraphicsCaptureSession.IsBorderRequired", e));
            }
            _ => {}
        }
        session
            .StartCapture()
            .map_err(|e| error("GraphicsCaptureSession.StartCapture", e))
    }

    /// Calls closed once the window closes, at once when it closed already.
    pub(super) fn when_closed(&self, closed: Box<dyn FnOnce() + Send>) {
        let mut on_closed = lock(&self.frames.on_closed);
        if lock(&self.frames.state).closed {
            drop(on_closed);
            closed();
            return;
        }
        *on_closed = Some(closed);
    }

    /// Whether PrintWindow draws the picture of the window at each read, because Windows.Graphics.Capture does not take the window.
    pub(super) fn printed(&self) -> bool {
        self.item.is_none()
    }

    /// Whether the window has shown no frame, without the close of the window or a failure of its frames.
    fn without_first_frame(&self) -> bool {
        let state = lock(&self.frames.state);
        state.frame.is_none() && !state.closed && state.failure.is_none()
    }

    /// Makes a wait for a frame read its end again.
    pub(super) fn wake(&self) {
        let _state = lock(&self.frames.state);
        self.frames.changed.notify_all();
    }

    /// Waits until the window has a frame and copies the newest one. ended answers the end of the wait, None while it waits: a frame,
    /// the close of the window, a failure of the frames and that end end it. The copy takes the lock of the device, which the pool
    /// holds while it calls arrived, so it runs without the lock of the state; the frame stays open until the copy ended, because a
    /// newer frame moves it to retired while the source has readers.
    pub(super) fn picture(&self, ended: &dyn Fn() -> Option<String>) -> Result<StillImage, String> {
        if self.item.is_none() {
            return printed_picture(self.window);
        }
        let mut state = lock(&self.frames.state);
        let mut end = None;
        while state.frame.is_none() && !state.closed && state.failure.is_none() {
            end = ended();
            if end.is_some() {
                break;
            }
            state = self
                .frames
                .changed
                .wait(state)
                // default: a poisoned lock still holds the state that the panicking thread left, which the wait reads.
                .unwrap_or_else(PoisonError::into_inner);
        }
        if let Some(failure) = &state.failure {
            return Err(format!(
                "the frames of window {} failed: {failure}",
                self.window
            ));
        }
        let Some(frame) = state.frame.clone() else {
            return Err(match end {
                Some(end) => format!("window {} showed no frame before {end}", self.window),
                None => format!("window {} closed before its first frame", self.window),
            });
        };
        state.readers += 1;
        drop(state);
        let picture = self.copy(&frame);
        let retired = {
            let mut state = lock(&self.frames.state);
            state.readers -= 1;
            if state.readers == 0 {
                std::mem::take(&mut state.retired)
            } else {
                Vec::new()
            }
        };
        self.frames.close_frames(retired);
        picture
    }

    /// Copies the pixels of frame. Call it without the lock of the state.
    fn copy(&self, frame: &Direct3D11CaptureFrame) -> Result<StillImage, String> {
        let content = frame
            .ContentSize()
            .map_err(|e| error("Direct3D11CaptureFrame.ContentSize", e))?;
        let surface = frame
            .Surface()
            .map_err(|e| error("Direct3D11CaptureFrame.Surface", e))?;
        let access: IDirect3DDxgiInterfaceAccess = surface
            .cast()
            .map_err(|e| error("IDirect3DDxgiInterfaceAccess", e))?;
        let texture: ID3D11Texture2D = unsafe { access.GetInterface() }.map_err(|e| {
            error(
                "IDirect3DDxgiInterfaceAccess.GetInterface(ID3D11Texture2D)",
                e,
            )
        })?;
        self.device.read(
            &texture,
            content.Width.max(0) as usize,
            content.Height.max(0) as usize,
        )
    }

    /// Ends the capture of the window and gives its objects back; the parts that open did not make are skipped.
    pub(super) fn release(&mut self) -> Result<(), String> {
        let mut failures = Vec::new();
        // The frames are closed without the lock of the state, which arrived takes while the pool holds the lock of the device.
        let closing = {
            let mut state = lock(&self.frames.state);
            state.released = true;
            let mut closing = std::mem::take(&mut state.retired);
            closing.extend(state.frame.take());
            closing
        };
        for frame in closing {
            if let Err(e) = frame.Close() {
                failures.push(error("Direct3D11CaptureFrame.Close", e));
            }
        }
        if let (Some(pool), Some(token)) = (&self.pool, self.arrived_token.take())
            && let Err(e) = pool.RemoveFrameArrived(token)
        {
            failures.push(error("Direct3D11CaptureFramePool.RemoveFrameArrived", e));
        }
        if let (Some(item), Some(token)) = (&self.item, self.closed_token.take())
            && let Err(e) = item.RemoveClosed(token)
        {
            failures.push(error("GraphicsCaptureItem.RemoveClosed", e));
        }
        if let Some(session) = self.session.take()
            && let Err(e) = session.Close()
        {
            failures.push(error("GraphicsCaptureSession.Close", e));
        }
        if let Some(pool) = self.pool.take()
            && let Err(e) = pool.Close()
        {
            failures.push(error("Direct3D11CaptureFramePool.Close", e));
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "the capture of window {} did not end: {}",
                self.window,
                failures.join("; ")
            ))
        }
    }
}

/// The rectangle of window on the screen in pixels without its shadow, which the frames of its capture hold.
pub(super) fn frame_bounds(window: Handle) -> Result<RECT, String> {
    let mut bounds = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            hwnd(window),
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut bounds).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    }
    .map_err(|e| {
        format!("DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS) of window {window}: {e}")
    })?;
    Ok(bounds)
}

/// Whether Windows.Graphics.Capture takes window: CreateForWindow accepts the windows that the task switcher lists, a window without
/// an owner or with WS_EX_APPWINDOW that is no tool window, and answers E_INVALIDARG for an owned window, such as a dialog over its
/// owner, and for a tool window (measured on Windows 10 build 19045).
fn framed_window(window: HWND) -> bool {
    // A window that is gone answers the style 0, and its capture then fails at its start.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
    if style & WS_EX_TOOLWINDOW.0 != 0 {
        return false;
    }
    // A window without an owner answers an error, which is no owner.
    let owned = unsafe { GetWindow(window, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid());
    !owned || style & WS_EX_APPWINDOW.0 != 0
}

/// The picture of window that PrintWindow draws with PW_RENDERFULLCONTENT, the content that the desktop window manager composes for
/// the window, also its web view and also while other windows cover it: the picture of a window that Windows.Graphics.Capture does
/// not take. PrintWindow draws the rectangle of GetWindowRect, which holds the invisible resize border, so the picture is cut to the
/// frame bounds, the rectangle that the frames of the other windows hold.
fn printed_picture(window: Handle) -> Result<StillImage, String> {
    let native = hwnd(window);
    let outer = in_pixels(|| {
        let mut outer = RECT::default();
        unsafe { GetWindowRect(native, &mut outer) }
            .map_err(|e| format!("window {window} frame: {e}"))?;
        Ok(outer)
    })?;
    let bounds = frame_bounds(window)?;
    let width = (outer.right - outer.left).max(0) as usize;
    let height = (outer.bottom - outer.top).max(0) as usize;
    if width == 0 || height == 0 {
        return Err(format!("window {window} has no pixel ({width} × {height})"));
    }
    let context = unsafe { CreateCompatibleDC(None) };
    if context.is_invalid() {
        return Err(format!(
            "the print of window {window}: CreateCompatibleDC: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let mut bitmap = HBITMAP::default();
    let printed = print_into(native, context, width, height, &mut bitmap).map(|bits| {
        let left = (bounds.left - outer.left).max(0) as usize;
        let top = (bounds.top - outer.top).max(0) as usize;
        let cut_width =
            ((bounds.right - bounds.left).max(0) as usize).min(width.saturating_sub(left));
        let cut_height =
            ((bounds.bottom - bounds.top).max(0) as usize).min(height.saturating_sub(top));
        let mut pixels = vec![0u8; cut_width * cut_height * 4];
        for row in 0..cut_height {
            let from = ((top + row) * width + left) * 4;
            pixels[row * cut_width * 4..(row + 1) * cut_width * 4]
                .copy_from_slice(&bits[from..from + cut_width * 4]);
        }
        StillImage {
            width: cut_width,
            height: cut_height,
            pixels,
        }
    });
    // The device context is deleted before the bitmap that it selects, because a selected bitmap cannot be deleted.
    let mut failures = Vec::new();
    if !unsafe { DeleteDC(context) }.as_bool() {
        failures.push("DeleteDC".to_string());
    }
    if !bitmap.is_invalid() && !unsafe { DeleteObject(bitmap.into()) }.as_bool() {
        failures.push("DeleteObject".to_string());
    }
    let printed = printed.and_then(|picture| {
        if picture.width == 0 || picture.height == 0 {
            Err(format!(
                "window {window} has no pixel inside its frame bounds"
            ))
        } else {
            Ok(picture)
        }
    });
    match (printed, failures.is_empty()) {
        (printed, true) => printed,
        (Ok(_), false) => Err(format!(
            "the print of window {window}: {} failed",
            failures.join(", ")
        )),
        (Err(failure), false) => Err(format!("{failure}; {} failed", failures.join(", "))),
    }
}

/// Prints window into a top-down 32-bit bitmap of width × height that it selects into context, and returns a copy of its bytes;
/// bitmap receives the bitmap, which the caller deletes after context.
fn print_into(
    window: HWND,
    context: HDC,
    width: usize,
    height: usize,
    bitmap: &mut HBITMAP,
) -> Result<Vec<u8>, String> {
    let header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            // A negative height makes the rows run from the top down, as the rows of the frames do.
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    *bitmap =
        unsafe { CreateDIBSection(Some(context), &header, DIB_RGB_COLORS, &mut bits, None, 0) }
            .map_err(|e| format!("CreateDIBSection: {e}"))?;
    if unsafe { SelectObject(context, (*bitmap).into()) }.is_invalid() {
        return Err("SelectObject failed".to_string());
    }
    if !unsafe { PrintWindow(window, context, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)) }.as_bool()
    {
        return Err(format!(
            "PrintWindow: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    // SAFETY: CreateDIBSection made a section of width × height pixels of 4 bytes, which lives until the bitmap is deleted.
    Ok(unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), width * height * 4) }.to_vec())
}

/// Whether owner owns window, directly or through the windows that own it.
fn owned_by(window: HWND, owner: HWND) -> Result<bool, String> {
    let mut current = window;
    for _ in 0..OWNER_CHAIN_LIMIT {
        match owner_of(current) {
            Ok(Some(next)) if next == owner => return Ok(true),
            Ok(Some(next)) => current = next,
            Ok(None) => return Ok(false),
            // A window that is gone is owned by no window, and the enumeration that listed it reads it no further.
            Err(error) if error.code() == ERROR_INVALID_WINDOW_HANDLE.to_hresult() => {
                return Ok(false);
            }
            Err(error) => {
                return Err(format!(
                    "the owner of window {:#x}: GetWindow: {error}",
                    current.0 as usize
                ));
            }
        }
    }
    Ok(false)
}

/// The owner of window, None for a window without an owner. GetWindow answers no window both for a window without an owner, for which
/// it keeps the last error of the thread (measured on Windows 10 build 19045), and for a failure, which sets the last error, so the
/// last error is cleared before the call.
fn owner_of(window: HWND) -> Result<Option<HWND>, ::windows::core::Error> {
    // SAFETY: SetLastError only writes the error of this thread.
    unsafe { SetLastError(WIN32_ERROR(0)) };
    match unsafe { GetWindow(window, GW_OWNER) } {
        Ok(owner) => Ok(Some(owner)),
        Err(error) if error.code() == HRESULT(0) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The process of window, 0 for a window that is gone.
fn process_of(window: HWND) -> u32 {
    let mut process = 0u32;
    // A window that is gone leaves process 0, which is no process of a window.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

/// The smallest rectangle that holds a and b; an empty a holds nothing.
pub(super) fn union(a: &RECT, b: &RECT) -> RECT {
    if a.right <= a.left || a.bottom <= a.top {
        return *b;
    }
    RECT {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// Whether a and b share a pixel.
fn meets(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// The windows that a still of window takes, from the front to the back, and the rectangle of the screen that the still holds: the
/// window and the windows on the screen that it owns, directly or through another owned window, in the rectangle that holds them all;
/// with display, every window of this process on the screen that meets the monitor that holds the most of window, in the rectangle of
/// that monitor. A window that is not on the screen has no still.
pub(super) fn still_windows(window: Handle, display: bool) -> Result<(Vec<Handle>, RECT), String> {
    let native = hwnd(window);
    if !on_screen(native).map_err(|e| format!("window {window}: {e}"))? {
        return Err(format!("window {window} is not on screen"));
    }
    let monitor = if display {
        Some(monitor_of(window)?)
    } else {
        None
    };
    let process = process_of(native);
    let mut windows = Vec::new();
    let mut area = RECT::default();
    for each in top_level_windows()? {
        if each != native {
            let member = match monitor {
                Some(_) => process_of(each) == process,
                None => owned_by(each, native)?,
            };
            if !member || !exists(each) || !on_screen(each)? {
                continue;
            }
        }
        let bounds = frame_bounds(each.0 as Handle)?;
        if let Some(monitor) = &monitor
            && !meets(&bounds, monitor)
        {
            continue;
        }
        windows.push(each.0 as Handle);
        area = union(&area, &bounds);
    }
    // default: a still of the windows holds the rectangle of its windows, and a still of the display the rectangle of the monitor.
    Ok((windows, monitor.unwrap_or(area)))
}

/// The rectangle in pixels of the monitor that holds the most of window.
pub(super) fn monitor_of(window: Handle) -> Result<RECT, String> {
    in_pixels(|| {
        let monitor = unsafe { MonitorFromWindow(hwnd(window), MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return Err(format!(
                "the monitor of window {window}: GetMonitorInfoW: {}",
                ::windows::core::Error::from_thread()
            ));
        }
        Ok(info.rcMonitor)
    })
}

/// Runs read on a thread that is aware of the DPI of each monitor, so the coordinates that it reads are pixels of the screen, the
/// coordinates of the frames and of DWMWA_EXTENDED_FRAME_BOUNDS, whatever DPI awareness the process declares. The thread gets its
/// earlier awareness back after read.
pub(super) fn in_pixels<T>(read: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let previous =
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if previous.is_invalid() {
        return Err(format!(
            "SetThreadDpiAwarenessContext: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let result = read();
    // The previous context that the first call answered is valid, so this call sets it.
    unsafe { SetThreadDpiAwarenessContext(previous) };
    result
}

/// The window and the windows on the screen that it owns, directly or through another owned window, from the front to the back, the
/// window first.
pub fn window_numbers(window: &Window) -> Result<Vec<isize>, String> {
    let handle = window.native_window().map_err(|e| e.to_string())?;
    numbers_of(handle as Handle).map_err(|e| format!("window numbers: {e}"))
}

fn numbers_of(window: Handle) -> Result<Vec<isize>, String> {
    let native = hwnd(window);
    let mut numbers = vec![window as isize];
    for each in top_level_windows()? {
        if each != native && owned_by(each, native)? && exists(each) && on_screen(each)? {
            numbers.push(each.0 as isize);
        }
    }
    Ok(numbers)
}

/// Takes the newest frame of each source with the place of its window on the screen. ended ends the waits for a first frame, as
/// picture reads it.
pub(super) fn take_layers(
    sources: &[&WindowSource],
    ended: &dyn Fn() -> Option<String>,
) -> Result<Vec<StillLayer>, String> {
    sources
        .iter()
        .map(|source| {
            let image = source.picture(ended)?;
            let bounds = frame_bounds(source.window)?;
            Ok(StillLayer {
                x: bounds.left,
                y: bounds.top,
                image,
            })
        })
        .collect()
}

/// The ICC profile of the monitor that holds the most of window, which names the colour space of the pixels that the desktop window
/// manager sends to it: GetICMProfileW of a device context of that monitor names the file of the profile.
pub(super) fn display_profile(window: Handle) -> Result<Vec<u8>, String> {
    let monitor = unsafe { MonitorFromWindow(hwnd(window), MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }.as_bool() {
        return Err(format!(
            "the colour profile of the display of window {window}: GetMonitorInfoW: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let device = String::from_utf16_lossy(
        &info.szDevice[..info
            .szDevice
            .iter()
            .position(|&unit| unit == 0)
            // default: a device name of 32 characters has no terminating 0 and ends at the end of the field.
            .unwrap_or(info.szDevice.len())],
    );
    let context = unsafe {
        CreateDCW(
            w!("DISPLAY"),
            PCWSTR(info.szDevice.as_ptr()),
            PCWSTR::null(),
            None,
        )
    };
    if context.is_invalid() {
        return Err(format!(
            "the colour profile of the display {device}: CreateDCW: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let profile = profile_of(context, &device);
    if !unsafe { DeleteDC(context) }.as_bool() {
        let deleted = format!("the device context of the display {device} was not deleted");
        return Err(match profile {
            Ok(_) => deleted,
            Err(failure) => format!("{failure}; {deleted}"),
        });
    }
    profile
}

/// The ICC profile that GetICMProfileW names for the device context of the display device.
fn profile_of(context: HDC, device: &str) -> Result<Vec<u8>, String> {
    let mut size = 260u32;
    loop {
        let mut name = vec![0u16; size as usize];
        let got = unsafe { GetICMProfileW(context, &mut size, Some(PWSTR(name.as_mut_ptr()))) };
        if !got.as_bool() && size as usize > name.len() {
            continue;
        }
        if !got.as_bool() {
            return Err(format!(
                "the colour profile of the display {device}: GetICMProfileW: {}",
                ::windows::core::Error::from_thread()
            ));
        }
        let end = name
            .iter()
            .position(|&unit| unit == 0)
            // default: a name that fills the buffer has no terminating 0 and ends at the end of the buffer.
            .unwrap_or(name.len());
        let path = String::from_utf16(&name[..end])
            .map_err(|e| format!("the colour profile of the display {device}: {e}"))?;
        return std::fs::read(&path)
            .map_err(|e| format!("the colour profile of the display {device}: {path}: {e}"));
    }
}

/// The frames of the sources of the stills that wait for their first frames, which the end of the wait of a still wakes.
static STILL_FRAMES: Mutex<Vec<Arc<SourceFrames>>> = Mutex::new(Vec::new());

/// Makes the stills that wait for a frame read the ends of their waits again (capture_recording::end_wait).
pub(super) fn wake_stills() {
    for frames in lock(&STILL_FRAMES).iter() {
        let _state = lock(&frames.state);
        frames.changed.notify_all();
    }
}

/// The frames of the sources of one still in STILL_FRAMES, which its drop removes.
struct WaitingStill(Vec<Arc<SourceFrames>>);

impl WaitingStill {
    fn new(sources: &[WindowSource]) -> Self {
        let frames: Vec<Arc<SourceFrames>> =
            sources.iter().map(|each| each.frames.clone()).collect();
        lock(&STILL_FRAMES).extend(frames.iter().cloned());
        Self(frames)
    }
}

impl Drop for WaitingStill {
    fn drop(&mut self) {
        lock(&STILL_FRAMES).retain(|each| !self.0.iter().any(|own| Arc::ptr_eq(own, each)));
    }
}

/// The failure of a still: the end of the wait of its request with the reason that the windows gave no frame, or the failure of a
/// step.
enum StillFailure {
    Ended(String),
    Failed(String),
}

/// Records the step of a still that begins, the event native.capture.still, so the log names the step at which a still that does not
/// answer waits; the step end carries the error of a still that failed.
fn still_step(step: &str, window: Handle, failure: Option<&str>) {
    let level = if failure.is_some() {
        Level::Warn
    } else {
        Level::Debug
    };
    emit_native(
        level,
        "native.capture.still",
        json!({"step": step, "window": window, "error": failure}),
    );
}

/// Writes the still of window and of the windows that it owns to path as a PNG named by the ICC profile of its display. The wait for
/// the first frame of each window ends by that frame, by the close of the window or by the end of token, the end of the request of
/// the still (diagnostics.capture.still): the desktop window manager delivers no frame of a window that it does not compose, such as
/// a minimized window, so no frame ends that wait.
pub fn capture_still(window_number: isize, path: &str, token: u64) -> Result<(), String> {
    let window = window_number as Handle;
    answer_still(window, token, |token| still(window, path, token))
}

/// Runs the still of window with the end of token and answers its result: `still capture did not answer before <end>: <reason>` for a
/// still that the end of its request ended, and `still capture failed: <failure>` for a failed step.
fn answer_still(
    window: Handle,
    token: u64,
    run: impl FnOnce(u64) -> Result<(), StillFailure>,
) -> Result<(), String> {
    keep_still_end(token);
    let result = run(token);
    forget_still_end(token);
    let answer = match result {
        Ok(()) => Ok(()),
        Err(StillFailure::Ended(reason)) => {
            Err(format!("still capture did not answer before {reason}"))
        }
        Err(StillFailure::Failed(failure)) => Err(format!("still capture failed: {failure}")),
    };
    still_step("end", window, answer.as_ref().err().map(String::as_str));
    answer
}

fn still(window: Handle, path: &str, token: u64) -> Result<(), StillFailure> {
    still_step("windows", window, None);
    let (windows, area) = still_windows(window, false).map_err(StillFailure::Failed)?;
    still_of(window, &windows, &area, path, token)
}

/// Writes the still of windows, the windows that still_windows chose for window, in area to path; the end of token ends the waits for
/// their first frames.
fn still_of(
    window: Handle,
    windows: &[Handle],
    area: &RECT,
    path: &str,
    token: u64,
) -> Result<(), StillFailure> {
    still_step("device", window, None);
    let device = Arc::new(CaptureDevice::new().map_err(StillFailure::Failed)?);
    let mut sources = Vec::with_capacity(windows.len());
    let taken = take_still(window, area, windows, &device, &mut sources, path, token);
    let released: Vec<String> = sources
        .iter_mut()
        .filter_map(|source| source.release().err())
        .collect();
    if released.is_empty() {
        return taken;
    }
    let released = released.join("; ");
    Err(match taken {
        Ok(()) => StillFailure::Failed(released),
        Err(StillFailure::Failed(failure)) => {
            StillFailure::Failed(format!("{failure}; {released}"))
        }
        Err(StillFailure::Ended(reason)) => StillFailure::Ended(format!("{reason}; {released}")),
    })
}

/// Opens a source of each window into sources, which the caller releases, and writes the still of their frames to path.
fn take_still(
    window: Handle,
    area: &RECT,
    windows: &[Handle],
    device: &Arc<CaptureDevice>,
    sources: &mut Vec<WindowSource>,
    path: &str,
    token: u64,
) -> Result<(), StillFailure> {
    for each in windows {
        still_step("source", *each, None);
        sources.push(WindowSource::open(device, *each).map_err(StillFailure::Failed)?);
    }
    let _waiting = WaitingStill::new(sources);
    let ended = || end_of(token);
    let mut layers = Vec::with_capacity(sources.len());
    for source in sources.iter() {
        let step = if source.printed() { "print" } else { "frame" };
        still_step(step, source.window, None);
        let image = match source.picture(&ended) {
            Ok(image) => image,
            Err(failure) => {
                return Err(match end_of(token) {
                    Some(end) if source.without_first_frame() => {
                        StillFailure::Ended(format!("{end}: {}", without_frame(source.window)))
                    }
                    _ => StillFailure::Failed(failure),
                });
            }
        };
        let bounds = frame_bounds(source.window).map_err(StillFailure::Failed)?;
        layers.push(StillLayer {
            x: bounds.left,
            y: bounds.top,
            image,
        });
    }
    still_step("profile", window, None);
    let profile = display_profile(window).map_err(StillFailure::Failed)?;
    still_step("write", window, None);
    let data = still_png(&compose_still(area, &layers), &profile).map_err(StillFailure::Failed)?;
    std::fs::write(path, data).map_err(|e| StillFailure::Failed(format!("{path}: {e}")))
}

/// Why window showed no frame when the end of the request of its still came: it left the screen, it stayed on the screen without a
/// frame, or it is gone.
fn without_frame(window: Handle) -> String {
    match on_screen(hwnd(window)) {
        Ok(false) => format!("window {window} left the screen before its first frame"),
        Ok(true) => format!("window {window} showed no frame while it was on the screen"),
        Err(failure) => format!("window {window} showed no frame: {failure}"),
    }
}

#[cfg(test)]
#[path = "capture_test.rs"]
pub(super) mod tests;
