//! The file drop of the main web view of a window on Windows.
//!
//! WebView2 takes a drop of files from another application into its page and gives the page no path of them. The platform therefore
//! turns that capability of the web view off (`AllowExternalDrop`) and registers its own OLE drop target on the window of the main web
//! view and on each descendant window of it in this process, as the drop target of the WebView2 lies in such a descendant window. OLE
//! gives a drag to the target of the window under the pointer or of the nearest ancestor window with one, so each drag over the window
//! reaches a target of the platform. A drag that offers file paths (`CF_HDROP`) is accepted as a copy, and its drop is delivered to the
//! receiver of the host as `{"urls":[...],"x":..,"y":..}`, the form of the other systems; a drag that offers no file path is refused,
//! so the pointer shows that the window takes no drop of it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::OsString;
use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use ::windows::Win32::Foundation::{
    DRAGDROP_E_NOTREGISTERED, DV_E_CLIPFORMAT, DV_E_DVASPECT, DV_E_FORMATETC, DV_E_LINDEX,
    DV_E_TYMED, HWND, LPARAM, LRESULT, POINT, POINTL, RECT, S_FALSE, S_OK, WPARAM,
};
use ::windows::Win32::Graphics::Gdi::ScreenToClient;
use ::windows::Win32::Storage::FileSystem::GetLongPathNameW;
use ::windows::Win32::System::Com::{
    CoTaskMemFree, DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL,
};
use ::windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    OleInitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use ::windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::Shell::{
    DefSubclassProc, DragQueryFileW, HDROP, IShellItemArray, RemoveWindowSubclass,
    SHCreateShellItemArrayFromDataObject, SIGDN_DESKTOPABSOLUTEPARSING, SetWindowSubclass,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetWindowThreadProcessId, WM_DESTROY,
};
use ::windows::core::{BOOL, Interface, PCWSTR, Ref, implement};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Controller, ICoreWebView2Controller4,
};

use super::ui_thread::error;
use crate::platform::Handle;

/// The function of the host that receives the JSON of each drop.
type Receive = dyn Fn(String);

/// The file drop of one window: its receiver, which the targets refer to weakly, and the windows on which the platform registered a
/// drop target.
struct FileDrop {
    receive: Rc<Box<Receive>>,
    registered: Vec<HWND>,
}

thread_local! {
    /// Whether start_thread_ole started OLE on this thread.
    static OLE_STARTED: Cell<bool> = const { Cell::new(false) };
    /// The file drops of the windows of the UI thread, by window. OLE calls the targets on this thread.
    static DROPS: RefCell<HashMap<Handle, FileDrop>> = RefCell::default();
}

/// The identifier of the subclass procedure that ends the file drop of a window at its destruction.
const SUBCLASS: usize = 0x736f_6b64;

/// Delivers each drop of files on the window of the main web view main, a registered main web view, to receive. A second call for the
/// same window replaces the receiver. Call it on the UI thread, whose OLE apartment takes the drops.
pub fn file_drop(main: Handle, receive: Box<Receive>) -> Result<(), String> {
    let view = super::webview::main_view(main).map_err(|e| format!("file drop: {e}"))?;
    let window = view.window;
    allow_external_drop(&view.controller, false).map_err(|e| format!("file drop: {e}"))?;
    start_thread_ole().map_err(|e| format!("file drop: {e}"))?;
    end(window);
    let receive = Rc::new(receive);
    let target = || -> IDropTarget {
        Target::new(window, view.controller.clone(), Rc::downgrade(&receive)).into()
    };
    register(window, &target()).map_err(|e| {
        format!(
            "file drop: the window {:#x} takes no drop target: {e}",
            window.0 as Handle
        )
    })?;
    let mut registered = vec![window];
    let children = match descendants(window) {
        Ok(children) => children,
        Err(e) => {
            revoke(&registered);
            return Err(format!("file drop: {e}"));
        }
    };
    for child in children {
        if let Err(e) = register(child, &target()) {
            revoke(&registered);
            return Err(format!(
                "file drop: the window {:#x} takes no drop target: {e}",
                child.0 as Handle
            ));
        }
        registered.push(child);
    }
    if !unsafe { SetWindowSubclass(window, Some(destroyed), SUBCLASS, 0) }.as_bool() {
        revoke(&registered);
        return Err(format!(
            "file drop: the window {:#x} was not subclassed: {}",
            window.0 as Handle,
            ::windows::core::Error::from_thread()
        ));
    }
    DROPS.with(|drops| {
        drops.borrow_mut().insert(
            window.0 as Handle,
            FileDrop {
                receive,
                registered,
            },
        )
    });
    Ok(())
}

