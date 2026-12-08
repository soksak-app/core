//go:build windows

package windows

import (
	"syscall"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// The reason of a Windows error code is the English (United States) message of the system with a lowercase first letter, as the
// Rust sok writes it, also on a system whose user interface language is another one.
// contract: cli.file.errors-name-the-path-and-the-reason
func TestTheReasonOfAWindowsErrorIsTheEnglishTextOfTheSystem(t *testing.T) {
	const want = "the system cannot find the file specified."
	if got := platform.Reason(syscall.ERROR_FILE_NOT_FOUND); got != want {
		t.Fatalf("Reason = %q, want %q", got, want)
	}
}
