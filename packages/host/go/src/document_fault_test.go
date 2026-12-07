//go:build diagnostics

package host

import (
	"reflect"
	"testing"
)

// Each step of a document records that it ran, and the step that the fault point names fails with its name; a take of the steps
// returns them in their order and starts the record again (docs/operations/examples.md#test-kinds).
// contract: diagnostics.fault.document-step-fails-where-the-point-names-it
func TestADocumentStepRecordsItsRunAndFailsWhereTheFaultPointNamesIt(t *testing.T) {
	documentStepsRan()
	t.Setenv(faultDocumentStep, "load")
	if err := documentStepFault("create"); err != nil {
		t.Fatalf("the step create failed with %v while the fault point names load", err)
	}
	if err := documentStepFault("load"); err == nil || err.Error() != "load failed" {
		t.Fatalf("the step load answered %v, want load failed", err)
	}
	if got := documentStepsRan(); !reflect.DeepEqual(got, []string{"create", "load"}) {
		t.Fatalf("the steps that ran are %v, want create and load", got)
	}
	if got := documentStepsRan(); len(got) != 0 {
		t.Fatalf("a second take returned %v, want no step", got)
	}
}
