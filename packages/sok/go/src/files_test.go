package sok

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"syscall"
	"testing"
	"unicode"
	"unicode/utf8"
)

// systemReason is the reason that the contract states for the system error of err: the text of the system with a lowercase first
// letter.
func systemReason(t *testing.T, err error) string {
	t.Helper()
	var errno syscall.Errno
	if !errors.As(err, &errno) {
		t.Fatalf("%v is no error of the system", err)
	}
	text := errno.Error()
	first, size := utf8.DecodeRuneInString(text)
	return string(unicode.ToLower(first)) + text[size:]
}

// A failed file operation is written as "<path>: <reason>" with the reason of the operating system, and the wrapped error
// still answers errors.Is.
// contract: cli.files.error-names-the-path-and-the-reason
func TestAFileErrorNamesThePathAndTheReasonOfTheSystem(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing.json")
	_, err := os.ReadFile(missing)
	wrapped := fileError(missing, err)
	if want := missing + ": " + systemReason(t, err); wrapped.Error() != want {
		t.Fatalf("fileError = %q, want %q", wrapped, want)
	}
	if !errors.Is(wrapped, fs.ErrNotExist) {
		t.Fatalf("fileError(%q) does not answer errors.Is(fs.ErrNotExist)", wrapped)
	}
}

// The reason of a system call error is its text; another error gives its own text.
// contract: cli.files.reason-is-the-text-of-the-system
func TestTheReasonOfAnErrorIsTheTextOfTheSystem(t *testing.T) {
	if got := osReason(fileError("/x", syscall.EACCES)); got != "permission denied" {
		t.Fatalf("osReason(EACCES) = %q, want %q", got, "permission denied")
	}
	if got := osReason(errors.New("the folder is full")); got != "the folder is full" {
		t.Fatalf("osReason(text) = %q, want %q", got, "the folder is full")
	}
}

// The cleanup of a failed operation removes the temporary path and keeps the error; a path that is already gone counts as
// removed; a removal that fails is appended to the error with its path.
// contract: cli.files.cleanup-reports-a-failed-removal
func TestTheCleanupOfAFailedOperationReportsOnlyAFailedRemoval(t *testing.T) {
	failure := errors.New("write: no space left on device")
	temp := filepath.Join(t.TempDir(), ".state.json.1")
	if err := os.WriteFile(temp, []byte("{}"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := withCleanup(failure, temp, os.Remove); err != failure {
		t.Fatalf("withCleanup with a removal = %v, want %v", err, failure)
	}
	if _, err := os.Stat(temp); !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("withCleanup left %s: %v", temp, err)
	}
	if err := withCleanup(failure, temp, os.Remove); err != failure {
		t.Fatalf("withCleanup of a missing path = %v, want %v", err, failure)
	}
	refused := func(path string) error { return &fs.PathError{Op: "remove", Path: path, Err: syscall.EACCES} }
	err := withCleanup(failure, temp, refused)
	if want := "write: no space left on device; cleanup " + temp + ": permission denied"; err == nil || err.Error() != want {
		t.Fatalf("withCleanup with a refused removal = %v, want %q", err, want)
	}
	if !errors.Is(err, failure) {
		t.Fatalf("withCleanup(%q) does not wrap the original error", err)
	}
}
