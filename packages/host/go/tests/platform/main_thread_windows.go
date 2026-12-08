//go:build windows

package platform

import (
	"github.com/soksak-app/core/packages/host/go/src/platform"
	_ "github.com/soksak-app/core/packages/host/go/src/platform/windows"
)

// InstallMainThread makes the main thread the UI thread of the Windows platform, as the start of the Windows host does on the thread
// that its framework locks for the message loop: the platform creates the message window of its UI tasks on the main thread, and the
// message loop of the tests (MainLoop) runs those tasks.
func InstallMainThread() {
	system, err := platform.Current()
	if err != nil {
		panic(err)
	}
	if err := system.RequireMainThread(); err != nil {
		panic(err)
	}
}
