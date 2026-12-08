//! The window buttons of a window whose title bar the page sets on Windows (docs/spec/hosts.md#window-buttons). The page draws the first
//! row of the window, and the platform draws minimize, maximize or restore, and close over its right end, as the mygo fork draws the
//! buttons of a window with a hidden title bar: the caption buttons of the system keep the caption height of the system and lie under the
//! drawing of the window, so they cannot fill a first row of another height or take the scheme of the page. The buttons are a layered
//! child window of the class CLASS above the windows of the web views, as tall as the title bar and one button width of 46 DIPs per
//! button, whose pixels carry their alpha (UpdateLayeredWindow), so the page shows around the glyphs. Its hit test answers HTMINBUTTON,
//! HTMAXBUTTON and HTCLOSE, so the default window procedure of the non-client move over the maximize button opens the Snap layouts of
//! Windows 11, and the release of the left button over the pressed button sends the window its system command.
//!
//! Each button is also a child window of the class BUTTON of the window of the buttons, at the place of the button, named by its command,
//! so UI Automation reads a button element with that name and the Invoke pattern, as it reads the caption buttons of the system. A
//! layered window that takes its pixels from UpdateLayeredWindow shows no child window, so the BUTTON windows draw nothing; their hit
//! test answers HTTRANSPARENT, so the pointer reaches the window of the buttons; and the click that Invoke sends (BM_CLICK) sends the
//! window the system command of the button without the focus that a click of a BUTTON takes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::OnceLock;

use ::windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use ::windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET,
    DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
    DrawTextW, FW_NORMAL, GdiFlush, GetTextFaceW, HBITMAP, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS,
    ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::Controls::WM_MOUSELEAVE;
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, IsWindowEnabled, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use ::windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, BN_CLICKED, BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW, DestroyWindow, GA_PARENT,
    GW_CHILD, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClientRect, GetDlgCtrlID,
    GetWindow, GetWindowLongPtrW, GetWindowTextW, HMENU, HTCLIENT, HTCLOSE, HTMAXBUTTON,
    HTMINBUTTON, HTTRANSPARENT, HWND_TOP, IsIconic, IsZoomed, RegisterClassExW, SC_CLOSE,
    SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW, SetWindowPos, SetWindowTextW, ULW_ALPHA,
    UpdateLayeredWindow, WINDOW_STYLE, WM_COMMAND, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
    WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCRBUTTONDBLCLK,
    WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WM_SYSCOMMAND, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
    WS_EX_LAYERED, WS_EX_NOPARENTNOTIFY, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_VISIBLE,
};
use ::windows::core::{PCWSTR, w};

use super::titlebar::{
    full_screen, scale, titlebar_of, titlebar_pixels, titlebar_state, update_titlebar,
};
use crate::platform::Handle;

/// The class of the windows of the window buttons.
pub(super) const CLASS: PCWSTR = w!("soksak-window-buttons");

/// The width of a window button in DIPs, as Windows draws it.
pub(super) const BUTTON_WIDTH: f64 = 46.0;

/// The size of the glyph of a window button in DIPs.
const GLYPH_SIZE: f64 = 10.0;

/// One of the window buttons.
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

impl Button {
    /// The glyph of the button in Segoe Fluent Icons and Segoe MDL2 Assets, which hold them at the same code points.
    fn glyph(self, maximized: bool) -> u16 {
        match self {
            Self::Minimize => 0xE921,              // ChromeMinimize
            Self::Maximize if maximized => 0xE923, // ChromeRestore
            Self::Maximize => 0xE922,              // ChromeMaximize
            Self::Close => 0xE8BB,                 // ChromeClose
        }
    }

    /// The answer of the hit test over the button.
    fn hit_test(self) -> u32 {
        match self {
            Self::Minimize => HTMINBUTTON,
            Self::Maximize => HTMAXBUTTON,
            Self::Close => HTCLOSE,
        }
    }

    /// The name of the button, the name of its command.
    fn name(self, maximized: bool) -> &'static str {
        match self {
            Self::Minimize => "Minimize",
            Self::Maximize if maximized => "Restore",
            Self::Maximize => "Maximize",
            Self::Close => "Close",
        }
    }

    /// The system command that a click of the button sends the window.
    fn command(self, maximized: bool) -> u32 {
        match self {
            Self::Minimize => SC_MINIMIZE,
            Self::Maximize if maximized => SC_RESTORE,
            Self::Maximize => SC_MAXIMIZE,
            Self::Close => SC_CLOSE,
        }
    }
}

