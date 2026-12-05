//go:build linux && diagnostics

package linux

// Counts the live library objects attached to windows and web views. The implementation is window_objects.c of packages/native,
// through host_api_window_objects.h; it answers through the diagnostic callback window_objects_counted. It is included only in
// diagnostic builds.

import (
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// windowObjectCounts has the layout of sp_window_objects of packages/native, whose long is 64 bits on Linux.
type windowObjectCounts struct {
	windowCompositions int64
	surfaceHosts       int64
	inputRegistrations int64
}

var (
	countWhen    func(expected unsafe.Pointer, handle uintptr)
	endCountWait func(handle uintptr)
)

func init() {
	bind("countWhen", &countWhen)
	bind("endCountWait", &endCountWait)
}

// windowObjectsCounted is the diagnostic callback window_objects_counted: it gives the count to the done of the wait of handle.
func windowObjectsCounted(handle uintptr, compositions, hosts, registrations int64, reached bool) {
	// handle is the value that WindowObjectsWhen created, and the library calls done once.
	h := handles.Handle(handle)
	done := h.Value().(func(platform.WindowObjects, bool))
	h.Delete()
	done(platform.WindowObjects{WindowCompositions: compositions, SurfaceHosts: hosts, InputRegistrations: registrations}, reached)
}

// WindowObjectsWhen gives done the count when it becomes equal to expected, the count of now when expected is nil, or the count
// when end ends the wait. Call it in a main-thread step.
func (implementation) WindowObjectsWhen(expected *platform.WindowObjects, done func(platform.WindowObjects, bool)) (end func()) {
	var wanted unsafe.Pointer
	if expected != nil {
		// The library copies the counts during the call.
		wanted = unsafe.Pointer(&windowObjectCounts{expected.WindowCompositions, expected.SurfaceHosts, expected.InputRegistrations})
	}
	handle := uintptr(handles.NewHandle(done))
	countWhen(wanted, handle)
	return func() { endCountWait(handle) }
}
