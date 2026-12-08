//go:build linux

package linux

import (
	"os"
	"regexp"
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

// The marks of a run on Linux are the system boot, the boot_id of the kernel as 32 lowercase hexadecimal digits without the
// dashes, which the journal writes as _BOOT_ID, and the process start, the decimal field 22 of the stat line of the process.
// contract: diagnostics.crash.run-marks-are-read-from-the-system
func TestTheMarksOfARunAreTheSystemBootAndTheProcessStart(t *testing.T) {
	marks, err := implementation{}.CrashRunMarks()
	if err != nil {
		t.Fatal(err)
	}
	if len(marks) != 2 || !regexp.MustCompile(`^[0-9a-f]{32}$`).MatchString(marks[0]) || !regexp.MustCompile(`^[0-9]+$`).MatchString(marks[1]) {
		t.Fatalf("marks %q, want 32 lowercase hexadecimal digits and a decimal number", marks)
	}
	// The name of the process stands in parentheses and can hold a space and a parenthesis, so the fields count after the last one.
	stat := "4242 (crash) 1 2) S 1 4242 4242 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 1 0 987654 1000 10 0\n"
	if start, err := processStart(stat); err != nil || start != "987654" {
		t.Fatalf("the start of %q is %q (error %v), want 987654", stat, start, err)
	}
	for _, malformed := range []string{"4242 crash S 1", "4242 (crash) S 1 2", "4242 (crash) S 1 4242 4242 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 1 0 -5 1000"} {
		if start, err := processStart(malformed); err == nil {
			t.Fatalf("the stat line %q gave the start %q, want an error", malformed, start)
		}
	}
}
