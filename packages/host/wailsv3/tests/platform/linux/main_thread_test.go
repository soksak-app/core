//go:build linux

package linux

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The Linux layer of the Wails framework adapter installs the worker function, the main function and the worker query of the Wails
// fork in the init of its package, so the start of the host finds every main-thread function.
// contract: wailsv3.linux.layer-installs-the-main-thread-functions
func TestTheLinuxLayerInstallsTheMainThreadFunctionsOfWails(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if err := system.RequireMainThread(); err != nil {
		t.Fatalf("the start of the host failed with %v, want the functions of the Wails worker", err)
	}
}
