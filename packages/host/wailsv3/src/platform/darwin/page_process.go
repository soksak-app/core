//go:build darwin

package darwin

import (
	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	"github.com/soksak-app/core/packages/host/wailsv3/src/platform"
)

// layer is the platform.Platform of macOS.
type layer struct{}

func init() { platform.Register(layer{}) }

// WatchPageProcessEnd delivers the event of Wails for the end of the WebContent process of the main web view of window, after
// which Wails loads the page again.
func (layer) WatchPageProcessEnd(window *application.WebviewWindow, ended func()) {
	window.OnWindowEvent(events.Mac.WebViewWebContentProcessDidTerminate, func(*application.WindowEvent) { ended() })
}
