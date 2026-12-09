//go:build darwin && purego && !cgo

package darwin

import (
	"unsafe"

	"github.com/ebitengine/purego"
	"github.com/wailsapp/wails/v3/pkg/application"

	common "github.com/soksak-app/core/packages/host/go/src/platform/darwin"
	"github.com/soksak-app/core/packages/host/go/src/platform/darwin/abi"
	"github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	"github.com/soksak-app/core/packages/host/wailsv3/src/platform/darwin/bindings"
	"github.com/soksak-app/core/packages/host/wailsv3/src/platform/darwin/nativecallback"
)

// The main-thread protocol of the native library starts in the init of the package, on the main goroutine, which the application
// package of Wails locked to the main thread in its own init, before the start of the host and before Run
// (docs/spec/hosts.md#main-thread-of-the-wails-host). The start loads libsoksak-darwin.dylib, records the main thread with syscallX
// and crosscall2 of the purego replacement, installs the task entries of the protocol and starts the worker; the two hooks of the
// library become the handoffs of purego, so that each callback that AppKit enters on the main thread runs on the worker and each
// Objective-C message of the worker runs on the main thread; and Wails runs the application through the run loop of the library and
// counts the worker as its main thread. The provider binds the library with purego and installs no main-thread functions, which the
// start installed.
func init() {
	protocol, err := common.StartMainThread(purego.SyscallXAddress(), purego.Crosscall2Address())
	if err != nil {
		panic(err)
	}
	purego.SetHandoff(protocol.Call, protocol.Callback)
	platform.RegisterMacOptions(application.MacOptions{RunLoop: protocol.Run, WorkerQuery: protocol.IsWorker})
	if err := common.InstallNativeProvider(func(callbacks abi.Callbacks) (abi.NativeFunctions, error) {
		library, err := common.NativeLibrary()
		if err != nil {
			return abi.NativeFunctions{}, err
		}
		functions, err := bindings.Functions(library)
		if err != nil {
			return abi.NativeFunctions{}, err
		}
		if err = functions.Validate(); err != nil {
			return abi.NativeFunctions{}, err
		}
		// Resolve before allocating addresses from purego's permanent callback pool.
		address, err := common.RequiredSymbol(library, "sp_host_callbacks_install")
		if err != nil {
			return abi.NativeFunctions{}, err
		}
		var install func(unsafe.Pointer) *byte
		purego.RegisterFunc(&install, address)
		table, err := nativecallback.Bind(callbacks)
		if err != nil {
			return abi.NativeFunctions{}, err
		}
		if err = abi.InstallationError("native callback registration", install(unsafe.Pointer(&table[0]))); err != nil {
			return abi.NativeFunctions{}, err
		}
		return functions, nil
	}); err != nil {
		panic(err)
	}
}
