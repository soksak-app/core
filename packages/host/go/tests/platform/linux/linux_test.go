//go:build linux

package linux

// Tests of the Linux module of the Go host library (src/platform/linux/) against the shared native library and real GTK windows on
// an X11 display, which xvfb-run gives the test. GTK and the library run on the main thread of the process, so the main goroutine
// runs the main loop of the default GLib main context there (tests/platform), and the tests run on goroutines of their own, off the
// main thread, and hand each GTK call to the main thread (onMainThread).

import (
	"fmt"
	"os"
	"runtime"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so GTK and the main loop run on the main
// thread as the framework adapter runs them.
func init() { runtime.LockOSThread() }

// TestMain starts the native library and GTK on the main thread and runs the main loop there while the tests run. The Linux
// module selects the X11 backend of GDK before GTK initializes, as the start of the host does before its framework initializes
// GTK (docs/spec/hosts.md#x11-display).
func TestMain(m *testing.M) {
	testplatform.InstallMainThread()
	system, err := platform.Current()
	if err == nil {
		err = system.SelectDisplayBackend()
	}
	if err == nil {
		err = startGTK()
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	loop, err := testplatform.StartMainLoop(runMainThreadSteps)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	mainThread.signal = loop.Signal
	finished := make(chan int, 1)
	go func() {
		code := m.Run()
		// The stop is a step, so it ends a loop that runs.
		onMainThread(loop.Stop)
		finished <- code
	}()
	loop.Run()
	os.Exit(<-finished)
}

// current returns the platform implementation of the host, the Linux module.
func current(t *testing.T) platform.Platform {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	return system
}
