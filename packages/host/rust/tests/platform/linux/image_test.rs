//! The image regions of the Linux module (src/platform/linux/image.rs) against the shared native library: a region in a surface
//! host of a real main web view on the X server, its raster, the presentation of a sealed memfd, its keyboard and its close.

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use soksak_host::platform::{ImagePresentation, Insets};

use super::gtk_window::TestWindow;
use super::webview_test::wait_for_child_processes;

#[link(name = "webkit2gtk-4.1")]
unsafe extern "C" {
    fn webkit_web_context_new() -> *mut c_void;
    fn webkit_web_view_new_with_context(context: *mut c_void) -> *mut c_void;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: *mut c_void) -> *mut c_void;
    fn gtk_container_add(container: *mut c_void, widget: *mut c_void);
    fn gtk_widget_show(widget: *mut c_void);
    fn gtk_window_get_focus(window: *mut c_void) -> *mut c_void;
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_unref(object: *mut c_void);
}

/// A sealed memfd of width × height opaque pixels of one color, as a supplier creates a transfer image.
fn transfer_image(width: u32, height: u32) -> Result<std::os::fd::OwnedFd, String> {
    use std::io::Write;
    use std::os::fd::{AsRawFd, FromRawFd};
    // SAFETY: memfd_create takes a NUL-terminated name and flags and returns a new descriptor.
    let fd = unsafe { libc::memfd_create(c"soksak-image-test".as_ptr(), libc::MFD_ALLOW_SEALING) };
    if fd < 0 {
        return Err(format!("memfd_create: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: fd is a new descriptor that nothing else owns.
    let owned = unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) };
    let mut file = std::fs::File::from(owned.try_clone().map_err(|error| error.to_string())?);
    let pixels = [0x20u8, 0x40, 0xc0, 0xff].repeat((width * height) as usize);
    file.write_all(&pixels).map_err(|error| error.to_string())?;
    // SAFETY: F_ADD_SEALS takes the seals to add.
    if unsafe {
        libc::fcntl(
            owned.as_raw_fd(),
            libc::F_ADD_SEALS,
            libc::F_SEAL_SHRINK | libc::F_SEAL_GROW,
        )
    } != 0
    {
        return Err(format!("F_ADD_SEALS: {}", std::io::Error::last_os_error()));
    }
    Ok(owned)
}

fn presentation(token_id: u32, width: f64, height: f64) -> ImagePresentation {
    ImagePresentation {
        token_id,
        nonce: [0; 16],
        width,
        height,
        scale: 1.0,
        generation: 1,
        raster: 2,
        sequence: 3,
    }
}

pub fn the_host_presents_an_image_region() -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys the web view with
    // itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(handle), view);
        gtk_widget_show(view);
        view
    };
    let events = Rc::new(RefCell::new(Vec::<String>::new()));
    let checked = (|| -> Result<(), String> {
        platform.set_main_webview(window.window, view as usize)?;
        let surface = platform.create_surface(window.window)?;
        platform.place_surface(surface, 20.0, 30.0, 200.0, 100.0)?;
        platform.set_surface_hidden_handle(surface, false)?;
        match platform.create_image(
            surface,
            "leased",
            Box::new(|_| {}),
            Some(Box::new(|_, _, _| {})),
        ) {
            Err(error) if error.contains("lease") => {}
            other => {
                return Err(format!(
                    "a region in the lease mode was not refused: {:?}",
                    other.map(|_| ())
                ));
            }
        }
        let received = Rc::clone(&events);
        let image = platform.create_image(
            surface,
            "screen",
            Box::new(move |json| received.borrow_mut().push(json)),
            None,
        )?;
        let insets = Insets {
            left: 10.0,
            top: 20.0,
            right: 30.0,
            bottom: 40.0,
        };
        platform.place_image(image, insets, true)?;
        let raster = platform
            .image_raster(image)?
            .ok_or("a placed region has no raster")?;
        if (raster.width, raster.height, raster.scale) != (160, 40, 1.0) {
            return Err(format!(
                "the raster of the region is {raster:?}, not 160 × 40 at the scale 1"
            ));
        }
        let image_fd = transfer_image(160, 40)?;
        let token = image_fd.as_raw_fd() as u32;
        if !platform.present_image(image, presentation(token, 160.0, 40.0))? {
            return Err("the region did not present the sealed memfd of its raster".into());
        }
        match platform.present_image(image, presentation(token, 10.0, 10.0)) {
            Err(reason) if reason == "size" => {}
            other => return Err(format!("a frame of another size was answered {other:?}")),
        }
        if !events
            .borrow()
            .iter()
            .any(|event| event.contains("\"reason\":\"size\""))
        {
            return Err(format!(
                "the refusal reached no event: {:?}",
                events.borrow()
            ));
        }
        let facts = platform.image_facts(image)?;
        if !facts.contains("\"presented\":{\"width\":160,\"height\":40") {
            return Err(format!(
                "the facts do not report the presented frame: {facts}"
            ));
        }
        platform.focus_image(image)?;
        // SAFETY: the window is alive.
        if unsafe { gtk_window_get_focus(handle) } as usize != image {
            return Err("the focused region does not hold the keyboard".into());
        }
        platform.close_image(image)?;
        // SAFETY: the window is alive.
        if unsafe { gtk_window_get_focus(handle) } != view {
            return Err("the closed region did not give the keyboard to the main web view".into());
        }
        platform.close_surface(surface)
    })();
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    checked
}
