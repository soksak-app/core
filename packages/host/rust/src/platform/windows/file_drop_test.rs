use super::*;

use std::sync::{Arc, Mutex};

use ::windows::Win32::Foundation::{HGLOBAL, RECT};
use ::windows::Win32::Graphics::Gdi::ClientToScreen;
use ::windows::Win32::System::Com::STGMEDIUM;
use ::windows::Win32::System::Memory::{GHND, GlobalAlloc, GlobalLock, GlobalUnlock};
use ::windows::Win32::System::Ole::OleInitialize;
use ::windows::Win32::UI::Shell::{DROPFILES, SHCreateDataObject};
use ::windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WINDOW_EX_STYLE, WS_CHILD};
use ::windows::core::w;

use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

/// Starts OLE on the test thread, as the framework starts it on its UI thread.
fn start_ole() {
    unsafe { OleInitialize(None) }.expect("OLE did not start on the test thread");
}

/// A data object of the shell that offers paths as CF_HDROP, as the shell offers the files that a person drags.
fn files_data(paths: &[&std::path::Path]) -> IDataObject {
    let data: IDataObject =
        unsafe { SHCreateDataObject(None, None, None) }.expect("the test data object was not made");
    let mut names: Vec<u16> = Vec::new();
    for path in paths {
        names.extend(path.as_os_str().encode_wide_lossless());
        names.push(0);
    }
    names.push(0);
    let header = std::mem::size_of::<DROPFILES>();
    let size = header + names.len() * 2;
    let memory = unsafe { GlobalAlloc(GHND, size) }.expect("the test drop was not allocated");
    let base = unsafe { GlobalLock(memory) }.cast::<u8>();
    unsafe {
        base.cast::<DROPFILES>().write(DROPFILES {
            pFiles: header as u32,
            fWide: true.into(),
            ..Default::default()
        });
        std::ptr::copy_nonoverlapping(
            names.as_ptr().cast::<u8>(),
            base.add(header),
            names.len() * 2,
        );
    }
    // GlobalUnlock answers an error when the lock count reaches zero, which is the end of the only lock.
    let _unlocked = unsafe { GlobalUnlock(memory) };
    set_medium(&data, CF_HDROP.0, memory);
    data
}

/// Gives the data object the global memory of format, which the data object then owns.
fn set_medium(data: &IDataObject, format: u16, memory: HGLOBAL) {
    let format = FORMATETC {
        cfFormat: format,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    };
    medium.u.hGlobal = memory;
    unsafe { data.SetData(&format, &medium, true) }.expect("the test data was not set");
}

/// The wide text of an OS string, for the names of a test drop.
trait Wide {
    fn encode_wide_lossless(&self) -> Vec<u16>;
}

impl Wide for std::ffi::OsStr {
    fn encode_wide_lossless(&self) -> Vec<u16> {
        std::os::windows::ffi::OsStrExt::encode_wide(self).collect()
    }
}

/// A file and a directory that a test drops, removed with the test.
struct Dropped {
    root: PathBuf,
}

impl Dropped {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("soksak-file-drop-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("folder")).expect("the test folder was not made");
        std::fs::write(root.join("a file.txt"), b"dropped").expect("the test file was not written");
        Self { root }
    }
}

impl std::ops::Drop for Dropped {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).expect("the test files were not removed");
    }
}

/// The screen point of the client point (x, y) of window.
fn screen_point(window: &TestWindow, x: i32, y: i32) -> POINTL {
    let mut point = POINT { x, y };
    assert!(unsafe { ClientToScreen(window.0, &mut point) }.as_bool());
    POINTL {
        x: point.x,
        y: point.y,
    }
}

/// The page pixels of a length of client pixels of window.
fn page_pixels(window: &TestWindow, length: i32) -> i32 {
    let scale = f64::from(unsafe { GetDpiForWindow(window.0) }) / 96.0;
    (f64::from(length) / scale).round() as i32
}

/// The drops that a receiver of a test took.
type Received = Arc<Mutex<Vec<String>>>;

fn receiver() -> (Rc<Box<Receive>>, Received) {
    let received = Received::default();
    let taking = received.clone();
    let receive: Box<Receive> =
        Box::new(move |json| taking.lock().expect("the test receiver failed").push(json));
    (Rc::new(receive), received)
}

