//go:build windows && diagnostics

package windows

// The recordings of the diagnostics on Windows (docs/spec/endpoint.md, diagnostics.capture.start and diagnostics.capture.stop;
// docs/spec/diagnostics.md): a series of stills of the prepared window, each requested at its planned time, as the native library
// of macOS and Linux records them (capture.m, capture.c).
//
// Still n is planned at the request of still 0 plus n·gap. A goroutine of the plan waits for the planned time of the next still and
// requests it on a goroutine of its own, whether or not the stills before it completed: the plan is a time that the caller set, and
// no event of the system marks it, so the goroutine waits for that time with a timer. Each still reads the windows of the recording
// (stillWindows) and the newest frame of each through its capture source (capture.go), which the desktop window manager delivers
// each time it composes the window; a source stays open from the first still that takes its window until the recording ends. The
// frames are encoded on the goroutine of their still and written by one writer goroutine in their order of arrival.
//
// The times of a recording are nanoseconds of the capture clock, the clock of MonotonicNanos (QueryUnbiasedInterruptTimePrecise),
// written in the fields of the raw mach ticks of the macOS recording with the timebase 1/1, as the recordings of Linux write the
// nanoseconds of CLOCK_MONOTONIC. display-link.json holds the state unavailable and no observation (noDisplayLink).
//
// The recording of a new window holds the next show of a window that is not shown (show_windows.go); the start of its recording
// shows the window on the UI thread and waits until the window is on the screen, which WinEvents of the window announce, before it
// requests still 0.

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"syscall"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sys "golang.org/x/sys/windows"
)

// The upper limit of the bytes of the encoded frames that wait for the writer, and of the stills in flight from their request until
// their frame is encoded (docs/spec/diagnostics.md).
const (
	capturePendingBytes = 128 << 20
	captureInFlight     = 8
)

// recording is one recording. Every field after the plan is guarded by recorder.mu.
type recording struct {
	session   string
	directory string
	window    uintptr
	display   bool
	gap       float64
	planned   int
	device    *captureDevice

	start                              uint64
	rows                               []stillRow
	next, outcomes, inFlight, written  int
	closed, requestsDone, firstSettled bool
	stopArmed, stopReached             bool
	stopAfter                          uint64
	profiles                           map[string]bool
	// ended is set when the requests close; a wait of a still for a first frame reads it without recorder.mu.
	ended atomic.Bool
	// wake ends the wait of the plan for the planned time of the next still.
	wake chan struct{}
	// planned ends when the goroutine of the plan ended; writer takes the encoded frames, and written ends when the writer ended.
	planEnded     chan struct{}
	frames        chan encodedFrame
	writerEnded   chan struct{}
	sourcesMu     sync.Mutex
	sources       map[uintptr]*windowSource
	sourceFailure []string
}

// encodedFrame is one encoded frame that waits for the writer.
type encodedFrame struct {
	index int
	data  []byte
}

// recorder is the state of the recordings, of the hold of a new window and of the waits of the capture calls; changed announces
// each change of it.
var recorder struct {
	mu       sync.Mutex
	changed  *sync.Cond
	current  *recording
	prepared bool
	window   uintptr
	display  bool
	sessions uint64
	// errors is the error of the recordings since the start of the last one.
	errors       []string
	missed, late int
	longest      float64
	ends         map[uint64]string
	// stills holds the tokens of the stills that wait for their frames, whose ends the return of a later call keeps (capture.go).
	stills             map[uint64]bool
	pending            int
	holdSet, heldShown bool
	held               uintptr
}

func init() {
	recorder.changed = sync.NewCond(&recorder.mu)
	recorder.ends = map[uint64]string{}
	recorder.stills = map[uint64]bool{}
}

// captureNow is the time of the capture clock in nanoseconds, the clock of MonotonicNanos.
func captureNow() uint64 {
	var units uint64
	// silent: QueryUnbiasedInterruptTimePrecise returns void and sets no last error, so Call has no result and no error to read.
	procQueryUnbiasedInterruptTimePrecise.Call(uintptr(unsafe.Pointer(&units)))
	return units * 100
}

