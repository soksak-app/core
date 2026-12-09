//go:build linux

package linux

import (
	"testing"

	"github.com/ebitengine/purego"
	"github.com/wailsapp/wails/v3/pkg/application"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/linux"
)

// The Linux layer of the Wails framework adapter starts the main-thread protocol of the native library in the init of its package,
// so the start of the host finds both main-thread functions, and registers the run loop and the worker query of the protocol as
// the Linux options of the application. Run of the adapter starts the application with them: TestMain runs this package inside
// the application started with the options of the layer, as Run does, so the main-thread work of Wails runs on the worker of the
// protocol, which the worker query names, and a goroutine of the tests does not.
// contract: wailsv3.linux.layer-starts-the-main-thread-protocol
func TestTheLinuxLayerStartsTheMainThreadProtocol(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if err := system.RequireMainThread(); err != nil {
		t.Fatalf("the start of the host failed with %v, want the main-thread functions of the protocol", err)
	}
	options := adapterplatform.LinuxOptions()
	if options.RunLoop == 0 || options.WorkerQuery == 0 {
		t.Fatalf("the layer registered the run loop %#x and the worker query %#x, want both", options.RunLoop, options.WorkerQuery)
	}
	launch := adapter.LaunchLinuxOptions()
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
