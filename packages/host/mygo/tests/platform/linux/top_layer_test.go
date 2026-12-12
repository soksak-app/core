//go:build linux

package linux

import (
	"testing"

	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
	_ "github.com/soksak-app/core/packages/host/mygo/src/platform/linux"
)

// The Linux layer of the mygo framework adapter registers in the init of its package that its surface shapes the window of its
// drawing area when mygo draws the frames in memory, so the covers of the top layer show opaque there
// (docs/spec/native-surfaces.md#top-layer).
// contract: mygo.linux.surface-shapes-the-window-drawn-in-memory
func TestTheLinuxLayerRegistersThatItsSurfaceShapesTheWindowDrawnInMemory(t *testing.T) {
	if !adapterplatform.ShapesWindowInMemory() {
		t.Fatal("the Linux layer did not register that its surface shapes the window drawn in memory")
	}
}
