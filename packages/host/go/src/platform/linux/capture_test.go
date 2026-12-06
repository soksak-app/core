//go:build linux && diagnostics

package linux

// The diagnostic capture operations of the Linux module call the functions of host_api_capture.h and answer through the
// diagnostic callbacks of the library; the tests replace the bound functions with functions that answer as the library answers, so
// they check the refusals, the error texts and the freed copies that a real window does not produce. The tests of
// tests/platform/linux/capture_test.go record a real GTK window, list the delivered notifications and hold a new window through
// the library.

import (
	"fmt"
	"reflect"
	"runtime"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The test binary keeps its main goroutine on the main thread, as GTK keeps the main thread of the host, so each test runs off the
// main thread, where a capture call of the library waits for its answer.
func init() { runtime.LockOSThread() }

// The Linux module records a window through the library and holds a new window for its recording.
var _ platform.NewWindowCapturer = implementation{}

// diagnosticArrival returns the function of the diagnostic callback table entry name, through which the library delivers that
// callback.
func diagnosticArrival(t *testing.T, name string) any {
	t.Helper()
	for _, entry := range diagnosticCallbacks {
		if entry.name == name {
			return entry.function
		}
	}
	t.Fatalf("the diagnostic callback table has no entry %s", name)
	return nil
}

// withCaptureTexts replaces strdup and free, because the texts of these tests are Go memory that the library did not allocate,
// and returns the number of freed texts.
func withCaptureTexts(t *testing.T) *int {
	t.Helper()
	savedCopy, savedFree := strdup, free
	t.Cleanup(func() { strdup, free = savedCopy, savedFree })
	freed := 0
	strdup = func(value string) *byte { return text(value) }
	free = func(unsafe.Pointer) { freed++ }
	return &freed
}

// answerLater answers context through capture_answered on another thread, as the library answers from the thread of the call.
func answerLater(t *testing.T, context uintptr, result int64, failure string) {
	t.Helper()
	answered := diagnosticArrival(t, "capture_answered").(func(uintptr, int64, *byte))
	var reason *byte
	if failure != "" {
		reason = text(failure)
	}
	go answered(context, result, reason)
}

// withWorker answers worker to the worker query of the module, as the worker query of the library answers on the worker.
func withWorker(t *testing.T, worker bool) {
	t.Helper()
	saved := onWorker
	t.Cleanup(func() { onWorker = saved })
	onWorker = func() bool { return worker }
}

// A still and the open of a recording wait for steps on the main thread, which wait for the worker of the framework when they run
// Go code, so a call on the worker is refused before the library is called.
// contract: recording.linux.capture-refuses-the-worker
func TestAStillAndAnOpenOnTheWorkerAreRefused(t *testing.T) {
	savedStill, savedOpen := scheduleCaptureStill, scheduleCaptureOpen
	t.Cleanup(func() { scheduleCaptureStill, scheduleCaptureOpen = savedStill, savedOpen })
	scheduled := 0
	scheduleCaptureStill = func(int64, *byte, uint64, uintptr) { scheduled++ }
	scheduleCaptureOpen = func(int64, bool, uintptr) { scheduled++ }
	withWorker(t, true)
	capture := implementation{}
	const still = "still capture failed: a still is taken off the worker, because it waits for steps on the main thread, which wait for the worker"
	if err := capture.CaptureStill(41, "/still.png", 7); err == nil || err.Error() != still {
		t.Fatalf("a still on the worker answered %v, want %q", err, still)
	}
	const open = "capture open failed: the call waits for steps on the main thread, which wait for the worker, so it runs off the worker"
	if err := capture.CaptureOpen(41, false); err == nil || err.Error() != open {
		t.Fatalf("an open on the worker answered %v, want %q", err, open)
	}
	if scheduled != 0 {
		t.Fatalf("the library received %d capture calls from the worker, want none", scheduled)
	}
}

// A still passes its path and its token to the library, whose end of the wait of that token (endCaptureWait) ends the wait of the
// still, and answers with the error of the library.
// contract: recording.linux.library-answers-the-recording
func TestAStillPassesItsTokenToTheLibrary(t *testing.T) {
	saved := scheduleCaptureStill
	t.Cleanup(func() { scheduleCaptureStill = saved })
	freed := withCaptureTexts(t)
	var calls []string
	scheduleCaptureStill = func(windowNumber int64, path *byte, token uint64, context uintptr) {
		calls = append(calls, fmt.Sprintf("still %d %s %d", windowNumber, goString(path), token))
		if token == 8 {
			answerLater(t, context, 0, "still capture did not answer before the window closed")
			return
		}
		answerLater(t, context, 1, "")
	}
	withWorker(t, false)
	capture := implementation{}
	if err := capture.CaptureStill(41, "/still.png", 7); err != nil {
		t.Fatalf("the still answered %v", err)
	}
	if err := capture.CaptureStill(41, "/ended.png", 8); err == nil || err.Error() != "still capture failed: still capture did not answer before the window closed" {
		t.Fatalf("the ended still answered %v", err)
	}
	if *freed != 2 {
		t.Fatalf("the stills freed %d copies of their paths, want 2", *freed)
	}
	want := []string{"still 41 /still.png 7", "still 41 /ended.png 8"}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("the library received %q, want %q", calls, want)
	}
}

