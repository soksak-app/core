//go:build darwin

package darwin

import (
	"os"
	"syscall"
	"testing"
)

// contract: platform.darwin.replaced-standard-error-writes-to-the-file
func TestTheReplacedStandardErrorWritesToTheFile(t *testing.T) {
	saved, err := syscall.Dup(int(os.Stderr.Fd()))
	if err != nil {
		t.Fatalf("keep the standard error: %v", err)
	}
	defer syscall.Close(saved)
	file, err := os.CreateTemp(t.TempDir(), "standard-error")
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	replaceErr := implementation{}.ReplaceStandardError(file)
	_, writeErr := os.Stderr.WriteString("written to the standard error\n")
	if err := syscall.Dup2(saved, int(os.Stderr.Fd())); err != nil {
		t.Fatalf("restore the standard error: %v", err)
	}
	if replaceErr != nil {
		t.Fatalf("replace the standard error: %v", replaceErr)
	}
	if writeErr != nil {
		t.Fatalf("write the standard error: %v", writeErr)
	}
	got, err := os.ReadFile(file.Name())
	if err != nil {
		t.Fatal(err)
	}
	if string(got) != "written to the standard error\n" {
		t.Fatalf("the file holds %q, want the line written to the standard error", got)
	}
}
