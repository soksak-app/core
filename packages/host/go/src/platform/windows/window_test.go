//go:build windows

package windows

import "testing"

// contract: platform.windows.window.resize-animation-needs-no-process-setting
func TestTheInstantResizeChangesNothingForTheProcess(t *testing.T) {
	if err := (implementation{}).InstantWindowResize(); err != nil {
		t.Fatal(err)
	}
}
