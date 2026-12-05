//go:build darwin

package darwin

import (
	"testing"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	adapterplatform "github.com/soksak-app/core/packages/host/wailsv3/src/platform"
	// The macOS layer registers itself in the init of its package.
	_ "github.com/soksak-app/core/packages/host/wailsv3/src/platform/darwin"
)

// Wails reports a change of the backing scale of a window only with the macOS event of a change of the backing properties of the
// NSWindow, so the macOS layer delivers that event as the change of the scale.
// contract: wailsv3.darwin.scale-change-is-the-backing-properties-change
func TestTheMacOSLayerDeliversTheChangeOfTheBackingProperties(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	app := application.New(application.Options{Name: "soksak-scale-change-test"})
	window := app.Window.New()
	changed := make(chan struct{})
	layer.WatchScaleChange(window, func() { close(changed) })
	window.HandleWindowEvent(uint(events.Mac.WindowDidChangeBackingProperties))
	<-changed
}
