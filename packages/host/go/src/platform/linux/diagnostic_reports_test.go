//go:build linux

package linux

import (
	"os"
	"strings"
	"testing"
)

var spDiagnosticReportsDirectoryOfPattern func(pattern string, failure **byte) *byte

func init() {
	bind("sp_diagnostic_reports_directory_of_pattern", &spDiagnosticReportsDirectoryOfPattern)
}

// The crash report folder is the folder that the core dump pattern of the kernel names, as the library reads the pattern
// (diagnostic_reports_linux.h); a pattern whose folder the library does not know is an error.
// contract: diagnostics.crash.folder-is-named-by-the-platform
func TestTheCrashReportFolderIsTheFolderOfTheCoreDumpPattern(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	pattern, err := os.ReadFile("/proc/sys/kernel/core_pattern")
	if err != nil {
		t.Fatal(err)
	}
	var failure *byte
	expected := spDiagnosticReportsDirectoryOfPattern(strings.TrimRight(string(pattern), "\n"), &failure)
	directory, err := implementation{}.DiagnosticReportsDirectory()
	if expected == nil {
		if err == nil {
			t.Fatalf("the pattern %q names no known folder, and the folder is %s", pattern, directory)
		}
		return
	}
	want := ownedText(expected)
	if err != nil || directory != want {
		t.Fatalf("the crash report folder is %q, %v; the pattern %q names %s", directory, err, pattern, want)
	}
}
