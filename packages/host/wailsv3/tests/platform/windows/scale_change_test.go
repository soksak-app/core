//go:build windows

package windows

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The Windows layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/windows"
)

// Wails sends WindowDPIChanged of Windows at each WM_DPICHANGED of a window, so the Windows layer delivers that event as the change of
// the scale.
// contract: wailsv3.windows.scale-change-is-the-dpi-change
func TestTheWindowsLayerDeliversTheChangeOfTheDPI(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	app := application.New(application.Options{Name: "soksak-scale-change-test"})
	window := app.Window.New()
	changed := make(chan struct{})
	layer.WatchScaleChange(window, func() { close(changed) })
	window.HandleWindowEvent(uint(events.Windows.WindowDPIChanged))
	<-changed
}
