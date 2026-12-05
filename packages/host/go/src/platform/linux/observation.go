//go:build linux

package linux

// The observations of the first responder, the cursor and the sheets of a window (host_api_window.h). The library calls the host
// callback of an observation (native_responder_changed, native_cursor_changed, native_sheet_changed) with the context that the
// observation took; the context is the handle of the function of the observation, which the host deletes after the end of the
// observation, because the library delivers no release of it.

import (
	"fmt"
	"os"
	"sync"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	nativeWindowObserveResponder           func(window, callback uintptr) unsafe.Pointer
	nativeWindowObserveCursor              func(window, callback uintptr) unsafe.Pointer
	nativeWindowObserveSheet               func(window, callback uintptr) unsafe.Pointer
	mainSpWindowEndResponderObservation    func(observation unsafe.Pointer)
	mainSpInputVirtualEndCursorObservation func(observation unsafe.Pointer)
	mainSpWindowEndSheetObservation        func(observation unsafe.Pointer)
)

func init() {
	bind("nativeWindowObserveResponder", &nativeWindowObserveResponder)
	bind("nativeWindowObserveCursor", &nativeWindowObserveCursor)
	bind("nativeWindowObserveSheet", &nativeWindowObserveSheet)
	bind("main_sp_window_end_responder_observation", &mainSpWindowEndResponderObservation)
	bind("main_sp_input_virtual_end_cursor_observation", &mainSpInputVirtualEndCursorObservation)
	bind("main_sp_window_end_sheet_observation", &mainSpWindowEndSheetObservation)
}

// observations holds the handle of the function of each observation that has not ended.
var observations = struct {
	sync.Mutex
	handles map[unsafe.Pointer]handles.Handle
}{handles: map[unsafe.Pointer]handles.Handle{}}

// observe starts an observation with start and returns it; changed runs on the main thread after each change.
func observe(kind string, window platform.Window, changed func(), start func(window, callback uintptr) unsafe.Pointer) (unsafe.Pointer, error) {
	handle := handles.NewHandle(changed)
	observation := start(uintptr(window), uintptr(handle))
	if observation == nil {
		handle.Delete()
		return nil, fmt.Errorf("the %s of the window cannot be observed", kind)
	}
	observations.Lock()
	observations.handles[observation] = handle
	observations.Unlock()
	return observation, nil
}

// endObservation ends an observation with end and deletes the handle of its function.
func endObservation(kind string, observation unsafe.Pointer, end func(unsafe.Pointer)) {
	end(observation)
	observations.Lock()
	handle, found := observations.handles[observation]
	delete(observations.handles, observation)
	observations.Unlock()
	if !found {
		fmt.Fprintf(os.Stderr, "the end of the %s observation %p found no function of it\n", kind, observation)
		return
	}
	handle.Delete()
}

func (implementation) ObserveResponder(window platform.Window, changed func()) (unsafe.Pointer, error) {
	return observe("first responder", window, changed, nativeWindowObserveResponder)
}

func (implementation) EndResponderObservation(observation unsafe.Pointer) {
	endObservation("first responder", observation, mainSpWindowEndResponderObservation)
}

func (implementation) ObserveCursor(window platform.Window, changed func()) (unsafe.Pointer, error) {
	return observe("cursor", window, changed, nativeWindowObserveCursor)
}

func (implementation) EndCursorObservation(observation unsafe.Pointer) {
	endObservation("cursor", observation, mainSpInputVirtualEndCursorObservation)
}

func (implementation) ObserveSheet(window platform.Window, changed func()) (unsafe.Pointer, error) {
	return observe("sheet", window, changed, nativeWindowObserveSheet)
}

func (implementation) EndSheetObservation(observation unsafe.Pointer) {
	endObservation("sheet", observation, mainSpWindowEndSheetObservation)
}

// observationChanged is the callback native_responder_changed, native_cursor_changed and native_sheet_changed: it calls the
// function of the context.
func observationChanged(context uintptr) {
	handles.Handle(context).Value().(func())()
}
