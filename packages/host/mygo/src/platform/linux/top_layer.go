//go:build linux

package linux

import "github.com/soksak-app/core/packages/host/mygo/src/platform"

// A Linux surface whose frames mygo draws in memory shapes the window of its drawing area, so the covers of the top layer show
// opaque; the frames of the GPU renderer go through its surface and blend (docs/spec/native-surfaces.md#top-layer).
func init() { platform.RegisterShapesWindowInMemory() }