// captureError records message as an error of the application, the error record `native capture`.
func captureError(where, message string) {
	platform.RecordNative("error", "native.record.error", map[string]any{"where": where, "text": message})
}

// setCaptureError appends message to the error of the recordings and records it.
func setCaptureError(message string) {
	recorder.mu.Lock()
	recorder.errors = append(recorder.errors, message)
	recorder.mu.Unlock()
	captureError("capture", message)
}

// recordingError is the error of the recordings, empty for none. Call it with recorder.mu held.
func recordingError() string { return strings.Join(recorder.errors, "; ") }

// forgetEnds forgets the ends of token and of every earlier token when the call of token returns: the host gives every call a new,
// larger token, so an end that comes after its call returned changes no later call. A still that waits keeps its end, because a still
// runs beside a recording and forgets its own end when it returns (forgetStillEnd). Call it with recorder.mu held.
func forgetEnds(token uint64) {
	for each := range recorder.ends {
		if each <= token && !recorder.stills[each] {
			delete(recorder.ends, each)
		}
	}
}

// keepStillEnd keeps the end of the still of token until the still returns (forgetStillEnd).
func keepStillEnd(token uint64) {
	recorder.mu.Lock()
	recorder.stills[token] = true
	recorder.mu.Unlock()
}

// forgetStillEnd forgets the end of the still of token when the still returns.
func forgetStillEnd(token uint64) {
	recorder.mu.Lock()
	delete(recorder.stills, token)
	delete(recorder.ends, token)
	recorder.mu.Unlock()
}

// forgetFinishedEnd forgets the end of token once its operation returned, also when the operation never reached this file, so no
// end of a returned operation stays.
func forgetFinishedEnd(token uint64) {
	recorder.mu.Lock()
	delete(recorder.ends, token)
	recorder.mu.Unlock()
}

// endOf is the end of the wait of token, empty while none came.
func endOf(token uint64) string {
	recorder.mu.Lock()
	defer recorder.mu.Unlock()
	return recorder.ends[token]
}

// endedWait is the error of a wait that the end of its token ended, `<missing> before <end>`, which it records.
func endedWait(missing, end string) string {
	message := missing + " before " + end
	captureError("capture wait", message)
	return message
}

// emitLifecycle records the event native.capture.lifecycle of r with the still index, -1 for none.
func emitLifecycle(r *recording, phase, level string, index int, reason *string) {
	recorder.mu.Lock()
	fields := map[string]any{"session": r.session, "phase": phase, "windowNumber": uint64(r.window), "display": r.display,
		"gap": r.gap, "plannedStills": r.planned, "index": nil, "plannedMachTicks": nil, "requestedMachTicks": nil,
		"completedMachTicks": nil, "machTimebaseNumerator": 1, "machTimebaseDenominator": 1, "written": r.written,
		"settled": r.outcomes,
		// The windows of a still are read at its request, so no read is ever skipped.
		"skippedWindowReads": 0, "reason": nil}
	if index >= 0 {
		fields["index"] = index
		fields["plannedMachTicks"] = tickText(plannedTime(r.start, r.gap, index))
		fields["requestedMachTicks"] = tickText(r.rows[index].requested)
		fields["completedMachTicks"] = tickText(r.rows[index].completed)
	}
	if reason != nil {
		fields["reason"] = *reason
	}
	recorder.mu.Unlock()
	platform.RecordNative(level, "native.capture.lifecycle", fields)
}

// settleStill settles still index: its outcome and its error. The first settled still 0 ends the wait of the start, and the stop
// waits until every requested still settled. A lost still is a fact of the recording, not an error record of the application.
func settleStill(r *recording, index int, failure error) {
	recorder.mu.Lock()
	row := &r.rows[index]
	if failure != nil {
		text := failure.Error()
		row.outcome, row.failure, row.frame = outcomeFailed, &text, false
		recorder.errors = append(recorder.errors, fmt.Sprintf("still %d: %s", index, text))
	} else {
		row.outcome, row.frame = outcomeWritten, true
		r.written++
	}
	r.outcomes++
	if index == 0 {
		r.firstSettled = true
	}
	recorder.changed.Broadcast()
	recorder.mu.Unlock()
	if failure != nil {
		text := failure.Error()
		emitLifecycle(r, "still-failed", "warn", index, &text)
	} else if index == 0 {
		emitLifecycle(r, "first-still", "debug", 0, nil)
	}
}

