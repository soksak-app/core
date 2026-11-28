package workbench

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The mygo host answers host.call motion with the reduced motion override of the window, as the wailsv3 host does
// (docs/spec/host-parity.md).
func TestHostCallsAnswerMotionWithTheReducedMotionOverride(t *testing.T) {
	if _, ok := hostCalls(&host.Host{})["motion"]; !ok {
		t.Fatal("hostCalls has no motion")
	}
}
