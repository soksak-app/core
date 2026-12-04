//! The permission bits of a file on Windows. Windows keeps no Unix mode: the access of a file is its access list (DACL), and a
//! program is a file whose extension is one of PATHEXT, the extensions that the command processor and the search of a program
//! run. The bits are a view of the access list:
//!
//! - the owner bits are the rights of the entries of the owner of the file, and the bits of the group and of the others are the
//!   rights of the entries of every other SID, because Windows has no group of a file that the host uses;
//! - r is FILE_READ_DATA, w is FILE_WRITE_DATA, and x is FILE_EXECUTE, which for a directory is the right to pass it and which
//!   counts for a file only when its extension is a program extension;
//! - an entry that denies takes its rights away, and an entry that only passes to new files and directories is not read.
//!
//! A write replaces the access list with a protected list of the owner entry and, for any bit of the others, an entry of
//! Everyone, so a mode of the owner alone is the private access of `private_files.rs`; a directory passes its entries to new
//! files and directories, as a private directory does.

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Foundation::GENERIC_ALL;
use windows::Win32::Security::Authorization::{
    GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetSecurityDescriptorOwner,
    INHERIT_ONLY_ACE, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID,
};
use windows::Win32::Storage::FileSystem::{FILE_EXECUTE, FILE_READ_DATA, FILE_WRITE_DATA};
use windows::Win32::System::SystemServices::{ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE};
use windows::core::{BOOL, PCWSTR};

use super::private_files::{access_list, free_local, io_error, sid_text, wide, with_descriptor};

/// The program extensions when PATHEXT is not set: the extensions that the command processor runs by default.
const DEFAULT_PROGRAM_EXTENSIONS: &str = ".COM;.EXE;.BAT;.CMD";

/// GENERIC_READ, GENERIC_WRITE and GENERIC_EXECUTE as access mask bits.
const GENERIC_READ_BIT: u32 = 0x8000_0000;
const GENERIC_WRITE_BIT: u32 = 0x4000_0000;
const GENERIC_EXECUTE_BIT: u32 = 0x2000_0000;

/// Whether the extension of path is one of the program extensions, which PATHEXT lists, without regard to letter case.
pub(super) fn program_extension(path: &Path, extensions: Option<&str>) -> bool {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    extensions
        // default: Windows runs these extensions when PATHEXT is not set.
        .unwrap_or(DEFAULT_PROGRAM_EXTENSIONS)
        .split(';')
        .filter(|listed| !listed.is_empty())
        .any(|listed| {
            listed
                .strip_prefix('.')
                .is_some_and(|listed| listed.eq_ignore_ascii_case(extension))
        })
}

/// The program extensions of the process: PATHEXT, or None when it is not set or empty, which leaves the default list.
fn program_extensions() -> Result<Option<String>, String> {
    program_extensions_of(std::env::var("PATHEXT"))
}

/// The program extensions of a read of PATHEXT. A value that is no Unicode text is an error, because no list of extensions can be read
/// from it and the default list would decide the execute bits of every file in its place.
pub(super) fn program_extensions_of(
    read: Result<String, std::env::VarError>,
) -> Result<Option<String>, String> {
    match read {
        Ok(value) => Ok((!value.is_empty()).then_some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(value)) => Err(format!(
            "PATHEXT holds no Unicode text: {}",
            value.to_string_lossy()
        )),
    }
}

/// The rwx bits of an access mask, with x only where execute counts.
pub(super) fn mask_bits(mask: u32, execute_counts: bool) -> u32 {
    let all = mask & GENERIC_ALL.0 != 0;
    let read = all || mask & (FILE_READ_DATA.0 | GENERIC_READ_BIT) != 0;
    let write = all || mask & (FILE_WRITE_DATA.0 | GENERIC_WRITE_BIT) != 0;
    let execute = all || mask & (FILE_EXECUTE.0 | GENERIC_EXECUTE_BIT) != 0;
    u32::from(read) << 2 | u32::from(write) << 1 | u32::from(execute && execute_counts)
}

/// The SDDL rights of rwx bits.
pub(super) fn rights(bits: u32) -> String {
    if bits & 0o7 == 0o7 {
        return "FA".to_string();
    }
    [(0o4, "FR"), (0o2, "FWSD"), (0o1, "FX")]
        .iter()
        .filter(|(bit, _)| bits & bit != 0)
        .map(|(_, right)| *right)
        .collect()
}

/// The access list in SDDL of mode for the owner SID owner; a directory passes its entries to new files and directories.
pub(super) fn mode_access(owner: &str, mode: u32, directory: bool) -> String {
    let inherit = if directory { "OICI" } else { "" };
    let mut sddl = "D:P".to_string();
    for (bits, sid) in [((mode >> 6) & 0o7, owner), (mode & 0o7, "WD")] {
        if bits != 0 {
            sddl.push_str(&format!("(A;{inherit};{};;;{sid})", rights(bits)));
        }
    }
    sddl
}