// setStage records the time of a processing stage of still index.
func setStage(r *recording, index, stage int, at uint64) {
	recorder.mu.Lock()
	r.rows[index].stages[stage] = at
	recorder.mu.Unlock()
}

// pendingFailure is the failure of a still that finds the encoded frames that wait for the writer at their limit.
var pendingFailure = fmt.Errorf("capture pending writer capacity exceeded (%d bytes)", capturePendingBytes)

// sourcesOf are the capture sources of windows, opened on first use; the source of the recorded window ends the recording when the
// window closes.
func (r *recording) sourcesOf(windows []uintptr) ([]*windowSource, error) {
	sources, recorded, err := r.openSources(windows)
	// A window that closed already calls the function at once, and the end of the recording wakes the sources under sourcesMu, so
	// the function is given after sourcesMu is released.
	if recorded != nil {
		recorded.whenClosed(func() { recordedWindowClosed(r) })
	}
	return sources, err
}

// openSources is the sources of windows, opened on first use, and the source of the recorded window when this call opened it.
func (r *recording) openSources(windows []uintptr) ([]*windowSource, *windowSource, error) {
	r.sourcesMu.Lock()
	defer r.sourcesMu.Unlock()
	var recorded *windowSource
	sources := make([]*windowSource, 0, len(windows))
	for _, window := range windows {
		source := r.sources[window]
		if source == nil {
			opened, err := openSource(r.device, window)
			if err != nil {
				return nil, recorded, err
			}
			source = opened
			r.sources[window] = source
			if window == r.window {
				recorded = source
			}
		}
		sources = append(sources, source)
	}
	return sources, recorded, nil
}

// wakeSources makes the waits of the stills for a first frame read the end of the recording.
func (r *recording) wakeSources() {
	r.sourcesMu.Lock()
	defer r.sourcesMu.Unlock()
	for _, source := range r.sources {
		source.wake()
	}
}

// endOfWait is the end of the waits of the stills for a first frame: the close of the requests.
func (r *recording) endOfWait() string {
	if r.ended.Load() {
		return "the stop of the recording"
	}
	return ""
}

// recordedWindowClosed ends the recording when its window closed: the stills not yet requested fail with the close, which is also
// the error of the recording.
func recordedWindowClosed(r *recording) {
	closed := fmt.Sprintf("the recorded window %d closed", r.window)
	// The error is set before the requests close: closing them can end the wait of a stop, which reads whether the recording has
	// an error to decide whether the plan ended before its time.
	setCaptureError(closed)
	recorder.mu.Lock()
	closeRequests(r, &closed)
	recorder.mu.Unlock()
	r.wakeSources()
}

// takeStill takes still index on its goroutine: it reads the request time right before it reads the windows and the completion time
// right after their pixels are drawn into one picture, and records both with the windows that the still took.
func takeStill(r *recording, index int) {
	defer func() {
		recorder.mu.Lock()
		r.inFlight--
		recorder.changed.Broadcast()
		recorder.mu.Unlock()
	}()
	requested := captureNow()
	windows, area, err := stillWindows(r.window, r.display)
	var still stillImage
	if err == nil {
		var sources []*windowSource
		if sources, err = r.sourcesOf(windows); err == nil {
			var layers []stillLayer
			if layers, err = takeLayers(sources, r.endOfWait); err == nil {
				still = composeStill(area, layers)
			}
		}
	}
	completed := captureNow()
	recorder.mu.Lock()
	row := &r.rows[index]
	row.requested = requested
	row.windows = append([]uintptr{}, windows...)
	if err == nil {
		row.completed = completed
	}
	if r.stopArmed && !r.stopReached && requested >= r.stopAfter {
		r.stopReached = true
	}
	recorder.changed.Broadcast()
	recorder.mu.Unlock()
	if err != nil {
		settleStill(r, index, err)
		return
	}
	processStill(r, index, still, requested, completed)
}

