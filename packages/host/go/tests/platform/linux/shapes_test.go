//go:build linux

package linux

// The shapes of the Linux module (src/platform/linux/shapes.go) against the native library and a real GTK window on the X server.

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// A shape is a child of the composition of a window, so a window without a registered main web view refuses it with the reason
// that names the missing view.
// contract: platform.linux.shape-needs-a-main-web-view
func TestAWindowWithoutAMainWebViewRefusesAShape(t *testing.T) {
	system := current(t)
	window := shownTestWindow(t, 40, 40)
	shape, err := system.CreateShape(platform.Window(window.window), 10, 10, 40, 20)
	if err == nil || err.Error() != "the window has no registered main web view and no native view for a shape" {
		t.Fatalf("a window without a main web view answered the shape %v and %v", shape, err)
	}
}