/// The style of window.
fn style(window: HWND) -> u32 {
    // A window that is gone answers the style 0; the callers hold a window that exists.
    (unsafe { GetWindowLongPtrW(window, GWL_STYLE) }) as u32
}

/// The buttons of window from the left to the right: close alone for a window that can be neither minimized nor maximized, as Windows
/// shows it.
fn shown_buttons(window: HWND) -> &'static [Button] {
    if style(window) & (WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0) == 0 {
        &[Button::Close]
    } else {
        &[Button::Minimize, Button::Maximize, Button::Close]
    }
}

/// Whether window takes the command of button.
fn enabled(window: HWND, button: Button) -> bool {
    match button {
        Button::Minimize => style(window) & WS_MINIMIZEBOX.0 != 0,
        Button::Maximize => style(window) & WS_MAXIMIZEBOX.0 != 0,
        Button::Close => true,
    }
}

fn error(what: &str, failure: ::windows::core::Error) -> String {
    format!("window buttons: {what}: {failure}")
}

/// Registers the class of the windows of the window buttons once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance =
                unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(|e| error("module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error("class", ::windows::core::Error::from_thread()));
            }
            Ok(())
        })
        .clone()
}

/// Creates the window of the buttons of window, hidden, as a layered child window of window. The desktop window manager shows the pixels
/// of a layered child window over a window without a redirection bitmap, as GPUI creates its windows, as over a window with one
/// (docs/spec/hosts.md#window-buttons).
pub(super) fn create_buttons(window: HWND) -> Result<HWND, String> {
    register_class()?;
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(|e| error("module", e))?;
    let buttons = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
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
    .map_err(|e| {
        // CreateWindowExW of a layered child window in a process whose manifest declares no Windows 8 or later fails without an error
        // code, which GetLastError then answers as 0.
        let cause = if e.code().is_ok() {
            "the system refused the window without an error code".to_string()
        } else {
            e.to_string()
        };
        format!(
            "window buttons of window {:#x}: {cause}; a layered child window needs the declaration of Windows 8 or later in the \
             manifest of the application",
            window.0 as Handle
        )
    })?;
    if unsafe { GetWindowLongPtrW(buttons, GWL_EXSTYLE) } as u32 & WS_EX_LAYERED.0 == 0 {
        // The window that this function created is destroyed, and nothing refers to it.
        let _destroyed = unsafe { DestroyWindow(buttons) };
        return Err(format!(
            "window buttons of window {:#x}: the system dropped WS_EX_LAYERED",
            window.0 as Handle
        ));
    }
    Ok(buttons)
}

/// The place of the window of the buttons of window in its client area, in pixels: the left edge, the width and the height, which is
/// the title bar.
pub(super) fn buttons_area(window: HWND) -> Result<(i32, i32, i32), String> {
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) }
        .map_err(|e| format!("window {:#x} client area: {e}", window.0 as Handle))?;
    let height = titlebar_pixels(window)?;
    let width = (BUTTON_WIDTH * scale(window)?).round() as i32 * shown_buttons(window).len() as i32;
    Ok((client.right - width, width, height))
}