// processStill encodes the picture of still index after its completion and hands its frame to the writer, with the colour profile
// of its display in the recording folder.
func processStill(r *recording, index int, still stillImage, requested, completed uint64) {
	started := captureNow()
	recorder.mu.Lock()
	full := recorder.pending >= capturePendingBytes
	recorder.mu.Unlock()
	// A still that waited for the writer would move the requests after it, so a still that finds the writer at its limit fails.
	if full {
		settleStill(r, index, pendingFailure)
		return
	}
	name, err := r.profileFile()
	if err != nil {
		settleStill(r, index, err)
		return
	}
	scale, err := windowScale(r.window)
	if err != nil {
		settleStill(r, index, err)
		return
	}
	data, err := encodeFrame(still, scale, requested, completed)
	setStage(r, index, stageWriteStart, started)
	setStage(r, index, stageWriteComplete, captureNow())
	if err != nil {
		settleStill(r, index, fmt.Errorf("the frame was not written: %w", err))
		return
	}
	recorder.mu.Lock()
	admitted := recorder.pending+len(data) <= capturePendingBytes
	if admitted {
		recorder.pending += len(data)
	}
	r.rows[index].profile = name
	recorder.mu.Unlock()
	if !admitted {
		settleStill(r, index, pendingFailure)
		return
	}
	setStage(r, index, stageWriterEnqueued, captureNow())
	r.frames <- encodedFrame{index: index, data: data}
}

// profileFile writes the ICC profile of the display of the recorded window into the recording folder once and returns its name.
func (r *recording) profileFile() (string, error) {
	profile, err := displayProfile(r.window)
	if err != nil {
		return "", err
	}
	name := profileName(profile)
	recorder.mu.Lock()
	written := r.profiles[name]
	recorder.mu.Unlock()
	if written {
		return name, nil
	}
	if err := os.WriteFile(filepath.Join(r.directory, name), profile, 0o600); err != nil {
		return "", fmt.Errorf("the colour profile %s could not be written: %w", name, err)
	}
	recorder.mu.Lock()
	r.profiles[name] = true
	recorder.mu.Unlock()
	return name, nil
}

// writeFrames is the writer: it writes each encoded frame first to a .partial file, which it renames when whole, and gives its bytes
// back to the limit of the writer.
func writeFrames(r *recording) {
	defer close(r.writerEnded)
	for frame := range r.frames {
		setStage(r, frame.index, stageWriterStart, captureNow())
		path := filepath.Join(r.directory, fmt.Sprintf("frame-%04d.bgra", frame.index))
		partial := path + ".partial"
		err := os.WriteFile(partial, frame.data, 0o600)
		if err == nil {
			err = os.Rename(partial, path)
		}
		if err != nil {
			if removed := os.Remove(partial); removed != nil && !errors.Is(removed, os.ErrNotExist) {
				err = errors.Join(err, removed)
			}
		}
		recorder.mu.Lock()
		recorder.pending -= len(frame.data)
		recorder.mu.Unlock()
		setStage(r, frame.index, stageWriterComplete, captureNow())
		if err != nil {
			settleStill(r, frame.index, fmt.Errorf("the frame was not written: %w", err))
		} else {
			settleStill(r, frame.index, nil)
		}
	}
}

// requestDueStills requests every still whose planned time has come: on a goroutine of its own, or, when captureInFlight stills are
// in flight, it fails at once with no window, so the requests after it keep their planned times. Call it with recorder.mu held; it
// returns with it held.
func requestDueStills(r *recording, now uint64) {
	for !r.closed && r.next < r.planned && plannedTime(r.start, r.gap, r.next) <= now {
		index := r.next
		r.next++
		if r.inFlight < captureInFlight {
			r.inFlight++
			routine.Go("capture-still", func() { takeStill(r, index) })
			continue
		}
		r.rows[index].requested = now
		r.rows[index].windows = []uintptr{}
		recorder.mu.Unlock()
		settleStill(r, index, fmt.Errorf("capture in-flight capacity exceeded (%d stills)", captureInFlight))
		recorder.mu.Lock()
	}
	if r.next >= r.planned {
		r.requestsDone = true
	}
}

