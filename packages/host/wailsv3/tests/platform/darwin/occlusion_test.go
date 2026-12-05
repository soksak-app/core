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

// Wails reports a change of the occlusion state of the NSWindow with the macOS events WindowShow, when the window becomes visible,
// and WindowHide, when it becomes completely covered, so the macOS layer delivers each of them as that change.
// contract: wailsv3.darwin.occlusion-is-the-wails-show-and-hide
func TestTheMacOSLayerDeliversTheChangesOfTheOcclusionState(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	app := application.New(application.Options{Name: "soksak-occlusion-test"})
	window := app.Window.New()
	shown, hidden := make(chan struct{}), make(chan struct{})
	layer.WatchOcclusion(window, true, func() { close(shown) })
	layer.WatchOcclusion(window, false, func() { close(hidden) })
	window.HandleWindowEvent(uint(events.Mac.WindowShow))
	<-shown
	window.HandleWindowEvent(uint(events.Mac.WindowHide))
	<-hidden
}
