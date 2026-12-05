package host

import (
	"os"
	"path/filepath"
	"testing"
)

// The lock file that another process holds is read to name its owner. A read that fails names the file and the reason text of the
// system error, without the operation, as the Rust host words it: the open of a path under a regular file fails with "not a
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
// Rust host words it: the open of a directory at the path of the lock for writing fails with "is a directory".
// contract: endpoint.lock.failed-open-names-the-file
func TestAFailedOpenOfTheLockNamesTheFileAndTheReason(t *testing.T) {
	folder := t.TempDir()
	path := filepath.Join(folder, "process.lock")
	if err := os.Mkdir(path, 0o700); err != nil {
		t.Fatal(err)
	}
	_, err := acquireProcessLock(folder)
	if want := path + ": is a directory"; err == nil || err.Error() != want {
		t.Fatalf("the open of a directory at the lock path answered %v; want %q", err, want)
	}
}

// A free lock file that was present is read through the locked file to name the earlier run. A read that fails names the file
// and the reason text of the system error, without the operation, as the Rust host words it: the read of a file that is open only
// for writing fails with "bad file descriptor".
// contract: endpoint.lock.failed-read-of-a-stale-lock-names-the-file
func TestAFailedReadOfAStaleLockNamesTheFileAndTheReason(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	file, err := os.OpenFile(path, os.O_CREATE|os.O_WRONLY, 0o600)
	if err != nil {
		t.Fatal(err)
	}
	contents, readErr := staleLockContents(file, path)
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	if want := path + ": bad file descriptor"; contents != nil || readErr == nil || readErr.Error() != want {
		t.Fatalf("the read of a file open for writing answered %q, %v; want %q", contents, readErr, want)
	}
}
