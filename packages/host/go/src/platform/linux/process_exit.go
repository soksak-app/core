//go:build linux && diagnostics

package linux

// Waits for the exit of a process. The implementation is process_exit.c of packages/native, which reads the process file
// descriptor of the kernel, through host_api_process_exit.h; it answers through the diagnostic callback process_exit_answered. It
// is included only in diagnostic builds.

import handles "github.com/soksak-app/core/packages/host/go/src/callback"

var (
	whenExited  func(pid int32, handle uintptr)
	endExitWait func(handle uintptr)
)

func init() {
	bind("whenExited", &whenExited)
	bind("endExitWait", &endExitWait)
}

// processExitAnswered is the diagnostic callback process_exit_answered: it gives the answer to the done of the wait of handle.
func processExitAnswered(handle uintptr, exited bool) {
	// handle is the value that WhenProcessExited created, and the library calls done once.
	h := handles.Handle(handle)
	done := h.Value().(func(bool))
	h.Delete()
	done(exited)
}

// WhenProcessExited replies to done when the process pid ends or end ends the wait. Call it in a main-thread step.
func (implementation) WhenProcessExited(pid int32, done func(bool)) (end func()) {
	handle := uintptr(handles.NewHandle(done))
	whenExited(pid, handle)
	return func() { endExitWait(handle) }
}
