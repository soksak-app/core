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
// (capture.go). Its wait for the frames ends by the frames, by the close of a window or by the end of token.
func (implementation) CaptureStill(windowNumber int, path string, token uint64) error {
	return captureStill(uintptr(windowNumber), path, token)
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

// CaptureBeginWait has nothing to prepare: captureEndWait keeps every end of a token until the call of the token returns, so an
// end that comes before its call waits ends the call when it waits.
func (implementation) CaptureBeginWait(uint64) {}

// CaptureFinishWait forgets the end of token once its operation returned (forgetFinishedEnd).
func (implementation) CaptureFinishWait(token uint64) { forgetFinishedEnd(token) }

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

// LayoutTraceStart starts to record the times of the layout transactions (layout.go), in place of a running record.
func (implementation) LayoutTraceStart() {
	layouts.Lock()
	layouts.trace, layouts.tracing = nil, true
	layouts.Unlock()
}

// LayoutTraceStop stops the record and returns the record of each transaction; a stop without a running trace has recorded no
// transaction, as on the other systems.
func (implementation) LayoutTraceStop() ([]platform.LayoutRecord, error) {
	layouts.Lock()
	defer layouts.Unlock()
	records := layouts.trace
	layouts.trace, layouts.tracing = nil, false
	return records, nil
}

// LayoutTraceRequested records the request of the presentation of the preparation that started last and returns the function that
// records its presentation.
func (implementation) LayoutTraceRequested() func() {
	ticket := traceLayoutRequested()
	return func() { traceLayoutPresented(ticket) }
}

// SettleState is the settle state of the layout transactions as JSON (docs/spec/endpoint.md): Windows holds no change of the screen
// for all windows; each open transaction with its window, its preparation and its waiting preparations; and each settled wait that has
// not answered with its window, its stage and the time since its request (ms).
func (implementation) SettleState() string {
	type settleWait struct {
		Window uintptr `json:"window"`
		Stage  string  `json:"stage"`
		Ms     float64 `json:"ms"`
	}
	type openLayout struct {
		Window     uintptr `json:"window"`
		Ticket     uint64  `json:"ticket"`
		Committing bool    `json:"committing"`
		Joins      int     `json:"joins"`
		Unresolved int     `json:"unresolved"`
		Waiting    int     `json:"waiting"`
	}
	state := struct {
		HoldOpen bool         `json:"holdOpen"`
		Layouts  []openLayout `json:"layouts"`
		Waits    []settleWait `json:"waits"`
	}{Layouts: []openLayout{}, Waits: []settleWait{}}
	layouts.Lock()
	for window, layout := range layouts.open {
		state.Layouts = append(state.Layouts, openLayout{Window: window, Ticket: layout.preparation, Waiting: len(layout.waiting)})
	}
	layouts.Unlock()
	now := layoutClock()
	settling.Lock()
	for _, wait := range settling.waits {
		state.Waits = append(state.Waits, settleWait{Window: wait.window, Stage: wait.stage, Ms: now - wait.started})
	}
	settling.Unlock()
	text, err := json.Marshal(state)
	if err != nil {
		// The state holds only numbers and booleans, which always encode.
		panic(fmt.Errorf("surface settle state: %w", err))
	}
	return string(text)
}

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
