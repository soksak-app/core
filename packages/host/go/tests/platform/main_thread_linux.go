//go:build linux

package platform

import (
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/platform/linux"
	fixture "github.com/soksak-app/core/packages/host/go/tests/platform/linux/standalone"
)

// InstallMainThread installs the test main-thread functions of the native test interface in the Linux module of the Go host
// library and starts the native library: a task of the library runs on the thread that hands it over, a call on the main thread
// runs at once, and a call on another thread runs in the main loop of the default GLib main context (MainLoop), which the tests
// run.
func InstallMainThread() {
	functions, err := fixture.TestOnlyMainThread()
	if err != nil {
		panic(err)
	}
	linux.InstallMainThread(functions.Worker, functions.Main, functions.IsWorker)
	system, err := platform.Current()
	if err != nil {
		panic(err)
	}
	if err := system.RequireMainThread(); err != nil {
		panic(err)
	}
}
