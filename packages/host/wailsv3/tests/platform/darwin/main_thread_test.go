//go:build darwin

package darwin

import (
	"strings"
	"testing"

	"github.com/ebitengine/purego"
	"github.com/wailsapp/wails/v3/pkg/application"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	common "github.com/soksak-app/core/packages/host/go/src/platform/darwin"
	"github.com/soksak-app/core/packages/host/go/src/platform/darwin/abi"
	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The macOS layer starts the main-thread protocol of the native library in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/darwin"
)

// The macOS layer starts the main-thread protocol of the native library before the start of the host, so the start finds both
// main-thread functions, installs the native provider of the adapter, after which a later provider is refused, and registers the
// run loop and the worker query of the protocol as the macOS options of Wails. Run of the adapter starts the application with
// them: TestMain runs this package inside a real NSApplication started with the options of the layer, as Run does, so the
// main-thread work of Wails runs on the worker of the protocol, which the worker query names, and a goroutine of the tests does not.
// contract: wailsv3.darwin.layer-starts-the-main-thread-protocol
func TestTheMacOSLayerStartsTheMainThreadProtocol(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if err := system.RequireMainThread(); err != nil {
		t.Fatalf("the start of the host failed with %v, want the main-thread functions of the protocol", err)
	}
	err = common.InstallNativeProvider(func(abi.Callbacks) (abi.NativeFunctions, error) { return abi.NativeFunctions{}, nil })
	if err == nil || !strings.Contains(err.Error(), "already installed or startup has begun") {
		t.Fatalf("a second provider answered %v, want the refusal of a second provider", err)
	}
	options := adapterplatform.MacOptions()
	if options.RunLoop == 0 || options.WorkerQuery == 0 {
		t.Fatalf("the layer registered the run loop %#x and the worker query %#x, want both", options.RunLoop, options.WorkerQuery)
	}
	launch := adapter.LaunchMacOptions()
	if launch.RunLoop != options.RunLoop || launch.WorkerQuery != options.WorkerQuery {
		t.Fatalf("Run starts the application with the run loop %#x and the worker query %#x, want %#x and %#x of the layer",
			launch.RunLoop, launch.WorkerQuery, options.RunLoop, options.WorkerQuery)
	}
	var isWorker func() bool
	purego.RegisterFunc(&isWorker, options.WorkerQuery)
	if isWorker() {
		t.Fatal("the worker query names a goroutine of the tests as the worker of the protocol")
	}
	if !application.InvokeSyncWithResult(isWorker) {
		t.Fatal("the main-thread work of Wails runs off the worker of the protocol, so the application does not run inside its run loop")
	}
}