/// Places the window of the buttons of window at the right end of its title bar above its other child windows and draws them, or hides
/// them while the window shows in full screen. A minimized window has no client area to place them in, so it keeps them. Call it on the
/// UI thread.
pub(super) fn layout_buttons(window: HWND) -> Result<(), String> {
    let Some(buttons) = titlebar_of(window).and_then(|titlebar| titlebar.buttons) else {
        return Ok(());
    };
    if unsafe { IsIconic(window) }.as_bool() {
        return Ok(());
    }
    if full_screen(window)? {
        return unsafe {
            SetWindowPos(
                buttons,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
            )
        }
        .map_err(|e| error("hide", e));
    }
    let (left, width, height) = buttons_area(window)?;
    place_elements(window, buttons, width, height)?;
    // HWND_TOP places the buttons above the windows of the web views, which the framework creates before and after them.
    unsafe {
        SetWindowPos(
            buttons,
            Some(HWND_TOP),
            left,
            0,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
    }
    .map_err(|e| error("place", e))?;
    paint_buttons(window)
}

/// A colour with straight alpha.
#[derive(Clone, Copy)]
struct Rgba {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

/// The close button of Windows 11 is red under the pointer, and that of Windows 10 a brighter red.
const CLOSE_RED_11: Rgba = rgba(0xC4, 0x2B, 0x1C, 0xFF);
const CLOSE_RED_10: Rgba = rgba(0xE8, 0x11, 0x23, 0xFF);

/// The state of a button that its colours follow.
#[derive(Clone, Copy)]
struct Look {
    enabled: bool,
    dark: bool,
    fluent: bool,
    active: bool,
    hot: bool,
    pressed: bool,
}

/// The backplate and the glyph colours of button, after those of Windows: the glyph in the text colour of the scheme, fainter in an
/// inactive window and for a disabled button; under the pointer a backplate of the glyph colour at 10 % and pressed at 20 %, or red behind
/// a white glyph for close. At rest the backplate has the alpha 1, so the window of the buttons takes the pointer over each pixel of the
/// buttons.
fn button_colors(button: Button, look: Look) -> (Rgba, Rgba) {
    let mut fore = if look.dark {
        rgba(0xFF, 0xFF, 0xFF, 0xFF)
    } else {
        rgba(0, 0, 0, 0xE4)
    };
    let mut back = rgba(0, 0, 0, 1);
    let red = if look.fluent {
        CLOSE_RED_11
    } else {
        CLOSE_RED_10
    };
    let white = rgba(0xFF, 0xFF, 0xFF, 0xFF);
    let close = button == Button::Close;
    if !look.enabled {
        fore.a = 0x5C;
    } else if look.pressed && close {
        (back, fore) = (rgba(red.r, red.g, red.b, 0xCC), white);
    } else if look.hot && close {
        (back, fore) = (red, white);
    } else if look.pressed {
        back = rgba(fore.r, fore.g, fore.b, 0x33);
    } else if look.hot {
        back = rgba(fore.r, fore.g, fore.b, 0x1A);
    } else if !look.active {
        fore.a = 0x72;
    }
    (back, fore)
}

/// Lays the glyph colour at the coverage (0 through 255) over the backplate and returns the premultiplied B, G, R, A pixel that
/// UpdateLayeredWindow takes.
fn glyph_over(fore: Rgba, coverage: u32, back: Rgba) -> u32 {
    let fore_alpha = u32::from(fore.a) * coverage / 255;
    let back_alpha = u32::from(back.a) * (255 - fore_alpha) / 255;
    let channel = |f: u8, b: u8| (u32::from(f) * fore_alpha + u32::from(b) * back_alpha) / 255;
    (fore_alpha + back_alpha) << 24
        | channel(fore.r, back.r) << 16
        | channel(fore.g, back.g) << 8
        | channel(fore.b, back.b)
}

thread_local! {
    /// The font of the glyphs at each DPI, and whether it is Segoe Fluent Icons of Windows 11; Windows 10 has Segoe MDL2 Assets. The
    /// windows of the UI thread share them for the life of the process.
    static FONTS: RefCell<HashMap<u32, (HFONT, bool)>> = RefCell::default();
}

/// The font of the glyphs at dpi, and whether it is Segoe Fluent Icons.
fn glyph_font(dpi: u32) -> Result<(HFONT, bool), String> {
    if let Some(font) = FONTS.with_borrow(|fonts| fonts.get(&dpi).copied()) {
        return Ok(font);
    }
    // The em height.
    let size = -((GLYPH_SIZE * f64::from(dpi) / 96.0).round() as i32);
    let font = named_font(size, "Segoe Fluent Icons")
        .map(|font| (font, true))
        .or_else(|_| named_font(size, "Segoe MDL2 Assets").map(|font| (font, false)))
        .map_err(|e| format!("window buttons: no font of the caption glyphs: {e}"))?;
    FONTS.with_borrow_mut(|fonts| fonts.insert(dpi, font));
    Ok(font)
}

/// Creates the font face of the em height height, and fails when the system has no such face and would substitute another.
fn named_font(height: i32, face: &str) -> Result<HFONT, String> {
    let name: Vec<u16> = face.encode_utf16().chain(Some(0)).collect();
    let font = unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            PCWSTR(name.as_ptr()),
        )
    };
    if font.is_invalid() {
        return Err(format!(
            "CreateFontW {face}: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let context = unsafe { CreateCompatibleDC(None) };
    if context.is_invalid() {
        // DeleteObject of a font that this function made frees it.
        let _deleted = unsafe { DeleteObject(font.into()) };
        return Err("CreateCompatibleDC failed".into());
    }
    // SelectObject of a font into a memory context answers the previous font, which is restored before the context goes.
    let previous = unsafe { SelectObject(context, font.into()) };
    let mut buffer = [0u16; 64];
    // GetTextFaceW answers the length of the name that it wrote, 0 for none, which the comparison below refuses.
    let length = unsafe { GetTextFaceW(context, Some(&mut buffer[..])) }.max(0) as usize;
    let _font_back = unsafe { SelectObject(context, previous) };
    let _deleted = unsafe { DeleteDC(context) };
    let got = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]);
    let got = got.trim_end_matches('\0');
    if !got.eq_ignore_ascii_case(face) {
        let _deleted = unsafe { DeleteObject(font.into()) };
        return Err(format!("the system has no font {face} and gives {got:?}"));
    }
    Ok(font)
}

/// A top-down 32-bit DIB section selected into a memory device context, freed when it drops.
struct Section {
    context: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u32,
    length: usize,
}

impl Section {
    /// Creates a DIB section of width × height pixels, all 0.
    fn new(width: i32, height: i32) -> Result<Self, String> {
        let context = unsafe { CreateCompatibleDC(None) };
        if context.is_invalid() {
            return Err("window buttons: CreateCompatibleDC failed".into());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // A negative height makes the rows run from the top down.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = match unsafe {
            CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        } {
            Ok(bitmap) if !bits.is_null() => bitmap,
            failed => {
                // DeleteObject and DeleteDC of what this function made free them.
                if let Ok(bitmap) = failed {
                    let _freed = unsafe { DeleteObject(bitmap.into()) };
                }
                let _deleted = unsafe { DeleteDC(context) };
                return Err("window buttons: CreateDIBSection failed".into());
            }
        };
        // SelectObject of a new bitmap into a new memory context answers its default bitmap, which the drop selects again.
        let previous = unsafe { SelectObject(context, bitmap.into()) };
        // The section holds width × height pixels of 4 bytes, which the system cleared to 0.
        let length = width as usize * height as usize;
        Ok(Self {
            context,
            bitmap,
            previous,
            bits: bits.cast(),
            length,
        })
    }

    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: bits points at length pixels that the section owns until it drops.
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.length) }
    }
}

