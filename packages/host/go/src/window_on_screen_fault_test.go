//go:build diagnostics

package host

import "testing"

// The read of the on-screen state of a window fails while the fault point names fail, and passes otherwise
// (docs/operations/examples.md#test-kinds).
// contract: diagnostics.fault.window-on-screen-fails-where-the-point-names-it
func TestTheOnScreenReadFailsWhileTheFaultPointNamesFail(t *testing.T) {
	t.Setenv(faultWindowOnScreen, "")
	if err := windowOnScreenFault(); err != nil {
		t.Fatalf("the read failed with %v without the fault point", err)
	}
	t.Setenv(faultWindowOnScreen, "fail")
	if err := windowOnScreenFault(); err == nil || err.Error() != "the window state cannot be read" {
		t.Fatalf("the read answered %v, want the window state cannot be read", err)
	}
}
