package adapter_test

// Checks the framework port of the Wails framework adapter (docs/spec/hosts.md#mygo-host).

import (
	"strings"
	"testing"

	"github.com/wailsapp/wails/v3/pkg/events"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

var (
	_ host.Framework = adapter.Framework{}
	_ host.Frontend  = adapter.Frontend{}
)

// contract: application.framework.names-the-application
func TestTheWailsFrameworkNamesTheApplicationOfTheEndpoint(t *testing.T) {
	if name := (adapter.Framework{}).ApplicationName(); name != "wailsv3" {
		t.Fatalf("application name %q, want wailsv3", name)
	}
	if name := (adapter.Framework{}).DisplayName(); name != "Wails v3" {
		t.Fatalf("display name %q, want Wails v3", name)
	}
}

// The port gives logical lengths as float64 and Wails holds integers, so the adapter takes the nearest integer.
// contract: application.framework.lengths-are-logical-pixels
func TestALogicalLengthOfThePortIsTheNearestIntegerOfWails(t *testing.T) {
	for length, want := range map[float64]int{1200: 1200, 1200.4: 1200, 1200.5: 1201, -10.6: -11} {
		if got := adapter.WailsPixels(length); got != want {
			t.Errorf("%v is %d pixels of Wails, want %d", length, got, want)
		}
	}
}

// Before the run the host runs on the main goroutine, which Wails locks to the main thread, and the step of Wails reads the
// platform of the application, which only the run sets: a step that Session.Open took before the run ended the process with a nil
// pointer before the host wrote its endpoint.
// contract: application.framework.step-before-the-run-is-the-call
func TestAStepOfWailsBeforeTheRunIsTheCallOfItsTask(t *testing.T) {
	ran := false
	adapter.Framework{}.Step(func() { ran = true })
	if !ran {
		t.Fatal("the step before the run returned before its task ran")
	}
}

// contract: application.framework.window-events-are-port-events
func TestEachWindowEventOfTheFrontendIsAnEventOfWails(t *testing.T) {
	for event, want := range map[host.WindowEvent]events.WindowEventType{
		host.WindowResize:    events.Common.WindowDidResize,
		host.WindowMove:      events.Common.WindowDidMove,
		host.WindowFocus:     events.Common.WindowFocus,
		host.WindowFocusLost: events.Common.WindowLostFocus,
	} {
		if got := adapter.WailsWindowEvent(event); got != want {
			t.Errorf("window event %d is the Wails event %d, want %d", event, got, want)
		}
	}
}

// Wails has an event for the end of the page process only on macOS, so the adapter takes that end from the layer of the system,
// which the adapter registers on each system that it runs on (docs/spec/hosts.md#process-lifecycle).
// contract: wailsv3.framework.page-process-end-comes-from-the-system-layer
func TestTheLayerOfTheSystemWatchesTheEndOfThePageProcess(t *testing.T) {
	if event := adapter.WailsWindowEvent(host.WindowWorkbenchEnded); event != 0 {
		t.Fatalf("the end of the page process is the Wails event %d, want the watch of the layer", event)
	}
	if _, err := adapterplatform.Current(); err != nil {
		t.Fatal(err)
	}
}

// Wails reports the commit of a navigation of the web view with an event of each system, so the adapter takes the event of the
// commit from the layer of the system, whose event tests/platform/<os>/page_commit_test.go checks.
// contract: wailsv3.framework.page-commit-comes-from-the-system-layer
func TestTheLayerOfTheSystemNamesTheEventOfTheCommitOfThePage(t *testing.T) {
	if event := adapter.WailsWindowEvent(host.WindowWorkbenchCommitted); event != 0 {
		t.Fatalf("the commit of the page is the Wails event %d, want the event of the layer", event)
	}
	if _, err := adapterplatform.Current(); err != nil {
		t.Fatal(err)
	}
}

// Wails reports a change of the backing scale of a window only on macOS, and its common event WindowDPIChanged only on Windows, so
// the adapter takes the change of the scale from the layer of the system, which delivers the event of Wails on macOS
// (tests/platform/darwin/scale_change_test.go) and observes the GtkWindow through the native library on Linux.
// contract: wailsv3.framework.window-scale-comes-from-the-system-layer
func TestTheLayerOfTheSystemWatchesTheScaleOfTheWindow(t *testing.T) {
	if event := adapter.WailsWindowEvent(host.WindowScaleChanged); event != 0 {
		t.Fatalf("the change of the scale is the Wails event %d, want the watch of the layer", event)
	}
	if _, err := adapterplatform.Current(); err != nil {
		t.Fatal(err)
	}
}

// Wails sends its common events WindowShow and WindowHide from the occlusion of the NSWindow on macOS, and on Linux it sends
// WindowShow only when a page finished loading and never WindowHide, so the adapter takes the occlusion of the window from the layer
// of the system, which delivers the events of Wails on macOS (tests/platform/darwin/occlusion_test.go) and observes the GtkWindow
// through the native library on Linux.
// contract: wailsv3.framework.window-occlusion-comes-from-the-system-layer
func TestTheLayerOfTheSystemWatchesTheOcclusionOfTheWindow(t *testing.T) {
	for _, event := range []host.WindowEvent{host.WindowShow, host.WindowHide} {
		if got := adapter.WailsWindowEvent(event); got != 0 {
			t.Errorf("window event %d is the Wails event %d, want the watch of the layer", event, got)
		}
	}
	if _, err := adapterplatform.Current(); err != nil {
		t.Fatal(err)
	}
}

// The fork of Wails runs every step of the main thread on a worker while the main thread waits, so a step that the host requests holds
// the main thread from its entry to its return; the adapter records each such step, named after the host function that requested
// it, while a recording runs. The adapter times a step with the clock of the registered platform, so without a registered platform
// the recording does not start and returns the error of the platform.
// contract: wailsv3.framework.records-the-steps-of-the-host
func TestTheWailsFrameworkRecordsTheStepsThatTheHostRequests(t *testing.T) {
	_, platformErr := platform.Current()
	var records []host.StepRecord
	lost := uint64(0)
	// A record and a lost count each end the wait, so a recording that loses the step fails with its count instead of waiting
	// without end.
	reported := make(chan struct{}, 2)
	flush, stop, err := (adapter.Framework{}).RecordSteps(func(record host.StepRecord) {
		records = append(records, record)
		reported <- struct{}{}
	}, func(count uint64) {
		lost += count
		reported <- struct{}{}
	})
	if platformErr != nil {
		if err == nil || err.Error() != platformErr.Error() {
			t.Fatalf("without a registered platform the recording returned %v, want the error %q of the platform", err, platformErr)
		}
		return
	}
	if err != nil {
		t.Fatal(err)
	}
	(adapter.Framework{}).Step(func() {})
	// The record is reported without a flush, so the log receives it while the recording runs.
	<-reported
	flush()
	if len(records) != 1 || lost != 0 {
		t.Fatalf("one step gave %d records and %d lost, want one record", len(records), lost)
	}
	step := records[0]
	if step.Kind != "closure" || !strings.HasSuffix(step.Callback, ".TestTheWailsFrameworkRecordsTheStepsThatTheHostRequests") ||
		step.Return < step.Entry || step.Wait != step.Return-step.Entry {
		t.Fatalf("the step was recorded as %+v, want a closure named after the test that requested it, its main thread held from entry to return", step)
	}
	stop()
	(adapter.Framework{}).Step(func() {})
	flush()
	if len(records) != 1 {
		t.Fatalf("a step after the recording stopped was recorded: %+v", records)
	}
}