// contract: recording.linux.library-answers-the-recording, recording.capture.refuses-a-nul-before-the-library
func TestARecordingIsOpenedStartedAndStoppedThroughTheAnswersOfTheLibrary(t *testing.T) {
	savedOpen, savedStart, savedStop := scheduleCaptureOpen, scheduleCaptureStart, scheduleCaptureStop
	t.Cleanup(func() {
		scheduleCaptureOpen, scheduleCaptureStart, scheduleCaptureStop = savedOpen, savedStart, savedStop
	})
	freed := withCaptureTexts(t)
	var calls []string
	scheduleCaptureOpen = func(windowNumber int64, display bool, context uintptr) {
		calls = append(calls, fmt.Sprintf("open %d %t", windowNumber, display))
		if display {
			answerLater(t, context, 0, "the window 41 is not a window of this application")
			return
		}
		answerLater(t, context, 1, "")
	}
	scheduleCaptureStart = func(directory *byte, gap, seconds float64, frames int32, token uint64, context uintptr) {
		calls = append(calls, fmt.Sprintf("start %s %v %v %d %d", goString(directory), gap, seconds, frames, token))
		answerLater(t, context, 1, "")
	}
	scheduleCaptureStop = func(after float64, token uint64, context uintptr) {
		calls = append(calls, fmt.Sprintf("stop %v %d", after, token))
		if after == 0 {
			answerLater(t, context, 9, "")
			return
		}
		answerLater(t, context, 3, "still 4 failed: the X server gave no image")
	}
	capture := implementation{}
	if err := capture.CaptureOpen(41, false); err != nil {
		t.Fatalf("the open answered %v", err)
	}
	if err := capture.CaptureOpen(41, true); err == nil || err.Error() != "capture open failed: the window 41 is not a window of this application" {
		t.Fatalf("the refused open answered %v", err)
	}
	if err := capture.CaptureStart("/recording", 20, 0, 10, 7); err != nil {
		t.Fatalf("the start answered %v", err)
	}
	if *freed != 1 {
		t.Fatalf("the start freed %d copies of the directory, want 1", *freed)
	}
	if err := capture.CaptureStart("/rec\x00ording", 20, 0, 10, 8); err == nil || err.Error() != "capture start failed: the directory holds a NUL character" {
		t.Fatalf("the start in a directory with a NUL character answered %v", err)
	}
	if frames, err := capture.CaptureStop(0, 9); err != nil || frames != 9 {
		t.Fatalf("the stop answered %d frames and %v, want 9 frames", frames, err)
	}
	if _, err := capture.CaptureStop(120, 10); err == nil || err.Error() != "capture stop failed: still 4 failed: the X server gave no image" {
		t.Fatalf("the failed stop answered %v", err)
	}
	want := []string{"open 41 false", "open 41 true", "start /recording 20 0 10 7", "stop 0 9", "stop 120 10"}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("the library received %q, want %q", calls, want)
	}
}

