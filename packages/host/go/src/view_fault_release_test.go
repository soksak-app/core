//go:build !diagnostics

package host

import "testing"

// A build without diagnostics has no view fault points: no step, load or post fails whatever the environment names.
// contract: diagnostics.fault.view-steps-release-build-has-no-point
func TestTheViewStepsOfAReleaseBuildNeverFail(t *testing.T) {
	t.Setenv("SOKSAK_FAULT_VIEW_STEP", "load")
	t.Setenv("SOKSAK_FAULT_VIEW_POST", "post")
	if err := viewStepFault("load"); err != nil {
		t.Fatalf("the step load failed with %v in a build without diagnostics", err)
	}
	if viewLoadFault() || viewPostFault() {
		t.Fatal("the load or the post failed in a build without diagnostics")
	}
}
