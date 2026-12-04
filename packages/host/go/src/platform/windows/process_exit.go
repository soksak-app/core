//go:build windows && diagnostics

package windows

// Waits for the exit of a process for the diagnostic methods: a goroutine waits for the handle of the process, which the system
// signals when the process ends, and for an event that the end of the wait sets. It is included only in diagnostic builds.

import (
	"errors"
	"fmt"
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/routine"
	"golang.org/x/sys/windows"
)

// exitWait is one wait of WhenProcessExited. done holds the reply until the UI thread or the end takes it, and stop is the event
// that ends the goroutine of the wait until that goroutine closes it.
type exitWait struct {
	mu   sync.Mutex
	done func(bool)
	stop windows.Handle
}

// take returns done once.
func (w *exitWait) take() func(bool) {
	w.mu.Lock()
	defer w.mu.Unlock()
	done := w.done
	w.done = nil
	return done
}

// answer gives exited to done on the UI thread, unless the end answered first.
func (w *exitWait) answer(exited bool) {
	if err := post(func() {
		if done := w.take(); done != nil {
			done(exited)
		}
	}); err != nil {
		logError("process exit wait", fmt.Sprint(err))
	}
}

// end answers false to a wait that has not answered and sets its stop event while its goroutine waits; an end after the answer
// does nothing.
func (w *exitWait) end() {
	done := w.take()
	if done == nil {
		return
	}
	done(false)
	w.mu.Lock()
	defer w.mu.Unlock()
	if w.stop != 0 {
		if err := windows.SetEvent(w.stop); err != nil {
			logError("process exit wait", fmt.Sprint(err))
		}
	}
}

// WhenProcessExited replies to done when the process pid ends or end ends the wait. Call it and end on the UI thread. A process that
// does not exist has ended; OpenProcess answers ERROR_INVALID_PARAMETER for it.
func (implementation) WhenProcessExited(pid int32, done func(bool)) (end func()) {
	wait := &exitWait{done: done}
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		wait.answer(true)
		return wait.end
	}
	if err == nil {
		wait.stop, err = windows.CreateEvent(nil, 1, 0, nil)
		if err != nil {
			err = errors.Join(err, windows.CloseHandle(process))
		}
	}
	if err != nil {
		// The wait has no error result, so a wait that cannot start writes its cause and answers that the process did not end.
		logError("process exit wait", fmt.Sprintf("process %d: %v", pid, err))
		wait.answer(false)
		return wait.end
	}
	routine.Go("process-exit-wait", func() {
		event, err := windows.WaitForMultipleObjects([]windows.Handle{process, wait.stop}, false, windows.INFINITE)
		if err != nil {
			logError("process exit wait", fmt.Sprintf("process %d: %v", pid, err))
		}
		wait.answer(err == nil && event == windows.WAIT_OBJECT_0)
		wait.mu.Lock()
		closeErr := errors.Join(windows.CloseHandle(process), windows.CloseHandle(wait.stop))
		wait.stop = 0
		wait.mu.Unlock()
		if closeErr != nil {
			logError("process exit wait", fmt.Sprintf("process %d: close: %v", pid, closeErr))
		}
	})
	return wait.end
}