// contract: platform.windows.file-drop.drop-delivers-file-urls
#[test]
fn a_drop_of_files_delivers_their_urls_at_the_page_point() {
    let _desktop = hold_desktop();
    start_ole();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    let bounds = RECT {
        left: 10,
        top: 20,
        right: 310,
        bottom: 220,
    };
    unsafe { main.0.SetBounds(bounds) }.expect("the test web view was not placed");
    let (receive, received) = receiver();
    let target: IDropTarget = Target::new(window.0, main.0.clone(), Rc::downgrade(&receive)).into();
    let dropped = Dropped::new("urls");
    let file = dropped.root.join("a file.txt");
    let folder = dropped.root.join("folder");
    let data = files_data(&[&file, &folder]);
    let point = screen_point(&window, 110, 220);
    let mut effect = DROPEFFECT_NONE;
    unsafe { target.DragEnter(&data, MODIFIERKEYS_FLAGS(0), point, &mut effect) }
        .expect("the drag did not enter");
    assert_eq!(effect, DROPEFFECT_COPY);
    unsafe { target.Drop(&data, MODIFIERKEYS_FLAGS(0), point, &mut effect) }
        .expect("the drop failed");
    assert_eq!(effect, DROPEFFECT_COPY);
    let expected = serde_json::json!({
        "urls": [
            url::Url::from_file_path(&file).expect("no file URL").to_string(),
            url::Url::from_directory_path(&folder).expect("no folder URL").to_string(),
        ],
        "x": page_pixels(&window, 100),
        "y": page_pixels(&window, 200),
    })
    .to_string();
    assert_eq!(
        *received.lock().expect("the test receiver failed"),
        vec![expected]
    );
    assert!(
        received.lock().expect("the test receiver failed")[0].contains("/folder/\""),
        "a folder URL ends with a slash"
    );
}

// contract: platform.windows.file-drop.drag-without-files-is-refused
#[test]
fn a_drag_without_files_is_refused() {
    let _desktop = hold_desktop();
    start_ole();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    let (receive, received) = receiver();
    let target: IDropTarget = Target::new(window.0, main.0.clone(), Rc::downgrade(&receive)).into();
    let data: IDataObject =
        unsafe { SHCreateDataObject(None, None, None) }.expect("the test data object was not made");
    let point = screen_point(&window, 5, 5);
    let mut effect = DROPEFFECT_COPY;
    unsafe { target.DragEnter(&data, MODIFIERKEYS_FLAGS(0), point, &mut effect) }
        .expect("the drag did not enter");
    assert_eq!(effect, DROPEFFECT_NONE);
    effect = DROPEFFECT_COPY;
    unsafe { target.DragOver(MODIFIERKEYS_FLAGS(0), point, &mut effect) }
        .expect("the drag did not move");
    assert_eq!(effect, DROPEFFECT_NONE);
    unsafe { target.Drop(&data, MODIFIERKEYS_FLAGS(0), point, &mut effect) }
        .expect("the drop failed");
    assert_eq!(effect, DROPEFFECT_NONE);
    assert!(
        received
            .lock()
            .expect("the test receiver failed")
            .is_empty()
    );
}

// contract: platform.windows.file-drop.main-web-view-takes-no-external-drop
#[test]
fn the_file_drop_takes_the_drops_of_the_main_web_view_window() {
    let _desktop = hold_desktop();
    start_ole();
    let window = TestWindow::new();
    let child = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            None,
            WS_CHILD,
            0,
            0,
            10,
            10,
            Some(window.0),
            None,
            None,
            None,
        )
    }
    .expect("the test child window was not made");
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    assert_eq!(file_drop(main.id(), Box::new(|_| {})), Ok(()));
    let mut allowed = BOOL::from(true);
    let controller = main
        .0
        .cast::<ICoreWebView2Controller4>()
        .expect("no ICoreWebView2Controller4");
    unsafe { controller.AllowExternalDrop(&mut allowed) }.expect("the drop setting was not read");
    assert!(
        !allowed.as_bool(),
        "the web view still takes external drops"
    );
    let registered = DROPS.with(|drops| drops.borrow()[&window.handle()].registered.clone());
    assert_eq!(registered.first(), Some(&window.0));
    assert!(
        registered.contains(&child),
        "the descendant window has no drop target"
    );
    // A second file drop of the window replaces the first one.
    assert_eq!(file_drop(main.id(), Box::new(|_| {})), Ok(()));
    let again = DROPS.with(|drops| drops.borrow()[&window.handle()].registered.len());
    assert_eq!(again, registered.len());
}

