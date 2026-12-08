//go:build darwin

package darwin

import (
	"os"
	"path/filepath"
	"testing"

	"golang.org/x/sys/unix"
)

// A lock of process.lock that fails reports the path and the reason of the system (docs/spec/endpoint.md#discovery).
// contract: endpoint.lock.failed-lock-call-omits-the-error-number
func TestTheFailedLockOfAFileNamesThePathAndTheReason(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	file, err := os.Create(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
	locked, err := (implementation{}).TryLockFile(file)
	if locked || err == nil {
		t.Fatalf("the lock of a closed file answered %v, %v; want an error", locked, err)
	}
	if want := path + ": bad file descriptor"; err.Error() != want {
		t.Fatalf("the lock error is %q, want %q", err, want)
	}
}

// The file mode is the Unix mode of a file, and a set mode changes an existing file and directory.
// contract: platform.files.mode-is-the-unix-mode
func TestTheFileModeIsTheUnixModeThatSetFileModeGives(t *testing.T) {
	directory := t.TempDir()
	file := filepath.Join(directory, "file")
	if err := os.WriteFile(file, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	mode := func(path string) uint32 {
		value, err := (implementation{}).FileMode(path)
		if err != nil {
			t.Fatal(err)
		}
		return value
	}
	for _, want := range []uint32{0o640, 0o600, 0o755} {
		if err := (implementation{}).SetFileMode(file, want); err != nil {
			t.Fatal(err)
		}
		if got := mode(file); got != want {
			t.Errorf("file mode %o, want %o", got, want)
		}
	}
	if err := (implementation{}).SetFileMode(directory, 0o700); err != nil {
		t.Fatal(err)
	}
	if got := mode(directory); got != 0o700 {
		t.Errorf("directory mode %o, want 700", got)
	}
	if err := (implementation{}).SetFileMode(filepath.Join(directory, "missing"), 0o600); err == nil {
		t.Error("the mode of a missing file was set")
	}
}

// The names of the environment of Unix are case sensitive, so only PATH names the PATH (docs/spec/sidecars.md#processes-of-a-surface).
// contract: sidecars.environment.sok-folder-first-on-path
func TestThePathVariableIsNamedExactly(t *testing.T) {
	for name, want := range map[string]bool{"PATH": true, "Path": false, "path": false, "PATHEXT": false} {
		if got := (implementation{}).PathVariable(name); got != want {
			t.Fatalf("PathVariable(%q) = %v, want %v", name, got, want)
		}
	}
}

// The index of a file is its inode number, which the stat call reads from the path again, and a new file at the path has another.
// contract: diagnostics.crash.file-index-is-the-number-of-the-file
func TestTheIndexOfAFileIsItsInode(t *testing.T) {
	path := filepath.Join(t.TempDir(), "report")
	if err := os.WriteFile(path, []byte("one"), 0o600); err != nil {
		t.Fatal(err)
	}
	// A second file keeps the inode of the first in use, so the file written after the removal gets another number.
	kept := filepath.Join(t.TempDir(), "kept")
	if err := os.Link(path, kept); err != nil {
		t.Fatal(err)
	}
	index := func() uint64 {
		t.Helper()
		info, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		index, err := implementation{}.FileIndex(path, info)
		if err != nil {
			t.Fatal(err)
		}
		var stat unix.Stat_t
		if err := unix.Stat(path, &stat); err != nil {
			t.Fatal(err)
		}
		if index != stat.Ino {
			t.Fatalf("the index of %s is %d, want its inode %d", path, index, stat.Ino)
		}
		return index
	}
	first := index()
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte("two"), 0o600); err != nil {
		t.Fatal(err)
	}
	if second := index(); second == first {
		t.Fatalf("a new file at %s has the index %d of the removed one", path, first)
	}
}
