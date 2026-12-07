//go:build !diagnostics

package host

import "testing"

// A build without diagnostics has no on-screen fault point: the read passes whatever the environment names.
// contract: diagnostics.fault.window-on-screen-release-build-has-no-point
func TestTheOnScreenReadOfAReleaseBuildNeverFails(t *testing.T) {
	t.Setenv("SOKSAK_FAULT_WINDOW_ON_SCREEN", "fail")
	if err := windowOnScreenFault(); err != nil {
		t.Fatalf("the read failed with %v in a build without diagnostics", err)
	}
}
