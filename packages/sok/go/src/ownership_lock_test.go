package sok

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// lockFilePlatform supplies only the open of the lock file, which the platforms of Linux and macOS make with these flags.
type lockFilePlatform struct {
	platform.Platform
}

func (lockFilePlatform) OpenProcessLockFile(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
}

// refusedLockPlatform gives the lock call of the platform a closed copy of the lock file, which the system refuses with "bad file
// descriptor", while the command keeps and closes the file that it opened.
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
	if want := filepath.Join(folder, "process.lock") + ": bad file descriptor"; err == nil || err.Error() != want {
		t.Fatalf("the refused lock call answered %v; want %q", err, want)
	}
}

// The lock file that another process holds is read to name its owner. A read that fails names the file and the reason text of the
// system error, without the operation, as the Rust command line words it: the open of a path under a regular file fails with "not a
// directory", and the read of a directory fails with "is a directory". A file that is gone reports no contents and no failure.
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
	for _, each := range []struct{ path, want string }{
		{filepath.Join(file, "process.lock"), filepath.Join(file, "process.lock") + ": not a directory"},
		{directory, directory + ": is a directory"},
	} {
		_, present, err := heldLockContents(each.path)
		if present || err == nil || err.Error() != each.want {
			t.Fatalf("the read of %s answered %v, %v; want %q", each.path, present, err, each.want)
		}
	}
	if contents, present, err := heldLockContents(filepath.Join(folder, "gone")); contents != nil || present || err != nil {
		t.Fatalf("the read of a file that is gone answered %q, %v, %v; want nothing", contents, present, err)
	}
}

// A lock file that cannot be opened names the file and the reason text of the system error, without the operation, as the
// Rust command line words it: the open of a directory at the path of the lock for writing fails with "is a directory".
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
	_, err := ownConfiguration(folder)
	if want := path + ": is a directory"; err == nil || err.Error() != want {
		t.Fatalf("the open of a directory at the lock path answered %v; want %q", err, want)
	}
}
