package adapter

import (
	host "github.com/soksak-app/core/packages/host/go/src"
)

// backgroundColor returns the native background colour of a window: the colour that the host read from the stored theme. An empty
// Background sets no colour, because the host read none, and the framework then draws the window without one.
func backgroundColor(options host.WindowOptions) string {
	return options.Background
}
