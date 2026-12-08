//go:build windows

package windows

import "github.com/soksak-app/core/packages/host/mygo/src/platform"

// mygo draws the minimize, maximize and close buttons of a window with a hidden title bar on Windows itself, at the height of its
// title bar, so the adapter gives the host the title bar of its windows in place of the Windows layer of the host, whose caption
// buttons of the system keep the caption height of the system (docs/spec/hosts.md#window-buttons).
func init() { platform.RegisterWindowButtons() }
