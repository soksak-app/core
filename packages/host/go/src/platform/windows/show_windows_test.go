//go:build windows

package windows

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The show of a hidden window makes it visible, and a second show of the shown window changes nothing and succeeds.
// contract: platform.windows.show.show-makes-a-hidden-window-visible
func TestAShowMakesTheWindowVisible(t *testing.T) {
	window := testWindow(t)
	// default: IsWindowVisible sets no error that GetLastError reads, so its value is the whole answer.
	if visible, _, _ := procIsWindowVisible.Call(window); visible != 0 {
		t.Fatal("the test window is visible before the show")
	}
	for show := 1; show <= 2; show++ {
		if err := (implementation{}).ShowWindow(platform.Window(window)); err != nil {
			t.Fatalf("show %d: %v", show, err)
		}
		// default: as above.
		if visible, _, _ := procIsWindowVisible.Call(window); visible == 0 {
			t.Fatalf("the window is hidden after show %d", show)
		}
	}
}
