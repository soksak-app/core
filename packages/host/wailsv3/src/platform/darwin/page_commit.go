//go:build darwin

package darwin

import "github.com/wailsapp/wails/v3/pkg/events"

// PageCommitEvent is the event that Wails sends when the WKWebView of a window commits a navigation.
func (layer) PageCommitEvent() events.WindowEventType { return events.Mac.WebViewDidCommitNavigation }
