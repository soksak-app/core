//go:build windows

package windows

import (
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The show of a window that is already shown is no failure and no event of the window, so it records nothing.
// contract: platform.windows.show.show-of-a-shown-window-records-nothing
func TestTheShowOfAShownWindowRecordsNothing(t *testing.T) {
	holdDesktop(t)
	captureNativeRecords()
	window := testWindow(t)
	showNow(window)
	from := recordCount()
	showNow(window)
	nativeRecords.Lock()
	defer nativeRecords.Unlock()
	for _, record := range nativeRecords.all[from:] {
		if strings.Contains(record.event, ".record.") && record.fields["where"] == "window show" {
			t.Fatalf("the show of a shown window recorded %v", record)
		}
	}
}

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
