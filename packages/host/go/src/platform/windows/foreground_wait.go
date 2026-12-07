package windows

import (
	"fmt"
	"time"
)

// foregroundSource is what a wait for the foreground reads and watches. read returns the foreground window; watch calls changed at
// each change of the foreground until its stop, and its calls arrive as later steps of the UI thread; after runs fire once after
// wait unless its cancel ran.
type foregroundSource struct {
	read  func() uintptr
	watch func(changed func()) (stop func(), err error)
	after func(wait time.Duration, fire func()) (cancel func())
}

// waitForeground calls done once: with nil when window holds the foreground, or with an error when the watch is refused or when no
// change gave window the foreground within bound. The watch starts before the first read, so a change between the read and the
// watch is not lost. The end stops the watch and the bound. Call it on the UI thread.
func waitForeground(window uintptr, source foregroundSource, bound time.Duration, done func(error)) {
	ended := false
	var stop, cancel func()
	end := func(err error) {
		if ended {
			return
		}
		ended = true
		stop()
		if cancel != nil {
			cancel()
		}
		done(err)
	}
	check := func() {
		if !ended && source.read() == window {
			end(nil)
		}
	}
	watched, err := source.watch(check)
	if err != nil {
		done(fmt.Errorf("foreground watch: %w", err))
		return
	}
	stop = watched
	check()
	if ended {
		return
	}
	// timer bound foreground change: the system may refuse the foreground to a process that is not in front, and a refusal gives no
	// change of the foreground, so the wait ends with that answer after bound.
	cancel = source.after(bound, func() {
		end(fmt.Errorf("the system did not give the window the foreground within %s", bound))
	})
}
