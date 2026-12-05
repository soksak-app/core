//go:build darwin

package darwin

import (
	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"
)

// WatchScaleChange delivers the event of Wails for a change of the backing properties of the NSWindow of window, which AppKit
// sends when the backing scale of the window changes.
func (layer) WatchScaleChange(window *application.WebviewWindow, changed func()) {
	window.OnWindowEvent(events.Mac.WindowDidChangeBackingProperties, func(*application.WindowEvent) { changed() })
}
