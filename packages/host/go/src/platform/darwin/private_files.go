//go:build darwin

package darwin

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"syscall"

	"golang.org/x/sys/unix"
)

// CreatePrivateDirectories creates the missing directories of path with mode 0700. It does not change the permissions of a directory
// that already exists.
func (implementation) CreatePrivateDirectories(path string) error {
	return os.MkdirAll(path, 0o700)
}

// AppendPrivateFile opens the file at path for appending. When it does not exist, it creates it with mode 0600. It does not change the permissions of an existing
// file.
func (implementation) AppendPrivateFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
}

// CreatePrivateFile creates a new file at path with mode 0600 and opens it for writing. When path already exists, the error is
// os.ErrExist.
func (implementation) CreatePrivateFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
}

// OpenPrivateFile opens the existing file at path for reading and writing. A missing file is an os.ErrNotExist error. Its contents and
// permissions are not changed.
func (implementation) OpenPrivateFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR, 0)
}

// TryLockFile takes flock(LOCK_EX|LOCK_NB) on file. A lock held by another open file is reported as false, not as an error.
func (implementation) TryLockFile(file *os.File) (bool, error) {
	err := unix.Flock(int(file.Fd()), unix.LOCK_EX|unix.LOCK_NB)
	if errors.Is(err, unix.EWOULDBLOCK) {
		return false, nil
	}
	if err != nil {
		return false, fmt.Errorf("%s: %w", file.Name(), err)
	}
	return true, nil
}

// IsNamedFile reports whether file is the file that path names now. A missing path names no file.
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

// FileMode reads the Unix mode of the file or directory at path from its stat record.
func (implementation) FileMode(path string) (uint32, error) {
	var stat unix.Stat_t
	if err := unix.Stat(path, &stat); err != nil {
		return 0, fmt.Errorf("file mode of %s: %w", path, err)
	}
	return uint32(stat.Mode) & 0o7777, nil
}

// SetFileMode sets the Unix mode of the file or directory at path with chmod.
func (implementation) SetFileMode(path string, mode uint32) error {
	if err := unix.Chmod(path, mode); err != nil {
		return fmt.Errorf("set file mode %o of %s: %w", mode, path, err)
	}
	return nil
}

// WritePrivateFile replaces the content of the file at path with data. When it does not exist, it creates it with mode 0600. It does not change the permissions of an existing
// file.
func (implementation) WritePrivateFile(path string, data []byte) error {
	return os.WriteFile(path, data, 0o600)
}

// SecureServiceDirectory changes the permissions of the persistent service directory path to 0700.
func (implementation) SecureServiceDirectory(path string) error {
	return os.Chmod(path, 0o700)
}

// PrivateDirectory makes path a directory that only the current user can access and, when it already exists, checks the kind, the owner and
// the permissions.
func (implementation) PrivateDirectory(path string) error {
	return privateDirectory(path)
}

// ExecutableFile reports whether the file is a regular file with an execute bit, as the process execution of the system requires. The
// mode of the file holds the bit, so the answer has no error.
func (implementation) ExecutableFile(_ string, info os.FileInfo) (bool, error) {
	return info.Mode().IsRegular() && info.Mode().Perm()&0o111 != 0, nil
}

// ProgramFileNames is the name alone: a program file of Unix has no extension of its kind.
func (implementation) ProgramFileNames(name string) ([]string, error) { return []string{name}, nil }

// PathVariable is the exact name PATH: the names of an environment of Unix are case sensitive.
func (implementation) PathVariable(name string) bool { return name == "PATH" }

// LinkSok makes path, the sok of a configuration directory, a symbolic link to target, the sok of the application, replacing what path
// held. The link is made as .<name>-<pid>.tmp in the folder of path and renamed over path, so a reader finds the earlier entry or the new
// link and never no entry.
func (implementation) LinkSok(path, target string) error {
	temporary := filepath.Join(filepath.Dir(path), fmt.Sprintf(".%s-%d.tmp", filepath.Base(path), os.Getpid()))
	if err := os.Remove(temporary); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return fmt.Errorf("%s: %w", temporary, err)
	}
	if err := os.Symlink(target, temporary); err != nil {
		return fmt.Errorf("%s: %w", temporary, err)
	}
	if err := os.Rename(temporary, path); err != nil {
		return errors.Join(fmt.Errorf("%s: %w", path, err), os.Remove(temporary))
	}
	return nil
}

// FileIndex is the inode number of the file, from its stat record.
func (implementation) FileIndex(path string, info os.FileInfo) (uint64, error) {
	stat, ok := info.Sys().(*syscall.Stat_t)
	if !ok {
		return 0, fmt.Errorf("file index of %s: the stat record is %T, not syscall.Stat_t", path, info.Sys())
	}
	return stat.Ino, nil
}
