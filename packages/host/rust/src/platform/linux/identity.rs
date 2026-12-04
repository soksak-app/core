//! Directory identification.
//!
//! A directory is identified by the UUID of its filesystem and its file handle: `<filesystem UUID>:<handle type>:<handle>`, the
//! UUID in the uppercase hyphenated form, the type of the handle in decimal and the bytes of the handle in uppercase hexadecimal.
//! The device number st_dev and the mount ID of name_to_handle_at do not identify a filesystem across boots, because the system
//! numbers block devices, device-mapper devices and the anonymous devices of btrfs subvolumes and mounts in the order in which it
//! finds or mounts them. FS_IOC_GETFSUUID returns the UUID that the superblock of the filesystem stores, which stays the same across
//! boots and remounts. The inode number st_ino does not identify a directory within one filesystem UUID: the subvolumes of a btrfs
//! filesystem share its UUID and number their inodes independently. The file handle of name_to_handle_at is the identifier that a
//! filesystem gives a file for the NFS server, which stays valid across boots: it holds the inode number and the generation on ext4
//! and XFS, and also the subvolume on btrfs, so it differs between subvolumes and between a removed directory and a new directory
//! that reuses its inode number. AT_HANDLE_FID asks for a handle that identifies the file without the need to open it again, which
//! a filesystem without NFS export support also gives. Both calls act on one open descriptor of the directory, so the UUID and the
//! handle describe the same directory, and every path of that directory, a symbolic link or a bind mount, gives the same identity.
//! A filesystem that gives no UUID, such as squashfs and procfs, has no identity that stays valid across boots, and
//! FS_IOC_GETFSUUID answers ENOTTY there, as it does on a kernel earlier than Linux 6.10, which added it; the error names the path.

use std::fs::OpenOptions;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// The form that identity returns: the uppercase hyphenated UUID of the filesystem, the decimal type of the file handle and its
/// bytes in uppercase hexadecimal, separated by colons.
pub const FORM: &str = "<filesystem UUID>:<handle type>:<handle>";

/// MAX_HANDLE_SZ of fcntl.h: the largest number of bytes of a file handle.
const MAX_HANDLE_SIZE: usize = 128;

/// FS_IOC_GETFSUUID of linux/fs.h, `_IOR(0x15, 0, struct fsuuid2)` in the generic encoding of Linux, which x86_64 and aarch64 use.
/// The libc crate declares neither the request nor struct fsuuid2.
const FS_IOC_GETFSUUID: u32 = 0x8011_1500;

/// struct fsuuid2 of linux/fs.h: the length of the UUID and its bytes.
#[repr(C)]
struct FsUuid {
    len: u8,
    uuid: [u8; 16],
}

/// struct file_handle of fcntl.h with room for the largest handle.
#[repr(C)]
struct FileHandle {
    handle_bytes: u32,
    handle_type: i32,
    f_handle: [u8; MAX_HANDLE_SIZE],
}

/// Returns whether identity has the form FORM.
pub fn is_valid(identity: &str) -> bool {
    let mut parts = identity.splitn(3, ':');
    let (Some(uuid), Some(kind), Some(handle)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let upper_hex = |part: &str| {
        part.bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    };
    let lengths = [8, 4, 4, 4, 12];
    let groups: Vec<&str> = uuid.split('-').collect();
    let uuid_ok = groups.len() == lengths.len()
        && groups
            .iter()
            .zip(lengths)
            .all(|(group, length)| group.len() == length && upper_hex(group));
    let kind_ok = !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_digit());
    let handle_ok = !handle.is_empty()
        && handle.len() % 2 == 0
        && handle.len() <= 2 * MAX_HANDLE_SIZE
        && upper_hex(handle);
    uuid_ok && kind_ok && handle_ok
}

/// Identifies the directory at path by the UUID of its filesystem and its file handle (the module comment gives the reasons).
pub fn identity(path: &Path) -> Result<String, String> {
    let failure = |what: &str, cause: std::io::Error| {
        let detail = match cause.raw_os_error() {
            Some(errno) => format!("errno {errno}"),
            None => cause.to_string(),
        };
        format!(
            "project directory {what} cannot be read: {} ({detail})",
            path.display()
        )
    };
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY)
        .open(path)
        .map_err(|cause| failure("descriptor", cause))?;
    let descriptor = directory.as_raw_fd();
    let mut fs = FsUuid {
        len: 0,
        uuid: [0; 16],
    };
    // SAFETY: the descriptor is open for the life of directory, and fs is a struct fsuuid2 that the kernel writes.
    if unsafe { libc::ioctl(descriptor, FS_IOC_GETFSUUID as libc::Ioctl, &mut fs) } != 0 {
        return Err(failure("filesystem UUID", std::io::Error::last_os_error()));
    }
    if fs.len != 16 {
        return Err(format!(
            "project directory filesystem UUID cannot be read: {} (the UUID has {} bytes, not 16)",
            path.display(),
            fs.len
        ));
    }
    let mut handle = FileHandle {
        handle_bytes: MAX_HANDLE_SIZE as u32,
        handle_type: 0,
        f_handle: [0; MAX_HANDLE_SIZE],
    };
    let mut mount = 0;
    // SAFETY: the empty name with AT_EMPTY_PATH names the open descriptor, and handle has room for handle_bytes bytes.
    let status = unsafe {
        libc::name_to_handle_at(
            descriptor,
            c"".as_ptr(),
            (&mut handle as *mut FileHandle).cast(),
            &mut mount,
            libc::AT_EMPTY_PATH | libc::AT_HANDLE_FID,
        )
    };
    if status != 0 {
        return Err(failure("file handle", std::io::Error::last_os_error()));
    }
    let bytes = handle.handle_bytes as usize;
    if handle.handle_type < 0 || bytes == 0 || bytes > MAX_HANDLE_SIZE {
        return Err(format!(
            "project directory file handle cannot be read: {} (the handle has the type {} and {bytes} bytes)",
            path.display(),
            handle.handle_type
        ));
    }
    let id = fs.uuid;
    let uuid = format!(
        "{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        id[0],
        id[1],
        id[2],
        id[3],
        id[4],
        id[5],
        id[6],
        id[7],
        id[8],
        id[9],
        id[10],
        id[11],
        id[12],
        id[13],
        id[14],
        id[15]
    );
    let hex: String = handle.f_handle[..bytes]
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    Ok(format!("{uuid}:{}:{hex}", handle.handle_type))
}
