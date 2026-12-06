//go:build linux && diagnostics

package linux

// The still capture and the recording of the Linux module (src/platform/linux/capture.go) against a real GTK window on the X
// server. The library takes a still on a thread of its own and answers it through the capture_answered callback, while the main
// thread runs the steps of the still. A test runs on a goroutine of its own, off the main thread, so its capture calls wait there.

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// pngSignature is the first eight bytes of every PNG file.
var pngSignature = []byte{0x89, 'P', 'N', 'G', 0x0d, 0x0a, 0x1a, 0x0a}

// capturer returns the recording operations of the host, which the Linux module provides in a diagnostic build.
func capturer(t *testing.T) (platform.Platform, platform.Capturer, platform.NewWindowCapturer) {
	t.Helper()
	system := current(t)
	capture, ok := system.(platform.Capturer)
	if !ok {
		t.Fatalf("the platform %T does not record a window", system)
	}
	hold, ok := system.(platform.NewWindowCapturer)
	if !ok {
		t.Fatalf("the platform %T does not hold a new window", system)
	}
	return system, capture, hold
}

// inStep runs step in a step of the main thread, whose Go code runs on the worker of the main-thread protocol while the main thread
// waits, as the Go code of a callback of the framework runs, and returns when step returned.
func inStep(t *testing.T, system platform.Platform, step func()) {
	t.Helper()
	done := make(chan struct{})
	if err := system.EnqueueUI(func() {
		defer close(done)
		step()
	}); err != nil {
		t.Fatal(err)
	}
	<-done
}

// A still that a thread other than the main thread asks for writes the PNG image of the window while the main thread runs the main
// context. A still in a step of the main thread, on the worker, would wait for steps of the main thread that wait for the worker,
// so it is refused. The end of the token of a still ends its wait for the frame of a window that it redirects for the first time,
// also an end that came before the still.
// contract: recording.linux.still-off-the-main-thread
func TestAStillOffTheMainThreadWritesTheImageOfTheWindow(t *testing.T) {
	system, capture, _ := capturer(t)
	number := shownTestWindow(t, 40, 40).number()
	folder := t.TempDir()
	path := filepath.Join(folder, "window.png")
	if err := capture.CaptureStill(number, path, 1); err != nil {
		t.Fatalf("the still answered %v", err)
	}
	image, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("read %s: %v", path, err)
	}
	if !bytes.HasPrefix(image, pngSignature) {
		t.Fatalf("%s is not a PNG image", path)
	}
	var onMain error
	inStep(t, system, func() { onMain = capture.CaptureStill(number, filepath.Join(folder, "main.png"), 2) })
	if onMain == nil || !strings.Contains(onMain.Error(), "a still is taken off the worker") {
		t.Fatalf("a still on the main thread answered %v", onMain)
	}
	fresh := shownTestWindow(t, 120, 40).number()
	capture.CaptureBeginWait(3)
	defer capture.CaptureFinishWait(3)
	capture.CaptureEndWait(3, "the end of the check")
	const ended = "still capture failed: still capture did not answer before the end of the check"
	if err := capture.CaptureStill(fresh, filepath.Join(folder, "ended.png"), 3); err == nil || err.Error() != ended {
		t.Fatalf("a still whose token ended answered %v, want %q", err, ended)
	}
}

