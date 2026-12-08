//go:build !windows

package platform

import (
	"fmt"
	"os"
	"syscall"
)

// PrivateFile fails unless the file at path is private to the user of the process as the host creates its private files: mode
// 0600 on macOS and Linux (docs/spec/logging.md#files).
func PrivateFile(path string) error {
	info, err := os.Stat(path)
	if err != nil {
		return err
	}
	if mode := info.Mode().Perm(); mode != 0o600 {
		return fmt.Errorf("%s has mode %o, not 0600", path, mode)
	}
	return nil
}

// PrivateDirectory fails unless the directory at path is private to the user of the process as the host creates its private
// directories: mode 0700 on macOS and Linux.
func PrivateDirectory(path string) error {
	info, err := os.Stat(path)
	if err != nil {
		return err
	}
	if mode := info.Mode().Perm(); !info.IsDir() || mode != 0o700 {
		return fmt.Errorf("%s is a %v with mode %o, not a directory with 0700", path, info.Mode().Type(), mode)
	}
	return nil
}

// AccessOf is the access of the file at path as macOS and Linux keep it: its permission bits.
func AccessOf(path string) (string, error) {
	info, err := os.Stat(path)
	if err != nil {
		return "", err
	}
	return fmt.Sprintf("%o", info.Mode().Perm()), nil
}

// DirectoryOpenReason is the reason text of the system error of an open for writing of a directory, as the host names it when a
// directory stands at the path of a private file: EISDIR, "is a directory".
func DirectoryOpenReason() string { return syscall.EISDIR.Error() }

// DenyFolder takes from the user every access to the folder at path, its search included: mode 0000. The answer gives the
// access back with mode 0755.
func DenyFolder(path string) (allow func() error, err error) {
	if err := os.Chmod(path, 0o000); err != nil {
		return nil, err
	}
	return func() error { return os.Chmod(path, 0o755) }, nil
}
