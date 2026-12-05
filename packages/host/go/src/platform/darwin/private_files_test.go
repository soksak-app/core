//go:build darwin

package darwin

import (
	"os"
	"path/filepath"
	"testing"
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
