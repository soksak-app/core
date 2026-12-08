//go:build windows

package windows

// Files and directories for the current user only. The Unix modes 0700 and 0600 of the other systems are a protected access
// list (DACL) on Windows: the current user owns the file, the list takes no entry from the parent directory, and its one entry
// allows the current user all access.

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"syscall"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

// privateDirectoryAccess is the security descriptor of a new private directory in SDDL, with the SID of the current user for %[1]s:
// the owner, a protected list (P), and one entry that allows all file access (FA) and passes to the files (OI) and directories (CI)
// that are created in the directory, so a file that another call creates there is private as well.
const privateDirectoryAccess = "O:%[1]sD:P(A;OICI;FA;;;%[1]s)"

// privateFileAccess is the security descriptor of a new private file in SDDL, with the SID of the current user for %[1]s.
const privateFileAccess = "O:%[1]sD:P(A;;FA;;;%[1]s)"

// privateShare lets other opens read, write and remove a private file while it is open, as Unix allows them. The access list
// decides who opens the file; the owner of a lock file removes it while it holds the file open.
const privateShare = sys.FILE_SHARE_READ | sys.FILE_SHARE_WRITE | sys.FILE_SHARE_DELETE

// currentUser is the SID of the user of the process token.
func currentUser() (*sys.SID, error) {
	user, err := sys.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return nil, fmt.Errorf("current user: %w", err)
	}
	return user.User.Sid.Copy()
}

// privateAttributes are the security attributes of a new file or directory with the descriptor form for the current user.
func privateAttributes(form string) (*sys.SecurityAttributes, error) {
	user, err := currentUser()
	if err != nil {
		return nil, err
	}
	descriptor, err := sys.SecurityDescriptorFromString(fmt.Sprintf(form, user.String()))
	if err != nil {
		return nil, fmt.Errorf("private access list: %w", err)
	}
	return &sys.SecurityAttributes{Length: uint32(unsafe.Sizeof(sys.SecurityAttributes{})), SecurityDescriptor: descriptor}, nil
}

// createDirectory creates the directory path with attributes.
func createDirectory(path string, attributes *sys.SecurityAttributes) error {
	name, err := sys.UTF16PtrFromString(path)
	if err == nil {
		err = sys.CreateDirectory(name, attributes)
	}
	if err != nil {
		return &os.PathError{Op: "mkdir", Path: path, Err: err}
	}
	return nil
}

// createDirectories creates the missing directories of path with attributes, the first missing one first, as os.MkdirAll creates
// them with a mode. An existing directory is not changed.
func createDirectories(path string, attributes *sys.SecurityAttributes) error {
	info, err := os.Stat(path)
	if err == nil {
		if info.IsDir() {
			return nil
		}
		return &os.PathError{Op: "mkdir", Path: path, Err: syscall.ENOTDIR}
	}
	if !errors.Is(err, os.ErrNotExist) {
		return err
	}
	if parent := filepath.Dir(path); parent != path {
		if err := createDirectories(parent, attributes); err != nil {
			return err
		}
	}
	if err := createDirectory(path, attributes); err != nil {
		// A directory that another process created after the check above is the directory that was asked for.
		if info, statErr := os.Lstat(path); statErr == nil && info.IsDir() {
			return nil
		}
		return err
	}
	return nil
}

// openFile opens path with access and disposition through CreateFile. Windows applies attributes only to a file that the call
// creates, so an existing file keeps its access list.
func openFile(path string, access, disposition uint32, attributes *sys.SecurityAttributes) (*os.File, error) {
	name, err := sys.UTF16PtrFromString(path)
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	handle, err := sys.CreateFile(name, access, privateShare, attributes, disposition, sys.FILE_ATTRIBUTE_NORMAL, 0)
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	return os.NewFile(uintptr(handle), path), nil
}

// openPrivateFile opens path with access and disposition and gives a file that the call creates the private access list.
func openPrivateFile(path string, access, disposition uint32) (*os.File, error) {
	attributes, err := privateAttributes(privateFileAccess)
	if err != nil {
		return nil, err
	}
	return openFile(path, access, disposition, attributes)
}

