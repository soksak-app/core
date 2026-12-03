//go:build linux

package platform

import (
	"github.com/ebitengine/purego"
	"golang.org/x/sys/unix"
)

// MainLoop is the run loop of the main thread of a test process. Run runs it on the main thread until Stop, and each Signal makes it call
// the perform function of StartMainLoop on the main thread. On Linux it is a GLib main loop on the default main context, which the native
// library of Linux dispatches its main-thread tasks to, so those tasks run in the same loop.
type MainLoop struct {
	loop    uintptr
	perform uintptr
	run     func(loop uintptr)
	quit    func(loop uintptr)
	idleAdd func(function, data uintptr) uint32
}

// StartMainLoop loads GLib and makes the main loop of the default main context.
func StartMainLoop(perform func()) (*MainLoop, error) {
	library, err := purego.Dlopen("libglib-2.0.so.0", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return nil, err
	}
	var (
		l       MainLoop
		newLoop func(context uintptr, running int32) uintptr
	)
	purego.RegisterLibFunc(&newLoop, library, "g_main_loop_new")
	purego.RegisterLibFunc(&l.run, library, "g_main_loop_run")
	purego.RegisterLibFunc(&l.quit, library, "g_main_loop_quit")
	purego.RegisterLibFunc(&l.idleAdd, library, "g_idle_add")
	l.loop = newLoop(0, 0)
	// The idle source ends after one call: the callback returns G_SOURCE_REMOVE.
	l.perform = purego.NewCallback(func(uintptr) int32 {
		perform()
		return 0
	})
	return &l, nil
}

// Run runs the main loop on the calling thread, which is the main thread, until Stop.
func (l *MainLoop) Run() { l.run(l.loop) }

// Signal makes the main loop call perform on the main thread. Any goroutine calls it: g_idle_add adds the source to the default main
// context and wakes it.
// GLib answers 0 for no source, which it never answers for a source that it added.
func (l *MainLoop) Signal() {
	if l.idleAdd(l.perform, 0) == 0 {
		panic("g_idle_add added no source to the main loop of the tests")
	}
}

// Stop ends Run.
func (l *MainLoop) Stop() { l.quit(l.loop) }

// IsMainThread tells whether the calling thread is the main thread of the process: the main thread of a Linux process has the thread
// id of the process id.
func IsMainThread() bool { return unix.Gettid() == unix.Getpid() }