// closeRequests closes the requests of r: no later still is requested, and the stills not requested fail with failure when it is
// given. Call it with recorder.mu held, and wake the sources after it.
func closeRequests(r *recording, failure *string) {
	r.closed, r.requestsDone = true, true
	r.ended.Store(true)
	for index := r.next; failure != nil && index < r.planned; index++ {
		text := *failure
		r.rows[index].outcome, r.rows[index].failure = outcomeFailed, &text
	}
	select {
	case r.wake <- struct{}{}:
	default:
		// silent: the plan has a wake that it has not read yet, which ends its wait as well.
	}
	recorder.changed.Broadcast()
}

// requestStills is the goroutine of the plan: it waits for the planned time of the next still and requests the stills that are due,
// until the requests close.
func requestStills(r *recording) {
	defer close(r.planEnded)
	for {
		recorder.mu.Lock()
		if r.closed || r.next >= r.planned {
			recorder.mu.Unlock()
			return
		}
		due, now := plannedTime(r.start, r.gap, r.next), captureNow()
		if now >= due {
			requestDueStills(r, now)
			recorder.mu.Unlock()
			continue
		}
		recorder.mu.Unlock()
		// timer clock capture plan: each still is planned at a fixed instant of the clock after the start, which no event of the system
		// marks; the close and a new request end the wait through r.wake.
		timer := time.NewTimer(time.Duration(due - now))
		select {
		case <-timer.C:
		case <-r.wake:
		}
		timer.Stop()
	}
}

// finishRecording ends the recording: every still whose planned time has come is requested, no later still is requested, every
// requested still settles, the sources end, the records are written, and the counts of the recording become those of CaptureMissed,
// CaptureLate and CaptureLongestGap.
func finishRecording(r *recording) int {
	recorder.mu.Lock()
	requestDueStills(r, captureNow())
	closeRequests(r, nil)
	recorder.mu.Unlock()
	r.wakeSources()
	<-r.planEnded
	recorder.mu.Lock()
	for r.outcomes < r.next || r.inFlight > 0 {
		recorder.changed.Wait()
	}
	recorder.mu.Unlock()
	close(r.frames)
	<-r.writerEnded
	r.sourcesMu.Lock()
	for _, source := range r.sources {
		if err := source.release(); err != nil {
			setCaptureError(err.Error())
		}
	}
	r.sourcesMu.Unlock()
	r.device.release()
	recorder.mu.Lock()
	rows := append([]stillRow{}, r.rows...)
	recorder.mu.Unlock()
	if data, err := stillsJSONL(rows, r.start, r.gap); err != nil {
		setCaptureError(err.Error())
	} else if err := os.WriteFile(filepath.Join(r.directory, "stills.jsonl"), data, 0o600); err != nil {
		setCaptureError(fmt.Sprintf("stills.jsonl could not be written: %v", err))
	}
	if err := os.WriteFile(filepath.Join(r.directory, "display-link.json"), displayLinkJSON(), 0o600); err != nil {
		setCaptureError(fmt.Sprintf("capture display-link trace could not be written: %v", err))
	}
	missed, late, longest := recordingCounts(rows, r.start, r.gap)
	recorder.mu.Lock()
	written := r.written
	recorder.missed, recorder.late, recorder.longest = missed, late, longest
	reason := recordingError()
	recorder.mu.Unlock()
	// A recording with an error ends at warn: a failure that is not a lost still was recorded as an error where it happened.
	if reason != "" {
		emitLifecycle(r, "end", "warn", -1, &reason)
	} else {
		emitLifecycle(r, "end", "debug", -1, nil)
	}
	recorder.mu.Lock()
	if recorder.current == r {
		recorder.current = nil
	}
	recorder.mu.Unlock()
	platform.RecordNative("info", "native.record.info", map[string]any{"where": "capture", "text": fmt.Sprintf(
		"%d of %d planned stills written, %d missed, %d late, longest gap %.1fms", written, r.planned, missed, late, longest)})
	return written
}

