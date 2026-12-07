//! The image regions of the Linux module (src/platform/linux/image.rs) against the shared native library: a region in a surface
//! host of a real main web view on the X server, its raster, the presentation of a sealed memfd, a region in the lease mode, its
//! keyboard and its close.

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

/// A region in the lease mode holds the file of its presented frame and gives each frame whose file it stops holding to the
/// receiver of its lease: the frame that a frame of another file replaced, and at its close the frame that it presents.
fn presents_a_region_in_the_lease_mode(
    platform: &'static dyn soksak_host::platform::Platform,
    surface: soksak_host::platform::Handle,
) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let released = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(u64, u64, i32)>::new()));
    let receiver = std::sync::Arc::clone(&released);
    let leased = platform.create_image(
        surface,
        "leased",
        Box::new(|_| {}),
        Some(Box::new(move |generation, raster, sequence| {
            receiver
                .lock()
                .expect("the receiver of the lease records the released frames")
                .push((generation, raster, sequence))
        })),
    )?;
    let insets = Insets {
        left: 10.0,
        top: 20.0,
        right: 30.0,
        bottom: 40.0,
    };
    platform.place_image(leased, insets, true)?;
    let first = transfer_image(160, 40)?;
    if !platform.present_image(leased, presentation(first.as_raw_fd() as u32, 160.0, 40.0))? {
        return Err(
            "the region in the lease mode did not present the sealed memfd of its raster".into(),
        );
    }
    drop(first);
    let second = transfer_image(160, 40)?;
    let later = ImagePresentation {
        sequence: 4,
        ..presentation(second.as_raw_fd() as u32, 160.0, 40.0)
    };
    if !platform.present_image(leased, later)? {
        return Err("the region in the lease mode did not present a frame of another file".into());
    }
    drop(second);
    let after_replace = released.lock().map_err(|error| error.to_string())?.clone();
    if after_replace != [(1, 2, 3)] {
        return Err(format!(
            "a frame of another file released {after_replace:?}, not the replaced frame (1, 2, 3)"
        ));
    }
    platform.close_image(leased)?;
    let after_close = released.lock().map_err(|error| error.to_string())?.clone();
    if after_close != [(1, 2, 3), (1, 2, 4)] {
        return Err(format!(
            "the close released {after_close:?}, not the presented frame (1, 2, 4) after the replaced one"
        ));
    }
    Ok(())
}

// contract: platform.linux.lease-region-gives-its-released-frames, platform.linux.refused-frame-answers-the-reason-of-the-library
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
        presents_a_region_in_the_lease_mode(platform, surface)?;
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

