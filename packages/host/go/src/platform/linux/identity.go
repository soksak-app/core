//go:build linux

package linux

// Directory identification.
//
// A directory is identified by the UUID of its filesystem and its file handle: `<filesystem UUID>:<handle type>:<handle>`, the
// UUID in the uppercase hyphenated form, the type of the handle in decimal and the bytes of the handle in uppercase hexadecimal.
// The device number st_dev and the mount ID of name_to_handle_at do not identify a filesystem across boots, because the system
// numbers block devices, device-mapper devices and the anonymous devices of btrfs subvolumes and mounts in the order in which it
// finds or mounts them. FS_IOC_GETFSUUID returns the UUID that the superblock of the filesystem stores, which stays the same across
// boots and remounts. The inode number st_ino does not identify a directory within one filesystem UUID: the subvolumes of a btrfs
// filesystem share its UUID and number their inodes independently. The file handle of name_to_handle_at is the identifier that a
// filesystem gives a file for the NFS server, which stays valid across boots: it holds the inode number and the generation on ext4
// and XFS, and also the subvolume on btrfs, so it differs between subvolumes and between a removed directory and a new directory
// that reuses its inode number. AT_HANDLE_FID asks for a handle that identifies the file without the need to open it again, which
// a filesystem without NFS export support also gives. Both calls act on one open descriptor of the directory, so the UUID and the
// handle describe the same directory, and every path of that directory, a symbolic link or a bind mount, gives the same identity.
// A filesystem that gives no UUID, such as squashfs and procfs, has no identity that stays valid across boots, and
// FS_IOC_GETFSUUID answers ENOTTY there, as it does on a kernel earlier than Linux 6.10, which added it; the error names the path.

import (
	"errors"
	"fmt"
	"os"
	"regexp"
	"syscall"
	"unsafe"

	"golang.org/x/sys/unix"
)

// directoryIdentityPattern is the form that DirectoryIdentity returns: the uppercase hyphenated UUID, the decimal handle type and
// the uppercase hexadecimal bytes of a handle of at most maxHandleSize bytes, separated by colons.
var directoryIdentityPattern = regexp.MustCompile(`^[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}:[0-9]+:(?:[0-9A-F]{2}){1,128}$`)

// maxHandleSize is MAX_HANDLE_SZ of fcntl.h: the largest number of bytes of a file handle.
const maxHandleSize = 128

// fsIocGetFsUUID is FS_IOC_GETFSUUID of linux/fs.h, `_IOR(0x15, 0, struct fsuuid2)` in the generic encoding of Linux, which amd64
// and arm64 use. golang.org/x/sys/unix declares neither the request nor struct fsuuid2.
const fsIocGetFsUUID = 0x80111500

// atHandleFID is AT_HANDLE_FID of linux/fcntl.h, which golang.org/x/sys/unix does not declare.
const atHandleFID = 0x200

// fsUUID is struct fsuuid2 of linux/fs.h: the length of the UUID and its bytes.
type fsUUID struct {
	length uint8
	uuid   [16]byte
}

// DirectoryIdentityForm names the form that DirectoryIdentity returns.
func (implementation) DirectoryIdentityForm() string {
	return "<filesystem UUID>:<handle type>:<handle>"
}

// ValidDirectoryIdentity reports whether identity has the form that DirectoryIdentity returns.
func (implementation) ValidDirectoryIdentity(identity string) bool {
	return directoryIdentityPattern.MatchString(identity)
}

// DirectoryIdentity identifies the directory at path by the UUID of its filesystem and its file handle (the comment at the top
// of this file gives the reasons).
func (implementation) DirectoryIdentity(path string, _ os.FileInfo) (string, error) {
	failure := func(what string, err error) error {
		var errno syscall.Errno
		if errors.As(err, &errno) {
			return fmt.Errorf("project directory %s cannot be read: %s (errno %d)", what, path, int(errno))
		}
		return fmt.Errorf("project directory %s cannot be read: %s (%v)", what, path, err)
	}
	descriptor, err := unix.Open(path, unix.O_RDONLY|unix.O_DIRECTORY|unix.O_CLOEXEC, 0)
	if err != nil {
		return "", failure("descriptor", err)
	}
	defer unix.Close(descriptor)
	var fs fsUUID
	// silent: FS_IOC_GETFSUUID writes the UUID into fs and answers 0 or an errno, so its result registers carry nothing to read.
	if _, _, errno := unix.Syscall(unix.SYS_IOCTL, uintptr(descriptor), fsIocGetFsUUID, uintptr(unsafe.Pointer(&fs))); errno != 0 {
		return "", failure("filesystem UUID", errno)
	}
	if fs.length != 16 {
		return "", fmt.Errorf("project directory filesystem UUID cannot be read: %s (the UUID has %d bytes, not 16)", path, fs.length)
	}
	handle, _, err := unix.NameToHandleAt(descriptor, "", unix.AT_EMPTY_PATH|atHandleFID)
	if err != nil {
		return "", failure("file handle", err)
	}
	bytes := handle.Bytes()
	if handle.Type() < 0 || len(bytes) == 0 || len(bytes) > maxHandleSize {
		return "", fmt.Errorf("project directory file handle cannot be read: %s (the handle has the type %d and %d bytes)",
			path, handle.Type(), len(bytes))
	}
	id := fs.uuid
	return fmt.Sprintf("%02X%02X%02X%02X-%02X%02X-%02X%02X-%02X%02X-%02X%02X%02X%02X%02X%02X:%d:%X",
		id[0], id[1], id[2], id[3], id[4], id[5], id[6], id[7], id[8], id[9], id[10], id[11], id[12], id[13], id[14], id[15],
		handle.Type(), bytes), nil
}
