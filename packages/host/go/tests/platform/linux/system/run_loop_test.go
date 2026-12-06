//go:build linux

package system_test

import (
	"fmt"
	"sync"
	"sync/atomic"
	"time"

	"github.com/ebitengine/purego"
)

// The tests of the stall watch run the default GLib main context of the child process on its main thread: the native library reads
// each poll of the context as an answer of the main thread, and a context that is not run answers none (stall_watch.c).

var (
	glibOnce             sync.Once
	glibError            error
	mainContextIteration func(context uintptr, mayBlock int32) int32
	timeoutAdd           func(interval uint32, function, data uintptr) uint32
	// timeEnded is the callback of the timeout source of pumpRunLoop, which ends the pump that waits for it.
	timeEnded uintptr
	pumped    atomic.Bool
)

func loadGLib() {
	library, err := purego.Dlopen("libglib-2.0.so.0", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		glibError = err
		return
	}
	purego.RegisterLibFunc(&mainContextIteration, library, "g_main_context_iteration")
	purego.RegisterLibFunc(&timeoutAdd, library, "g_timeout_add")
	// The source runs once: the callback returns G_SOURCE_REMOVE.
	timeEnded = purego.NewCallback(func(uintptr) int32 {
		pumped.Store(true)
		return 0
	})
}

// pumpRunLoop runs the default main context on the calling thread, which must be the main thread, for duration. The context waits
// for an event while no source is ready, and the timeout source of the duration wakes it when the time ends.
func pumpRunLoop(duration time.Duration) error {
	glibOnce.Do(loadGLib)
	if glibError != nil {
		return glibError
	}
	interval := duration.Milliseconds()
	if interval <= 0 || interval > 1<<31 {
		return fmt.Errorf("the run of the main context of %v is not a positive count of milliseconds", duration)
	}
	pumped.Store(false)
	// GLib answers 0 for no source, which it never answers for a source that it added.
	if timeoutAdd(uint32(interval), timeEnded, 0) == 0 {
		return fmt.Errorf("g_timeout_add added no source for the run of the main context")
	}
	for !pumped.Load() {
		mainContextIteration(0, 1)
	}
	return nil
}
