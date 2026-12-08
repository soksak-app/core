package host

import (
	"errors"
	"os"
	"path/filepath"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// The lock file that another process holds is read to name its owner. A read that fails names the file and the reason text of the
// system error, without the operation, as the Rust host words it: on macOS and Linux the open of a path under a regular file fails
// with "not a directory" and the read of a directory with "is a directory", and Windows finds no file under a regular file, which
// reads as gone. A file that is gone reports no contents and no failure. The test takes the reason from the same read of the system.
// contract: endpoint.lock.failed-read-of-a-held-lock-names-the-file
func TestAFailedReadOfAHeldLockNamesTheFileAndTheReason(t *testing.T) {
	folder := t.TempDir()
	file := filepath.Join(folder, "file")
	if err := os.WriteFile(file, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	directory := filepath.Join(folder, "process.lock")
	if err := os.Mkdir(directory, 0o700); err != nil {
		t.Fatal(err)
	}
	for _, path := range []string{filepath.Join(file, "process.lock"), directory} {
		_, systemErr := os.ReadFile(path)
		if systemErr == nil {
			t.Fatalf("the system read %s", path)
		}
		_, present, err := heldLockContents(path)
		if errors.Is(systemErr, os.ErrNotExist) {
			if present || err != nil {
				t.Fatalf("the read of %s, which the system does not find, answered %v, %v; want nothing", path, present, err)
			}
			continue
		}
		if want := path + ": " + systemReason(systemErr); present || err == nil || err.Error() != want {
			t.Fatalf("the read of %s answered %v, %v; want %q", path, present, err, want)
		}
	}
	if contents, present, err := heldLockContents(filepath.Join(folder, "gone")); contents != nil || present || err != nil {
		t.Fatalf("the read of a file that is gone answered %q, %v, %v; want nothing", contents, present, err)
	}
}

// A lock file that cannot be opened names the file and the reason text of the system error, without the operation, as the
// Rust host words it: the open of a directory at the path of the lock for writing fails with "is a directory" on macOS and Linux
// and "Access is denied." on Windows, as the test platform names it (DirectoryOpenReason).
// contract: endpoint.lock.failed-open-names-the-file
func TestAFailedOpenOfTheLockNamesTheFileAndTheReason(t *testing.T) {
	folder := t.TempDir()
	path := filepath.Join(folder, "process.lock")
	if err := os.Mkdir(path, 0o700); err != nil {
		t.Fatal(err)
	}
	_, err := acquireProcessLock(folder)
	if want := path + ": " + testplatform.DirectoryOpenReason(); err == nil || err.Error() != want {
		t.Fatalf("the open of a directory at the lock path answered %v; want %q", err, want)
	}
}

// A free lock file that was present is read through the locked file to name the earlier run. A read that fails names the file
// and the reason text of the system error, without the operation, as the Rust host words it: the read of a file that is open only
// for writing fails with "bad file descriptor" on macOS and Linux and "Access is denied." on Windows. The test takes the reason
// from a read of the system through a second file open only for writing.
// contract: endpoint.lock.failed-read-of-a-stale-lock-names-the-file
func TestAFailedReadOfAStaleLockNamesTheFileAndTheReason(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	file, err := os.OpenFile(path, os.O_CREATE|os.O_WRONLY, 0o600)
	if err != nil {
		t.Fatal(err)
	}
	other, err := os.OpenFile(path, os.O_WRONLY, 0)
	if err != nil {
		t.Fatal(err)
	}
	_, systemErr := other.Read(make([]byte, 1))
	other.Close()
	if systemErr == nil {
		t.Fatalf("the system read %s through a file open only for writing", path)
	}
	contents, readErr := staleLockContents(file, path)
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if want := path + ": " + systemReason(systemErr); contents != nil || readErr == nil || readErr.Error() != want {
		t.Fatalf("the read of a file open for writing answered %q, %v; want %q", contents, readErr, want)
	}
}

// systemReason is the reason text of the system error err, without the operation and the path.
func systemReason(err error) string {
	var pathErr *os.PathError
	if errors.As(err, &pathErr) {
		return pathErr.Err.Error()
	}
	return err.Error()
}