// LinkSok writes no link of the sok of a configuration directory: Windows creates a symbolic link only for a user who holds the
// privilege to create symbolic links or in Developer Mode, which an ordinary user has neither of, so the Windows host leaves path as it
// is and records nothing, and the session restart hook, which finds no executable at path, runs the sok that the PATH of the sidecar
// names first (docs/spec/sidecars.md#processes-of-a-surface).
func (implementation) LinkSok(string, string) error {
	return nil
}

// CreatePrivateDirectories creates the missing directories of path with the private access list. It does not change the access of a
// directory that already exists.
func (implementation) CreatePrivateDirectories(path string) error {
	attributes, err := privateAttributes(privateDirectoryAccess)
	if err != nil {
		return err
	}
	return createDirectories(path, attributes)
}

// AppendPrivateFile opens the file at path for appending. When it does not exist, it creates it with the private access list. It does
// not change the access of an existing file. The access has no FILE_WRITE_DATA, so each write goes to the end of the file.
func (implementation) AppendPrivateFile(path string) (*os.File, error) {
	return openPrivateFile(path, sys.FILE_GENERIC_WRITE&^sys.FILE_WRITE_DATA, sys.OPEN_ALWAYS)
}

// CreatePrivateFile creates a new file at path with the private access list and opens it for writing. When path already exists, the
// error is os.ErrExist.
func (implementation) CreatePrivateFile(path string) (*os.File, error) {
	return openPrivateFile(path, sys.GENERIC_WRITE, sys.CREATE_NEW)
}

// OpenPrivateFile opens the existing file at path for reading and writing. A missing file is an os.ErrNotExist error. Its contents and
// access are not changed.
func (implementation) OpenPrivateFile(path string) (*os.File, error) {
	return openFile(path, sys.GENERIC_READ|sys.GENERIC_WRITE, sys.OPEN_EXISTING, nil)
}

// lockOffset is the offset of the one byte that TryLockFile locks, the largest offset below the end of the signed 64-bit range. A lock of
// LockFileEx refuses the reads and writes of other opens in its range, while flock of Unix is advisory and refuses nothing, so the lock
// covers a byte after the end of any content and other opens still read the content of a held lock file.
const lockOffset = 1<<63 - 2

// TryLockFile takes LockFileEx(LOCKFILE_EXCLUSIVE_LOCK|LOCKFILE_FAIL_IMMEDIATELY) on the byte at lockOffset of file. A lock held by another
// open file is reported as false, not as an error. Windows releases the lock when the file closes or the process ends.
func (implementation) TryLockFile(file *os.File) (bool, error) {
	overlapped := sys.Overlapped{Offset: uint32(lockOffset & 0xFFFFFFFF), OffsetHigh: uint32(lockOffset >> 32)}
	err := sys.LockFileEx(sys.Handle(file.Fd()), sys.LOCKFILE_EXCLUSIVE_LOCK|sys.LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &overlapped)
	if errors.Is(err, sys.ERROR_LOCK_VIOLATION) {
		return false, nil
	}
	if err != nil {
		return false, fmt.Errorf("%s: %w", file.Name(), err)
	}
	return true, nil
}

// IsNamedFile reports whether file is the file that path names now, which is the same volume and file index. A missing path names
// no file.
func (implementation) IsNamedFile(file *os.File, path string) (bool, error) {
	opened, err := file.Stat()
	if err != nil {
		return false, err
	}
	named, err := os.Stat(path)
	if errors.Is(err, os.ErrNotExist) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return os.SameFile(opened, named), nil
}

// WritePrivateFile replaces the content of the file at path with data. When it does not exist, it creates it with the private access
// list. It does not change the access of an existing file.
func (implementation) WritePrivateFile(path string, data []byte) error {
	file, err := openPrivateFile(path, sys.GENERIC_WRITE, sys.CREATE_ALWAYS)
	if err != nil {
		return err
	}
	_, writeErr := file.Write(data)
	return errors.Join(writeErr, file.Close())
}

