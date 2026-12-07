//go:build darwin

package darwin

import (
	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"
)

// WatchOcclusion delivers the event of Wails for a change of the occlusion state of the NSWindow of window: Wails sends WindowShow
// when the state becomes visible and WindowHide when the window becomes completely covered.
func (layer) WatchOcclusion(window *application.WebviewWindow, visible bool, changed func()) {
	event := events.Mac.WindowHide
	if visible {
		event = events.Mac.WindowShow
	}
	window.OnWindowEvent(event, func(*application.WindowEvent) { changed() })
}
