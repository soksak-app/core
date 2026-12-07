//go:build windows

package windows

import "github.com/wailsapp/wails/v3/pkg/events"

// PageCommitEvent is the event that Wails sends when the navigation of the WebView2 of a window completed. Wails sends no event at the
// commit of a navigation on Windows, and the completion of a navigation follows its commit.
func (layer) PageCommitEvent() events.WindowEventType {
	return events.Windows.WebViewNavigationCompleted
}
