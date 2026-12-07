//go:build !diagnostics

package host

import "testing"

// A build without diagnostics has no document fault point: every step passes whatever the environment names.
// contract: diagnostics.fault.document-step-release-build-has-no-point
func TestADocumentStepOfAReleaseBuildNeverFails(t *testing.T) {
	t.Setenv("SOKSAK_FAULT_DOCUMENT_STEP", "load")
	for _, step := range []string{"create", "load"} {
		if err := documentStepFault(step); err != nil {
			t.Fatalf("the step %s failed with %v in a build without diagnostics", step, err)
		}
	}
}
