//go:build linux

package linux

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/linux"
)

// The Linux layer of the Wails framework adapter starts the main-thread protocol of the native library in the init of its package,
// so the start of the host finds both main-thread functions, and registers the run loop and the worker query of the protocol as
// the Linux options of the application.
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
}
