//! The image frames of the envelope tests on Windows: a section token, which names the handle of a section of the paging file in
//! the process of the supplier, and the supplier is this process (docs/spec/native-surfaces.md#image-frames-on-windows).

use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::sync::{Arc, OnceLock};

use soksak_host::platform::TransferImage;
use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::{CreateFileMappingW, PAGE_READWRITE};
use windows::core::PCWSTR;

/// The token of a frame of the platform: a section token, whose handle `supply` gives when it makes the section of the frame.
pub fn token() -> serde_json::Value {
    serde_json::json!({ "kind": "section" })
}

/// The nonce that the decision presents for a frame of the token: a section token has none, so it is zero.
pub fn nonce() -> [u8; 16] {
    [0; 16]
}

/// A section of the paging file of size bytes. It panics when the system refuses it.
fn new_section(size: u64) -> OwnedHandle {
    // SAFETY: a mapping of the paging file with no name and no attributes; the handle is owned by the returned value.
    let section = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            None,
            PAGE_READWRITE,
            (size >> 32) as u32,
            size as u32,
            PCWSTR::null(),
        )
    }
    .unwrap_or_else(|error| panic!("CreateFileMappingW of {size} bytes: {error}"));
    // SAFETY: the handle is open and owned by no other value.
    unsafe { OwnedHandle::from_raw_handle(section.0) }
}

/// The body of an envelope as a supplier sends it: for a section token without a handle, a section of the width × 4 × height
/// bytes of the envelope, whose handle the token names, with this process as the supplier of the message, as the readers of both
/// transports give the process of the sidecar. The section stays open while the value lives. A body without such a token is
/// given as it is, with this process as its supplier.
pub fn supply(body: &str) -> super::SuppliedFrame {
    let supplier = soksak_host::platform::current()
        .and_then(|system| system.child_image_supplier(std::process::id()))
        .unwrap_or_else(|error| panic!("the image supplier of this process: {error}"))
        .expect("Windows names the supplier of an image");
    let mut frame = super::SuppliedFrame {
        body: body.to_string(),
        image: None,
        supplier: Some(Arc::new(supplier)),
        held: None,
    };
    let Ok(mut envelope) = serde_json::from_str::<serde_json::Value>(body) else {
        return frame;
    };
    let image = &mut envelope["image"];
    if image["token"]["kind"] != "section" || !image["token"]["handle"].is_null() {
        return frame;
    }
    let size = image["width"].as_u64().unwrap_or(0) * 4 * image["height"].as_u64().unwrap_or(0);
    let section = new_section(size);
    image["token"]["handle"] = serde_json::json!(std::os::windows::io::AsRawHandle::as_raw_handle(
        &section
    ) as usize as u64);
    frame.body = envelope.to_string();
    frame.held = Some(Box::new(section));
    frame
}

/// Checks the image that the decision presents for a frame: the section that the host duplicated from the supplier, presented
/// by the value of its handle.
pub fn check_presented(_sent: Option<u32>, id: u32, presented: Option<&TransferImage>) {
    let presented = presented.unwrap_or_else(|| {
        panic!("the decision presents the identifier {id} without the duplicated section")
    });
    assert_eq!(
        id,
        presented.token_id(),
        "the decision presents the identifier {id} for the section of the handle {}",
        presented.token_id()
    );
}

/// A section of one page, which is no section of a frame of 800 × 600; the test process keeps it.
fn page_section() -> u64 {
    static SECTION: OnceLock<OwnedHandle> = OnceLock::new();
    let section = SECTION.get_or_init(|| new_section(page_size()));
    std::os::windows::io::AsRawHandle::as_raw_handle(section) as usize as u64
}

/// The size of a page of the system.
fn page_size() -> u64 {
    let mut info = windows::Win32::System::SystemInformation::SYSTEM_INFO::default();
    // SAFETY: info receives the information of the system.
    unsafe { windows::Win32::System::SystemInformation::GetSystemInfo(&mut info) };
    u64::from(info.dwPageSize)
}

/// The tokens of the platform kind that the host refuses with a recorded cause, for a frame of 800 × 600: a handle that names
/// this process and not a section, and a section of one page.
pub fn token_causes() -> Vec<super::TokenCause> {
    let cause = |handle: u64, want: String| super::TokenCause {
        token: serde_json::json!({ "kind": "section", "handle": handle }),
        line: Box::new(move |frame, sequence| {
            format!("surface=tab-1 name=view sender=sidecar-a {frame} sequence={sequence} {want}")
        }),
    };
    // The pseudo handle of the current process, -1 as the value of a handle.
    let process = HANDLE(-1isize as *mut std::ffi::c_void).0 as usize as u64;
    vec![
        cause(
            process,
            format!("handle {process} names no section: NTSTATUS "),
        ),
        cause(
            page_section(),
            format!(
                "the section holds {} bytes, not 800 × 4 × 600 = ",
                page_size()
            ),
        ),
    ]
}
