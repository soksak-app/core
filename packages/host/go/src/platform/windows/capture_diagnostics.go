//go:build windows && diagnostics

package windows

import (
	"encoding/json"
	"fmt"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// WindowNumbers returns the handle of the window and the handles of the windows on the screen that it owns, the window first
// (capture.go). A web view is a child window of its window, which the picture of the window holds, so it has no number of its own.
func (implementation) WindowNumbers(window platform.Window) ([]int, error) {
	return windowNumbers(uintptr(window))
}

// CaptureStill writes the still of the window with the handle windowNumber and of the windows that it owns to path as a PNG
// (capture.go). Its wait for the frames ends by the frames or by the close of a window.
func (implementation) CaptureStill(windowNumber int, path string) error {
	return captureStill(uintptr(windowNumber), path)
}

// CaptureOpen prepares the window with the handle windowNumber as the recording target; with display, it records the windows of this
// process on the monitor that holds the window (capture_recording.go).
func (implementation) CaptureOpen(windowNumber int, display bool) error {
	if err := captureOpen(windowNumber, display); err != nil {
		return fmt.Errorf("capture open failed: %w", err)
	}
	return nil
}

// CaptureStart starts the recording of the prepared window in directory and returns once still 0 is written.
func (implementation) CaptureStart(directory string, gap, seconds float64, frames int, token uint64) error {
	if err := captureStart(directory, gap, seconds, frames, token); err != nil {
		return fmt.Errorf("capture start failed: %w", err)
	}
	return nil
}

// CaptureStop stops the recording and returns the number of written frames. The error of the recording fails the stop, which has
// ended the recording all the same.
func (implementation) CaptureStop(after float64, token uint64) (int, error) {
	written, err := captureStop(after, token)
	if err != nil {
		return 0, fmt.Errorf("capture stop failed: %w", err)
	}
	return written, nil
}

// CaptureEndWait ends the wait of the capture call of token with reason, from any thread.
func (implementation) CaptureEndWait(token uint64, reason string) { captureEndWait(token, reason) }

// CaptureHoldNewWindow holds the next show of a window that is not shown, for the recording of a new window from its first still.
func (implementation) CaptureHoldNewWindow() error {
	if err := captureHoldNewWindow(); err != nil {
		return fmt.Errorf("capture hold of a new window failed: %w", err)
	}
	return nil
}

// CaptureWaitNewWindow waits until a show was held and returns the handle of the held window. The end of the wait of token
// (CaptureEndWait) ends the hold and fails the wait with `no new window was shown before <reason>`.
func (implementation) CaptureWaitNewWindow(token uint64) (int, error) {
	return captureWaitNewWindow(token)
}

// CaptureReleaseNewWindow ends the hold of a new window at once, from any thread: a held window goes on the screen.
func (implementation) CaptureReleaseNewWindow() { captureReleaseNewWindow() }

// InputReference answers the reference of an input as not implemented, through done as the other platforms answer it.
func (implementation) InputReference(_ platform.Window, _ string, _ *string, done func(json.RawMessage, error)) {
	done(nil, unsupported("input reference"))
}

// EndInputReferenceWait has no wait to end: InputReference answers at once on this platform.
func (implementation) EndInputReferenceWait(platform.Window, string) {}

// InputSource, SelectInputSource and RestoreInputSource answer the keyboard input sources as not implemented, the selections
// through adopted at once, so their ends have no wait to end.
func (implementation) InputSource() (string, string, error) {
	return "", "", unsupported("keyboard input sources")
}

func (implementation) SelectInputSource(_ string, adopted func(error)) func(string) {
	adopted(unsupported("keyboard input sources"))
	return func(string) {}
}

func (implementation) RestoreInputSource(_ string, adopted func(error)) func(string) {
	adopted(unsupported("keyboard input sources"))
	return func(string) {}
}

// CountPageObjects answers the page object counts as not implemented, through done as the other platforms answer a failure.
func (implementation) CountPageObjects(_ unsafe.Pointer, _ bool, done func(elements, documents int64, err error)) {
	done(0, 0, unsupported("page object counts"))
}

// CaptureMissed is the number of planned stills of the recording stopped last without a written frame.
func (implementation) CaptureMissed() int {
	recorder.mu.Lock()
	defer recorder.mu.Unlock()
	return recorder.missed
}

// CaptureLate is the number of stills of the recording stopped last requested more than one gap after their planned time.
func (implementation) CaptureLate() int {
	recorder.mu.Lock()
	defer recorder.mu.Unlock()
	return recorder.late
}

// CaptureLongestGap is the longest interval (ms) between the request times of two consecutive written frames of the recording
// stopped last.
func (implementation) CaptureLongestGap() float64 {
	recorder.mu.Lock()
	defer recorder.mu.Unlock()
	return recorder.longest
}

// CaptureClock is the current time (ms) on the clock of the request and completion times of the stills, the clock of
// MonotonicNanos.
func (implementation) CaptureClock() float64 { return float64(captureNow()) / 1e6 }

func (implementation) LayoutTraceStart() {}

func (implementation) LayoutTraceStop() ([]platform.LayoutRecord, error) {
	return nil, unsupported("layout trace")
}

func (implementation) LayoutTraceRequested() func() { return func() {} }

// SettleState answers the refusal as its text: Windows keeps no layout transactions here.
func (implementation) SettleState() string { return "not implemented on windows" }

// DeliveredNotifications gives done the notifications that the notification center still shows, on the UI thread after this call
// (notifications.go). A failure is answered as its text, which is no list, so the request fails and names it.
func (implementation) DeliveredNotifications(done func(json string)) {
	list, err := deliveredNotificationList()
	if err != nil {
		done(err.Error())
		return
	}
	if err := post(func() { done(list) }); err != nil {
		done("delivered notifications: " + err.Error())
	}
}
