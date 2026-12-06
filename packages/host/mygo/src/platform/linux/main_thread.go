//go:build linux && (amd64 || arm64)

package linux

import (
	"github.com/ebitengine/purego"
	_ "github.com/egoist/mygo"

	hostlinux "github.com/soksak-app/core/packages/host/go/src/platform/linux"
	"github.com/soksak-app/core/packages/host/mygo/src/platform"
)

// The main-thread protocol of the native library starts in the init of the package, on the main goroutine, which the mygo package
// locked to the main thread in its own init, before the start of the host and before Run (docs/spec/hosts.md#mygo-on-linux). The
// start records the main thread with syscallX and crosscall2 of the purego replacement and starts the worker; the two hooks of
// the library become the handoffs of purego, so that each callback that the main thread enters runs on the worker and each toolkit
// call that mygo binds with RegisterFuncHandoff runs on the main thread. The adapter gives mygo the run loop of the library, which
// runs the loop of mygo, and the worker query, with which mygo counts the worker as its main thread.
func init() {
	protocol, err := hostlinux.StartMainThread(purego.SyscallXAddress(), purego.Crosscall2Address())
	if err != nil {
		panic(err)
	}
	purego.SetHandoff(protocol.Call, protocol.Callback)
	platform.RegisterMainThread(platform.MainThread{RunLoop: protocol.Run, WorkerQuery: protocol.IsWorker})
}
