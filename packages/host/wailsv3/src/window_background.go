package adapter

import (
	"fmt"
	"strconv"

	"github.com/wailsapp/wails/v3/pkg/application"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// backgroundRGBA parses a window background of the form #rrggbb into the colour of the Wails window options.
func backgroundRGBA(color string) (application.RGBA, error) {
	if err := host.CheckHexColour(color); err != nil {
		return application.RGBA{}, err
	}
	value, err := strconv.ParseUint(color[1:], 16, 32)
	if err != nil {
		return application.RGBA{}, fmt.Errorf("window background %q is not #rrggbb: %w", color, err)
	}
	return application.NewRGB(uint8(value>>16), uint8(value>>8), uint8(value)), nil
}

// WindowBackground returns the background of a new window: the colour that the host read from the stored theme, parsed from #rrggbb.
// A window without a stored background sets no colour, so the zero colour is returned and no colour is substituted for it.
func WindowBackground(options host.WindowOptions) (application.RGBA, error) {
	if options.Background == "" {
		return application.RGBA{}, nil
	}
	return backgroundRGBA(options.Background)
}