// captureOpen prepares the recording of the window with the handle windowNumber, or with display of the windows of this process on
// its monitor. A failed open leaves no prepared window; the held window is off the screen until the start shows it.
func captureOpen(windowNumber int, display bool) error {
	recorder.mu.Lock()
	running := recorder.current != nil
	if !running {
		recorder.prepared = false
	}
	held := recorder.heldShown && recorder.held == uintptr(windowNumber)
	recorder.mu.Unlock()
	if running {
		return errors.New("capture is already running")
	}
	if display || !held {
		if _, _, err := stillWindows(uintptr(windowNumber), display); err != nil {
			return err
		}
	}
	recorder.mu.Lock()
	recorder.prepared, recorder.window, recorder.display = true, uintptr(windowNumber), display
	recorder.mu.Unlock()
	return nil
}

// refuseStart ends a start that failed before its recording began: its token is forgotten and its error returned.
func refuseStart(token uint64, failure error) error {
	recorder.mu.Lock()
	forgetEnds(token)
	recorder.mu.Unlock()
	return failure
}

// captureStart starts the recording of the prepared window in directory and returns once still 0 is written. A held window goes on
// the screen first, and still 0 takes it once it is on the screen.
func captureStart(directory string, gap, seconds float64, frames int, token uint64) error {
	recorder.mu.Lock()
	running := recorder.current != nil
	if !running {
		recorder.errors = nil
	}
	prepared, window, display := recorder.prepared, recorder.window, recorder.display
	held := !display && recorder.heldShown && recorder.held == window
	recorder.mu.Unlock()
	if running {
		return errors.New("capture is already running")
	}
	planned, err := stillPlan(gap, seconds, frames)
	if err != nil {
		return refuseStart(token, err)
	}
	if !prepared {
		return refuseStart(token, errors.New("capture has no prepared window"))
	}
	if held && onUIThread() {
		return refuseStart(token, errors.New("a recording of a new window is started off the UI thread, because the show of the window waits for a step of the UI thread"))
	}
	device, err := newCaptureDevice()
	if err != nil {
		return refuseStart(token, err)
	}
	r := &recording{directory: directory, window: window, display: display, gap: gap, planned: planned, device: device,
		rows: make([]stillRow, planned), profiles: map[string]bool{}, wake: make(chan struct{}, 1), planEnded: make(chan struct{}),
		frames: make(chan encodedFrame, captureInFlight), writerEnded: make(chan struct{}), sources: map[uintptr]*windowSource{}}
	for index := range r.rows {
		r.rows[index].outcome = outcomeNotRequested
	}
	var shown error
	if held {
		shown = showHeldWindow(window)
	}
	recorder.mu.Lock()
	if recorder.current != nil {
		recorder.mu.Unlock()
		device.release()
		return refuseStart(token, errors.New("capture is already running"))
	}
	recorder.sessions++
	r.session = fmt.Sprintf("capture-%d", recorder.sessions)
	recorder.current = r
	recorder.mu.Unlock()
	emitLifecycle(r, "start", "debug", -1, nil)
	routine.Go("capture-frames", func() { writeFrames(r) })
	// The plan starts at the request of still 0; the goroutine of the plan requests stills 1 and later at their planned times whether
	// or not still 0 has completed.
	recorder.mu.Lock()
	r.start = captureNow()
	r.next, r.inFlight, r.requestsDone = 1, 1, planned == 1
	recorder.mu.Unlock()
	if planned > 1 {
		routine.Go("capture-stills", func() { requestStills(r) })
	} else {
		close(r.planEnded)
	}
	if shown != nil {
		recorder.mu.Lock()
		r.inFlight--
		r.rows[0].requested, r.rows[0].windows = r.start, []uintptr{}
		recorder.mu.Unlock()
		settleStill(r, 0, shown)
	} else {
		routine.Go("capture-still", func() { takeStill(r, 0) })
	}
	recorder.mu.Lock()
	end := ""
	for !r.firstSettled {
		if end = recorder.ends[token]; end != "" {
			break
		}
		recorder.changed.Wait()
	}
	var failure error
	switch {
	case !r.firstSettled:
		failure = errors.New(endedWait("the first still was not written", end))
		recorder.errors = append(recorder.errors, failure.Error())
	case r.rows[0].outcome != outcomeWritten:
		failure = errors.New(*r.rows[0].failure)
	}
	forgetEnds(token)
	recorder.mu.Unlock()
	if failure == nil {
		return nil
	}
	finishRecording(r)
	return failure
}

