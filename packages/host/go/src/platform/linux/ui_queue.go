//go:build linux

package linux

// Main queue execution outside the framework event lock: the UI queue of the native library on the default GLib main context
// (host_api_ui_queue.h), which runs each call in its order on the thread that runs that context.

import (
	handles "github.com/soksak-app/core/packages/host/go/src/callback"
)

// RequireMainThread starts the native library and fails with the name of each main-thread function that the library does not
// hold, because the framework adapter did not start the main-thread protocol (StartMainThread).
func (implementation) RequireMainThread() error {
	if err := ensureNative(); err != nil {
		return err
	}
	return requireMainThread()
}

func (implementation) EnqueueUI(work func()) error {
	enqueue(work)
	return nil
}

// enqueue hands work to the UI queue of the library, which passes the handle back to native_ui_run once.
func enqueue(work func()) {
	uiEnqueue(uintptr(handles.NewHandle(work)))
}

// uiRun is the callback native_ui_run: it runs the work of one enqueue and deletes its handle.
func uiRun(context uintptr) {
	handle := handles.Handle(context)
	work := handle.Value().(func())
	handle.Delete()
	work()
}
