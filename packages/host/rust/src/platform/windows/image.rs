//! The transfer images of Windows: a section backed by the paging file, whose handle in the process of the supplier the host
//! duplicates into its own process (docs/spec/native-surfaces.md#image-frames-on-windows). The host opens the supplier process
//! once for its transport, so its process id names no other process while the host holds it.

use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use ::windows::Win32::Foundation::{DUPLICATE_HANDLE_OPTIONS, DuplicateHandle, HANDLE, NTSTATUS};
use ::windows::Win32::System::Memory::{SEC_FILE, SEC_IMAGE, SECTION_MAP_READ, SECTION_QUERY};
use ::windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use ::windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE};

use super::super::ImageRefusal;

/// The largest width and height of a frame.
const IMAGE_SIDE_LIMIT: u32 = 32767;
/// SectionBasicInformation of SECTION_INFORMATION_CLASS.
const SECTION_BASIC_INFORMATION_CLASS: u32 = 0;

/// The page size of the system, to which the memory manager rounds up the size of a section of the paging file.
fn page_size() -> i64 {
    static PAGE_SIZE: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *PAGE_SIZE.get_or_init(|| {
        let mut information = SYSTEM_INFO::default();
        // SAFETY: the call writes the information, and it cannot fail.
        unsafe { GetSystemInfo(&mut information) };
        i64::from(information.dwPageSize)
    })
}

/// The MaximumSize that NtQuerySection reads for a section of the paging file of size bytes: the size rounded up to the page size.
fn section_size(size: i64) -> i64 {
    (size + page_size() - 1) / page_size() * page_size()
}

/// SECTION_BASIC_INFORMATION.
#[repr(C)]
struct SectionBasicInformation {
    base: *mut c_void,
    allocation_attributes: u32,
    maximum_size: i64,
}

// NtQuerySection of ntdll reads the allocation attributes and the size of a section; no function of the Windows API reads them
// (docs/operations/private-native-apis.md).
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySection(
        section: HANDLE,
        class: u32,
        information: *mut c_void,
        length: usize,
        returned: *mut usize,
    ) -> NTSTATUS;
}

/// The process of a supplier of transfer images, opened with PROCESS_DUP_HANDLE.
#[derive(Debug)]
pub struct ImageSupplier(OwnedHandle);

/// A section of a supplier that the host duplicated into its own process with SECTION_QUERY and SECTION_MAP_READ. It closes its
/// handle when it is dropped.
#[derive(Debug)]
pub struct TransferImage(OwnedHandle);

impl TransferImage {
    /// The token identifier of the image that the platform presents: the value of the duplicated handle, which stays open while
    /// this value lives. Windows gives handles values that 32 bits hold.
    pub fn token_id(&self) -> u32 {
        self.0.as_raw_handle() as usize as u32
    }
}

/// Opens the process pid with PROCESS_DUP_HANDLE.
pub fn image_supplier(pid: u32) -> Result<ImageSupplier, String> {
    // SAFETY: the call opens the process by its id.
    let process = unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, pid) }
        .map_err(|error| format!("cannot open the image supplier process {pid}: {error}"))?;
    // SAFETY: the handle is open and owned by nothing else.
    Ok(ImageSupplier(unsafe {
        OwnedHandle::from_raw_handle(process.0)
    }))
}

/// Duplicates the section handle of supplier into this process with SECTION_QUERY and SECTION_MAP_READ and checks it: a handle
/// that cannot be duplicated is `notFound`, an object that is not a section or a section of a file is `unsupported`, and a size
/// outside 1 to 32767 or a section whose size is not width × 4 × height bytes rounded up to the page size is `size`. The host reads
/// only the first width × 4 × height bytes of the section.
pub fn take_image_section(
    supplier: &ImageSupplier,
    handle: u64,
    width: u32,
    height: u32,
) -> Result<TransferImage, ImageRefusal> {
    let refusal = |reason, text| ImageRefusal { reason, text };
    let mut duplicate = HANDLE::default();
    // SAFETY: the supplier process is open with PROCESS_DUP_HANDLE, and the call writes the duplicate.
    unsafe {
        DuplicateHandle(
            HANDLE(supplier.0.as_raw_handle()),
            HANDLE(handle as usize as *mut c_void),
            GetCurrentProcess(),
            &mut duplicate,
            (SECTION_QUERY | SECTION_MAP_READ).0,
            false,
            DUPLICATE_HANDLE_OPTIONS(0),
        )
    }
    .map_err(|error| {
        refusal(
            "notFound",
            format!("handle {handle} of the supplier cannot be duplicated: {error}"),
        )
    })?;
    // SAFETY: the duplicate is open and owned by nothing else; dropping the image closes it, also for a refused frame.
    let image = TransferImage(unsafe { OwnedHandle::from_raw_handle(duplicate.0) });
    let mut information = SectionBasicInformation {
        base: std::ptr::null_mut(),
        allocation_attributes: 0,
        maximum_size: 0,
    };
    // SAFETY: the information has the size that the call states.
    let status = unsafe {
        NtQuerySection(
            HANDLE(image.0.as_raw_handle()),
            SECTION_BASIC_INFORMATION_CLASS,
            (&raw mut information).cast(),
            size_of::<SectionBasicInformation>(),
            std::ptr::null_mut(),
        )
    };
    if status.0 < 0 {
        return Err(refusal(
            "unsupported",
            format!(
                "handle {handle} names no section: NTSTATUS {:#x}",
                status.0 as u32
            ),
        ));
    }
    if information.allocation_attributes & (SEC_FILE.0 | SEC_IMAGE.0) != 0 {
        return Err(refusal(
            "unsupported",
            format!("handle {handle} names a section of a file, not of the paging file"),
        ));
    }
    if !(1..=IMAGE_SIDE_LIMIT).contains(&width) || !(1..=IMAGE_SIDE_LIMIT).contains(&height) {
        return Err(refusal(
            "size",
            format!("the size {width} × {height} is outside 1 to {IMAGE_SIDE_LIMIT}"),
        ));
    }
    let want = i64::from(width) * 4 * i64::from(height);
    if information.maximum_size != section_size(want) {
        return Err(refusal(
            "size",
            format!(
                "the section holds {} bytes, not {width} × 4 × {height} = {want} rounded up to the page size {} = {}",
                information.maximum_size,
                page_size(),
                section_size(want)
            ),
        ));
    }
    Ok(image)
}

#[cfg(test)]
#[path = "image_test.rs"]
mod tests;
