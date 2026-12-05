//go:build !diagnostics

package host

import (
	"path/filepath"
	"testing"
)

// A sample of a build without diagnostics ends at once whatever the environment names, even a file that does not exist.
// contract: diagnostics.stall-fault.release-build-ignores-the-point
func TestASampleOfAReleaseBuildIgnoresTheFaultPoint(t *testing.T) {
	t.Setenv("SOKSAK_FAULT_STALL_SAMPLE", filepath.Join(t.TempDir(), "missing"))
	if err := stallSampleFault(); err != nil {
		t.Fatalf("a sample of a build without diagnostics failed with %v", err)
	}
}
