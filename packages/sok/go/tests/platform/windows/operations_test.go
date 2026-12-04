//go:build windows

package windows

import (
	"os"
	"path/filepath"
	"runtime"
	"testing"
	"time"
)

// contract: platform.private.answers-by-its-implementation
func TestKeyNamesWindowsAndTheArchitecture(t *testing.T) {
	key, err := selectedPlatform(t).Key()
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]string{"amd64": "windows-x64", "arm64": "windows-arm64"}[runtime.GOARCH]
	if key != want {
		t.Fatalf("platform key %q, want %q", key, want)
	}
}

// contract: platform.private.answers-by-its-implementation
func TestMonotonicNanosAdvances(t *testing.T) {
	first, err := selectedPlatform(t).MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	time.Sleep(20 * time.Millisecond)
	second, err := selectedPlatform(t).MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	if first == 0 || second < first+10_000_000 {
		t.Fatalf("monotonic clock read %d and then %d after 20 ms", first, second)
	}
}

// contract: endpoint.process.lock-mode-0600
func TestALockExcludesAnotherOpenFileUntilItsClose(t *testing.T) {
	path := filepath.Join(t.TempDir(), "index.idx")
	current := selectedPlatform(t)
	holder, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := current.LockFile(holder); err != nil {
		t.Fatal(err)
	}
	other, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer other.Close()
	locked, err := current.TryLockFile(other)
	if err != nil || locked {
		t.Fatalf("a second open file took the held lock: locked %v, error %v", locked, err)
	}
	waited := make(chan error, 1)
	go func() { waited <- current.LockFile(other) }()
	select {
	case err := <-waited:
		t.Fatalf("the wait for the held lock ended before its release: %v", err)
	case <-time.After(100 * time.Millisecond):
	}
	if err := holder.Close(); err != nil {
		t.Fatal(err)
	}
	if err := <-waited; err != nil {
		t.Fatalf("the wait for the released lock: %v", err)
	}
}

// contract: endpoint.process.lock-mode-0600
func TestAHeldProcessLockKeepsItsOwnerReadable(t *testing.T) {
	path := filepath.Join(t.TempDir(), "process.lock")
	current := selectedPlatform(t)
	holder, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer holder.Close()
	if locked, err := current.TryLockFile(holder); err != nil || !locked {
		t.Fatalf("the first lock: locked %v, error %v", locked, err)
	}
	if _, err := holder.WriteString(`{"pid":1}`); err != nil {
		t.Fatal(err)
	}
	other, err := current.OpenProcessLockFile(path)
	if err != nil {
		t.Fatal(err)
	}
	defer other.Close()
	if locked, err := current.TryLockFile(other); err != nil || locked {
		t.Fatalf("a second open file took the held process lock: locked %v, error %v", locked, err)
	}
	data, err := os.ReadFile(path)
	if err != nil || string(data) != `{"pid":1}` {
		t.Fatalf("the owner of the held lock reads %q, %v", data, err)
	}
}

// contract: platform.private.answers-by-its-implementation
func TestTheTemporaryFolderIsOnAWritableVolume(t *testing.T) {
	readOnly, err := selectedPlatform(t).ReadOnlyVolume(t.TempDir())
	if err != nil || readOnly {
		t.Fatalf("the temporary folder: read-only %v, error %v", readOnly, err)
	}
}
