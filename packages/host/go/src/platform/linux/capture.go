//go:build linux && diagnostics

package linux

// The window numbers and the still capture of the diagnostics (host_api_capture.h). A still is the image of the window and of
// the windows that are transient for it, which the X server holds without moving the window to the front; the library answers
// it through the diagnostic callback capture_answered. The list of the delivered notifications answers through the diagnostic
// callback delivered_notifications. The layout trace and the settle state read the layout transactions of the library
// (surface_layout_linux.h). The open, the start and the stop of a recording and the wait for a new window run on a thread of the
// library and answer through capture_answered as a still does; the library sets the hold of a new window on the main thread.

import (
	"errors"
	"fmt"
	"math"
	"strings"
	"sync"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	windowNumbers                func(window uintptr, out *int64, max int32) int32
	scheduleCaptureStill         func(windowNumber int64, path *byte, token uint64, context uintptr)
	scheduleCaptureOpen          func(windowNumber int64, display bool, context uintptr)
	scheduleCaptureStart         func(directory *byte, gap, seconds float64, frames int32, token uint64, context uintptr)
	scheduleCaptureStop          func(after float64, token uint64, context uintptr)
	holdCaptureNewWindow         func(error **byte) bool
	scheduleCaptureWaitNewWindow func(token uint64, context uintptr)
	releaseCaptureNewWindow      func()
	endCaptureWait               func(token uint64, reason *byte)
	beginCaptureWait             func(token uint64)
	finishCaptureWait            func(token uint64)
	captureMissed                func() int32
	captureLate                  func() int32
	captureLongestGap            func() float64
	captureClock                 func() float64
	listDeliveredNotifications   func()
	surfaceLayoutTraceStart      func()
	surfaceLayoutTraceStop       func(out *float64, capacity uintptr) uintptr
	surfaceLayoutTraceRequested  func() uint64
	surfaceLayoutTracePresented  func(ticket uint64)
	surfaceLayoutSettleStateText func() *byte
)

func init() {
	bind("windowNumbers", &windowNumbers)
	bind("scheduleCaptureStill", &scheduleCaptureStill)
	bind("scheduleCaptureOpen", &scheduleCaptureOpen)
	bind("scheduleCaptureStart", &scheduleCaptureStart)
	bind("scheduleCaptureStop", &scheduleCaptureStop)
	bind("main_sp_capture_hold_new_window", &holdCaptureNewWindow)
	bind("scheduleCaptureWaitNewWindow", &scheduleCaptureWaitNewWindow)
	bind("releaseCaptureNewWindow", &releaseCaptureNewWindow)
	bind("endCaptureWait", &endCaptureWait)
	bind("beginCaptureWait", &beginCaptureWait)
	bind("finishCaptureWait", &finishCaptureWait)
	bind("sp_capture_missed", &captureMissed)
	bind("sp_capture_late", &captureLate)
	bind("sp_capture_longest_gap", &captureLongestGap)
	bind("sp_capture_clock", &captureClock)
	bind("listDeliveredNotifications", &listDeliveredNotifications)
	bind("main_surfaceLayoutTraceStart", &surfaceLayoutTraceStart)
	bind("main_surfaceLayoutTraceStop", &surfaceLayoutTraceStop)
	bind("main_surfaceLayoutTraceRequested", &surfaceLayoutTraceRequested)
	bind("main_surfaceLayoutTracePresented", &surfaceLayoutTracePresented)
	bind("main_surfaceLayoutSettleState", &surfaceLayoutSettleStateText)
}

// The number of values in the native record of one transaction and the commit path codes of the record (SURFACE_LAYOUT_TRACE_STAGES
// and SURFACE_LAYOUT_COMMIT_* of surface_layout.h).
const (
	surfaceLayoutTraceStages       = 10
	surfaceLayoutCommitPresent     = 1
	surfaceLayoutCommitStart       = 2
	surfaceLayoutCommitViewJoin    = 3
	surfaceLayoutCommitViewAbandon = 4
	surfaceLayoutCommitCancel      = 5
	surfaceLayoutCommitInput       = 6
)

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

// captureAnswer is the answer of the library to a capture call: 1 or 0 with the error of a still, an open or a start, the number
// of written frames with the error of the recording after a stop, or the number of the held window, or -1 with the end of its
// wait. failed reports that the library answered an error text.
type captureAnswer struct {
	result  int64
	failure string
	failed  bool
}

// captureAnswered is the diagnostic callback capture_answered: it hands the answer of a capture call to the caller that waits for
// it. The library frees failure after the callback returns, so the text is copied.
func captureAnswered(context uintptr, result int64, failure *byte) {
	handle := handles.Handle(context)
	answer := handle.Value().(chan captureAnswer)
	handle.Delete()
	answer <- captureAnswer{result: result, failure: goString(failure), failed: failure != nil}
}

