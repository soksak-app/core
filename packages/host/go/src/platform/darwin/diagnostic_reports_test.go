//go:build darwin

package darwin

import (
	"path/filepath"
	"strings"
	"testing"
)

// The crash report folder of macOS is the absolute folder Library/Logs/DiagnosticReports of the user.
// contract: diagnostics.crash.folder-is-named-by-the-platform
func TestTheCrashReportFolderIsTheDiagnosticReportsOfTheUser(t *testing.T) {
	directory, err := implementation{}.DiagnosticReportsDirectory()
	if err != nil || !filepath.IsAbs(directory) || !strings.HasSuffix(directory, "/Library/Logs/DiagnosticReports") {
		t.Fatalf("the crash report folder is %q, %v, want an absolute folder that ends with Library/Logs/DiagnosticReports", directory, err)
	}
}

// A crash report of macOS names the launch and the capture of its process, which hold the moment of the run, so a run of macOS
// has no marks.
// contract: diagnostics.crash.run-marks-are-read-from-the-system
func TestARunOfMacOSHasNoMarks(t *testing.T) {
	marks, err := implementation{}.CrashRunMarks()
	if err != nil || len(marks) != 0 {
		t.Fatalf("marks %q (error %v), want none", marks, err)
	}
}
