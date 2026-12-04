//go:build windows && diagnostics

package windows

import (
	"encoding/json"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// WindowNumbers returns the handle of the window. It is the number that CaptureStill takes, and a web view is no window of its own here.
func (implementation) WindowNumbers(window platform.Window) ([]int, error) {
	return []int{int(uintptr(window))}, nil
}

// CaptureStill writes one picture of the web view of the window to path as PNG. Call it outside the UI thread. windowNumber is
// the handle that WindowNumbers returns. Its wait keeps the limit of captureStill, so no wait of it ends by token.
func (implementation) CaptureStill(windowNumber int, path string, _ uint64) error {
	return captureStill(uintptr(windowNumber), path)
}

func (implementation) CaptureOpen(int, bool) error { return unsupported("window recording") }

func (implementation) CaptureStart(string, float64, float64, int, uint64) error {
	return unsupported("window recording")
}

func (implementation) CaptureStop(float64, uint64) (int, error) {
	return 0, unsupported("window recording")
}

// CaptureEndWait has no wait to end: this platform records no window, and its still capture ends by its own limit.
func (implementation) CaptureEndWait(uint64, string) {}

// CaptureBeginWait and CaptureFinishWait keep no token, because no wait of this platform ends by one.
func (implementation) CaptureBeginWait(uint64)  {}
func (implementation) CaptureFinishWait(uint64) {}

func (implementation) CaptureHoldNewWindow() error {
	return unsupported("the recording of a new window")
}

func (implementation) CaptureWaitNewWindow(uint64) (int, error) {
	return 0, unsupported("the recording of a new window")
}

// CaptureReleaseNewWindow has no hold to end: CaptureHoldNewWindow sets none on this platform.
func (implementation) CaptureReleaseNewWindow() {}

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

func (implementation) CaptureMissed() int { return 0 }

func (implementation) CaptureLate() int { return 0 }

func (implementation) CaptureLongestGap() float64 { return 0 }

func (implementation) CaptureClock() float64 { return 0 }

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

func (implementation) DispatchPersonInput(platform.Window, string, float64, float64) error {
	return unsupported("the action of a person")
}
