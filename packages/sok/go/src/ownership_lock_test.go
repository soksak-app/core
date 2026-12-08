package sok

import (
	"errors"
	"os"
	"path/filepath"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/sok/go/tests/platform"
)

// lockFilePlatform supplies only the open of the lock file, which the platforms of Linux and macOS make with these flags.
type lockFilePlatform struct {
	platform.Platform
}

func (lockFilePlatform) OpenProcessLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
}

// refusedLockPlatform gives the lock call of the platform a closed copy of the lock file, which the system refuses with the error of
// a closed file (testplatform.ClosedFileError), while the command keeps and closes the file that it opened.
type refusedLockPlatform struct {
	platform.Platform
}

func (p refusedLockPlatform) TryLockFile(file *os.File) (bool, error) {
	closed, err := os.Open(file.Name())
	if err != nil {
		return false, err
	}
	if err := closed.Close(); err != nil {
		return false, err
	}
	return p.Platform.TryLockFile(closed)
}

// A lock call that the system refuses names the lock file and the reason text of the system error, which starts with a lowercase
// letter and omits the error number, as the Rust command line words it.
// contract: endpoint.lock.failed-lock-call-omits-the-error-number
func TestAFailedLockCallNamesTheFileAndTheReason(t *testing.T) {
	folder := t.TempDir()
	previous, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	platform.Register(refusedLockPlatform{Platform: previous})
	t.Cleanup(func() { platform.Register(previous) })
	_, err = ownConfiguration(folder)
	if want := filepath.Join(folder, "process.lock") + ": " + platform.Reason(testplatform.ClosedFileError()); err == nil || err.Error() != want {
		t.Fatalf("the refused lock call answered %v; want %q", err, want)
	}
}

// The lock file that another process holds is read to name its owner. A read that fails names the file and the reason text of the
// system error, without the operation, as the Rust command line words it: the read of a path under a regular file and the read of
// a directory each fail with the error that the system gives for that read. A file that is gone reports no contents and no
// failure, and so does a path under a regular file on a system that answers that it does not exist.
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
		_, readErr := os.ReadFile(path)
		if readErr == nil {
			t.Fatalf("the read of %s succeeded", path)
		}
		contents, present, err := heldLockContents(path)
		if errors.Is(readErr, os.ErrNotExist) {
			if contents != nil || present || err != nil {
				t.Fatalf("the read of %s, which does not exist, answered %q, %v, %v; want nothing", path, contents, present, err)
			}
			continue
		}
		if want := fileError(path, readErr).Error(); present || err == nil || err.Error() != want {
			t.Fatalf("the read of %s answered %v, %v; want %q", path, present, err, want)
		}
	}
	if contents, present, err := heldLockContents(filepath.Join(folder, "gone")); contents != nil || present || err != nil {
		t.Fatalf("the read of a file that is gone answered %q, %v, %v; want nothing", contents, present, err)
	}
}

// A lock file that cannot be opened names the file and the reason text of the system error, without the operation, as the
// Rust command line words it: the open of a directory at the path of the lock for writing fails with the error that the system
// gives for that open.
// contract: endpoint.lock.failed-open-names-the-file
func TestAFailedOpenOfTheLockNamesTheFileAndTheReason(t *testing.T) {
	folder := t.TempDir()
	path := filepath.Join(folder, "process.lock")
	if err := os.Mkdir(path, 0o700); err != nil {
		t.Fatal(err)
	}
	previous, _ := platform.Current()
	platform.Register(lockFilePlatform{Platform: previous})
	t.Cleanup(func() { platform.Register(previous) })
	_, openErr := os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
	if openErr == nil {
		t.Fatalf("the open of the directory %s succeeded", path)
	}
	_, err := ownConfiguration(folder)
	if want := fileError(path, openErr).Error(); err == nil || err.Error() != want {
		t.Fatalf("the open of a directory at the lock path answered %v; want %q", err, want)
	}
}
