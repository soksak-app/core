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

// Wails reports the end of the WebContent process of the main web view of a window with the macOS event
// WebViewWebContentProcessDidTerminate, so the macOS layer delivers that event as the end of the page process.
// contract: wailsv3.darwin.page-process-end-is-the-web-content-termination
func TestTheMacOSLayerDeliversTheEndOfTheWebContentProcess(t *testing.T) {
	layer, err := adapterplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	app := application.New(application.Options{Name: "soksak-page-process-test"})
	window := app.Window.New()
	ended := make(chan struct{})
	layer.WatchPageProcessEnd(window, func() { close(ended) })
	window.HandleWindowEvent(uint(events.Mac.WebViewWebContentProcessDidTerminate))
	<-ended
}