// captureStop stops the recording and returns the number of written frames and the error of the recording. With after above 0 it
// waits until a still requested at or after after (ms) completed, the plan ended without one, or the recording ended.
func captureStop(after float64, token uint64) (int, error) {
	recorder.mu.Lock()
	r := recorder.current
	if r == nil {
		recorder.errors = append(recorder.errors, "capture is not running")
		forgetEnds(token)
		recorder.mu.Unlock()
		captureError("capture", "capture is not running")
		return 0, errors.New("capture is not running")
	}
	recorder.mu.Unlock()
	var stopReason *string
	if after > 0 {
		text := fmt.Sprintf("after %.3f ms", after)
		stopReason = &text
	}
	emitLifecycle(r, "stop", "debug", -1, stopReason)
	if after > 0 {
		afterTime := uint64(after * 1e6)
		recorder.mu.Lock()
		r.stopAfter, r.stopArmed = afterTime, true
		for _, row := range r.rows {
			r.stopReached = r.stopReached || row.completed != 0 && row.requested >= afterTime
		}
		var waitEnded string
		reached, ended := false, false
		for {
			reached = r.stopReached
			ended = r.requestsDone && r.outcomes == r.next && r.inFlight == 0
			if reached || ended {
				break
			}
			if end := recorder.ends[token]; end != "" {
				waitEnded = end
				break
			}
			recorder.changed.Wait()
		}
		var last uint64
		for _, row := range r.rows {
			if row.requested != 0 {
				last = row.requested
			}
		}
		failed := recordingError() != ""
		recorder.mu.Unlock()
		if waitEnded != "" {
			setCaptureError(endedWait("no still was requested at the requested time", waitEnded))
		} else if !reached && ended && !failed {
			setCaptureError(fmt.Sprintf("the recording ended at %.3f ms, before the requested time %.3f ms", float64(last)/1e6, after))
		}
	}
	recorder.mu.Lock()
	forgetEnds(token)
	recorder.mu.Unlock()
	written := finishRecording(r)
	recorder.mu.Lock()
	failure := recordingError()
	recorder.mu.Unlock()
	if failure != "" {
		return 0, errors.New(failure)
	}
	return written, nil
}

// captureEndWait ends the wait of the call of token with reason, from any thread.
func captureEndWait(token uint64, reason string) {
	if reason == "" {
		reason = "its wait ended"
	}
	recorder.mu.Lock()
	recorder.ends[token] = reason
	recorder.changed.Broadcast()
	recorder.mu.Unlock()
	recorder.mu.Lock()
	r := recorder.current
	recorder.mu.Unlock()
	wakeStills()
	if r != nil {
		r.wakeSources()
	}
}

// windowHeld records the window whose show the hold took.
func windowHeld(window uintptr) {
	recorder.mu.Lock()
	recorder.held, recorder.heldShown = window, true
	recorder.changed.Broadcast()
	recorder.mu.Unlock()
}

// forgetHold clears the state of the hold of this file, after the hold of the show ended.
func forgetHold() {
	recorder.mu.Lock()
	recorder.holdSet, recorder.heldShown, recorder.held = false, false, 0
	recorder.changed.Broadcast()
	recorder.mu.Unlock()
}

// captureHoldNewWindow holds the next show of a window that is not shown. It fails while a recording runs or a hold is set.
func captureHoldNewWindow() error {
	recorder.mu.Lock()
	running := recorder.current != nil
	if !running {
		// The failure of the wait that this hold begins is the error of the recordings, so the hold begins it without the failures of
		// earlier waits, as the start of a recording does.
		recorder.errors = nil
		recorder.holdSet, recorder.heldShown, recorder.held = true, false, 0
	}
	recorder.mu.Unlock()
	if running {
		return errors.New("capture is already running")
	}
	if !holdNextShow(windowHeld) {
		recorder.mu.Lock()
		recorder.holdSet = false
		recorder.mu.Unlock()
		return errors.New("a new window is already held for a recording")
	}
	return nil
}