impl Drop for Section {
    fn drop(&mut self) {
        // The bitmap is selected out before it is deleted, and DeleteDC and DeleteObject of what new made free them.
        let _bitmap_back = unsafe { SelectObject(self.context, self.previous) };
        let _deleted = unsafe { DeleteDC(self.context) };
        let _freed = unsafe { DeleteObject(self.bitmap.into()) };
    }
}

/// Draws the buttons of window for its state and its scheme: the premultiplied B, G, R, A pixels, top row first, of a picture width ×
/// height pixels.
pub(super) fn render_buttons(window: HWND) -> Result<(Vec<u32>, i32, i32), String> {
    let drawn = titlebar_of(window).ok_or_else(|| {
        format!(
            "the window {:#x} has no title bar of the page",
            window.0 as Handle
        )
    })?;
    let buttons = shown_buttons(window);
    let (_, width, height) = buttons_area(window)?;
    if width <= 0 || height <= 0 {
        return Err(format!(
            "the window buttons of window {:#x} have no pixel ({width} × {height})",
            window.0 as Handle
        ));
    }
    let each = width / buttons.len() as i32;
    let (font, fluent) = glyph_font(unsafe { GetDpiForWindow(window) })?;
    let mut mask = Section::new(width, height)?;
    // The glyphs are drawn white on black, so a channel of a pixel is the coverage of the glyph. SelectObject of a font into a memory
    // context answers the previous font, which is restored after the drawing; SetBkMode and SetTextColor fail only for an invalid
    // context.
    let previous = unsafe { SelectObject(mask.context, font.into()) };
    let _mode = unsafe { SetBkMode(mask.context, TRANSPARENT) };
    let _color = unsafe { SetTextColor(mask.context, COLORREF(0x00FF_FFFF)) };
    let maximized = unsafe { IsZoomed(window) }.as_bool();
    let mut drawing = Ok(());
    for (index, button) in buttons.iter().enumerate() {
        let mut glyph = [button.glyph(maximized)];
        let mut area = RECT {
            left: index as i32 * each,
            top: 0,
            right: (index as i32 + 1) * each,
            bottom: height,
        };
        if unsafe {
            DrawTextW(
                mask.context,
                &mut glyph,
                &mut area,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            )
        } == 0
        {
            drawing = Err(format!(
                "window buttons glyph: {}",
                ::windows::core::Error::from_thread()
            ));
            break;
        }
    }
    let _font_back = unsafe { SelectObject(mask.context, previous) };
    drawing?;
    // GdiFlush answers whether the batch of the thread ran, which the drawn text above already reported.
    let _flushed = unsafe { GdiFlush() };
    let coverage = mask.pixels();
    let mut pixels = vec![0u32; coverage.len()];
    for (index, button) in buttons.iter().enumerate() {
        let hot = drawn.hot == Some(index) && drawn.pressed.is_none_or(|pressed| pressed == index);
        let (back, fore) = button_colors(
            *button,
            Look {
                enabled: enabled(window, *button),
                dark: drawn.dark,
                fluent,
                active: drawn.active,
                hot,
                pressed: hot && drawn.pressed == Some(index),
            },
        );
        for y in 0..height {
            let row = (y * width) as usize;
            for x in index as i32 * each..(index as i32 + 1) * each {
                let at = row + x as usize;
                pixels[at] = glyph_over(fore, coverage[at] & 0xFF, back);
            }
        }
    }
    Ok((pixels, width, height))
}

