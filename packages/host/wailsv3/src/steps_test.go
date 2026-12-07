package adapter

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// A step that a recording wrapped is reported only while that recording runs: a step that returns after the recording stopped is
// neither reported nor counted as lost, and the flush and the stop of a stopped recording return at once.
// contract: wailsv3.steps.stopped-recording-takes-no-step
func TestAStepThatReturnsAfterItsRecordingStoppedIsNotRecorded(t *testing.T) {
	var records []host.StepRecord
	var lost uint64
	flush, stop, err := (Framework{}).RecordSteps(func(record host.StepRecord) { records = append(records, record) },
		func(count uint64) { lost += count })
	if err != nil {
		t.Fatal(err)
	}
	ran := 0
	wrapped := recorded(func() { ran++ })
	stop()
	wrapped()
	stop()
	flush()
	if ran != 1 || len(records) != 0 || lost != 0 {
		t.Fatalf("the step ran %d times and gave %d records and %d lost after the stop, want one run and nothing recorded", ran,
			len(records), lost)
	}
	unrecorded := 0
	recorded(func() { unrecorded++ })()
	if unrecorded != 1 {
		t.Fatalf("a step without a recording ran %d times, want once", unrecorded)
	}
}

// A step is named after the first function that requested it outside the adapter. This test and requestStep are functions of the
// package of the adapter, so the name skips both and is the function of the test runner that called the test.
// contract: wailsv3.steps.named-outside-the-adapter
func TestAStepIsNamedAfterTheFirstCallerOutsideTheAdapter(t *testing.T) {
	reported := make(chan host.StepRecord, 1)
	flush, stop, err := (Framework{}).RecordSteps(func(record host.StepRecord) { reported <- record },
		func(count uint64) { t.Errorf("%d steps were lost", count) })
	if err != nil {
		t.Fatal(err)
	}
	defer stop()
	requestStep(func() {})
	flush()
	record := <-reported
	if record.Kind != "closure" || record.Callback != "testing.tRunner" {
		t.Fatalf("the step was recorded as %+v, want a closure named testing.tRunner", record)
	}
}

// requestStep requests a step for task through the step of the framework, as a function of the host does.
//
//go:noinline
func requestStep(task func()) { (Framework{}).Step(task) }
