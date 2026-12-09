//go:build darwin

package darwin

import (
	"runtime"
	"testing"
)

// The tests of this package install the direct runner as the main-thread functions (TestMain), which a started protocol refuses
// (main_thread_darwin.h), so they check the refusals that StartMainThread answers before it loads the library; the start itself is
// checked by the Wails adapter, which starts it in its init.

// A start on a thread other than the main thread is refused, because the library would end the process.
// contract: platform.darwin.main-thread-starts-on-the-main-thread
func TestTheMainThreadProtocolStartsOnlyOnTheMainThread(t *testing.T) {
	answer := make(chan error)
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		_, err := StartMainThread(1, 1)
		answer <- err
	}()
	if err := <-answer; err == nil || err.Error() != "the main-thread protocol of the native library starts on the main thread, and the calling thread is another thread" {
		t.Fatalf("a start on another thread answered %v, want the refusal of another thread", err)
	}
}

// A start without the call function or the enter function of the purego fork is refused.
// contract: platform.darwin.main-thread-needs-its-handoff-functions
func TestTheMainThreadProtocolNeedsTheCallAndTheEnterFunction(t *testing.T) {
	for _, each := range [][2]uintptr{{0, 1}, {1, 0}, {0, 0}} {
		if _, err := StartMainThread(each[0], each[1]); err == nil || err.Error() != "the main-thread protocol of the native library needs the call function and the enter function" {
			t.Errorf("StartMainThread(%#x, %#x) answered %v, want the refusal of a missing function", each[0], each[1], err)
		}
	}
}