// contract: platform.windows.file-drop.main-web-view-takes-no-external-drop
#[test]
fn a_web_view_that_is_no_main_web_view_takes_no_file_drop() {
    let _desktop = hold_desktop();
    start_ole();
    let window = TestWindow::new();
    let view = TestWebview::new(&window);
    assert_eq!(
        file_drop(view.id(), Box::new(|_| {})),
        Err(format!(
            "file drop: the web view {:#x} is no registered main web view",
            view.id()
        ))
    );
}

/// The variable that names the process of the_file_drop_starts_ole_in_a_process_with_only_com that registers the file drop.
const OLE_CHILD: &str = "SOKSAK_TEST_FILE_DROP_OLE_CHILD";

// contract: platform.windows.file-drop.main-web-view-takes-no-external-drop
#[test]
fn the_file_drop_starts_ole_in_a_process_with_only_com() {
    if std::env::var_os(OLE_CHILD).is_some() {
        let _desktop = hold_desktop();
        // The test web view starts COM on the thread of the test, and no thread of this process started OLE.
        let window = TestWindow::new();
        let main = TestWebview::new(&window);
        set_main(window.handle(), main.id()).expect("the main web view was not registered");
        assert_eq!(file_drop(main.id(), Box::new(|_| {})), Ok(()));
        return;
    }
    // The child holds the desktop lock while it shows its web view, so this process, which waits for the child, does not hold it.
    // OLE that a thread of the process started lets RegisterDragDrop succeed on the other threads, so the drop runs in a process of its
    // own, as in a framework that starts only the apartment that WebView2 requires.
    let output = std::process::Command::new(std::env::current_exe().expect("no test program"))
        .args([
            "--exact",
            "platform::windows::file_drop::tests::the_file_drop_starts_ole_in_a_process_with_only_com",
            "--test-threads=1",
        ])
        .env(OLE_CHILD, "1")
        .output()
        .expect("the child did not run");
    assert!(
        output.status.success(),
        "the file drop of the child failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

// contract: platform.windows.file-drop.drop-delivers-file-urls
#[test]
fn a_drop_of_a_path_of_260_characters_or_more_delivers_the_path() {
    let _desktop = hold_desktop();
    use ::windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use ::windows::Win32::UI::Shell::{
        ILClone, ILFindLastID, ILFree, ILRemoveLastID, SHParseDisplayName,
    };
    use ::windows::core::HSTRING;
    start_ole();
    let dropped = Dropped::new("long");
    // A folder of a name of 200 characters in a folder of another 200 holds a path longer than 260 characters.
    let long = dropped.root.join("d".repeat(200)).join("e".repeat(200));
    std::fs::create_dir_all(&long).expect("the long test folder was not made");
    assert!(long.as_os_str().len() > 260);
    let name = HSTRING::from(long.as_os_str());
    let mut item: *mut ITEMIDLIST = std::ptr::null_mut();
    unsafe { SHParseDisplayName(&name, None, &mut item, 0, None) }
        .expect("the shell did not parse the long path");
    // The shell names the items of a data object relative to their folder, as File Explorer does; a data object of a list relative
    // to the desktop offers no shell item list (DV_E_FORMATETC).
    let folder = unsafe { ILClone(item.cast_const()) };
    assert!(!folder.is_null(), "ILClone answered no list");
    assert!(
        unsafe { ILRemoveLastID(Some(folder)) }.as_bool(),
        "ILRemoveLastID removed no item"
    );
    let child = unsafe { ILFindLastID(item.cast_const()) };
    let data: IDataObject =
        unsafe { SHCreateDataObject(Some(folder.cast_const()), Some(&[child.cast_const()]), None) }
            .expect("the test data object was not made");
    unsafe { ILFree(Some(folder.cast_const())) };
    unsafe { ILFree(Some(item.cast_const())) };
    // The shell items of the data hold the path whatever its length.
    assert_eq!(
        shell_item_paths(&data),
        Ok(Some(vec![long.clone().into_os_string()]))
    );
    assert_eq!(dropped_paths(&data), Ok(Some(vec![long])));
}

// contract: platform.windows.file-drop.drop-delivers-file-urls
#[test]
fn a_short_or_verbatim_name_of_a_dropped_path_is_read_as_its_long_path() {
    let _desktop = hold_desktop();
    use ::windows::Win32::Storage::FileSystem::GetShortPathNameW;
    use std::os::windows::ffi::OsStrExt;
    let dropped = Dropped::new("names");
    let long = dropped.root.join("d".repeat(200)).join("e".repeat(200));
    std::fs::create_dir_all(&long).expect("the long test folder was not made");
    let wide: Vec<u16> = long.as_os_str().encode_wide().collect();
    let verbatim: Vec<u16> = r"\\?\".encode_utf16().chain(wide.iter().copied()).collect();
    // The shell gives a process that is not long-path aware the path with the short (8.3) names of its folders where the volume keeps
    // short names, the form that GetShortPathNameW gives, which is the long path on a volume that keeps none.
    let name: Vec<u16> = verbatim.iter().copied().chain([0]).collect();
    let mut short = vec![0u16; 32768];
    let length = unsafe { GetShortPathNameW(PCWSTR(name.as_ptr()), Some(&mut short)) } as usize;
    assert!(
        length > 0 && length < short.len(),
        "GetShortPathNameW failed: {}",
        ::windows::core::Error::from_thread()
    );
    let short = without_verbatim_prefix(&short[..length]);
    assert_eq!(long_path(&short), Ok(wide.clone()));
    // On a volume that keeps no short names the shell gives the path after the prefix \\?\.
    assert_eq!(without_verbatim_prefix(&verbatim), wide);
    assert_eq!(
        long_path(&without_verbatim_prefix(&verbatim)),
        Ok(wide.clone())
    );
    // A path of a share after the prefix \\?\UNC\ is the path that starts with \\.
    assert_eq!(
        without_verbatim_prefix(
            &r"\\?\UNC\server\share\file"
                .encode_utf16()
                .collect::<Vec<_>>()
        ),
        r"\\server\share\file".encode_utf16().collect::<Vec<_>>()
    );
    // A path that names no file is an error.
    let missing: Vec<u16> = long.join("missing").as_os_str().encode_wide().collect();
    let missing = long_path(&missing).expect_err("the long path of a missing file was read");
    assert!(missing.contains("GetLongPathNameW"), "{missing}");
}

// contract: platform.windows.file-drop.unpaired-surrogate-is-refused
#[test]
fn a_path_with_an_unpaired_surrogate_is_refused_and_not_changed() {
    let _desktop = hold_desktop();
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    start_ole();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    let (receive, received) = receiver();
    let target: IDropTarget = Target::new(window.0, main.0.clone(), Rc::downgrade(&receive)).into();
    // A name of Windows may hold a surrogate without its pair; no file is needed, because the drop reads the names that the data offers.
    let mut name: Vec<u16> = r"C:\dropped-".encode_utf16().collect();
    name.push(0xD800);
    let path = PathBuf::from(OsString::from_wide(&name));
    let data = files_data(&[&path]);
    // The names are read without loss: the code unit is the one that the data holds.
    let read = hdrop_paths(&data)
        .expect("the read of the names")
        .expect("no names");
    assert_eq!(read[0].encode_wide().collect::<Vec<_>>(), name);
    let refused = dropped_paths(&data).expect_err("a path with an unpaired surrogate was taken");
    assert!(refused.contains("without its pair"), "{refused}");
    let point = screen_point(&window, 5, 5);
    let mut effect = DROPEFFECT_COPY;
    unsafe { target.DragEnter(&data, MODIFIERKEYS_FLAGS(0), point, &mut effect) }
        .expect("the drag did not enter");
    assert_eq!(effect, DROPEFFECT_NONE);
    unsafe { target.Drop(&data, MODIFIERKEYS_FLAGS(0), point, &mut effect) }
        .expect("the drop failed");
    assert_eq!(effect, DROPEFFECT_NONE);
    assert!(
        received
            .lock()
            .expect("the test receiver failed")
            .is_empty()
    );
}
