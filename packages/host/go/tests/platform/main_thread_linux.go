//go:build linux

package platform

import (
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/platform/linux"
	fixture "github.com/soksak-app/core/packages/host/go/tests/platform/linux/standalone"
)

// InstallMainThread starts the main-thread protocol of the native library in the Linux module of the Go host library with the
// call function and the enter function of the native test interface, which also starts the native library: a task of the library
// runs on the worker of the protocol, a call on the main thread runs at once, and a call on another thread runs in the main loop
// of the default GLib main context (MainLoop), which the tests run. The caller runs on the main thread, to which an init of its
// package locked the main goroutine.
func InstallMainThread() {
	handoffs, err := fixture.TestOnlyHandoffs()
	if err != nil {
		panic(err)
	}
	if _, err := linux.StartMainThread(handoffs.Call, handoffs.Enter); err != nil {
		panic(err)
	}
	system, err := platform.Current()
	if err != nil {
		panic(err)
	}
	if err := system.RequireMainThread(); err != nil {
		panic(err)
	}
}
