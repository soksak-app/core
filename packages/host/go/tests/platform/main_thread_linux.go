//go:build linux

package platform

import (
	"github.com/soksak-app/core/packages/host/go/src/platform"
	_ "github.com/soksak-app/core/packages/host/go/src/platform/linux"
)

// InstallMainThread starts the native library of Linux, whose Linux module of the Go host library installs its own main-thread
// functions: a call on the main thread runs at once, and a call on another thread runs in the main loop of the default GLib main
// context (MainLoop), which the tests run.
func InstallMainThread() {
	system, err := platform.Current()
	if err != nil {
		panic(err)
	}
	if err := system.RequireMainThread(); err != nil {
		panic(err)
	}
}
