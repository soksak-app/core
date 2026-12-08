//go:build windows

package windows

// Checks the step records of the mygo framework adapter on Windows, where mygo hands no callback of the main thread to a worker and so
// records no step (row P10 of the host tree).

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
)

// The Windows layer registers no step records, so the framework records nothing and returns no recording and no error.
// contract: window.frames.step-recording-follows-the-policy
func TestRecordStepsReturnsNoRecording(t *testing.T) {
	if adapterplatform.RecordsSteps() {
		t.Fatal("the Windows layer of the mygo framework adapter registered step records")
	}
	flush, stop, err := (&adapter.Framework{}).RecordSteps(func(host.StepRecord) { t.Error("the framework reported a step") }, func(uint64) {})
	if flush != nil || stop != nil || err != nil {
		t.Fatalf("the framework returned a recording (flush %t, stop %t) and the error %v, want none", flush != nil, stop != nil, err)
	}
}
