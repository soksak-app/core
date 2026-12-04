//go:build windows

package windows

import (
	"strings"
	"testing"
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