/// Gives the window of the buttons of window the pixels of its buttons. Call it on the UI thread.
pub(super) fn paint_buttons(window: HWND) -> Result<(), String> {
    let Some(buttons) = titlebar_of(window).and_then(|titlebar| titlebar.buttons) else {
        return Ok(());
    };
    let (pixels, width, height) = render_buttons(window)?;
    let mut section = Section::new(width, height)?;
    section.pixels().copy_from_slice(&pixels);
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let origin = POINT::default();
    // AC_SRC_OVER with the constant alpha 255 and AC_SRC_ALPHA, the per-pixel alpha of premultiplied pixels.
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        UpdateLayeredWindow(
            buttons,
            None,
            None,
            Some(&raw const size),
            Some(section.context),
            Some(&raw const origin),
            COLORREF(0),
            Some(&raw const blend),
            ULW_ALPHA,
        )
    }
    .map_err(|e| {
        format!(
            "window buttons of window {:#x} UpdateLayeredWindow: {e}",
            window.0 as Handle
        )
    })
}

/// Draws the buttons of window in the dark or the light scheme, which the theme of its page gives. Call it on the UI thread.
pub(super) fn set_buttons_dark(window: Handle, dark: bool) -> Result<(), String> {
    let native = HWND(window as *mut c_void);
    let before = titlebar_state(native)?;
    if before.dark == dark {
        return Ok(());
    }
    update_titlebar(native, |titlebar| titlebar.dark = dark);
    paint_buttons(native)
}