// contract: recording.linux.library-holds-and-releases-a-new-window
func TestANewWindowIsHeldReportedAndReleasedThroughTheLibrary(t *testing.T) {
	savedHold, savedWait, savedRelease, savedEnd := holdCaptureNewWindow, scheduleCaptureWaitNewWindow, releaseCaptureNewWindow, endCaptureWait
	t.Cleanup(func() {
		holdCaptureNewWindow, scheduleCaptureWaitNewWindow, releaseCaptureNewWindow, endCaptureWait = savedHold, savedWait, savedRelease, savedEnd
	})
	freed := withCaptureTexts(t)
	holds := 0
	holdCaptureNewWindow = func(error **byte) bool {
		holds++
		if holds == 2 {
			*error = text("a new window is already held for a recording")
			return false
		}
		return true
	}
	capture := implementation{}
	if err := capture.CaptureHoldNewWindow(); err != nil {
		t.Fatalf("the hold answered %v", err)
	}
	if err := capture.CaptureHoldNewWindow(); err == nil || err.Error() != "capture hold of a new window failed: a new window is already held for a recording" {
		t.Fatalf("the second hold answered %v", err)
	}
	if *freed != 1 {
		t.Fatalf("the refused hold freed %d errors of the library, want 1", *freed)
	}
	var waits []uint64
	scheduleCaptureWaitNewWindow = func(token uint64, context uintptr) {
		waits = append(waits, token)
		if token == 1 {
			answerLater(t, context, 4194311, "")
			return
		}
		answerLater(t, context, -1, "no new window was shown before the window closed")
	}
	if number, err := capture.CaptureWaitNewWindow(1); err != nil || number != 4194311 {
		t.Fatalf("the wait answered %d and %v, want the window 4194311", number, err)
	}
	if _, err := capture.CaptureWaitNewWindow(2); err == nil || err.Error() != "no new window was shown before the window closed" {
		t.Fatalf("the ended wait answered %v", err)
	}
	if !reflect.DeepEqual(waits, []uint64{1, 2}) {
		t.Fatalf("the library received the waits %v, want [1 2]", waits)
	}
	released := 0
	releaseCaptureNewWindow = func() { released++ }
	capture.CaptureReleaseNewWindow()
	if released != 1 {
		t.Fatalf("the library received %d releases, want 1", released)
	}
	var ends []string
	endCaptureWait = func(token uint64, reason *byte) {
		if reason == nil {
			ends = append(ends, fmt.Sprintf("%d without a reason", token))
			return
		}
		ends = append(ends, fmt.Sprintf("%d %s", token, goString(reason)))
	}
	capture.CaptureEndWait(3, "the window closed")
	capture.CaptureEndWait(4, "the page\x00ended")
	if want := []string{"3 the window closed", "4 without a reason"}; !reflect.DeepEqual(ends, want) {
		t.Fatalf("the library received the ends %q, want %q", ends, want)
	}
}

// contract: recording.linux.counts-and-clock-are-the-values-of-the-library
func TestTheCountsAndTheClockOfTheRecordingAreTheValuesOfTheLibrary(t *testing.T) {
	savedMissed, savedLate, savedGap, savedClock := captureMissed, captureLate, captureLongestGap, captureClock
	t.Cleanup(func() {
		captureMissed, captureLate, captureLongestGap, captureClock = savedMissed, savedLate, savedGap, savedClock
	})
	captureMissed = func() int32 { return 2 }
	captureLate = func() int32 { return 5 }
	captureLongestGap = func() float64 { return 41.5 }
	captureClock = func() float64 { return 1234.25 }
	capture := implementation{}
	missed, late, gap, clock := capture.CaptureMissed(), capture.CaptureLate(), capture.CaptureLongestGap(), capture.CaptureClock()
	if missed != 2 || late != 5 || gap != 41.5 || clock != 1234.25 {
		t.Fatalf("the recording answered missed %d, late %d, longest gap %v and clock %v, want 2, 5, 41.5 and 1234.25", missed, late, gap, clock)
	}
}