// SecureServiceDirectory replaces the access list of the persistent service directory path with the private access list, as chmod
// 0700 replaces its mode. Windows passes the inheritable entry to the files and directories in it that inherit their access.
func (implementation) SecureServiceDirectory(path string) error {
	attributes, err := privateAttributes(privateDirectoryAccess)
	if err != nil {
		return err
	}
	dacl, _, err := attributes.SecurityDescriptor.DACL()
	if err != nil {
		return fmt.Errorf("private access list: %w", err)
	}
	if err := sys.SetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.DACL_SECURITY_INFORMATION|sys.PROTECTED_DACL_SECURITY_INFORMATION, nil, nil, dacl, nil); err != nil {
		return fmt.Errorf("%s cannot be made private: %w", path, err)
	}
	return nil
}

// PrivateDirectory makes path a directory that only the current user can access, together with its parent directories. When it
// already exists, it checks the kind, the owner and the access list in turn.
func (implementation) PrivateDirectory(path string) error {
	attributes, err := privateAttributes(privateDirectoryAccess)
	if err != nil {
		return err
	}
	if err := createDirectories(filepath.Dir(path), attributes); err != nil {
		return err
	}
	if err := createDirectory(path, attributes); err != nil && !errors.Is(err, os.ErrExist) {
		return err
	}
	info, err := os.Lstat(path)
	if err != nil {
		return err
	}
	if !info.IsDir() {
		return fmt.Errorf("%s is not a directory", path)
	}
	descriptor, err := sys.GetNamedSecurityInfo(path, sys.SE_FILE_OBJECT, sys.OWNER_SECURITY_INFORMATION|sys.DACL_SECURITY_INFORMATION)
	if err != nil {
		return fmt.Errorf("%s: %w", path, err)
	}
	user, err := currentUser()
	if err != nil {
		return err
	}
	return checkPrivateAccess(path, descriptor, user)
}

// checkPrivateAccess fails when the descriptor of path names an owner other than user, or when its access list allows any other SID,
// which is the Windows form of a mode other than 0700. An entry that denies access takes nothing from the check.
func checkPrivateAccess(path string, descriptor *sys.SECURITY_DESCRIPTOR, user *sys.SID) error {
	owner, _, err := descriptor.Owner()
	if err != nil {
		return fmt.Errorf("%s: owner: %w", path, err)
	}
	if owner == nil || !owner.Equals(user) {
		return fmt.Errorf("%s belongs to another user", path)
	}
	dacl, _, err := descriptor.DACL()
	if err != nil {
		return fmt.Errorf("%s: access list: %w", path, err)
	}
	// A NULL list allows every access to everyone.
	if dacl == nil {
		return fmt.Errorf("%s grants access to everyone, want the current user alone", path)
	}
	for index := uint32(0); index < uint32(dacl.AceCount); index++ {
		var entry *sys.ACCESS_ALLOWED_ACE
		if err := sys.GetAce(dacl, index, &entry); err != nil {
			return fmt.Errorf("%s: access entry %d: %w", path, index, err)
		}
		switch entry.Header.AceType {
		case sys.ACCESS_DENIED_ACE_TYPE:
		case sys.ACCESS_ALLOWED_ACE_TYPE:
			if sid := (*sys.SID)(unsafe.Pointer(&entry.SidStart)); !sid.Equals(user) {
				return fmt.Errorf("%s grants access to %s, want the current user alone", path, sid)
			}
		default:
			return fmt.Errorf("%s has an access entry of type %d, want the current user alone", path, entry.Header.AceType)
		}
	}
	return nil
}

// FileIndex is the file index of the file in its volume, which GetFileInformationByHandle reads from the path again.
func (implementation) FileIndex(path string, _ os.FileInfo) (uint64, error) {
	info, err := fileInformation(path)
	if err != nil {
		return 0, fmt.Errorf("file index of %s: %w", path, err)
	}
	return fileIndex(info), nil
}
