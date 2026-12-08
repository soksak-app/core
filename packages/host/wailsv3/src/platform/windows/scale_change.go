//go:build windows

package windows

import (
	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"
)

// WatchScaleChange delivers the event of Wails for a change of the DPI of the window of window, which Wails sends at each
// WM_DPICHANGED: Windows sends that message when the scale of the monitor of the window changes or the window moves to a monitor of
// another scale.
func (layer) WatchScaleChange(window *application.WebviewWindow, changed func()) {
	window.OnWindowEvent(events.Windows.WindowDPIChanged, func(*application.WindowEvent) { changed() })
}