/// Registers target as the drop target of window in place of the target that window had.
fn register(window: HWND, target: &IDropTarget) -> Result<(), String> {
    // A window that has no target of its own refuses its revoke, which leaves nothing to revoke.
    if let Err(e) = unsafe { RevokeDragDrop(window) }
        && e.code() != DRAGDROP_E_NOTREGISTERED
    {
        return Err(error("RevokeDragDrop", e));
    }
    unsafe { RegisterDragDrop(window, target) }.map_err(|e| error("RegisterDragDrop", e))
}

/// Starts OLE on the calling thread once. RegisterDragDrop answers E_OUTOFMEMORY in a process in which no thread started OLE, as a
/// framework may start only the apartment that WebView2 requires. OLE stays for the life of the thread, which runs the windows whose
/// targets it holds; a thread on which the framework started OLE before answers S_FALSE, which counts as started.
fn start_thread_ole() -> Result<(), String> {
    if OLE_STARTED.get() {
        return Ok(());
    }
    unsafe { OleInitialize(None) }.map_err(|e| error("OleInitialize", e))?;
    OLE_STARTED.set(true);
    Ok(())
}

/// Turns the drop of the WebView2 of controller on or off.
pub(super) fn allow_external_drop(
    controller: &ICoreWebView2Controller,
    allowed: bool,
) -> Result<(), String> {
    let controller = controller
        .cast::<ICoreWebView2Controller4>()
        .map_err(|e| error("ICoreWebView2Controller4", e))?;
    unsafe { controller.SetAllowExternalDrop(allowed) }
        .map_err(|e| error("put_AllowExternalDrop", e))
}

/// The descendant windows of window that belong to this process, in the order of EnumChildWindows. A descendant window of another
/// process, as a window of the WebView2 browser process, takes no drop target of this process; OLE gives a drag over it to the
/// nearest ancestor window with a target.
fn descendants(window: HWND) -> Result<Vec<HWND>, String> {
    unsafe extern "system" fn add(child: HWND, found: LPARAM) -> BOOL {
        // SAFETY: descendants passes its vector, which lives until EnumChildWindows returns.
        unsafe { &mut *(found.0 as *mut Vec<HWND>) }.push(child);
        true.into()
    }
    let mut found = Vec::new();
    // EnumChildWindows answers no failure: its result is the value that the callback returned last.
    let _last =
        unsafe { EnumChildWindows(Some(window), Some(add), LPARAM(&raw mut found as isize)) };
    let own = unsafe { GetCurrentProcessId() };
    let mut owned = Vec::with_capacity(found.len());
    for child in found {
        let mut process = 0;
        if unsafe { GetWindowThreadProcessId(child, Some(&mut process)) } == 0 {
            return Err(format!(
                "the descendant window {:#x} has no process: {}",
                child.0 as Handle,
                ::windows::core::Error::from_thread()
            ));
        }
        if process == own {
            owned.push(child);
        }
    }
    Ok(owned)
}

/// Revokes the targets of the platform on windows. A window that was destroyed lost its target with it.
fn revoke(windows: &[HWND]) {
    for window in windows {
        // A window that the system destroyed before its parent has no target left to revoke, which is the state that the revoke
        // asks for.
        let _revoked = unsafe { RevokeDragDrop(*window) };
    }
}

/// Ends the file drop of window: its targets are revoked and its receiver is released.
fn end(window: HWND) {
    if let Some(FileDrop {
        receive,
        registered,
    }) = DROPS.with(|drops| drops.borrow_mut().remove(&(window.0 as Handle)))
    {
        revoke(&registered);
        // The targets refer to the receiver weakly, so a target that OLE still holds delivers nothing after this release.
        drop(receive);
    }
}