/// Reads the owner and the access list of path and gives them to body.
fn with_security<T>(
    path: &Path,
    body: impl FnOnce(PSECURITY_DESCRIPTOR, PSID) -> Result<T, String>,
) -> Result<T, String> {
    let name = wide(path);
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: name is a NUL-terminated path, and the call stores an allocation in descriptor.
    unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            None,
            None,
            None,
            None,
            &mut descriptor,
        )
    }
    .ok()
    .map_err(|error| format!("{}: {}", path.display(), io_error(error)))?;
    let mut owner = PSID::default();
    let mut defaulted = BOOL::default();
    // SAFETY: descriptor is a valid descriptor, and the call stores a pointer into it.
    let result = unsafe { GetSecurityDescriptorOwner(descriptor, &mut owner, &mut defaulted) }
        .map_err(|error| format!("{}: owner: {error}", path.display()))
        .and_then(|()| body(descriptor, owner));
    free_local(descriptor.0)?;
    result
}

/// The permission bits of the file or directory at path, read from its access list.
pub fn file_mode(path: &Path) -> Result<u32, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let execute_counts =
        metadata.is_dir() || program_extension(path, program_extensions()?.as_deref());
    with_security(path, |descriptor, owner| {
        let dacl = access_list(descriptor)
            .map_err(|error| format!("{}: access list: {error}", path.display()))?
            .ok_or_else(|| format!("{}: access list: the descriptor has none", path.display()))?;
        // A NULL list allows every access to everyone.
        if dacl.is_null() {
            let bits = mask_bits(GENERIC_ALL.0, execute_counts);
            return Ok(bits << 6 | bits << 3 | bits);
        }
        // The allowed and the denied masks of the owner and of every other SID.
        let (mut allowed, mut denied) = ([0u32; 2], [0u32; 2]);
        // SAFETY: dacl points to a valid list inside descriptor.
        let count = unsafe { (*dacl).AceCount };
        for index in 0..u32::from(count) {
            let mut entry = std::ptr::null_mut::<c_void>();
            // SAFETY: index is below the entry count of the list, and the call stores a pointer into it.
            unsafe { GetAce(dacl, index, &mut entry) }
                .map_err(|error| format!("{}: access entry {index}: {error}", path.display()))?;
            let entry = entry.cast::<ACCESS_ALLOWED_ACE>();
            // SAFETY: every entry starts with its header; an allowing and a denying entry hold the mask and the SID in the
            // same places.
            let (kind, flags, mask, sid) = unsafe {
                (
                    u32::from((*entry).Header.AceType),
                    u32::from((*entry).Header.AceFlags),
                    (*entry).Mask,
                    PSID(std::ptr::addr_of_mut!((*entry).SidStart).cast()),
                )
            };
            if flags & INHERIT_ONLY_ACE.0 != 0 {
                continue;
            }
            // EqualSid answers FALSE for two different SIDs, which the crate gives as an error.
            // SAFETY: both SIDs are valid for the call.
            let class = usize::from(unsafe { EqualSid(sid, owner) }.is_err());
            match kind {
                ACCESS_ALLOWED_ACE_TYPE => allowed[class] |= mask,
                ACCESS_DENIED_ACE_TYPE => denied[class] |= mask,
                other => {
                    return Err(format!(
                        "{}: access entry {index} of {} has the type {other}, which names no permission bits",
                        path.display(),
                        sid_text(sid)?
                    ));
                }
            }
        }
        let bits = |class: usize| {
            mask_bits(allowed[class], execute_counts) & !mask_bits(denied[class], execute_counts)
        };
        let others = bits(1);
        Ok(bits(0) << 6 | others << 3 | others)
    })
}

/// Replaces the access list of the file or directory at path with the list of mode.
pub fn set_file_mode(path: &Path, mode: u32) -> Result<(), String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let owner = with_security(path, |_, owner| sid_text(owner))?;
    with_descriptor(
        &mode_access(&owner, mode, metadata.is_dir()),
        |descriptor| {
            let dacl = access_list(descriptor)
                .map_err(|error| format!("mode {mode:o}: access list: {error}"))?
                .ok_or_else(|| format!("mode {mode:o}: the descriptor has no access list"))?;
            let name = wide(path);
            // SAFETY: name is a NUL-terminated path, and dacl points into the descriptor that is valid during the call.
            unsafe {
                SetNamedSecurityInfoW(
                    PCWSTR(name.as_ptr()),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    None,
                    None,
                    Some(dacl),
                    None,
                )
            }
            .ok()
            .map_err(|error| format!("{}: mode {mode:o}: {}", path.display(), io_error(error)))
        },
    )
}

#[cfg(test)]
#[path = "file_mode_test.rs"]
mod tests;
