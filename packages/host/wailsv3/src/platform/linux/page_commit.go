//go:build linux

package linux

import "github.com/wailsapp/wails/v3/pkg/events"

// PageCommitEvent is the event that Wails sends when the load of the WebKitGTK web view of a window reaches its commit, the stage
// at which the web view received the first data of the new page.
func (layer) PageCommitEvent() events.WindowEventType { return events.Linux.WindowLoadCommitted }