// awaitCapture runs one capture call of the library through schedule, which receives the context of the call, and returns its
// answer. The library runs the call on a thread of its own, and the call waits for steps on the main thread, which wait for the
// worker of the framework when they run Go code, so a call on the worker returns an error instead of waiting for itself.
func awaitCapture(operation string, schedule func(context uintptr)) (captureAnswer, error) {
	if onWorker() {
		return captureAnswer{}, fmt.Errorf("%s: the call waits for steps on the main thread, which wait for the worker, so it runs off the worker", operation)
	}
	// The callback does not wait for the caller, so the channel holds the one answer.
	answer := make(chan captureAnswer, 1)
	schedule(uintptr(handles.NewHandle(answer)))
	return <-answer, nil
}

// answerResult is the result of a still, an open or a start: nil for 1 without an error, the error of the library otherwise.
func answerResult(operation string, answer captureAnswer) error {
	switch {
	case answer.failed:
		return fmt.Errorf("%s: %s", operation, answer.failure)
	case answer.result == 1:
		return nil
	default:
		return fmt.Errorf("%s: native failure has no reason (result %d)", operation, answer.result)
	}
}

// CaptureStill takes one picture of the window with the X window number windowNumber and its transient windows and writes it to
// path as PNG. A still is taken off the worker of the framework, because it waits for steps on the main thread, which wait for the
// worker. CaptureEndWait of token ends its wait for the frame of a window that it redirected for the first time.
func (implementation) CaptureStill(windowNumber int, path string, token uint64) error {
	const operation = "still capture failed"
	if onWorker() {
		return errors.New("still capture failed: a still is taken off the worker, because it waits for steps on the main thread, which wait for the worker")
	}
	if err := withoutNul(operation+": the path", path); err != nil {
		return err
	}
	target := strdup(path)
	if target == nil {
		return errors.New("still capture failed: no memory for the copy of the path")
	}
	defer free(unsafe.Pointer(target))
	answer, err := awaitCapture(operation, func(context uintptr) { scheduleCaptureStill(int64(windowNumber), target, token, context) })
	if err != nil {
		return err
	}
	return answerResult(operation, answer)
}

// CaptureOpen prepares the window with the X window number windowNumber as the recording target. With display, it records the
// windows of this application on the monitor that holds the window.
func (implementation) CaptureOpen(windowNumber int, display bool) error {
	const operation = "capture open failed"
	answer, err := awaitCapture(operation, func(context uintptr) { scheduleCaptureOpen(int64(windowNumber), display, context) })
	if err != nil {
		return err
	}
	return answerResult(operation, answer)
}

// CaptureStart starts the recording of the prepared window in directory and returns once still 0 is written. A directory that
// holds a NUL character and a frame count outside a C int are refused.
func (implementation) CaptureStart(directory string, gap, seconds float64, frames int, token uint64) error {
	const operation = "capture start failed"
	if err := withoutNul(operation+": the directory", directory); err != nil {
		return err
	}
	if frames < math.MinInt32 || frames > math.MaxInt32 {
		return fmt.Errorf("%s: the frame count %d is outside the range of a C int", operation, frames)
	}
	folder := strdup(directory)
	if folder == nil {
		return fmt.Errorf("%s: no memory for the copy of the directory", operation)
	}
	defer free(unsafe.Pointer(folder))
	answer, err := awaitCapture(operation, func(context uintptr) {
		scheduleCaptureStart(folder, gap, seconds, int32(frames), token, context)
	})
	if err != nil {
		return err
	}
	return answerResult(operation, answer)
}

// CaptureStop stops the recording and returns the number of written frames. The error of the recording fails the stop, which has
// ended the recording all the same.
func (implementation) CaptureStop(after float64, token uint64) (int, error) {
	const operation = "capture stop failed"
	answer, err := awaitCapture(operation, func(context uintptr) { scheduleCaptureStop(after, token, context) })
	if err != nil {
		return 0, err
	}
	if answer.failed {
		return 0, fmt.Errorf("%s: %s", operation, answer.failure)
	}
	return int(answer.result), nil
}

// CaptureHoldNewWindow holds the next show of a window that is not mapped, for the recording of a new window from its first
// still. The library sets the hold on the main thread.
func (implementation) CaptureHoldNewWindow() error {
	const operation = "capture hold of a new window failed"
	var nativeError *byte
	held := holdCaptureNewWindow(&nativeError)
	if nativeError != nil {
		return fmt.Errorf("%s: %s", operation, ownedText(nativeError))
	}
	if !held {
		return fmt.Errorf("%s: native failure has no reason", operation)
	}
	return nil
}