/// Sends line with the descriptor image as `SCM_RIGHTS` ancillary data in one message, as a supplier sends an image envelope.
fn send_with_descriptor(
    socket: &std::os::unix::net::UnixStream,
    line: &[u8],
    image: std::os::fd::RawFd,
) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let mut control = [0u64; 4];
    // SAFETY: CMSG_SPACE and CMSG_LEN compute sizes from their argument.
    let (space, length) = unsafe {
        (
            libc::CMSG_SPACE(std::mem::size_of::<libc::c_int>() as u32) as usize,
            libc::CMSG_LEN(std::mem::size_of::<libc::c_int>() as u32) as usize,
        )
    };
    let mut part = libc::iovec {
        iov_base: line.as_ptr() as *mut c_void,
        iov_len: line.len(),
    };
    // SAFETY: msghdr is a plain C structure, for which all bytes zero is a valid value.
    let mut message: libc::msghdr = unsafe { std::mem::zeroed() };
    message.msg_iov = &mut part;
    message.msg_iovlen = 1;
    message.msg_control = control.as_mut_ptr().cast();
    message.msg_controllen = space as _;
    // SAFETY: the control buffer holds one header with one descriptor, and message points to buffers that live during the call.
    let sent = unsafe {
        let header = libc::CMSG_FIRSTHDR(&message);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        (*header).cmsg_len = length as _;
        libc::CMSG_DATA(header)
            .cast::<libc::c_int>()
            .write_unaligned(image);
        libc::sendmsg(socket.as_raw_fd(), &message, 0)
    };
    if sent != line.len() as isize {
        return Err(format!(
            "sendmsg sent {sent} of {} bytes: {}",
            line.len(),
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// The inode of the file that descriptor names.
fn inode(descriptor: std::os::fd::RawFd) -> Result<u64, String> {
    // SAFETY: stat is a plain C structure that fstat fills.
    let mut status: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: descriptor is open, and status lives during the call.
    if unsafe { libc::fstat(descriptor, &mut status) } != 0 {
        return Err(format!("fstat: {}", std::io::Error::last_os_error()));
    }
    Ok(status.st_ino)
}

/// A persistent connection gives each line with the transfer image that came with it and no other line an image, also when one
/// receive returns a line without an image before the line of an image (docs/spec/native-surfaces.md#image-frames-on-linux).
// contract: images.linux.frame-line-brings-its-transfer-image
pub fn a_frame_line_brings_its_transfer_image() -> Result<(), String> {
    use soksak_host::sidecars::{MessageLine, ReceivedLines};
    use std::io::Write;
    use std::os::fd::AsRawFd;
    let platform = soksak_host::platform::current()?;
    let folder = soksak_host_test_support::folder::Folder::new();
    let address = folder.path().join("service.sock");
    let listener =
        std::os::unix::net::UnixListener::bind(&address).map_err(|error| error.to_string())?;
    let stream = platform.connect_service(&address.to_string_lossy())?;
    let (mut supplier, _) = listener.accept().map_err(|error| error.to_string())?;
    let image = transfer_image(2, 2)?;
    // The lines are written before the first receive, so the receive that brings the image also returns the line before it.
    supplier
        .write_all(b"{\"line\":1}\n")
        .map_err(|error| error.to_string())?;
    send_with_descriptor(&supplier, b"{\"line\":2}\n", image.as_raw_fd())?;
    supplier
        .write_all(b"{\"line\":3}\n")
        .map_err(|error| error.to_string())?;
    drop(supplier);
    let mut lines = ReceivedLines::new(stream);
    let mut line = Vec::new();
    let mut received = Vec::new();
    loop {
        let (end, brought) = lines
            .read_line(1024, &mut line)
            .map_err(|error| error.to_string())?;
        match end {
            MessageLine::Complete => {
                let brought = brought
                    .map(|brought| inode(brought.token_id() as i32))
                    .transpose()?;
                received.push((String::from_utf8_lossy(&line).into_owned(), brought));
            }
            MessageLine::End => break,
            other => return Err(format!("the connection ended with {other:?}")),
        }
    }
    let expected = vec![
        ("{\"line\":1}\n".to_string(), None),
        (
            "{\"line\":2}\n".to_string(),
            Some(inode(image.as_raw_fd())?),
        ),
        ("{\"line\":3}\n".to_string(), None),
    ];
    if received != expected {
        return Err(format!("the lines came as {received:?}, want {expected:?}"));
    }
    Ok(())
}

/// A receive that recvmsg fails gives no byte and an error that names the receive of the service. The supplier closes the
/// connection while bytes of the host wait unread in its socket, so the kernel resets the connection and recvmsg fails with
/// ECONNRESET (unix(7)).
// contract: platform.linux.failed-service-receive-names-the-receive
pub fn a_failed_receive_of_the_service_is_an_error_that_names_the_receive() -> Result<(), String> {
    use std::io::Write;
    let platform = soksak_host::platform::current()?;
    let folder = soksak_host_test_support::folder::Folder::new();
    let address = folder.path().join("service.sock");
    let listener =
        std::os::unix::net::UnixListener::bind(&address).map_err(|error| error.to_string())?;
    let mut stream = platform.connect_service(&address.to_string_lossy())?;
    let (supplier, _) = listener.accept().map_err(|error| error.to_string())?;
    stream
        .write_all(b"{\"unread\":true}\n")
        .map_err(|error| error.to_string())?;
    drop(supplier);
    let mut buffer = [0u8; 1024];
    match stream.receive(&mut buffer) {
        Err(error)
            if error.kind() == std::io::ErrorKind::ConnectionReset
                && error
                    .to_string()
                    .starts_with("cannot receive from the service: ") =>
        {
            Ok(())
        }
        Err(error) => Err(format!(
            "the failed receive gave the error {error} of kind {:?}, want a reset that names the receive of the service",
            error.kind()
        )),
        Ok((read, image)) => Err(format!(
            "the receive gave {read} bytes and the transfer image {image:?}, want a failure"
        )),
    }
}

/// A memfd token presents the transfer image of its line, whose descriptor the decision holds, and a memfd token without a
/// transfer image is answered `notFound`; an IOSurface token is answered `unsupported` on Linux
/// (docs/spec/native-surfaces.md#image-frames-on-linux).
// contract: images.linux.memfd-frame-presents-its-transfer-image
pub fn a_memfd_frame_presents_the_transfer_image_of_its_line() -> Result<(), String> {
    use soksak_host::images::{Decision, Images, Key, decide};
    use soksak_host::message_body::MessageBody;
    use std::os::fd::AsRawFd;
    let images = Images::default();
    let key: Key = ("tab-1".to_string(), "view".to_string());
    images.reserve(&key, "owner", "supplier")?;
    images.set(&key, 100);
    let configured = images
        .configure_raster(&key, 4, 2, 1.0, true)?
        .ok_or("the region has no configuration")?;
    let envelope = |token: serde_json::Value, sequence: i32| {
        serde_json::json!({
            "image": {
                "name": "view", "token": token, "width": 4, "height": 2, "scale": 1.0, "format": "bgra8",
                "generation": configured.generation, "raster": configured.raster, "sequence": sequence
            }
        })
        .to_string()
    };
    let error = |decision: Decision| match decision {
        Decision::Reply { reason, .. } => reason,
        other => format!("{other:?}"),
    };

    let memfd = envelope(serde_json::json!({"kind": "memfd"}), 1);
    let answer = error(decide(
        &MessageBody::read(&memfd),
        "supplier",
        "tab-1",
        &images,
    ));
    if answer != "notFound" {
        return Err(format!(
            "a memfd token without a transfer image was answered {answer}"
        ));
    }

    let iosurface = envelope(
        serde_json::json!({"kind": "iosurface-global", "id": 7, "nonce": "AAAAAAAAAAAAAAAAAAAAAA=="}),
        2,
    );
    let answer = error(decide(
        &MessageBody::read(&iosurface),
        "supplier",
        "tab-1",
        &images,
    ));
    if answer != "unsupported" {
        return Err(format!("an IOSurface token on Linux was answered {answer}"));
    }

    // The transfer image comes through the connection, as the reader of a persistent service receives it.
    let folder = soksak_host_test_support::folder::Folder::new();
    let address = folder.path().join("service.sock");
    let listener =
        std::os::unix::net::UnixListener::bind(&address).map_err(|error| error.to_string())?;
    let stream = soksak_host::platform::current()?.connect_service(&address.to_string_lossy())?;
    let (supplier, _) = listener.accept().map_err(|error| error.to_string())?;
    let image = transfer_image(4, 2)?;
    let line = envelope(serde_json::json!({"kind": "memfd"}), 3) + "\n";
    send_with_descriptor(&supplier, line.as_bytes(), image.as_raw_fd())?;
    let mut lines = soksak_host::sidecars::ReceivedLines::new(stream);
    let mut received = Vec::new();
    let (_, brought) = lines
        .read_line(1024, &mut received)
        .map_err(|error| error.to_string())?;
    let brought = brought.ok_or("the line of the frame came without its transfer image")?;
    let body = MessageBody::read(&line);
    body.give_transfer_image(brought);
    match decide(&body, "supplier", "tab-1", &images) {
        Decision::Present {
            id,
            image: Some(held),
            ..
        } if id == held.token_id() => {
            if inode(id as i32)? != inode(image.as_raw_fd())? {
                return Err(
                    "the presented descriptor names another file than the transfer image".into(),
                );
            }
        }
        other => {
            return Err(format!(
                "the memfd frame with its transfer image was decided {other:?}"
            ));
        }
    }
    Ok(())
}
