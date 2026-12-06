//go:build linux && purego && gtk3 && (amd64 || arm64) && !cgo

package linux

import (
	"github.com/ebitengine/purego"
	"github.com/wailsapp/wails/v3/pkg/application"

	hostlinux "github.com/soksak-app/core/packages/host/go/src/platform/linux"
	"github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// The main-thread protocol of the native library starts in the init of the package, on the main goroutine, which the application
// package of Wails locked to the main thread in its own init, before the start of the host and before Run
// (docs/spec/hosts.md#main-thread-of-the-wails-host). The start records the main thread with syscallX and crosscall2 of the purego
// replacement and starts the worker; the two hooks of the library become the handoffs of purego, so that each callback that the
// main thread enters runs on the worker and each toolkit call that Wails binds with RegisterFuncHandoff runs on the main thread;
// and Wails runs its loop through the run loop of the library and counts the worker as its main thread.
func init() {
	protocol, err := hostlinux.StartMainThread(purego.SyscallXAddress(), purego.Crosscall2Address())
	if err != nil {
		panic(err)
	}
	purego.SetHandoff(protocol.Call, protocol.Callback)
	platform.RegisterLinuxOptions(application.LinuxOptions{RunLoop: protocol.Run, WorkerQuery: protocol.IsWorker})
}