/// The subclass procedure of a window with a file drop: the destruction of the window ends the drop while its descendant windows still
/// exist, because OLE keeps the target of a window that is destroyed without a revoke.
unsafe extern "system" fn destroyed(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_DESTROY {
        end(window);
        // The subclass leaves with the window; a removal that the system refuses names a subclass that is already gone.
        let _removed = unsafe { RemoveWindowSubclass(window, Some(destroyed), SUBCLASS) };
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// The file paths that data offers, or None when it offers none. The paths are read from the shell items of the data when it offers a
/// shell item list, which names a path at any length, and otherwise from its `CF_HDROP`, which a program that offers no shell item
/// list builds. File Explorer offers no `CF_HDROP` when a path holds 260 characters or more, and GetData of the `CF_HDROP` of a data
/// object of SHCreateDataObject fails with ERROR_INSUFFICIENT_BUFFER for such a path, so the shell items come first. A read that fails
/// is an error. A name of Windows is a sequence of UTF-16 code units that need not pair its surrogates, while a file URL of the page
/// names text, which the hosts read back as a path; a name with a code unit without its pair is therefore refused with an error that
/// names it, and no name is changed.
pub(super) fn dropped_paths(data: &IDataObject) -> Result<Option<Vec<PathBuf>>, String> {
    let names = match shell_item_paths(data)? {
        Some(names) => names,
        None => match hdrop_paths(data)? {
            Some(names) => names,
            None => return Ok(None),
        },
    };
    names
        .into_iter()
        .map(|name| match name.to_str() {
            Some(_) => Ok(PathBuf::from(name)),
            None => Err(format!(
                "the dropped path {} holds a UTF-16 code unit without its pair, which no file URL of the page names",
                name.to_string_lossy()
            )),
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// The answers of QueryGetData for a format, medium, aspect or index that the data does not offer.
const NOT_OFFERED: [::windows::core::HRESULT; 5] = [
    DV_E_FORMATETC,
    DV_E_TYMED,
    DV_E_DVASPECT,
    DV_E_LINDEX,
    DV_E_CLIPFORMAT,
];

/// The paths of the `CF_HDROP` of data, or None when data offers none. QueryGetData answers S_OK for a format that GetData gives, and
/// S_FALSE or a `DV_E_*` code for a format that the data does not offer; any other answer and a failed GetData are errors.
fn hdrop_paths(data: &IDataObject) -> Result<Option<Vec<OsString>>, String> {
    let format = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let offered = unsafe { data.QueryGetData(&format) };
    if offered != S_OK {
        if offered == S_FALSE || NOT_OFFERED.contains(&offered) {
            return Ok(None);
        }
        return Err(error("QueryGetData", ::windows::core::Error::from(offered)));
    }
    let mut medium = unsafe { data.GetData(&format) }.map_err(|e| error("GetData", e))?;
    let files = HDROP(unsafe { medium.u.hGlobal }.0);
    let count = unsafe { DragQueryFileW(files, u32::MAX, None) };
    let mut paths = Vec::with_capacity(count as usize);
    for index in 0..count {
        let length = unsafe { DragQueryFileW(files, index, None) } as usize;
        let mut name = vec![0u16; length + 1];
        let copied = unsafe { DragQueryFileW(files, index, Some(&mut name)) } as usize;
        paths.push(OsString::from_wide(&name[..copied]));
    }
    unsafe { ReleaseStgMedium(&mut medium) };
    Ok((!paths.is_empty()).then_some(paths))
}

/// The paths of the shell items of data, or None when data holds no shell item. The path of an item is its parsing name relative to the
/// desktop, read as its long path. The shell gives that name at its full length only to a process that is long-path aware
/// (RtlAreLongPathsEnabled); to any other process it gives a path of more than 260 characters in a form of at most 260 characters, with
/// the short (8.3) names of its folders, or, on a volume that keeps no short names, after the prefix `\\?\`. The Go runtime makes each Go
/// process long-path aware at its start, while a Rust process is long-path aware only when its manifest declares it and the system
/// setting LongPathsEnabled is on, which Windows leaves off; the read therefore takes the long path of each name, so both hosts deliver
/// the same path in any process. An item that is no file of the file system, as a virtual item of the shell, has a parsing name that is
/// no absolute path, which no file URL names, and its drag is refused with an error that names it, as a shell item array without items
/// and a failed read are.
fn shell_item_paths(data: &IDataObject) -> Result<Option<Vec<OsString>>, String> {
    // Data that offers no shell item list answers one of the codes of a format that it does not offer, which leaves the drag without
    // files; any other failure is an error.
    let items = match unsafe { SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(data) } {
        Ok(items) => items,
        Err(e) if NOT_OFFERED.contains(&e.code()) => return Ok(None),
        Err(e) => return Err(error("SHCreateShellItemArrayFromDataObject", e)),
    };
    let count = unsafe { items.GetCount() }.map_err(|e| error("IShellItemArray::GetCount", e))?;
    if count == 0 {
        return Err("the dropped shell item array holds no item".into());
    }
    let mut paths = Vec::with_capacity(count as usize);
    for index in 0..count {
        let item = unsafe { items.GetItemAt(index) }
            .map_err(|e| error("IShellItemArray::GetItemAt", e))?;
        let name = unsafe { item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) }
            .map_err(|e| error("IShellItem::GetDisplayName", e))?;
        let path = without_verbatim_prefix(unsafe { name.as_wide() });
        unsafe { CoTaskMemFree(Some(name.0 as *const c_void)) };
        if !std::path::Path::new(&OsString::from_wide(&path)).is_absolute() {
            return Err(format!(
                "the dropped item {} is no file of the file system",
                OsString::from_wide(&path).to_string_lossy()
            ));
        }
        paths.push(OsString::from_wide(&long_path(&path)?));
    }
    Ok(Some(paths))
}

/// path without the prefix `\\?\`, and the path of a share `\\?\UNC\server\share` as `\\server\share`.
fn without_verbatim_prefix(path: &[u16]) -> Vec<u16> {
    let share: Vec<u16> = r"\\?\UNC\".encode_utf16().collect();
    let verbatim: Vec<u16> = r"\\?\".encode_utf16().collect();
    if let Some(rest) = path.strip_prefix(share.as_slice()) {
        r"\\".encode_utf16().chain(rest.iter().copied()).collect()
    } else if let Some(rest) = path.strip_prefix(verbatim.as_slice()) {
        rest.to_vec()
    } else {
        path.to_vec()
    }
}

/// The long path of the absolute path: the path with the long name of each of its folders and its file, at any length. GetLongPathNameW
/// reads a path of more than 260 characters in a process that is not long-path aware only after the prefix `\\?\`, which it keeps in its
/// answer, so the path is given with the prefix and answered without it. A path that names no file is an error.
fn long_path(path: &[u16]) -> Result<Vec<u16>, String> {
    let share: Vec<u16> = r"\\".encode_utf16().collect();
    let mut verbatim: Vec<u16> = match path.strip_prefix(share.as_slice()) {
        Some(rest) => r"\\?\UNC\"
            .encode_utf16()
            .chain(rest.iter().copied())
            .collect(),
        None => r"\\?\".encode_utf16().chain(path.iter().copied()).collect(),
    };
    verbatim.push(0);
    let mut long: Vec<u16> = Vec::new();
    loop {
        // GetLongPathNameW answers the length of the path that it copied, without its NUL, when the buffer holds the path, the length
        // of the buffer that the path needs, with its NUL, when the buffer does not, and 0 when it fails.
        let buffer = (!long.is_empty()).then_some(long.as_mut_slice());
        let length = unsafe { GetLongPathNameW(PCWSTR(verbatim.as_ptr()), buffer) } as usize;
        if length == 0 {
            return Err(error(
                "GetLongPathNameW",
                ::windows::core::Error::from_thread(),
            ));
        }
        if length < long.len() {
            return Ok(without_verbatim_prefix(&long[..length]));
        }
        long.resize(length, 0);
    }
}

/// The file URL of path: a directory ends with a slash, as the drop of the other systems writes it.
pub(super) fn file_url(path: &std::path::Path) -> Result<String, String> {
    let url = if path.is_dir() {
        url::Url::from_directory_path(path)
    } else {
        url::Url::from_file_path(path)
    };
    url.map(String::from)
        .map_err(|()| format!("the dropped path {} is no absolute path", path.display()))
}

/// The JSON of a drop of paths at the page point (x, y), the form of the other systems.
pub(super) fn drop_json(paths: &[PathBuf], x: i32, y: i32) -> Result<String, String> {
    let urls = paths
        .iter()
        .map(|path| file_url(path))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(serde_json::json!({"urls": urls, "x": x, "y": y}).to_string())
}

/// The point of the page of the web view controller in window under the screen point: the client point of window less the origin of
/// the web view, in the pixels of the page, which are the pixels of the screen divided by the scale of window.
pub(super) fn page_point(
    window: HWND,
    controller: &ICoreWebView2Controller,
    screen: POINTL,
) -> Result<(i32, i32), String> {
    let mut point = POINT {
        x: screen.x,
        y: screen.y,
    };
    if !unsafe { ScreenToClient(window, &mut point) }.as_bool() {
        return Err(format!(
            "window {:#x}: the screen point has no client point",
            window.0 as Handle
        ));
    }
    let mut bounds = RECT::default();
    unsafe { controller.Bounds(&mut bounds) }.map_err(|e| error("web view bounds", e))?;
    let dpi = unsafe { GetDpiForWindow(window) };
    if dpi == 0 {
        return Err(format!(
            "window {:#x}: the window has no DPI",
            window.0 as Handle
        ));
    }
    let scale = f64::from(dpi) / 96.0;
    Ok((
        (f64::from(point.x - bounds.left) / scale).round() as i32,
        (f64::from(point.y - bounds.top) / scale).round() as i32,
    ))
}

/// The drop target of a window with a file drop. It refers to the receiver weakly, because OLE may hold a target after its revoke.
#[implement(IDropTarget)]
pub(super) struct Target {
    window: HWND,
    controller: ICoreWebView2Controller,
    receive: Weak<Box<Receive>>,
    /// The effect that the drag over the window answers: a copy for a drag that offers file paths, nothing otherwise.
    effect: Cell<DROPEFFECT>,
}

impl Target {
    pub(super) fn new(
        window: HWND,
        controller: ICoreWebView2Controller,
        receive: Weak<Box<Receive>>,
    ) -> Self {
        Self {
            window,
            controller,
            receive,
            effect: Cell::new(DROPEFFECT_NONE),
        }
    }

    /// Delivers the drop of paths at the screen point to the receiver, or writes its failure to the application log; a drop has no
    /// caller to answer.
    fn deliver(&self, paths: &[PathBuf], screen: POINTL) {
        let Some(receive) = self.receive.upgrade() else {
            // The file drop of the window ended, and OLE still held this target; the drop belongs to no receiver.
            return super::application_log::log_error(
                "file drop",
                format!(
                    "window {:#x}: a drop arrived after the end of the file drop",
                    self.window.0 as Handle
                ),
            );
        };
        match page_point(self.window, &self.controller, screen)
            .and_then(|(x, y)| drop_json(paths, x, y))
        {
            Ok(json) => receive(json),
            Err(failure) => super::application_log::log_error("file drop", failure),
        }
    }
}

/// Writes effect through the pointer of OLE.
fn answer(effect: *mut DROPEFFECT, value: DROPEFFECT) {
    // SAFETY: OLE passes a valid pointer to the effect of each call of a drop target.
    unsafe { *effect = value };
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> ::windows::core::Result<()> {
        let files = match data.as_ref().map(dropped_paths) {
            Some(Ok(paths)) => paths.is_some(),
            Some(Err(failure)) => {
                super::application_log::log_error("file drop", failure);
                false
            }
            None => false,
        };
        self.effect.set(if files {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        });
        answer(effect, self.effect.get());
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        _point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> ::windows::core::Result<()> {
        answer(effect, self.effect.get());
        Ok(())
    }

    fn DragLeave(&self) -> ::windows::core::Result<()> {
        self.effect.set(DROPEFFECT_NONE);
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> ::windows::core::Result<()> {
        self.effect.set(DROPEFFECT_NONE);
        match data.as_ref().map(dropped_paths) {
            Some(Ok(Some(paths))) => {
                answer(effect, DROPEFFECT_COPY);
                self.deliver(&paths, *point);
            }
            Some(Err(failure)) => {
                super::application_log::log_error("file drop", failure);
                answer(effect, DROPEFFECT_NONE);
            }
            Some(Ok(None)) | None => answer(effect, DROPEFFECT_NONE),
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "file_drop_test.rs"]
mod tests;
