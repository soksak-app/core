use super::*;

use crate::platform::PersistentStream;

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use ::windows::Win32::Foundation::INVALID_HANDLE_VALUE;
use ::windows::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX};
use ::windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MapViewOfFile, PAGE_READONLY,
    PAGE_READWRITE, UnmapViewOfFile,
};
use ::windows::Win32::System::Pipes::{
    CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use ::windows::core::PCWSTR;

/// A section of the paging file of size bytes whose first bytes are content, as a supplier creates its transfer image.
fn new_section(size: u32, content: &[u8]) -> OwnedHandle {
    // SAFETY: a section of the paging file without attributes and name.
    let section = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            None,
            PAGE_READWRITE,
            0,
            size,
            PCWSTR::null(),
        )
    }
    .expect("CreateFileMappingW");
    // SAFETY: the handle is open and owned by nothing else.
    let section = unsafe { OwnedHandle::from_raw_handle(section.0) };
    // SAFETY: the view maps size bytes of the open section, and the copy writes inside it.
    unsafe {
        let view = MapViewOfFile(
            HANDLE(section.as_raw_handle()),
            FILE_MAP_WRITE,
            0,
            0,
            size as usize,
        );
        assert!(!view.Value.is_null(), "MapViewOfFile");
        std::ptr::copy_nonoverlapping(content.as_ptr(), view.Value.cast(), content.len());
        UnmapViewOfFile(view).expect("UnmapViewOfFile");
    }
    section
}

/// The first n bytes of a taken section, read through a read-only view.
fn read_image(image: &TransferImage, n: usize) -> Vec<u8> {
    // SAFETY: the view maps n bytes of the open section, and the copy reads inside it.
    unsafe {
        let view = MapViewOfFile(HANDLE(image.0.as_raw_handle()), FILE_MAP_READ, 0, 0, n);
        assert!(!view.Value.is_null(), "MapViewOfFile of the taken section");
        let bytes = std::slice::from_raw_parts(view.Value.cast::<u8>(), n).to_vec();
        UnmapViewOfFile(view).expect("UnmapViewOfFile");
        bytes
    }
}

/// This test process as the supplier of its transfer images.
fn own_supplier() -> ImageSupplier {
    image_supplier(std::process::id()).expect("the supplier of this process")
}

// contract: platform.windows.image.section-is-taken-from-its-supplier
#[test]
fn a_section_is_taken_from_its_supplier() {
    let section = new_section(4 * 4 * 2, &[1, 2, 3, 4]);
    let image = take_image_section(&own_supplier(), section.as_raw_handle() as u64, 4, 2)
        .expect("the section is taken");
    assert_ne!(
        image.0.as_raw_handle(),
        section.as_raw_handle(),
        "the transfer image is the handle of the supplier, not a duplicate"
    );
    assert_eq!(read_image(&image, 4), [1, 2, 3, 4]);
    // The duplicate has no write access, so a writable view of it is refused.
    // SAFETY: the call maps no byte that the test reads.
    let view = unsafe { MapViewOfFile(HANDLE(image.0.as_raw_handle()), FILE_MAP_WRITE, 0, 0, 4) };
    assert!(
        view.Value.is_null(),
        "the taken section can be mapped for writing"
    );
}