/// The BUTTON child windows of the window of the buttons buttons, from the first child.
fn element_windows(buttons: HWND) -> Vec<HWND> {
    let mut children = Vec::new();
    // default: GetWindow answers a null window, which windows reports as an error, after the last child window.
    let mut child = unsafe { GetWindow(buttons, GW_CHILD) }.ok();
    while let Some(current) = child {
        children.push(current);
        // default: GetWindow answers a null window, which windows reports as an error, after the last child window.
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    children
}

/// Gives the window of the buttons buttons of window, width by height pixels, one BUTTON child window for each shown button at its place,
/// with the name of its command and enabled when window takes the command; it creates and destroys the BUTTON windows that the shown
/// buttons need.
fn place_elements(window: HWND, buttons: HWND, width: i32, height: i32) -> Result<(), String> {
    let shown = shown_buttons(window);
    let maximized = unsafe { IsZoomed(window) }.as_bool();
    let mut children = element_windows(buttons);
    while children.len() > shown.len() {
        if let Some(extra) = children.pop() {
            unsafe { DestroyWindow(extra) }.map_err(|e| error("destroy a button element", e))?;
        }
    }
    let each = width / shown.len() as i32;
    for (index, button) in shown.iter().enumerate() {
        let name: Vec<u16> = button.name(maximized).encode_utf16().chain([0]).collect();
        let child = match children.get(index) {
            Some(child) => *child,
            None => {
                // WS_EX_NOPARENTNOTIFY keeps the creation from the parent notice, which lays the buttons out again.
                let child = unsafe {
                    CreateWindowExW(
                        WS_EX_NOPARENTNOTIFY,
                        w!("BUTTON"),
                        PCWSTR(name.as_ptr()),
                        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                        0,
                        0,
                        0,
                        0,
                        Some(buttons),
                        Some(HMENU(index as *mut c_void)),
                        None,
                        None,
                    )
                }
                .map_err(|e| error("button element", e))?;
                if !unsafe {
                    SetWindowSubclass(child, Some(element_procedure), ELEMENT_SUBCLASS, 0)
                }
                .as_bool()
                {
                    return Err(error(
                        "button element subclass",
                        ::windows::core::Error::from_thread(),
                    ));
                }
                child
            }
        };
        let mut current = [0u16; 16];
        let length = unsafe { GetWindowTextW(child, &mut current) } as usize;
        if current[..length] != name[..name.len() - 1] {
            unsafe { SetWindowTextW(child, PCWSTR(name.as_ptr())) }
                .map_err(|e| error("button element name", e))?;
        }
        let take = enabled(window, *button);
        if unsafe { IsWindowEnabled(child) }.as_bool() != take {
            // EnableWindow answers whether the window was disabled before, not a failure.
            let _was_disabled = unsafe { EnableWindow(child, take) };
        }
        unsafe {
            SetWindowPos(
                child,
                None,
                index as i32 * each,
                0,
                each,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .map_err(|e| error("place a button element", e))?;
    }
    Ok(())
}

/// The id of the subclass of the BUTTON windows of the window buttons.
const ELEMENT_SUBCLASS: usize = 0x736f_6b62;

/// The subclass of a BUTTON window of the window buttons: its hit test passes the pointer to the window of the buttons, and its click
/// tells the window of the buttons that the button was clicked without taking the focus or the mouse capture.
unsafe extern "system" fn element_procedure(
    element: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        BM_CLICK => {
            if unsafe { IsWindowEnabled(element) }.as_bool() {
                let id = unsafe { GetDlgCtrlID(element) } as usize;
                let buttons = unsafe { GetAncestor(element, GA_PARENT) };
                // The window of the buttons runs the command, and the window may close during the call.
                let _handled = unsafe {
                    SendMessageW(
                        buttons,
                        WM_COMMAND,
                        Some(WPARAM(id | ((BN_CLICKED as usize) << 16))),
                        Some(LPARAM(element.0 as isize)),
                    )
                };
            }
            LRESULT(0)
        }
        _ => unsafe { DefSubclassProc(element, message, wparam, lparam) },
    }
}

/// Sends window the system command of its shown button index, as the caption buttons of the system send it, when window takes it.
fn run_command(window: HWND, index: usize) {
    let shown = shown_buttons(window);
    let Some(button) = shown.get(index).filter(|button| enabled(window, **button)) else {
        return;
    };
    let maximized = unsafe { IsZoomed(window) }.as_bool();
    // Sent, as the caption buttons of the system send it; the window may close during the call, and its answer is 0 for a handled
    // command.
    let _handled = unsafe {
        SendMessageW(
            window,
            WM_SYSCOMMAND,
            Some(WPARAM(button.command(maximized) as usize)),
            None,
        )
    };
}

/// The index of the button of window under the screen point of a non-client mouse message.
fn button_at(window: HWND, buttons: HWND, lparam: LPARAM) -> Option<usize> {
    let mut point = POINT {
        x: i32::from(lparam.0 as u16 as i16),
        y: i32::from((lparam.0 >> 16) as u16 as i16),
    };
    // ScreenToClient fails only for a window that is gone, whose point then lies outside the buttons.
    let _converted = unsafe { ScreenToClient(buttons, &mut point) };
    // default: a window whose buttons have no area has no button under the point.
    let (_, width, height) = buttons_area(window).ok()?;
    let count = shown_buttons(window).len() as i32;
    if point.x < 0 || point.y < 0 || point.x >= width || point.y >= height || width < count {
        return None;
    }
    Some((point.x / (width / count)).min(count - 1) as usize)
}

/// The index of the enabled button of window under the screen point of a non-client mouse message.
fn enabled_button_at(window: HWND, buttons: HWND, lparam: LPARAM) -> Option<usize> {
    button_at(window, buttons, lparam)
        .filter(|index| enabled(window, shown_buttons(window)[*index]))
}

/// Sets the button under the pointer and the pressed button of window, and draws the buttons again when they changed.
fn set_button_state(window: HWND, hot: Option<usize>, pressed: Option<usize>) {
    let changed = update_titlebar(window, |titlebar| {
        let changed = titlebar.hot != hot || titlebar.pressed != pressed;
        titlebar.hot = hot;
        titlebar.pressed = pressed;
        changed
    });
    if changed == Some(true)
        && let Err(failure) = paint_buttons(window)
    {
        super::application_log::log_error("window buttons", failure);
    }
}

/// The window procedure of the window of the buttons.
unsafe extern "system" fn procedure(
    buttons: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The parent of the window of the buttons is the window whose buttons it shows.
    let window = unsafe { GetAncestor(buttons, GA_PARENT) };
    let Some(state) = titlebar_of(window) else {
        return unsafe { DefWindowProcW(buttons, message, wparam, lparam) };
    };
    let shown = shown_buttons(window);
    match message {
        WM_NCHITTEST => {
            let hit = enabled_button_at(window, buttons, lparam)
                .map_or(HTCLIENT, |index| shown[index].hit_test());
            return LRESULT(hit as isize);
        }
        WM_NCMOUSEMOVE => {
            set_button_state(
                window,
                enabled_button_at(window, buttons, lparam),
                state.pressed,
            );
            if !state.tracking {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: buttons,
                    dwHoverTime: 0,
                };
                match unsafe { TrackMouseEvent(&mut track) } {
                    Ok(()) => {
                        update_titlebar(window, |titlebar| titlebar.tracking = true);
                    }
                    Err(e) => super::application_log::log_error(
                        "window buttons",
                        format!("window {:#x} TrackMouseEvent: {e}", window.0 as Handle),
                    ),
                }
            }
            // The default window procedure opens the Snap layouts of Windows 11 over HTMAXBUTTON.
        }
        WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
            update_titlebar(window, |titlebar| titlebar.tracking = false);
            set_button_state(window, None, None);
            return LRESULT(0);
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            // The default window procedure would run the caption buttons of the system on this child window.
            if let Some(index) = enabled_button_at(window, buttons, lparam) {
                set_button_state(window, Some(index), Some(index));
            }
            return LRESULT(0);
        }
        WM_NCLBUTTONUP => {
            let index = button_at(window, buttons, lparam);
            set_button_state(window, index, None);
            if let Some(index) = index.filter(|index| state.pressed == Some(*index)) {
                run_command(window, index);
            }
            return LRESULT(0);
        }
        WM_COMMAND if (wparam.0 >> 16) as u32 == BN_CLICKED => {
            // The click of a BUTTON window of the buttons, which UI Automation sends through the Invoke pattern.
            run_command(window, wparam.0 & 0xFFFF);
            return LRESULT(0);
        }
        WM_NCRBUTTONDOWN | WM_NCRBUTTONUP | WM_NCRBUTTONDBLCLK => return LRESULT(0),
        _ => {}
    }
    unsafe { DefWindowProcW(buttons, message, wparam, lparam) }
}

/// The window after which SetWindowPos places a child window of parent at the top of the child windows of parent: the window buttons of
/// parent, so the child stands directly below them, or HWND_TOP for a parent without window buttons.
pub(super) fn top_place(parent: HWND) -> HWND {
    titlebar_of(parent)
        .and_then(|titlebar| titlebar.buttons)
        // default: a parent without window buttons places the child at the top of its child windows.
        .unwrap_or(HWND_TOP)
}

#[cfg(test)]
#[path = "window_buttons_test.rs"]
mod tests;