// CaptureWaitNewWindow waits until a show was held and returns the X window number of the held window. The end of the wait of
// token (CaptureEndWait) ends the hold and fails the wait with `no new window was shown before <reason>`.
func (implementation) CaptureWaitNewWindow(token uint64) (int, error) {
	const operation = "capture wait for a new window failed"
	answer, err := awaitCapture(operation, func(context uintptr) { scheduleCaptureWaitNewWindow(token, context) })
	switch {
	case err != nil:
		return -1, err
	case answer.failed:
		return -1, errors.New(answer.failure)
	case answer.result > 0:
		return int(answer.result), nil
	default:
		return -1, fmt.Errorf("%s: native failure has no reason (result %d)", operation, answer.result)
	}
}

// CaptureReleaseNewWindow ends the hold of a new window at once, from any thread: a held window goes on screen.
func (implementation) CaptureReleaseNewWindow() { releaseCaptureNewWindow() }

// CaptureEndWait ends the wait of the capture call of token with reason, from any thread; the library copies the reason before the
// call returns. A reason that holds a NUL character ends the wait without its text, which the library names "its wait ended".
func (implementation) CaptureEndWait(token uint64, reason string) {
	if strings.IndexByte(reason, 0) >= 0 {
		endCaptureWait(token, nil)
		return
	}
	text := append([]byte(reason), 0)
	endCaptureWait(token, &text[0])
}

// CaptureBeginWait makes token take an end before its call starts (beginCaptureWait).
func (implementation) CaptureBeginWait(token uint64) { beginCaptureWait(token) }

// CaptureFinishWait ends token after its operation returned (finishCaptureWait).
func (implementation) CaptureFinishWait(token uint64) { finishCaptureWait(token) }

// CaptureMissed is the number of planned stills of the recording stopped last without a written frame.
func (implementation) CaptureMissed() int { return int(captureMissed()) }

// CaptureLate is the number of stills of the recording stopped last requested more than one gap after their planned time.
func (implementation) CaptureLate() int { return int(captureLate()) }

// CaptureLongestGap is the longest interval (ms) between the request times of two consecutive written frames of the recording
// stopped last.
func (implementation) CaptureLongestGap() float64 { return captureLongestGap() }

// CaptureClock is the current time (ms) on the clock of the request and completion times of the stills, CLOCK_MONOTONIC.
func (implementation) CaptureClock() float64 { return captureClock() }

func (implementation) LayoutTraceStart() { surfaceLayoutTraceStart() }

func (implementation) LayoutTraceRequested() (presented func()) {
	ticket := surfaceLayoutTraceRequested()
	return func() { surfaceLayoutTracePresented(ticket) }
}

func (implementation) SettleState() string {
	state := surfaceLayoutSettleStateText()
	defer free(unsafe.Pointer(state))
	return goString(state)
}

func (implementation) LayoutTraceStop() ([]platform.LayoutRecord, error) {
	const capacity = 4096
	values := make([]float64, capacity*surfaceLayoutTraceStages)
	count := int(surfaceLayoutTraceStop(&values[0], capacity))
	if count > capacity {
		return nil, fmt.Errorf("layout trace capacity exceeded: %d records, capacity %d", count, capacity)
	}
	return layoutRecords(values, count)
}

// layoutCommitPaths names each commit path code of the native layout trace.
var layoutCommitPaths = map[float64]string{
	surfaceLayoutCommitPresent:     "present",
	surfaceLayoutCommitStart:       "start",
	surfaceLayoutCommitViewJoin:    "view-join",
	surfaceLayoutCommitViewAbandon: "view-abandon",
	surfaceLayoutCommitCancel:      "cancel",
	surfaceLayoutCommitInput:       "input",
}

// layoutRecords reads count native layout records of surfaceLayoutTraceStages values each: ticket, begun, presented, committed,
// requested, commit path code, open at commit, flushed, displayed and refreshed. A code that the native code does not declare is
// an error.
func layoutRecords(values []float64, count int) ([]platform.LayoutRecord, error) {
	records := make([]platform.LayoutRecord, count)
	for i := range records {
		value := values[i*surfaceLayoutTraceStages : (i+1)*surfaceLayoutTraceStages]
		path := ""
		if !math.IsNaN(value[5]) {
			name, ok := layoutCommitPaths[value[5]]
			if !ok {
				return nil, fmt.Errorf("layout transaction %d has the unknown commit path %v", uint64(value[0]), value[5])
			}
			path = name
		}
		records[i] = platform.LayoutRecord{
			Ticket: uint64(value[0]), Begun: value[1], Presented: value[2], Committed: value[3], Requested: value[4],
			CommitPath: path, OpenAtCommit: value[6], Flushed: value[7], Displayed: value[8], Refreshed: value[9],
		}
	}
	return records, nil
}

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
