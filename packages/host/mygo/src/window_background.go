package adapter

import (
	"fmt"
	"strconv"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// backgroundColor returns the native background colour of a window: the colour that the host read from the stored theme. An empty
// Background sets no colour, because the host read none, and the framework then draws the window without one.
func backgroundColor(options host.WindowOptions) string {
	return options.Background
}

// checkHexBackground returns an error for a colour that is not of the form #rrggbb. The mygo library takes any CSS colour, so the
// host refuses the other forms itself, as the Wails host does (docs/spec/host-contract.md#contract-cases).
func checkHexBackground(color string) error {
	if len(color) != 7 || color[0] != '#' {
		return fmt.Errorf("window background %q is not #rrggbb", color)
	}
	if _, err := strconv.ParseUint(color[1:], 16, 32); err != nil {
		return fmt.Errorf("window background %q is not #rrggbb: %w", color, err)
	}
	return nil
}