// A recording that a thread other than the main thread opens, starts and stops writes a frame of each still that its plan
// requested, stills.jsonl and display-link.json, while the main thread runs the main context; its counts follow the plan. An open
// in a step of the main thread would wait for itself, so it is refused.
// contract: recording.linux.recording-off-the-main-thread
func TestARecordingOffTheMainThreadWritesTheFramesOfTheWindow(t *testing.T) {
	system, capture, _ := capturer(t)
	number := shownTestWindow(t, 40, 40).number()
	frames := filepath.Join(t.TempDir(), "recording")
	if err := os.Mkdir(frames, 0o755); err != nil {
		t.Fatal(err)
	}
	before := capture.CaptureClock()
	if err := capture.CaptureOpen(number, false); err != nil {
		t.Fatalf("the open answered %v", err)
	}
	if err := capture.CaptureStart(frames, 20, 0, 10, 1); err != nil {
		t.Fatalf("the start answered %v", err)
	}
	written, err := capture.CaptureStop(0, 2)
	if err != nil {
		t.Fatalf("the stop answered %v", err)
	}
	if after := capture.CaptureClock(); after <= before {
		t.Fatalf("the clock went from %v ms to %v ms", before, after)
	}
	if missed := capture.CaptureMissed(); written < 1 || written+missed != 10 {
		t.Fatalf("the recording of 10 stills wrote %d frames and missed %d", written, missed)
	}
	for _, name := range []string{"frame-0000.bgra", "stills.jsonl", "display-link.json"} {
		path := filepath.Join(frames, name)
		if info, err := os.Stat(path); err != nil || !info.Mode().IsRegular() {
			t.Fatalf("the recording wrote no %s (%v)", path, err)
		}
	}
	var onMain error
	inStep(t, system, func() { onMain = capture.CaptureOpen(number, false) })
	if onMain == nil || !strings.Contains(onMain.Error(), "so it runs off the worker") {
		t.Fatalf("an open on the main thread answered %v", onMain)
	}
}

// The list of the delivered notifications reaches each caller in the order of the calls through the diagnostic callback
// delivered_notifications of the library, after the notifications started on the session bus of the display run. The host posted
// no notification, so each list is empty.
// contract: recording.linux.delivered-notifications-in-call-order
func TestEachListOfTheDeliveredNotificationsReachesItsCaller(t *testing.T) {
	system, capture, _ := capturer(t)
	answers := make(chan string, 2)
	var started error
	onMainThread(func() {
		if started = system.StartNotifications(func(string) {}); started != nil {
			return
		}
		for _, caller := range []string{"first", "second"} {
			capture.DeliveredNotifications(func(json string) { answers <- caller + " " + json })
		}
	})
	if started != nil {
		t.Fatalf("the start of the notifications answered %v", started)
	}
	if first, second := <-answers, <-answers; first != "first []" || second != "second []" {
		t.Fatalf("the lists answered %q and %q", first, second)
	}
}

// The hold of a new window keeps the next show of a window that is not mapped off the screen and reports the X window of that
// window to a wait off the main thread; the release puts the window on screen. A second hold while one is set is refused.
// contract: recording.linux.held-new-window
func TestAHeldNewWindowIsReportedAndReleasedThroughTheLibrary(t *testing.T) {
	system, _, hold := capturer(t)
	var first, second error
	onMainThread(func() {
		if first = hold.CaptureHoldNewWindow(); first == nil {
			second = hold.CaptureHoldNewWindow()
		}
	})
	if first != nil {
		t.Fatalf("the hold answered %v", first)
	}
	// The tests share one process, so a failed test ends the hold for the next.
	t.Cleanup(hold.CaptureReleaseNewWindow)
	if second == nil || second.Error() != "capture hold of a new window failed: a new window is already held for a recording" {
		t.Fatalf("a second hold answered %v", second)
	}
	window := newTestWindow(t, 40, 40)
	var shown error
	onMainThread(func() { shown = system.ShowWindow(platform.Window(window.window)) })
	if shown != nil {
		t.Fatalf("the show answered %v", shown)
	}
	if window.mapped() {
		t.Fatal("the held show mapped the window")
	}
	// The tests share one process, and the token of a wait is larger than the token of every earlier call (platform.Capturer), so
	// the wait takes a token above those of the recording test.
	number, err := hold.CaptureWaitNewWindow(3)
	if err != nil {
		t.Fatalf("the wait answered %v", err)
	}
	if want := window.number(); number != want {
		t.Fatalf("the wait reported the window %d, not the held window %d", number, want)
	}
	hold.CaptureReleaseNewWindow()
	window.waitMapped()
}