// contract: platform.windows.image.section-is-taken-from-its-supplier
#[test]
fn a_service_supplies_its_sections_through_its_pipe() {
    let address = format!(
        r"\\.\pipe\soksak-test-image-supplier-{}",
        std::process::id()
    );
    let wide: Vec<u16> = address.encode_utf16().chain(Some(0)).collect();
    // SAFETY: wide is a NUL-terminated name.
    let server = unsafe {
        CreateNamedPipeW(
            PCWSTR(wide.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            PIPE_UNLIMITED_INSTANCES,
            4096,
            4096,
            0,
            None,
        )
    };
    assert_ne!(server, INVALID_HANDLE_VALUE, "CreateNamedPipeW");
    // SAFETY: the handle is open and owned by nothing else.
    let _server = unsafe { OwnedHandle::from_raw_handle(server.0) };
    let connection = super::super::endpoint::connect_service(&address).expect("connect");
    // This process is the server of the pipe, so the supplier of the connection is this process.
    let supplier = connection
        .image_supplier()
        .expect("the supplier of the connection")
        .expect("a supplier on windows");
    let section = new_section(4 * 4, &[9]);
    let image = take_image_section(&supplier, section.as_raw_handle() as u64, 4, 1)
        .expect("the section of the service is taken");
    assert_eq!(read_image(&image, 1), [9]);
}

// contract: platform.windows.image.section-refusals
#[test]
fn a_section_is_refused_by_its_checks() {
    let supplier = own_supplier();
    let refused = |name: &str, handle: u64, width: u32, height: u32, reason: &str, text: &str| {
        let refusal = take_image_section(&supplier, handle, width, height)
            .expect_err(&format!("{name} was taken, want {reason}"));
        assert_eq!(refusal.reason, reason, "{name}: {}", refusal.text);
        assert!(refusal.text.contains(text), "{name}: {}", refusal.text);
    };

    // A section of 4 × 4 × 2 bytes holds one page, which also holds 4 × 4 × 3 bytes, so the section of another size spans two pages.
    let section = new_section(2 * page_size() as u32, &[]);
    refused(
        "a section of another size",
        section.as_raw_handle() as u64,
        4,
        3,
        "size",
        &format!(
            "holds {} bytes, not 4 × 4 × 3 = 48 rounded up to the page size {} = {}",
            2 * page_size(),
            page_size(),
            page_size()
        ),
    );
    let small = new_section(16, &[]);
    refused(
        "a frame without a width",
        small.as_raw_handle() as u64,
        0,
        4,
        "size",
        "outside 1 to 32767",
    );

    let folder = tempfile::tempdir().expect("a test folder");
    let path = folder.path().join("frame");
    std::fs::write(&path, [0u8; 32]).expect("the file of a frame");
    // The access rights of a section, SECTION_QUERY and SECTION_MAP_READ, are FILE_READ_DATA and FILE_APPEND_DATA of a file, so the
    // handle of a file opened for reading and writing is duplicated and found to be no section; a file opened only for reading
    // lacks FILE_APPEND_DATA and is refused at the duplication.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .expect("open the file");
    refused(
        "the handle of a file",
        file.as_raw_handle() as u64,
        4,
        2,
        "unsupported",
        "names no section",
    );
    // SAFETY: a section of the open file without attributes and name.
    let file_section = unsafe {
        CreateFileMappingW(
            HANDLE(file.as_raw_handle()),
            None,
            PAGE_READONLY,
            0,
            0,
            PCWSTR::null(),
        )
    }
    .expect("CreateFileMappingW of a file");
    // SAFETY: the handle is open and owned by nothing else.
    let file_section = unsafe { OwnedHandle::from_raw_handle(file_section.0) };
    refused(
        "a section of a file",
        file_section.as_raw_handle() as u64,
        4,
        2,
        "unsupported",
        "section of a file",
    );
    // The value 0 is the null handle, which names no object in any process.
    refused(
        "the null handle",
        0,
        4,
        2,
        "notFound",
        "cannot be duplicated",
    );
}

/// A section token takes its section from the supplier of the message: a message without a supplier is answered `notFound`, a
/// section of another size `size`, a taken section is presented by the value of its handle, and a section token with an
/// identifier and a section token without a handle are malformed, and a memfd token is of another kind than the kind of Windows
/// (docs/spec/native-surfaces.md#image-frames-on-windows).
// contract: images.transfer.section-token-takes-the-section-of-its-supplier
#[test]
fn a_section_frame_presents_the_section_of_its_supplier() {
    use crate::images::{Decision, Images, Key, decide};
    use crate::message_body::MessageBody;
    let images = Images::default();
    let key: Key = ("tab-1".to_string(), "view".to_string());
    images.reserve(&key, "owner", "supplier").expect("reserve");
    images.set(&key, 100);
    let configured = images
        .configure_raster(&key, 4, 2, 1.0, true)
        .expect("configure")
        .expect("the region has a configuration");
    let envelope = |token: serde_json::Value, sequence: i32| {
        serde_json::json!({
            "image": {
                "name": "view", "token": token, "width": 4, "height": 2, "scale": 1.0, "format": "bgra8",
                "generation": configured.generation, "raster": configured.raster, "sequence": sequence
            }
        })
        .to_string()
    };
    let supplier = std::sync::Arc::new(own_supplier());
    let section = new_section(4 * 4 * 2, &[]);
    // A section of 4 × 4 × 2 bytes takes one page, so the section of another size spans two pages.
    let wrong = new_section(2 * page_size() as u32, &[]);
    let token = |handle: &OwnedHandle| serde_json::json!({"kind": "section", "handle": handle.as_raw_handle() as u64});

    let line = envelope(token(&section), 1);
    match decide(&MessageBody::read(&line), "supplier", "tab-1", &images) {
        Decision::Reply { reason, .. } if reason == "notFound" => {}
        other => panic!("a section token without a supplier was decided {other:?}"),
    }
    let line = envelope(token(&wrong), 2);
    let body = MessageBody::read(&line);
    body.give_image_supplier(std::sync::Arc::clone(&supplier));
    match decide(&body, "supplier", "tab-1", &images) {
        Decision::Reply { reason, .. } if reason == "size" => {}
        other => panic!("a section of another size was decided {other:?}"),
    }
    let line = envelope(token(&section), 3);
    let body = MessageBody::read(&line);
    body.give_image_supplier(std::sync::Arc::clone(&supplier));
    match decide(&body, "supplier", "tab-1", &images) {
        Decision::Present {
            id,
            image: Some(held),
            ..
        } if id == held.token_id() && id != section.as_raw_handle() as usize as u32 => {}
        other => panic!("the section frame was decided {other:?}"),
    }
    for malformed in [
        serde_json::json!({"kind": "section"}),
        serde_json::json!({"kind": "section", "handle": 4, "id": 7}),
        serde_json::json!({"kind": "memfd", "handle": 4}),
    ] {
        let line = envelope(malformed.clone(), 4);
        let body = MessageBody::read(&line);
        body.give_image_supplier(std::sync::Arc::clone(&supplier));
        match decide(&body, "supplier", "tab-1", &images) {
            Decision::Reply { reason, .. }
                if reason == "unsupported" && malformed["kind"] == "memfd" => {}
            Decision::NotImage if malformed["kind"] == "section" => {}
            other => panic!("the token {malformed} was decided {other:?}"),
        }
    }
}
