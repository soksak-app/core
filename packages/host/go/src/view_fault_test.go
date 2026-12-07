//go:build diagnostics

package host

import "testing"

// The step of a view that the fault point names fails with its name, the load fails when the point names load, and the post of a
// view fails when its own point names post; no other step fails (docs/operations/examples.md#test-kinds).
// contract: diagnostics.fault.view-steps-fail-where-the-points-name-them
func TestTheViewFaultPointsFailTheStepsThatTheyName(t *testing.T) {
	t.Setenv(faultViewStep, "create")
	t.Setenv(faultViewPost, "")
	if err := viewStepFault("create"); err == nil || err.Error() != "create failed" {
		t.Fatalf("the step create answered %v, want create failed", err)
	}
	if err := viewStepFault("attach"); err != nil {
		t.Fatalf("the step attach failed with %v while the point names create", err)
	}
	if viewLoadFault() || viewPostFault() {
		t.Fatal("the load or the post failed while the points name neither")
	}
	t.Setenv(faultViewStep, "load")
	t.Setenv(faultViewPost, "post")
	if !viewLoadFault() || !viewPostFault() {
		t.Fatal("the load or the post passed while the points name them")
	}
}
