// The title bar row is the design height of 38 points: the title bar of the design, .tb, holds the tools and the tabs of the bar.
package workbench_test

import "testing"

// The title bar row is 38 points high, as the design draws it.
func TestTheTitleBarRowIsThirtyEightPointsHigh(t *testing.T) {
	f := projectWithPlugins(t)
	box := f.box("core.chrome.bar", "")
	if box.H != 38 {
		t.Fatalf("the title bar row is %v points high, want the design height 38", box.H)
	}
}
