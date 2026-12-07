//go:build linux

package linux

import (
	"os"
	"runtime"
	"testing"

	fixture "github.com/soksak-app/core/packages/host/go/tests/platform/linux/standalone"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so the main-thread protocol starts on the
// main thread as the framework adapter starts it.
func init() { runtime.LockOSThread() }

// TestMain starts the main-thread protocol of the library with the call function and the enter function of the native test
// interface, because the tests of this package run the Linux module without a framework adapter and the start of the host
// requires the main-thread functions that the start of the protocol installs (RequireMainThread).
func TestMain(m *testing.M) {
	handoffs, err := fixture.TestOnlyHandoffs()
	if err != nil {
		panic(err)
	}
	if _, err := StartMainThread(handoffs.Call, handoffs.Enter); err != nil {
		panic(err)
	}
	os.Exit(m.Run())
}