// captureWaitNewWindow waits until a show was held and returns the held window. The end of the wait of token ends the hold.
func captureWaitNewWindow(token uint64) (int, error) {
	recorder.mu.Lock()
	failure, number := "", 0
	if !recorder.holdSet {
		failure = "no new window is held for a recording"
	} else {
		end := ""
		for recorder.holdSet && !recorder.heldShown {
			if end = recorder.ends[token]; end != "" {
				break
			}
			recorder.changed.Wait()
		}
		switch {
		case recorder.heldShown:
			number = int(recorder.held)
		case end != "":
			failure = endedWait("no new window was shown", end)
		default:
			failure = "no new window was shown before the hold ended"
		}
	}
	held := recorder.holdSet
	forgetEnds(token)
	recorder.mu.Unlock()
	if failure == "" {
		return number, nil
	}
	setCaptureError(failure)
	if held {
		captureReleaseNewWindow()
	}
	return -1, errors.New(failure)
}

// captureReleaseNewWindow ends the hold at once, from any thread: a held window goes on the screen in a step of the UI thread.
func captureReleaseNewWindow() {
	if err := post(func() {
		if window := releaseHeldShow(); window != 0 {
			showNow(window)
		}
		forgetHold()
	}); err != nil {
		captureError("capture hold", fmt.Sprintf("the held window was not released: %v", err))
	}
}

// shownWaits are the waits of showHeldWindow, by window, with their WinEvent hooks. Only the UI thread reads and changes them.
var shownWaits = map[uintptr]*shownWait{}

type shownWait struct {
	hooks []uintptr
	done  chan error
}

// shownEvent judges the window of a WinEvent of a wait of showHeldWindow again: the destruction of the window fails the wait, and
// the window on the screen ends it.
var shownEvent = syscall.NewCallback(func(_, event, window, object, child, _, _ uintptr) uintptr {
	wait := shownWaits[window]
	if wait == nil || int32(object) != objectWindow || int32(child) != childSelf {
		return 0
	}
	var failure error
	if event == eventObjectDestroy {
		failure = fmt.Errorf("the held window %d was destroyed before it was on the screen", window)
	} else if shown, err := onScreen(window); err != nil {
		failure = err
	} else if !shown {
		return 0
	}
	endShownWait(window, failure)
	return 0
})

// endShownWait ends the wait of showHeldWindow for window with failure, nil when the window is on the screen.
func endShownWait(window uintptr, failure error) {
	wait := shownWaits[window]
	delete(shownWaits, window)
	for _, hook := range wait.hooks {
		if unhooked, _, err := procUnhookWinEvent.Call(hook); unhooked == 0 {
			captureError("capture hold", fmt.Sprintf("a WinEvent hook of the held window was not removed: %v", err))
		}
	}
	wait.done <- failure
}

// showHeldWindow shows the held window on the UI thread and returns once it is on the screen: the host may cloak a new window until
// its page is drawn, so the show alone does not put it there.
func showHeldWindow(window uintptr) error {
	done := make(chan error, 1)
	if err := post(func() {
		if releaseHeldShow() != window {
			done <- fmt.Errorf("the held window %d is no longer held", window)
			forgetHold()
			return
		}
		forgetHold()
		if !windowExists(window) {
			done <- fmt.Errorf("the held window %d was destroyed before its recording", window)
			return
		}
		showNow(window)
		wait := &shownWait{done: done}
		shownWaits[window] = wait
		for _, events := range [][2]uintptr{{eventObjectDestroy, eventObjectHide}, {eventSystemMinimizeStart, eventSystemMinimizeEnd},
			{eventObjectCloaked, eventObjectUncloaked}} {
			hook, _, err := procSetWinEventHook.Call(events[0], events[1], 0, shownEvent, uintptr(sys.GetCurrentProcessId()), 0,
				winEventOutOfContext)
			if hook == 0 {
				endShownWait(window, fmt.Errorf("SetWinEventHook(%#x..%#x): %w", events[0], events[1], err))
				return
			}
			wait.hooks = append(wait.hooks, hook)
		}
		if shown, err := onScreen(window); err != nil || shown {
			endShownWait(window, err)
		}
	}); err != nil {
		return err
	}
	return <-done
}
