package host

// The step records of the main thread of a framework that hands the callbacks of the main thread to a worker
// (docs/spec/hosts.md#framework-changes, U7).

import (
	"strconv"
	"sync"
)

// StepRecord is the record of one step. The times are nanoseconds of the host event clock. Window is the window with the
// keyboard focus when the record is written, without one the only open window, otherwise "". Kind is selector, block or callback.
type StepRecord struct {
	Window, Kind, Callback         string
	Entry, Return, Forwarded, Wait uint64
}

// stepRecordsStored reports whether the policy of log stores the step records. A step runs for each callback of the main thread,
// several times in each display refresh of a drawing window, so its record is a trace event (docs/spec/logging.md#entrances).
func stepRecordsStored(log *EventLog) bool { return log.Enabled(ClassFrame, LevelTrace) }

// writeStepRecord writes the event of one step.
func writeStepRecord(record StepRecord) {
	if !GateEvent(ClassFrame, LevelTrace) {
		return
	}
	var window any
	if record.Window != "" {
		window = record.Window
	}
	EmitHost(LevelTrace, "host.frame.step", map[string]any{
		"window": window, "kind": record.Kind, "callback": record.Callback,
		"entry_ns": strconv.FormatUint(record.Entry, 10), "return_ns": strconv.FormatUint(record.Return, 10),
		"forwarded": record.Forwarded, "wait_ns": strconv.FormatUint(record.Wait, 10),
	})
}

// stepRecording runs the recording of the framework while the policy stores the step records or a listener hears them, because
// a recording costs a drain of its records and a time reading in each step. A recording that the framework cannot start is an
// error record of the place step records, or the error of the listen that started it.
type stepRecording struct {
	mu      sync.Mutex
	start   func(report func(StepRecord), lost func(uint64)) (flush, stop func(), err error)
	enabled func() bool
	lost    func(uint64)
	running bool
	drain   func()
	end     func()
	// listener hears each step until its listen ends; r.mu guards it.
	listener func(StepRecord)
}

func newStepRecording(start func(func(StepRecord), func(uint64)) (func(), func(), error), enabled func() bool, lost func(uint64)) *stepRecording {
	return &stepRecording{start: start, enabled: enabled, lost: lost}
}

// sync starts or stops the recording after the policy changed.
func (r *stepRecording) sync() {
	r.mu.Lock()
	defer r.mu.Unlock()
	if err := r.follow(); err != nil {
		LogError("step records", err)
	}
}

// follow starts or stops the recording as the policy and the listener ask, and returns the error of a start that failed. r.mu is
// held.
func (r *stepRecording) follow() error {
	on := r.enabled() || r.listener != nil
	switch {
	case on && !r.running:
		return r.begin()
	case !on && r.running:
		r.halt()
	}
	return nil
}

// listen gives each step to report until the returned function returns, which has reported the last step before it. A running
// recording ends for each change of the listener, because only the end of a recording drains what the main thread recorded. It
// returns the error of a recording that cannot start, and then report hears nothing.
func (r *stepRecording) listen(report func(StepRecord)) (end func(), err error) {
	if err := r.relisten(report); err != nil {
		return nil, err
	}
	return func() {
		if err := r.relisten(nil); err != nil {
			LogError("step records", err)
		}
	}, nil
}

func (r *stepRecording) relisten(report func(StepRecord)) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.running {
		r.halt()
	}
	r.listener = report
	err := r.follow()
	if err != nil {
		r.listener = nil
	}
	return err
}

// begin starts the recording and returns the error of the framework when it cannot. r.mu is held.
func (r *stepRecording) begin() error {
	listener := r.listener
	drain, end, err := r.start(func(record StepRecord) {
		writeStepRecord(record)
		if listener != nil {
			listener(record)
		}
	}, r.lost)
	if err != nil {
		return err
	}
	r.drain, r.end, r.running = drain, end, true
	return nil
}

// flush returns after the records of the steps that returned before it were written, so a flush of the event log holds them.
func (r *stepRecording) flush() {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.running && r.drain != nil {
		r.drain()
	}
}

// stop ends the recording for good.
func (r *stepRecording) stop() {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.enabled = func() bool { return false }
	if r.running {
		r.halt()
	}
}

func (r *stepRecording) halt() {
	r.running = false
	r.drain = nil
	if r.end != nil {
		r.end()
		r.end = nil
	}
}
