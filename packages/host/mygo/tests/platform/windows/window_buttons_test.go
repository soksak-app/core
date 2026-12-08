//go:build windows

package windows

// Checks the registration of the Windows layer of the mygo framework adapter (src/platform/windows/window_buttons.go).

import (
	"testing"

	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
	// The Windows layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/mygo/src/platform/windows"
)

// mygo draws the window buttons of its windows on Windows itself, so the Windows layer registers them, and the adapter gives the host
// the title bar of its windows (docs/spec/hosts.md#window-buttons).
// contract: mygo.framework.window-buttons-fill-the-title-bar
func TestTheWindowsLayerRegistersTheWindowButtonsOfMygo(t *testing.T) {
	if !adapterplatform.DrawsWindowButtons() {
		t.Fatal("the Windows layer of the mygo framework adapter registered no window buttons of mygo")
	}
}
