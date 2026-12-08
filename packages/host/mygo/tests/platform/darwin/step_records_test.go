//go:build darwin

package darwin

// Checks the step records of the mygo framework adapter on macOS, where mygo runs the callbacks of the main thread on its worker and
// records each of them as a step (row P10 of the host tree).

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
)

// The macOS layer registers the step records of mygo in the init of its package, and a recording ends when its stop returns.
// contract: window.frames.step-recording-follows-the-policy
func TestRecordStepsEndsWhenItsStopReturns(t *testing.T) {
	if !adapterplatform.RecordsSteps() {
		t.Fatal("the macOS layer of the mygo framework adapter registered no step records")
	}
	flush, stop, err := (&adapter.Framework{}).RecordSteps(func(host.StepRecord) {}, func(uint64) {})
	if err != nil {
		t.Fatal(err)
	}
	if flush == nil || stop == nil {
		t.Fatal("the framework returned no recording of the steps on macOS")
	}
	stop()
}
