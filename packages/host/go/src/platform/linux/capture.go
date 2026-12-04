//go:build linux && diagnostics

package linux

// The window numbers and the still capture of the diagnostics (host_api_capture.h). A still is the image of the window and of
// the windows that are transient for it, which the X server holds without moving the window to the front; the library answers
// it through the diagnostic callback capture_answered. The list of the delivered notifications answers through the diagnostic
// callback delivered_notifications. The window recording and the layout trace are not implemented on Linux.

import (
	"errors"
	"fmt"
	"sync"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	windowNumbers              func(window uintptr, out *int64, max int32) int32
	scheduleCaptureStill       func(windowNumber int64, path *byte, context uintptr)
	listDeliveredNotifications func()
)

func init() {
	bind("windowNumbers", &windowNumbers)
	bind("scheduleCaptureStill", &scheduleCaptureStill)
	bind("listDeliveredNotifications", &listDeliveredNotifications)
}

// WindowNumbers returns the X window number of the window and of the windows that are transient for it, the window first. A
// window that GTK has not realized has no number, which is an error.
func (implementation) WindowNumbers(window platform.Window) ([]int, error) {
	// The library records at most the capacity, so a list that fills it is read again with a larger capacity until it ends below
	// the capacity.
	for capacity := 8; ; capacity *= 2 {
		out := make([]int64, capacity)
		count := int(windowNumbers(uintptr(window), &out[0], int32(capacity)))
		if count < 0 {
			return nil, fmt.Errorf("window numbers: the native library answered the count %d", count)
		}
		if count == 0 {
			return nil, errors.New("window numbers: the window has no X window, because GTK has not realized it")
		}
		if count < capacity {
			numbers := make([]int, count)
			for index, number := range out[:count] {
				numbers[index] = int(number)
			}
			return numbers, nil
		}
	}
}

// stillAnswer is the answer of the library to a still: 1 for a written still, or a failure text.
type stillAnswer struct {
	result  int64
	failure string
}

// captureAnswered is the diagnostic callback capture_answered: it hands the answer of a still to the caller that waits for it.
func captureAnswered(context uintptr, result int64, failure *byte) {
	handle := handles.Handle(context)
	answer := handle.Value().(chan stillAnswer)
	handle.Delete()
	answer <- stillAnswer{result: result, failure: goString(failure)}
}

// CaptureStill takes one picture of the window with the X window number windowNumber and its transient windows and writes it to
// path as PNG. A still is taken off the main thread, because it waits for steps on the main thread.
func (implementation) CaptureStill(windowNumber int, path string) error {
	if isMainThread() {
		return errors.New("still capture failed: a still is taken off the main thread, because it waits for steps on the main thread")
	}
	if err := withoutNul("still capture failed: the path", path); err != nil {
		return err
	}
	target := strdup(path)
	if target == nil {
		return errors.New("still capture failed: no memory for the copy of the path")
	}
	defer free(unsafe.Pointer(target))
	// The callback runs on the main thread and does not wait for the caller, so the channel holds the one answer.
	answer := make(chan stillAnswer, 1)
	scheduleCaptureStill(int64(windowNumber), target, uintptr(handles.NewHandle(answer)))
	got := <-answer
	switch {
	case got.failure != "":
		return fmt.Errorf("still capture failed: %s", got.failure)
	case got.result == 1:
		return nil
	default:
		return fmt.Errorf("still capture failed: native failure has no reason (result %d)", got.result)
	}
}

func (implementation) CaptureOpen(int, bool) error { return unsupported("window recording") }

func (implementation) CaptureStart(string, float64, float64, int, uint64) error {
	return unsupported("window recording")
}

func (implementation) CaptureStop(float64, uint64) (int, error) {
	return 0, unsupported("window recording")
}

// CaptureEndWait has no wait to end: this platform records no window, and a still ends with the answer of the library.
func (implementation) CaptureEndWait(uint64, string) {}

func (implementation) CaptureMissed() int { return 0 }

func (implementation) CaptureLate() int { return 0 }

func (implementation) CaptureLongestGap() float64 { return 0 }

func (implementation) CaptureClock() float64 { return 0 }

func (implementation) LayoutTraceStart() {}

func (implementation) LayoutTraceStop() ([]platform.LayoutRecord, error) {
	return nil, unsupported("layout trace")
}

func (implementation) LayoutTraceRequested() func() { return func() {} }

// SettleState answers the refusal as its text: the layout trace of the settle state is not implemented on Linux.
func (implementation) SettleState() string { return "not implemented on linux" }

// deliveredWaits holds the done of each list that the library has not answered, in the order of the calls; the library answers
// the calls of listDeliveredNotifications in their order and without a context.
var (
	deliveredLock  sync.Mutex
	deliveredWaits []func(string)
)

// deliveredNotifications is the diagnostic callback delivered_notifications: it hands the list to the earliest caller that waits.
func deliveredNotifications(_ uintptr, json *byte) {
	deliveredLock.Lock()
	if len(deliveredWaits) == 0 {
		deliveredLock.Unlock()
		abortArrival("delivered_notifications")
	}
	done := deliveredWaits[0]
	deliveredWaits = deliveredWaits[1:]
	deliveredLock.Unlock()
	done(goString(json))
}

// DeliveredNotifications gives done the notifications that the host posted and the notification server has not closed, as
// [{identifier, title, body}] JSON (sp_notifications_delivered of the library).
func (implementation) DeliveredNotifications(done func(json string)) {
	deliveredLock.Lock()
	deliveredWaits = append(deliveredWaits, done)
	deliveredLock.Unlock()
	listDeliveredNotifications()
}

func (implementation) DispatchPersonInput(platform.Window, string, float64, float64) error {
	return unsupported("the action of a person")
}
